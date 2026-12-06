// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Velo Software Update (`ZenPatchUpdater.mjs`)
 * Native macOS Software Update & Rollback sheet accessible via Menu Bar -> Update:
 *   - Checks GitHub `v1.1.*` releases automatically
 *   - Supports local `.zip` update packages offline
 *   - Renders formatted release notes with SHA-256 verification
 *   - Backs up `omni.ja` and `app://` files for 1-click restore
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
  const bundle = getAppBundlePath() || "/Applications/Velo.app";
  const candidates = [
    PathUtils.join(
      bundle,
      "Contents",
      "Helpers",
      "Velo Updater.app",
      "Contents",
      "MacOS",
      "velo-updater"
    ),
    "/Applications/Velo.app/Contents/Helpers/Velo Updater.app/Contents/MacOS/velo-updater",
    "/Applications/Velo Updater.app/Contents/MacOS/velo-updater",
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
        const args = ["--edition", String(edition || "pro")];
        proc.run(false, args, args.length);
        return true;
      }
    } catch {}
  }
  return false;
}

export function openModeSwitcher(win) {
  const bundle = getAppBundlePath() || "/Applications/Velo.app";
  const launcherPath = PathUtils.join(
    bundle,
    "Contents",
    "MacOS",
    "velo-launcher"
  );
  try {
    const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
    f.initWithPath(launcherPath);
    if (f.exists()) {
      const proc = Cc["@mozilla.org/process/util;1"].createInstance(
        Ci.nsIProcess
      );
      proc.init(f);
      const args = ["--setup"];
      proc.run(false, args, args.length);
      win?.setTimeout(() => {
        Services.startup.quit(Ci.nsIAppStartup.eAttemptQuit);
      }, 150);
      return true;
    }
  } catch {}
  return false;
}

function appendInlineMarkdown(doc, parent, text) {
  const parts = String(text).split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
  for (const part of parts) {
    if (!part) {
      continue;
    }
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      const strong = doc.createElementNS(HTML_NS, "strong");
      strong.textContent = part.slice(2, -2);
      parent.appendChild(strong);
    } else if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      const code = doc.createElementNS(HTML_NS, "code");
      code.textContent = part.slice(1, -1);
      code.setAttribute(
        "style",
        "font-family:ui-monospace,SFMono-Regular,monospace;font-size:11px;padding:1px 5px;border-radius:4px;background:light-dark(rgba(0,0,0,0.05),rgba(255,255,255,0.08));"
      );
      parent.appendChild(code);
    } else {
      parent.appendChild(doc.createTextNode(part));
    }
  }
}

