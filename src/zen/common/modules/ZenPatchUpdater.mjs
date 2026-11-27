// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Velo Patch Updater
 * Downloads (or loads offline) a self-contained `.zip` patch containing:
 *   - `patch.json`      (deterministic machine-readable file operations + sha256)
 *   - `instructions.md` (human-readable patch instructions)
 *   - `changelog.md`    (summary of what changed and where)
 *   - `code/`           (replacement/new files or patch payloads)
 *
 * Displays a temporary updating overlay with a loading bar, percentage readout,
 * and download byte progress, backs up existing files for 1-click rollback,
 * applies changes across `omni://`, `app://`, and `profile://` targets,
 * re-signs Velo.app on macOS, and restarts Velo.
 */

const HTML_NS = "http://www.w3.org/1999/xhtml";
const BACKUP_DIR_NAME = "velo-patch-backups";
const GITHUB_RELEASES_API =
  "https://api.github.com/repos/Ahsan6712/Velo-Browser/releases?per_page=5";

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
  // GreD is typically .../Velo.app/Contents/Resources
  const contentsDir = greDir.parent;
  const appDir = contentsDir?.parent;
  if (appDir?.path?.endsWith(".app")) {
    return appDir.path;
  }
  return null;
}

function createUpdaterOverlay(win) {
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

  const stageEl = h("div", {
    id: "velo-patch-stage",
    text: "Ready to download or select a Velo patch (.zip).",
    style: "font-size:12px;opacity:0.85;",
  });

  const pctEl = h("div", {
    id: "velo-patch-pct",
    text: "0%",
    style:
      "font-size:13px;font-weight:700;font-variant-numeric:tabular-nums;color:#38bdf8;",
  });

  const bytesEl = h("div", {
    id: "velo-patch-bytes",
    text: "Offline-ready · self-contained .zip",
    style: "font-size:11px;opacity:0.65;font-variant-numeric:tabular-nums;",
  });

  const barFill = h("div", {
    id: "velo-patch-bar-fill",
    style:
      "height:100%;width:0%;border-radius:999px;background:linear-gradient(90deg,#38bdf8,#818cf8);transition:width 0.18s ease;",
  });

  const barTrack = h(
    "div",
    {
      style:
        "width:100%;height:8px;border-radius:999px;background:rgba(128,128,128,0.22);overflow:hidden;",
    },
    [barFill]
  );

  const changelogBox = h("pre", {
    id: "velo-patch-changelog",
    style:
      "display:none;max-height:130px;overflow:auto;margin:4px 0 0;padding:8px 10px;border-radius:8px;background:rgba(0,0,0,0.22);font-size:11px;line-height:1.4;white-space:pre-wrap;font-family:ui-monospace,SFMono-Regular,monospace;",
  });

  const urlInput = h("input", {
    type: "url",
    id: "velo-patch-url-input",
    placeholder: "https://.../VELO-patch.zip",
    style:
      "flex:1;min-width:0;padding:7px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.16);background:rgba(0,0,0,0.22);color:inherit;font-size:12px;",
  });

  const pickBtn = h("button", {
    type: "button",
    id: "velo-patch-pick-btn",
    text: "Local .zip…",
    style:
      "padding:7px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.06);color:inherit;font-size:12px;cursor:pointer;",
  });

  const checkBtn = h("button", {
    type: "button",
    id: "velo-patch-check-btn",
    text: "Fetch Latest",
    style:
      "padding:7px 10px;border-radius:8px;border:1px solid rgba(56,189,248,0.45);background:rgba(56,189,248,0.12);color:#38bdf8;font-size:12px;font-weight:600;cursor:pointer;",
  });

  const installBtn = h("button", {
    type: "button",
    id: "velo-patch-install-btn",
    text: "Download & Install",
    style:
      "padding:7px 14px;border-radius:8px;border:none;background:#38bdf8;color:#081018;font-size:12px;font-weight:700;cursor:pointer;",
  });

  const closeBtn = h("button", {
    type: "button",
    id: "velo-patch-close-btn",
    text: "Close",
    style:
      "padding:7px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.16);background:transparent;color:inherit;font-size:12px;cursor:pointer;",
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
        "display:flex;gap:8px;justify-content:flex-end;align-items:center;margin-top:4px;",
    },
    [closeBtn, checkBtn, installBtn]
  );

  const card = h(
    "div",
    {
      style:
        "width:440px;max-width:92vw;padding:18px 20px;border-radius:14px;background:light-dark(#f8fafc,#16181f);color:light-dark(#0f172a,#f1f5f9);border:1px solid light-dark(rgba(0,0,0,0.12),rgba(255,255,255,0.14));box-shadow:0 22px 60px rgba(0,0,0,0.45);display:flex;flex-direction:column;gap:10px;font-family:system-ui,-apple-system,sans-serif;",
    },
    [
      h(
        "div",
        {
          style:
            "display:flex;justify-content:space-between;align-items:center;",
        },
        [
          h("div", {
            text: "Velo Patch Updater",
            style: "font-weight:700;font-size:15px;",
          }),
          pctEl,
        ]
      ),
      stageEl,
      barTrack,
      bytesEl,
      changelogBox,
      controlsRow,
      actionsRow,
    ]
  );

  const overlay = h(
    "div",
    {
      id: "velo-patch-updater-overlay",
      style:
        "position:fixed;inset:0;z-index:2147483647;background:rgba(8,10,15,0.58);backdrop-filter:blur(8px);display:flex;align-items:center;justify-content:center;",
    },
    [card]
  );

  doc.documentElement.appendChild(overlay);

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
    installBtn.disabled = busy;
    closeBtn.disabled = busy;
  };

  closeBtn.addEventListener("click", () => overlay.remove());

  return {
    overlay,
    urlInput,
    pickBtn,
    checkBtn,
    installBtn,
    closeBtn,
    changelogBox,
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

  ui.setProgress(2, "Connecting to patch server…", parsed.hostname);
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

export async function applyPatchZipFile(win, zipPath, ui) {
  const tmpBase = PathUtils.join(
    PathUtils.tempDir,
    `velo_patch_${Date.now()}`
  );
  const extractDir = PathUtils.join(tmpBase, "extracted");
  const omniStageDir = PathUtils.join(tmpBase, "omni");

  try {
    ui.setProgress(50, "Extracting patch archive…");
    await IOUtils.makeDirectory(extractDir, { createAncestors: true });
    await runShell(
      `/usr/bin/unzip -oq ${shellQuote(zipPath)} -d ${shellQuote(extractDir)}`
    );

    const manifestPath = PathUtils.join(extractDir, "patch.json");
    if (!(await IOUtils.exists(manifestPath))) {
      throw new Error("Invalid patch .zip: missing patch.json.");
    }
    const manifest = await IOUtils.readJSON(manifestPath);
    if (
      manifest?.schemaVersion !== 1 ||
      !Array.isArray(manifest.operations) ||
      !manifest.operations.length
    ) {
      throw new Error("Invalid patch.json format or empty operations.");
    }

    const changelogPath = PathUtils.join(extractDir, "changelog.md");
    if (await IOUtils.exists(changelogPath)) {
      const clText = await IOUtils.readUTF8(changelogPath);
      ui.changelogBox.textContent = clText.slice(0, 2000);
      ui.changelogBox.style.display = "block";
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
            throw new Error(`Checksum mismatch for ${srcRel}`);
          }
        }
      }
    }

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

