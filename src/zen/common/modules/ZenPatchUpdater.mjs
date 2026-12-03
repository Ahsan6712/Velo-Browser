// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Velo Update Wizard (`ZenPatchUpdater.mjs`)
 * Dedicated 3-step Update & Rollback Wizard accessible via Menu Bar -> Update:
 *   Step 1: Select Patch (Check GitHub Latest, HTTPS URL, or Local .zip offline)
 *   Step 2: Review & Verify (Inspect patch.json, changelog.md, instructions.md & SHA-256)
 *   Step 3: Install & Restart (Live progress bar, %, byte progress, backup, codesign, restart)
 */

const HTML_NS = "http://www.w3.org/1999/xhtml";
const BACKUP_DIR_NAME = "velo-patch-backups";
const GITHUB_RELEASES_API =
  "https://api.github.com/repos/Ahsan6712/Velo-Browser/releases?per_page=20";

function sanitizeRelPath(rel) {
  if (typeof rel !== "string" || !rel) {
    return null;
  }
  const normalized = rel.replace(/\\/g, "/").replace(/^\/+/, "");
  if (!normalized || normalized.includes("\0")) {
    return null;
  }
  const parts = normalized.split("/");
  if (parts.some(p => !p || p === "." || p === "..")) {
    return null;
  }
  return parts.join("/");
}

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "0 B";
  }
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function sha256Hex(uint8) {
  const digest = await crypto.subtle.digest("SHA-256", uint8);
  return Array.from(new Uint8Array(digest), b =>
    b.toString(16).padStart(2, "0")
  ).join("");
}

function runShell(cmd) {
  return new Promise((resolve, reject) => {
    try {
      const sh = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      sh.initWithPath("/bin/sh");
      const proc = Cc["@mozilla.org/process/util;1"].createInstance(
        Ci.nsIProcess
      );
      proc.init(sh);
      proc.runwAsync(["-c", cmd], 2, {
        observe(subject, topic) {
          if (topic === "process-finished") {
            if (proc.exitValue === 0) {
              resolve(0);
            } else {
              reject(new Error(`Shell command exited with ${proc.exitValue}`));
            }
          } else if (topic === "process-failed") {
            reject(new Error("Shell process failed to launch"));
          }
        },
      });
    } catch (e) {
      reject(e);
    }
  });
}