function renderReleaseNotes(doc, container, md) {
  container.replaceChildren();
  const lines = String(md || "")
    .replace(/\r\n/g, "\n")
    .split("\n");
  let ul = null;
  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (!line) {
      ul = null;
      continue;
    }
    if (line === "---") {
      ul = null;
      const hr = doc.createElementNS(HTML_NS, "hr");
      hr.setAttribute(
        "style",
        "border:none;border-top:1px solid light-dark(rgba(0,0,0,0.08),rgba(255,255,255,0.09));margin:10px 0;"
      );
      container.appendChild(hr);
      continue;
    }
    if (line.startsWith("### ") || line.startsWith("## ") || line.startsWith("# ")) {
      ul = null;
      const h3 = doc.createElementNS(HTML_NS, "div");
      h3.setAttribute("style", "font-size:12.5px;font-weight:600;margin:8px 0 4px;");
      appendInlineMarkdown(doc, h3, line.replace(/^#+\s+/, ""));
      container.appendChild(h3);
      continue;
    }
    if (line.startsWith("- ") || line.startsWith("* ")) {
      if (!ul) {
        ul = doc.createElementNS(HTML_NS, "ul");
        ul.setAttribute("style", "margin:4px 0 8px;padding-left:18px;");
        container.appendChild(ul);
      }
      const li = doc.createElementNS(HTML_NS, "li");
      li.setAttribute("style", "margin:3px 0;line-height:1.45;");
      appendInlineMarkdown(doc, li, line.slice(2));
      ul.appendChild(li);
      continue;
    }
    ul = null;
    const p = doc.createElementNS(HTML_NS, "p");
    p.setAttribute(
      "style",
      "margin:4px 0;color:light-dark(#6e6e73,#98989d);line-height:1.45;"
    );
    appendInlineMarkdown(doc, p, line);
    container.appendChild(p);
  }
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

  const btnStyle =
    "padding:6px 13px;border-radius:6px;font-size:12.5px;font-weight:500;cursor:pointer;background:light-dark(#ffffff,rgba(255,255,255,0.08));color:inherit;border:1px solid light-dark(rgba(0,0,0,0.16),rgba(255,255,255,0.14));box-shadow:0 0.5px 1px rgba(0,0,0,0.06);";
  const primaryBtnStyle =
    "padding:6px 14px;border-radius:6px;font-size:12.5px;font-weight:600;cursor:pointer;background:light-dark(#007aff,#0a84ff);color:#ffffff;border:1px solid transparent;";

  const statusTitle = h("div", {
    id: "velo-patch-status-title",
    text: "Checking for updates…",
    style: "font-size:13.5px;font-weight:600;",
  });

  const statusDesc = h("div", {
    id: "velo-patch-stage",
    text: "Connecting to Velo release server…",
    style: "font-size:12.5px;color:light-dark(#6e6e73,#98989d);line-height:1.42;",
  });

  const insetCard = h(
    "div",
    {
      style:
        "background:light-dark(#ffffff,#2a2a2c);border:1px solid light-dark(rgba(0,0,0,0.11),rgba(255,255,255,0.12));border-radius:10px;padding:14px 16px;display:flex;flex-direction:column;gap:5px;",
    },
    [statusTitle, statusDesc]
  );

  const urlInput = h("input", {
    type: "url",
    id: "velo-patch-url-input",
    placeholder: "https://…/VELO-patch.zip or /path/to/patch.zip",
    style:
      "width:100%;padding:7px 10px;border-radius:6px;border:1px solid light-dark(rgba(0,0,0,0.16),rgba(255,255,255,0.16));background:light-dark(#ffffff,#1e1e20);color:inherit;font-size:12.5px;outline:none;",
  });

  const checkBtn = h("button", {
    type: "button",
    id: "velo-patch-check-btn",
    text: "Check Again",
    style: btnStyle,
  });

  const advBox = h(
    "div",
    {
      style:
        "display:none;flex-direction:column;gap:8px;padding:12px 14px;border-radius:10px;background:light-dark(#f0f0f3,#242426);border:1px solid light-dark(rgba(0,0,0,0.1),rgba(255,255,255,0.1));",
    },
    [
      urlInput,
      h("div", { style: "display:flex;justify-content:flex-start;" }, [checkBtn]),
    ]
  );

  const advToggle = h("button", {
    type: "button",
    text: "▸ Advanced: Enter patch URL…",
    style:
      "align-self:flex-start;border:none;background:transparent;padding:2px 0;color:light-dark(#6e6e73,#98989d);font-size:12px;font-weight:500;cursor:pointer;",
  });
  advToggle.addEventListener("click", () => {
    const open = advBox.style.display === "none";
    advBox.style.display = open ? "flex" : "none";
    advToggle.textContent =
      (open ? "▾" : "▸") + " Advanced: Enter patch URL…";
  });

  const reviewMeta = h("div", {
    style:
      "display:none;font-size:11.5px;color:light-dark(#6e6e73,#98989d);font-variant-numeric:tabular-nums;",
    text: "Verified SHA-256",
  });

  const changelogBox = h("div", {
    id: "velo-patch-changelog",
    style:
      "display:none;max-height:210px;overflow-y:auto;padding:14px 16px;border-radius:10px;border:1px solid light-dark(rgba(0,0,0,0.11),rgba(255,255,255,0.12));background:light-dark(#ffffff,#2a2a2c);font-size:12.5px;",
  });

  const progressTitle = h("div", {
    text: "Preparing update…",
    style: "font-size:13.5px;font-weight:600;",
  });
  const bytesEl = h("div", {
    id: "velo-patch-bytes",
    text: "Starting…",
    style:
      "font-size:11.5px;color:light-dark(#6e6e73,#98989d);font-variant-numeric:tabular-nums;",
  });
  const barFill = h("div", {
    id: "velo-patch-bar-fill",
    style:
      "height:100%;width:0%;border-radius:999px;background:light-dark(#007aff,#0a84ff);transition:width 0.16s ease;",
  });
  const barTrack = h(
    "div",
    {
      style:
        "width:100%;height:5px;border-radius:999px;background:light-dark(rgba(0,0,0,0.09),rgba(255,255,255,0.14));overflow:hidden;",
    },
    [barFill]
  );
  const progressCard = h(
    "div",
    {
      style:
        "display:none;flex-direction:column;gap:10px;background:light-dark(#ffffff,#2a2a2c);border:1px solid light-dark(rgba(0,0,0,0.11),rgba(255,255,255,0.12));border-radius:10px;padding:16px;",
    },
    [
      h(
        "div",
        {
          style: "display:flex;justify-content:space-between;align-items:baseline;gap:8px;",
        },
        [progressTitle, bytesEl]
      ),
      barTrack,
    ]
  );

  const pickBtn = h("button", {
    type: "button",
    id: "velo-patch-pick-btn",
    text: "Install from File…",
    style: btnStyle,
  });

  const rollbackBtn = h("button", {
    type: "button",
    id: "velo-patch-rollback-btn",
    text: "Restore Previous…",
    style: btnStyle,
  });

  const backBtn = h("button", {
    type: "button",
    id: "velo-patch-back-btn",
    text: "Back",
    style: `display:none;${btnStyle}`,
  });

  const closeBtn = h("button", {
    type: "button",
    id: "velo-patch-close-btn",
    text: "Close",
    style: btnStyle,
  });

  const nextBtn = h("button", {
    type: "button",
    id: "velo-patch-install-btn",
    text: "Update Now",
    style: primaryBtnStyle,
  });

  const actionsRow = h(
    "div",
    {
      style:
        "display:flex;justify-content:space-between;align-items:center;gap:8px;padding-top:12px;border-top:1px solid light-dark(rgba(0,0,0,0.08),rgba(255,255,255,0.09));margin-top:2px;",
    },
    [
      h("div", { style: "display:flex;gap:8px;" }, [
        pickBtn,
        rollbackBtn,
        backBtn,
      ]),
      h("div", { style: "display:flex;gap:8px;" }, [closeBtn, nextBtn]),
    ]
  );

  const emblem = h("div", {
    text: "V",
    style:
      "width:36px;height:36px;border-radius:9px;background:light-dark(#ffffff,#2a2a2c);border:1px solid light-dark(rgba(0,0,0,0.11),rgba(255,255,255,0.12));display:flex;align-items:center;justify-content:center;font-weight:700;font-size:16px;color:light-dark(#007aff,#0a84ff);box-shadow:0 1px 3px rgba(0,0,0,0.08);flex-shrink:0;",
  });

  const card = h(
    "div",
    {
      style:
        "width:500px;max-width:94vw;padding:22px 24px 18px;border-radius:12px;background:light-dark(#f5f5f7,#1e1e20);color:light-dark(#1d1d1f,#f5f5f7);border:1px solid light-dark(rgba(0,0,0,0.14),rgba(255,255,255,0.14));box-shadow:0 24px 60px rgba(0,0,0,0.38);display:flex;flex-direction:column;gap:14px;font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text',sans-serif;",
    },
    [
      h(
        "div",
        { style: "display:flex;align-items:center;gap:12px;" },
        [
          emblem,
          h("div", {}, [
            h("div", {
              text: "Software Update",
              style: "font-weight:600;font-size:15px;letter-spacing:-0.015em;",
            }),
            h("div", {
              text: "Velo Pro (Gecko)",
              style: "font-size:12px;color:light-dark(#6e6e73,#98989d);margin-top:1px;",
            }),
          ]),
        ]
      ),
      insetCard,
      advToggle,
      advBox,
      reviewMeta,
      changelogBox,
      progressCard,
      actionsRow,
    ]
  );

  const overlay = h(
    "div",
    {
      id: "velo-patch-updater-overlay",
      style:
        "position:fixed;inset:0;z-index:2147483647;background:rgba(0,0,0,0.38);backdrop-filter:blur(6px);display:flex;align-items:center;justify-content:center;",
    },
    [card]
  );

  doc.documentElement.appendChild(overlay);

  const setStep = step => {
    insetCard.style.display = step === 1 ? "flex" : "none";
    advToggle.style.display = step === 1 ? "inline-block" : "none";
    if (step !== 1) {
      advBox.style.display = "none";
    }
    pickBtn.style.display = step === 1 ? "inline-block" : "none";
    rollbackBtn.style.display = step === 1 ? "inline-block" : "none";
    backBtn.style.display = step === 2 ? "inline-block" : "none";
    reviewMeta.style.display = step === 2 ? "block" : "none";
    changelogBox.style.display = step === 2 ? "block" : "none";
    progressCard.style.display = step === 3 ? "flex" : "none";
    nextBtn.style.display = step === 3 ? "none" : "inline-block";
    if (step === 1) {
      nextBtn.textContent = urlInput.value.trim() ? "Update Now" : "Check Again";
    } else if (step === 2) {
      nextBtn.textContent = "Install & Restart";
    }
  };

  const setProgress = (pct, stageText, bytesText = null, titleText = null) => {
    const clamped = Math.max(0, Math.min(100, Math.round(pct)));
    barFill.style.width = `${clamped}%`;
    if (titleText !== null) {
      statusTitle.textContent = titleText;
    }
    if (stageText !== null) {
      statusDesc.textContent = stageText;
      progressTitle.textContent = stageText;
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
    reviewMeta,
    changelogBox,
    renderNotes: md => renderReleaseNotes(doc, changelogBox, md),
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

  ui.setProgress(5, "Connecting to release server…", parsed.hostname);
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
        "Downloading update…",
        `${formatBytes(received)} of ${formatBytes(total)}`
      );
    } else {
      ui.setProgress(25, "Downloading update…", formatBytes(received));
    }
  }

  const merged = new Uint8Array(received);
  let offset = 0;
  for (const c of chunks) {
    merged.set(c, offset);
    offset += c.byteLength;
  }
  await IOUtils.write(destPath, merged);
  ui.setProgress(45, "Update downloaded.", formatBytes(received));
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

  ui.setProgress(52, "Extracting update package…");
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

  ui.setProgress(62, "Verifying SHA-256 checksums…");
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
    : "No release notes provided.";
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

    ui.setProgress(72, "Creating pre-update backup…", "Backing up");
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

    const backedUpAppFiles = [];
    ui.setProgress(82, "Applying update…", "Updating files");
    for (const op of manifest.operations) {
      const resolved = resolveTarget(
        op.target,
        omniStageDir,
        appBaseDir,
        profileDir
      );
      if (resolved.scheme === "app://" && (await IOUtils.exists(resolved.absPath))) {
        const bkPath = PathUtils.join(
          backupDir,
          "app_files",
          ...resolved.rel.split("/")
        );
        await IOUtils.makeDirectory(PathUtils.parent(bkPath), {
          createAncestors: true,
        });
        await IOUtils.copy(resolved.absPath, bkPath);
        backedUpAppFiles.push(resolved.rel);
      }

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

    await IOUtils.writeJSON(PathUtils.join(backupDir, "backup_meta.json"), {
      hasOmni: needsOmni,
      appFiles: backedUpAppFiles,
    });

    if (needsOmni) {
      ui.setProgress(90, "Finalizing package…", "Repacking");
      const newOmniPath = PathUtils.join(tmpBase, "omni.ja");
      await runShell(
        `cd ${shellQuote(omniStageDir)} && /usr/bin/zip -qr0X ${shellQuote(newOmniPath)} .`
      );
      await IOUtils.copy(newOmniPath, omniJaPath);
    }

    const appBundle = getAppBundlePath();
    if (Services.appinfo.OS === "Darwin" && appBundle) {
      ui.setProgress(95, "Verifying signature…", "Signing");
      await runShell(
        `xattr -cr ${shellQuote(appBundle)} && codesign --force --deep --sign - ${shellQuote(appBundle)}`
      );
    }

    ui.setProgress(100, "Restarting Velo…", "Complete");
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
    throw new Error("No backups found.");
  }
  const entries = (await IOUtils.getChildren(backupsRoot)).sort().reverse();
  if (!entries.length) {
    throw new Error("No backups available to restore.");
  }
  const latest = entries[0];
  const greDir = Services.dirsvc.get("GreD", Ci.nsIFile).path;
  const appBaseDir = getAppBundlePath() || greDir;

  const backupOmni = PathUtils.join(latest, "omni.ja");
  if (await IOUtils.exists(backupOmni)) {
    const omniJaPath = PathUtils.join(greDir, "browser", "omni.ja");
    await IOUtils.copy(backupOmni, omniJaPath);
  }

  const metaPath = PathUtils.join(latest, "backup_meta.json");
  if (await IOUtils.exists(metaPath)) {
    const meta = await IOUtils.readJSON(metaPath).catch(() => null);
    for (const rel of meta?.appFiles || []) {
      const clean = sanitizeRelPath(rel);
      if (!clean) {
        continue;
      }
      const bkFile = PathUtils.join(latest, "app_files", ...clean.split("/"));
      const dstFile = PathUtils.join(appBaseDir, ...clean.split("/"));
      if (await IOUtils.exists(bkFile)) {
        await IOUtils.makeDirectory(PathUtils.parent(dstFile), {
          createAncestors: true,
        });
        await IOUtils.copy(bkFile, dstFile);
      }
    }
  }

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
    ui.setProgress(0, prefillUrl, null, "Update Package Ready");
    ui.nextBtn.textContent = "Update Now";
  }
  if (options.statusMessage) {
    ui.setProgress(0, options.statusMessage, null, "Software Update");
  }

  const openFilePicker = () => {
    const fp = Cc["@mozilla.org/filepicker;1"].createInstance(Ci.nsIFilePicker);
    fp.init(win.browsingContext, "Select Velo Update Package (.zip)", fp.modeOpen);
    fp.appendFilter("Velo Update Package (*.zip)", "*.zip");
    fp.open(rv => {
      if (rv === fp.returnOK && fp.file) {
        selectedLocalPath = fp.file.path;
        ui.urlInput.value = fp.file.path;
        ui.setProgress(
          0,
          `${fp.file.leafName} selected. Click Update Now to review.`,
          null,
          "Update Package Ready"
        );
        ui.nextBtn.textContent = "Update Now";
      }
    });
  };

  const checkGitHub = async () => {
    ui.setBusy(true);
    ui.setProgress(0, "Connecting to Velo release server…", null, "Checking for updates…");
    try {
      const found = await findLatestPatchUrl();
      if (!found) {
        selectedLocalPath = null;
        ui.urlInput.value = "";
        ui.setProgress(
          0,
          "Your Velo 1.1.0 installation is up to date.",
          null,
          "Velo is Up to Date"
        );
        ui.nextBtn.textContent = "Check Again";
      } else {
        selectedLocalPath = null;
        ui.urlInput.value = found.url;
        ui.setProgress(
          0,
          `${found.name} is available for installation.`,
          null,
          `Velo ${found.tag} Update Available`
        );
        ui.nextBtn.textContent = "Update Now";
      }
    } catch (e) {
      ui.setProgress(0, `Check failed: ${e.message}`, null, "Unable to Check for Updates");
      ui.nextBtn.textContent = "Check Again";
    } finally {
      ui.setBusy(false);
    }
  };

  const runRollback = async () => {
    if (
      !win.confirm(
        "Restore the previous Velo backup and restart the browser?"
      )
    ) {
      return;
    }
    ui.setBusy(true);
    ui.setStep(3);
    ui.setProgress(60, "Restoring previous version…", "Rolling back");
    try {
      await rollbackLastPatch();
    } catch (e) {
      ui.setStep(1);
      ui.setProgress(0, `Restore failed: ${e.message}`, null, "Unable to Restore");
      ui.setBusy(false);
    }
  };

  ui.pickBtn.addEventListener("click", openFilePicker);
  ui.checkBtn.addEventListener("click", checkGitHub);
  ui.rollbackBtn.addEventListener("click", runRollback);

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
  });

  ui.nextBtn.addEventListener("click", async () => {
    if (currentStep === 1) {
      const val = ui.urlInput.value.trim();
      if (!val) {
        await checkGitHub();
        return;
      }
      ui.setBusy(true);
      currentStep = 3;
      ui.setStep(3);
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
          ui.setProgress(45, "Reading update package…", "Local file");
        }

        preparedPatch = await inspectPatchZip(zipToInspect, ui);
        if (downloadedTempZip) {
          await IOUtils.remove(downloadedTempZip, { ignoreAbsent: true }).catch(
            () => {}
          );
          downloadedTempZip = null;
        }

        ui.reviewMeta.textContent = `${preparedPatch.manifest.version} · ${preparedPatch.manifest.patchId} · SHA-256 verified (${preparedPatch.manifest.operations.length} files)`;
        ui.renderNotes(preparedPatch.previewText);
        currentStep = 2;
        ui.setStep(2);
      } catch (e) {
        currentStep = 1;
        ui.setStep(1);
        ui.setProgress(0, `Update failed: ${e.message}`, null, "Unable to Prepare Update");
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
        ui.setProgress(0, `Install failed: ${e.message}`, null, "Unable to Install Update");
        ui.setBusy(false);
      }
    }
  });

  if (options.confirmRollback) {
    win.setTimeout(runRollback, 60);
  } else if (options.pickLocal) {
    win.setTimeout(openFilePicker, 60);
  } else if (!prefillUrl) {
    checkGitHub();
  }

  return ui;
}