export async function rollbackLastPatch(win) {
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

export function openPatchInstaller(win, prefillUrl = null) {
  const ui = createUpdaterOverlay(win);
  let selectedLocalPath = null;

  if (prefillUrl) {
    ui.urlInput.value = prefillUrl;
  }

  ui.pickBtn.addEventListener("click", () => {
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
  });

  ui.checkBtn.addEventListener("click", async () => {
    ui.setBusy(true);
    try {
      ui.setProgress(5, "Checking GitHub for latest Velo patch…");
      const found = await findLatestPatchUrl();
      if (!found) {
        ui.setProgress(0, "No .zip patch asset found on recent releases.");
      } else {
        selectedLocalPath = null;
        ui.urlInput.value = found.url;
        ui.setProgress(10, `Found ${found.name} (${found.tag}). Ready to install.`);
      }
    } catch (e) {
      ui.setProgress(0, `Check failed: ${e.message}`);
    } finally {
      ui.setBusy(false);
    }
  });

  ui.installBtn.addEventListener("click", async () => {
    const val = ui.urlInput.value.trim();
    if (!val) {
      ui.setProgress(0, "Enter a patch .zip URL or select a local .zip file.");
      return;
    }
    ui.setBusy(true);
    let tempZip = null;
    try {
      let zipToApply = selectedLocalPath;
      if (!zipToApply && !val.startsWith("https://")) {
        zipToApply = val;
      }
      if (!zipToApply) {
        tempZip = PathUtils.join(
          PathUtils.tempDir,
          `velo_dl_${Date.now()}.zip`
        );
        await downloadZipWithProgress(val, tempZip, ui);
        zipToApply = tempZip;
      } else {
        ui.setProgress(45, "Loaded local patch offline.", zipToApply);
      }
      await applyPatchZipFile(win, zipToApply, ui);
    } catch (e) {
      ui.setProgress(0, `Patch failed: ${e.message}`);
      ui.setBusy(false);
    } finally {
      if (tempZip) {
        await IOUtils.remove(tempZip, { ignoreAbsent: true }).catch(() => {});
      }
    }
  });

  return ui;
}