function shellQuote(s) {
  return `'${String(s).replace(/'/g, `'\\''`)}'`;
}

function getAppBundlePath() {
  const greDir = Services.dirsvc.get("GreD", Ci.nsIFile);
  const appDir = greDir.parent?.parent;
  if (appDir?.path?.endsWith(".app")) {
    return appDir.path;
  }
  return null;
}

export function openExternalUpdater(edition = "fast") {
  const candidates = [
    "/Applications/Velo Updater.app/Contents/MacOS/velo-updater",
    "/Applications/Velo Fast.app/Contents/Helpers/Velo Updater.app/Contents/MacOS/velo-updater",
    "/Applications/Velo Light.app/Contents/Helpers/Velo Updater.app/Contents/MacOS/velo-updater",
  ];
  for (const binPath of candidates) {
    try {
      const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      f.initWithPath(binPath);
      if (f.exists()) {
        const proc = Cc["@mozilla.org/process/util;1"].createInstance(
          Ci.nsIProcess
        );
        proc.init(f);
        const args = ["--edition", String(edition || "fast")];
        proc.run(false, args, args.length);
        return true;
      }
    } catch {}
  }
  return false;
}

function createWizardOverlay(win) {
  const doc = win.document;
  doc.getElementById("velo-patch-updater-overlay")?.remove();

  const h = (tag, attrs = {}, children = []) => {
    const el = doc.createElementNS(HTML_NS, tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (k === "text") {
        el.textContent = v;
      } else {
        el.setAttribute(k, v);
      }
    }
    for (const c of children) {
      if (c) {
        el.appendChild(c);
      }
    }
    return el;
  };

  const pillStyle = active =>
    `flex:1;text-align:center;padding:6px 8px;border-radius:8px;font-size:11px;font-weight:600;transition:all 0.14s ease;` +
    (active
      ? "background:light-dark(rgba(14,165,233,0.14),rgba(56,189,248,0.16));color:light-dark(#0284c7,#38bdf8);border:1px solid light-dark(rgba(14,165,233,0.36),rgba(56,189,248,0.38));"
      : "background:light-dark(rgba(0,0,0,0.05),rgba(255,255,255,0.06));color:inherit;opacity:0.72;border:1px solid transparent;");

  const step1Pill = h("div", { text: "1. Select Patch", style: pillStyle(true) });
  const step2Pill = h("div", { text: "2. Review & Verify", style: pillStyle(false) });
  const step3Pill = h("div", { text: "3. Install & Restart", style: pillStyle(false) });

  const stageEl = h("div", {
    id: "velo-patch-stage",
    text: "Choose a Velo patch archive (.zip) or check GitHub for the latest update.",
    style: "font-size:12px;opacity:0.86;",
  });

  const pctEl = h("div", {
    id: "velo-patch-pct",
    text: "0%",
    style:
      "font-size:13px;font-weight:700;font-variant-numeric:tabular-nums;color:light-dark(#0284c7,#38bdf8);",
  });

  const bytesEl = h("div", {
    id: "velo-patch-bytes",
    text: "Offline-ready · self-contained .zip",
    style: "font-size:11px;opacity:0.65;font-variant-numeric:tabular-nums;",
  });

  const barFill = h("div", {
    id: "velo-patch-bar-fill",
    style:
      "height:100%;width:0%;border-radius:999px;background:linear-gradient(90deg,light-dark(#0ea5e9,#38bdf8),#6366f1);transition:width 0.18s ease;",
  });

  const barTrack = h(
    "div",
    {
      style:
        "width:100%;height:8px;border-radius:999px;background:light-dark(rgba(0,0,0,0.1),rgba(255,255,255,0.14));overflow:hidden;",
    },
    [barFill]
  );

  const changelogBox = h("pre", {
    id: "velo-patch-changelog",
    style:
      "display:none;max-height:180px;overflow:auto;margin:2px 0;padding:10px 12px;border-radius:9px;border:1px solid light-dark(rgba(0,0,0,0.08),rgba(255,255,255,0.1));background:light-dark(rgba(0,0,0,0.04),rgba(0,0,0,0.28));font-size:11px;line-height:1.48;white-space:pre-wrap;font-family:ui-monospace,SFMono-Regular,monospace;",
  });

  const urlInput = h("input", {
    type: "url",
    id: "velo-patch-url-input",
    placeholder: "https://.../VELO-patch.zip or /path/to/patch.zip",
    style:
      "flex:1;min-width:0;padding:8px 10px;border-radius:8px;border:1px solid light-dark(rgba(0,0,0,0.14),rgba(255,255,255,0.16));background:light-dark(#fff,rgba(0,0,0,0.24));color:inherit;font-size:12px;outline:none;",
  });

  const pickBtn = h("button", {
    type: "button",
    id: "velo-patch-pick-btn",
    text: "Local .zip…",
    style:
      "padding:8px 11px;border-radius:8px;border:1px solid light-dark(rgba(0,0,0,0.14),rgba(255,255,255,0.16));background:light-dark(rgba(0,0,0,0.05),rgba(255,255,255,0.08));color:inherit;font-size:12px;font-weight:600;cursor:pointer;",
  });

  const checkBtn = h("button", {
    type: "button",
    id: "velo-patch-check-btn",
    text: "Check GitHub",
    style:
      "padding:8px 11px;border-radius:8px;border:1px solid light-dark(rgba(14,165,233,0.45),rgba(56,189,248,0.45));background:light-dark(rgba(14,165,233,0.1),rgba(56,189,248,0.12));color:light-dark(#0284c7,#38bdf8);font-size:12px;font-weight:600;cursor:pointer;",
  });

  const rollbackBtn = h("button", {
    type: "button",
    id: "velo-patch-rollback-btn",
    text: "Rollback",
    style:
      "padding:8px 10px;border-radius:8px;border:1px solid light-dark(rgba(0,0,0,0.14),rgba(255,255,255,0.16));background:transparent;color:inherit;font-size:12px;cursor:pointer;",
  });

  const backBtn = h("button", {
    type: "button",
    id: "velo-patch-back-btn",
    text: "← Back",
    style:
      "display:none;padding:8px 11px;border-radius:8px;border:1px solid light-dark(rgba(0,0,0,0.14),rgba(255,255,255,0.16));background:transparent;color:inherit;font-size:12px;cursor:pointer;",
  });

  const nextBtn = h("button", {
    type: "button",
    id: "velo-patch-install-btn",
    text: "Next: Inspect Patch →",
    style:
      "padding:8px 14px;border-radius:8px;border:none;background:light-dark(#0ea5e9,#38bdf8);color:#06121a;font-size:12px;font-weight:700;cursor:pointer;",
  });

  const closeBtn = h("button", {
    type: "button",
    id: "velo-patch-close-btn",
    text: "Close",
    style:
      "padding:8px 10px;border-radius:8px;border:1px solid rgba(128,128,128,0.28);background:transparent;color:inherit;font-size:12px;cursor:pointer;",
  });

  const controlsRow = h(
    "div",
    { style: "display:flex;gap:6px;align-items:center;" },
    [urlInput, pickBtn]
  );

  const actionsRow = h(
    "div",
    {
      style:
        "display:flex;gap:8px;justify-content:space-between;align-items:center;margin-top:4px;",
    },
    [
      h("div", { style: "display:flex;gap:6px;" }, [closeBtn, rollbackBtn, backBtn]),
      h("div", { style: "display:flex;gap:6px;" }, [checkBtn, nextBtn]),
    ]
  );

  const card = h(
    "div",
    {
      style:
        "width:500px;max-width:94vw;padding:20px 22px;border-radius:14px;background:light-dark(#f8fafc,#141720);color:light-dark(#0f172a,#f1f5f9);border:1px solid light-dark(rgba(0,0,0,0.12),rgba(255,255,255,0.14));box-shadow:0 22px 60px rgba(0,0,0,0.48);display:flex;flex-direction:column;gap:11px;font-family:system-ui,-apple-system,sans-serif;",
    },
    [
      h(
        "div",
        {
          style: "display:flex;justify-content:space-between;align-items:center;",
        },
        [
          h("div", {
            text: "Velo Pro Update Wizard",
            style: "font-weight:700;font-size:15px;",
          }),
          pctEl,
        ]
      ),
      h("div", { style: "display:flex;gap:6px;" }, [
        step1Pill,
        step2Pill,
        step3Pill,
      ]),
      stageEl,
      barTrack,
      bytesEl,
      controlsRow,
      changelogBox,
      actionsRow,
    ]
  );

  const overlay = h(
    "div",
    {
      id: "velo-patch-updater-overlay",
      style:
        "position:fixed;inset:0;z-index:2147483647;background:rgba(8,10,15,0.62);backdrop-filter:blur(8px);display:flex;align-items:center;justify-content:center;",
    },
    [card]
  );

  doc.documentElement.appendChild(overlay);

  const setStep = step => {
    step1Pill.setAttribute("style", pillStyle(step === 1));
    step2Pill.setAttribute("style", pillStyle(step === 2));
    step3Pill.setAttribute("style", pillStyle(step === 3));
    controlsRow.style.display = step === 1 ? "flex" : "none";
    checkBtn.style.display = step === 1 ? "inline-block" : "none";
    rollbackBtn.style.display = step === 1 ? "inline-block" : "none";
    backBtn.style.display = step === 2 ? "inline-block" : "none";
    changelogBox.style.display = step >= 2 ? "block" : "none";
    nextBtn.style.display = step === 3 ? "none" : "inline-block";
    nextBtn.textContent =
      step === 1 ? "Next: Inspect Patch →" : "Install & Restart Velo";
  };

  const setProgress = (pct, stageText, bytesText = null) => {
    const clamped = Math.max(0, Math.min(100, Math.round(pct)));
    barFill.style.width = `${clamped}%`;
    pctEl.textContent = `${clamped}%`;
    if (stageText !== null) {
      stageEl.textContent = stageText;
    }
    if (bytesText !== null) {
      bytesEl.textContent = bytesText;
    }
  };

  const setBusy = busy => {
    urlInput.disabled = busy;
    pickBtn.disabled = busy;
    checkBtn.disabled = busy;
    rollbackBtn.disabled = busy;
    backBtn.disabled = busy;
    nextBtn.disabled = busy;
    closeBtn.disabled = busy;
  };

  const closeOverlay = () => {
    win.removeEventListener("keydown", onEsc, true);
    overlay.remove();
  };
  const onEsc = e => {
    if (e.key === "Escape" && !nextBtn.disabled) {
      e.preventDefault();
      closeOverlay();
    }
  };
  win.addEventListener("keydown", onEsc, true);
  closeBtn.addEventListener("click", closeOverlay);

  return {
    overlay,
    urlInput,
    pickBtn,
    checkBtn,
    rollbackBtn,
    backBtn,
    nextBtn,
    closeBtn,
    changelogBox,
    setStep,
    setProgress,
    setBusy,
  };
}

async function downloadZipWithProgress(url, destPath, ui) {
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    throw new Error("Invalid patch URL.");
  }
  if (parsed.protocol !== "https:") {
    throw new Error("Only HTTPS patch URLs are permitted.");
  }

  ui.setProgress(5, "Connecting to patch server…", parsed.hostname);
  const resp = await fetch(parsed.href, {
    signal:
      typeof AbortSignal?.timeout === "function"
        ? AbortSignal.timeout(120000)
        : undefined,
  });
  if (!resp.ok) {
    throw new Error(`Patch download failed (HTTP ${resp.status}).`);
  }

  const total = Number(resp.headers.get("content-length")) || 0;
  if (!resp.body) {
    const buf = new Uint8Array(await resp.arrayBuffer());
    await IOUtils.write(destPath, buf);
    ui.setProgress(45, "Download complete.", formatBytes(buf.byteLength));
    return destPath;
  }

  const reader = resp.body.getReader();
  const chunks = [];
  let received = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) {
      break;
    }
    chunks.push(value);
    received += value.byteLength;
    if (total > 0) {
      const pct = 5 + (received / total) * 40;
      ui.setProgress(
        pct,
        "Downloading update patch…",
        `${formatBytes(received)} / ${formatBytes(total)}`
      );
    } else {
      ui.setProgress(25, "Downloading update patch…", formatBytes(received));
    }
  }

  const merged = new Uint8Array(received);
  let offset = 0;
  for (const c of chunks) {
    merged.set(c, offset);
    offset += c.byteLength;
  }
  await IOUtils.write(destPath, merged);
  ui.setProgress(45, "Patch downloaded.", `${formatBytes(received)} saved`);
  return destPath;
}

function resolveTarget(target, omniStageDir, appBaseDir, profileDir) {
  if (typeof target !== "string") {
    throw new Error("Invalid target path.");
  }
  for (const [scheme, root] of [
    ["omni://", omniStageDir],
    ["app://", appBaseDir],
    ["profile://", profileDir],
  ]) {
    if (target.startsWith(scheme)) {
      const rel = sanitizeRelPath(target.slice(scheme.length));
      if (!rel) {
        throw new Error(`Unsafe target path rejected: ${target}`);
      }
      return {
        scheme,
        rel,
        absPath: PathUtils.join(root, ...rel.split("/")),
      };
    }
  }
  throw new Error(`Unsupported target scheme: ${target}`);
}

async function inspectPatchZip(zipPath, ui) {
  const tmpBase = PathUtils.join(
    PathUtils.tempDir,
    `velo_patch_${Date.now()}`
  );
  const extractDir = PathUtils.join(tmpBase, "extracted");

  ui.setProgress(52, "Extracting patch archive…");
  await IOUtils.makeDirectory(extractDir, { createAncestors: true });
  await runShell(
    `/usr/bin/unzip -oq ${shellQuote(zipPath)} -d ${shellQuote(extractDir)}`
  );

  const manifestPath = PathUtils.join(extractDir, "patch.json");
  if (!(await IOUtils.exists(manifestPath))) {
    await IOUtils.remove(tmpBase, { recursive: true, ignoreAbsent: true }).catch(() => {});
    throw new Error("Invalid patch .zip: missing patch.json.");
  }
  const manifest = await IOUtils.readJSON(manifestPath);
  if (
    manifest?.schemaVersion !== 1 ||
    !Array.isArray(manifest.operations) ||
    !manifest.operations.length
  ) {
    await IOUtils.remove(tmpBase, { recursive: true, ignoreAbsent: true }).catch(() => {});
    throw new Error("Invalid patch.json format or empty operations.");
  }

  ui.setProgress(62, "Verifying offline SHA-256 checksums…");
  for (const op of manifest.operations) {
    if (op.action === "replace" || op.action === "add") {
      const srcRel = sanitizeRelPath(op.source);
      if (!srcRel) {
        throw new Error(`Unsafe source path in patch.json: ${op.source}`);
      }
      const srcAbs = PathUtils.join(extractDir, ...srcRel.split("/"));
      const bytes = await IOUtils.read(srcAbs);
      if (op.sha256) {
        const actual = await sha256Hex(bytes);
        if (actual.toLowerCase() !== String(op.sha256).toLowerCase()) {
          throw new Error(`Offline SHA-256 mismatch for ${srcRel}`);
        }
      }
    }
  }

  const changelogPath = PathUtils.join(extractDir, "changelog.md");
  const instructionsPath = PathUtils.join(extractDir, "instructions.md");
  const clText = (await IOUtils.exists(changelogPath))
    ? await IOUtils.readUTF8(changelogPath)
    : "No changelog.md provided.";
  const instText = (await IOUtils.exists(instructionsPath))
    ? await IOUtils.readUTF8(instructionsPath)
    : "";

  return {
    tmpBase,
    extractDir,
    manifest,
    previewText: `${clText}${instText ? `\n\n---\n\n${instText}` : ""}`,
  };
}

async function applyVerifiedPatch(win, prepared, ui) {
  const { tmpBase, extractDir, manifest } = prepared;
  const omniStageDir = PathUtils.join(tmpBase, "omni");

  try {
    ui.setStep(3);
    const greDir = Services.dirsvc.get("GreD", Ci.nsIFile).path;
    const omniJaPath = PathUtils.join(greDir, "browser", "omni.ja");
    const appBaseDir = getAppBundlePath() || greDir;
    const profileDir = PathUtils.profileDir;

    const needsOmni = manifest.operations.some(op =>
      String(op.target).startsWith("omni://")
    );

    ui.setProgress(72, "Creating pre-patch backup…");
    const backupId = `${Date.now()}_${String(manifest.patchId || "patch").replace(/[^a-zA-Z0-9._-]/g, "_")}`;
    const backupDir = PathUtils.join(profileDir, BACKUP_DIR_NAME, backupId);
    await IOUtils.makeDirectory(backupDir, { createAncestors: true });

    if (needsOmni) {
      if (!(await IOUtils.exists(omniJaPath))) {
        throw new Error(`omni.ja not found at ${omniJaPath}`);
      }
      await IOUtils.copy(omniJaPath, PathUtils.join(backupDir, "omni.ja"));
      await IOUtils.makeDirectory(omniStageDir, { createAncestors: true });
      await runShell(
        `/usr/bin/unzip -oq ${shellQuote(omniJaPath)} -d ${shellQuote(omniStageDir)} || true`
      );
    }

    ui.setProgress(82, "Applying patch operations…");
    for (const op of manifest.operations) {
      const resolved = resolveTarget(
        op.target,
        omniStageDir,
        appBaseDir,
        profileDir
      );
      if (op.action === "replace" || op.action === "add") {
        const srcRel = sanitizeRelPath(op.source);
        const srcAbs = PathUtils.join(extractDir, ...srcRel.split("/"));
        await IOUtils.makeDirectory(PathUtils.parent(resolved.absPath), {
          createAncestors: true,
        });
        await IOUtils.copy(srcAbs, resolved.absPath);
      } else if (op.action === "patch") {
        if (typeof op.find !== "string" || typeof op.replace !== "string") {
          throw new Error(`Invalid patch op for ${op.target}`);
        }
        const existing = await IOUtils.readUTF8(resolved.absPath);
        if (!existing.includes(op.find)) {
          throw new Error(`Target snippet not found in ${op.target}`);
        }
        await IOUtils.writeUTF8(
          resolved.absPath,
          existing.replace(op.find, op.replace)
        );
      } else if (op.action === "delete") {
        await IOUtils.remove(resolved.absPath, { ignoreAbsent: true });
      } else {
        throw new Error(`Unknown patch action: ${op.action}`);
      }
    }

    if (needsOmni) {
      ui.setProgress(90, "Repacking browser omni.ja…");
      const newOmniPath = PathUtils.join(tmpBase, "omni.ja");
      await runShell(
        `cd ${shellQuote(omniStageDir)} && /usr/bin/zip -qr0X ${shellQuote(newOmniPath)} .`
      );
      await IOUtils.copy(newOmniPath, omniJaPath);
    }

    const appBundle = getAppBundlePath();
    if (Services.appinfo.OS === "Darwin" && appBundle) {
      ui.setProgress(95, "Re-signing Velo.app & clearing startup cache…");
      await runShell(
        `xattr -cr ${shellQuote(appBundle)} && codesign --force --deep --sign - ${shellQuote(appBundle)}`
      );
    }

    ui.setProgress(100, "Patch installed! Restarting Velo…", "100% Complete");
    await new Promise(r => win.setTimeout(r, 700));
    await clearMozillaUpdateCache();
    Services.appinfo.invalidateCachesOnRestart();
    Services.startup.quit(
      Ci.nsIAppStartup.eRestart | Ci.nsIAppStartup.eAttemptQuit
    );
  } finally {
    await IOUtils.remove(tmpBase, { recursive: true, ignoreAbsent: true }).catch(
      () => {}
    );
  }
}

async function clearMozillaUpdateCache() {
  const dirs = new Set();
  try {
    const updRoot = Services.dirsvc.get("UpdRootD", Ci.nsIFile)?.path;
    if (updRoot) {
      dirs.add(updRoot);
    }
  } catch {}
  try {
    if (Services.appinfo.OS === "Darwin") {
      const home = Services.dirsvc.get("Home", Ci.nsIFile)?.path;
      if (home) {
        dirs.add(
          PathUtils.join(
            home,
            "Library",
            "Caches",
            "Mozilla",
            "updates",
            "Applications",
            "Velo"
          )
        );
      }
    }
  } catch {}
  for (const dir of dirs) {
    await IOUtils.remove(dir, { recursive: true, ignoreAbsent: true }).catch(
      () => {}
    );
  }
}

export async function rollbackLastPatch() {
  const backupsRoot = PathUtils.join(PathUtils.profileDir, BACKUP_DIR_NAME);
  if (!(await IOUtils.exists(backupsRoot))) {
    throw new Error("No patch backups found.");
  }
  const entries = (await IOUtils.getChildren(backupsRoot)).sort().reverse();
  if (!entries.length) {
    throw new Error("No patch backups available to restore.");
  }
  const latest = entries[0];
  const backupOmni = PathUtils.join(latest, "omni.ja");
  if (!(await IOUtils.exists(backupOmni))) {
    throw new Error("Latest backup does not contain omni.ja.");
  }
  const greDir = Services.dirsvc.get("GreD", Ci.nsIFile).path;
  const omniJaPath = PathUtils.join(greDir, "browser", "omni.ja");
  await IOUtils.copy(backupOmni, omniJaPath);

  const appBundle = getAppBundlePath();
  if (Services.appinfo.OS === "Darwin" && appBundle) {
    await runShell(
      `xattr -cr ${shellQuote(appBundle)} && codesign --force --deep --sign - ${shellQuote(appBundle)}`
    );
  }
  await clearMozillaUpdateCache();
  Services.appinfo.invalidateCachesOnRestart();
  Services.startup.quit(
    Ci.nsIAppStartup.eRestart | Ci.nsIAppStartup.eAttemptQuit
  );
}

export async function findLatestPatchUrl() {
  const resp = await fetch(GITHUB_RELEASES_API, {
    headers: { Accept: "application/vnd.github+json" },
    signal:
      typeof AbortSignal?.timeout === "function"
        ? AbortSignal.timeout(10000)
        : undefined,
  });
  if (!resp.ok) {
    throw new Error(`GitHub check failed (HTTP ${resp.status}).`);
  }
  const releases = await resp.json();
  for (const rel of releases) {
    if (!String(rel.tag_name || "").startsWith("v1.1.")) {
      continue;
    }
    const asset = (rel.assets || []).find(a =>
      String(a.name || "").endsWith("-patch.zip")
    );
    if (asset?.browser_download_url) {
      return {
        url: asset.browser_download_url,
        name: asset.name,
        tag: rel.tag_name,
      };
    }
  }
  return null;
}

export function openPatchInstaller(win, prefillUrl = null, options = {}) {
  const ui = createWizardOverlay(win);
  let selectedLocalPath = null;
  let preparedPatch = null;
  let downloadedTempZip = null;
  let currentStep = 1;

  ui.setStep(1);
  if (prefillUrl) {
    ui.urlInput.value = prefillUrl;
  }
  if (options.statusMessage) {
    ui.setProgress(0, options.statusMessage);
  }

  const openFilePicker = () => {
    const fp = Cc["@mozilla.org/filepicker;1"].createInstance(Ci.nsIFilePicker);
    fp.init(win.browsingContext, "Select Velo Update Patch (.zip)", fp.modeOpen);
    fp.appendFilter("Velo Patch Archive (*.zip)", "*.zip");
    fp.open(rv => {
      if (rv === fp.returnOK && fp.file) {
        selectedLocalPath = fp.file.path;
        ui.urlInput.value = fp.file.path;
        ui.setProgress(0, "Local patch selected (ready offline).", fp.file.leafName);
      }
    });
  };

  const checkGitHub = async () => {
    ui.setBusy(true);
    try {
      ui.setProgress(5, "Checking GitHub for latest Velo patch…");
      const found = await findLatestPatchUrl();
      if (!found) {
        ui.setProgress(0, "No .zip patch asset found on recent releases.");
      } else {
        selectedLocalPath = null;
        ui.urlInput.value = found.url;
        ui.setProgress(
          10,
          `Found ${found.name} (${found.tag}). Click Next to inspect.`
        );
      }
    } catch (e) {
      ui.setProgress(0, `Check failed: ${e.message}`);
    } finally {
      ui.setBusy(false);
    }
  };

  ui.pickBtn.addEventListener("click", openFilePicker);
  ui.checkBtn.addEventListener("click", checkGitHub);

  ui.rollbackBtn.addEventListener("click", async () => {
    ui.setBusy(true);
    ui.setStep(3);
    ui.setProgress(60, "Restoring latest pre-patch backup…");
    try {
      await rollbackLastPatch();
    } catch (e) {
      ui.setStep(1);
      ui.setProgress(0, `Rollback failed: ${e.message}`);
      ui.setBusy(false);
    }
  });

  ui.backBtn.addEventListener("click", async () => {
    if (preparedPatch?.tmpBase) {
      await IOUtils.remove(preparedPatch.tmpBase, {
        recursive: true,
        ignoreAbsent: true,
      }).catch(() => {});
      preparedPatch = null;
    }
    currentStep = 1;
    ui.setStep(1);
    ui.setProgress(0, "Select a patch archive or check GitHub.");
  });

  ui.nextBtn.addEventListener("click", async () => {
    if (currentStep === 1) {
      const val = ui.urlInput.value.trim();
      if (!val) {
        ui.setProgress(0, "Enter an HTTPS patch URL or pick a local .zip file.");
        return;
      }
      ui.setBusy(true);
      try {
        let zipToInspect = selectedLocalPath;
        if (!zipToInspect && !val.startsWith("https://")) {
          zipToInspect = val;
        }
        if (!zipToInspect) {
          downloadedTempZip = PathUtils.join(
            PathUtils.tempDir,
            `velo_dl_${Date.now()}.zip`
          );
          await downloadZipWithProgress(val, downloadedTempZip, ui);
          zipToInspect = downloadedTempZip;
        } else {
          ui.setProgress(45, "Loaded local patch offline.", zipToInspect);
        }

        preparedPatch = await inspectPatchZip(zipToInspect, ui);
        if (downloadedTempZip) {
          await IOUtils.remove(downloadedTempZip, { ignoreAbsent: true }).catch(
            () => {}
          );
          downloadedTempZip = null;
        }

        ui.changelogBox.textContent = preparedPatch.previewText;
        currentStep = 2;
        ui.setStep(2);
        ui.setProgress(
          65,
          `Verified ${preparedPatch.manifest.patchId} (${preparedPatch.manifest.operations.length} file ops). Click Install & Restart Velo.`,
          "Offline SHA-256 verified"
        );
      } catch (e) {
        ui.setStep(1);
        ui.setProgress(0, `Inspect failed: ${e.message}`);
      } finally {
        ui.setBusy(false);
      }
    } else if (currentStep === 2 && preparedPatch) {
      ui.setBusy(true);
      currentStep = 3;
      try {
        await applyVerifiedPatch(win, preparedPatch, ui);
      } catch (e) {
        currentStep = 1;
        ui.setStep(1);
        ui.setProgress(0, `Patch failed: ${e.message}`);
        ui.setBusy(false);
      }
    }
  });

  if (options.autoCheck) {
    checkGitHub();
  } else if (options.pickLocal) {
    win.setTimeout(openFilePicker, 80);
  }

  return ui;
}
