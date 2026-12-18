// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Velo Chrome Web Store Integration (`ZenChromeWebStore.mjs`)
 * Powered by Velo's native CORE `#HIGH` + `#LOW` `velo-cws-bridge` binary.
 *   - Downloads CRX2/CRX3 packages directly from Chrome Web Store
 *   - Converts local `.crx` / `.zip` packages into Gecko `.xpi` archives
 *   - Preserves `sidePanel` / `side_panel` for Velo's Extension Sidebar
 *   - Provides a clean in-app installer modal and live Web Store actor bridge
 */

const { AddonManager } = ChromeUtils.importESModule(
  "resource://gre/modules/AddonManager.sys.mjs"
);

const HTML_NS = "http://www.w3.org/1999/xhtml";
const CHROME_WEB_STORE_URL = "https://chromewebstore.google.com/";

function getBridgeBinaryPath() {
  const candidates = [];
  try {
    const greDir = Services.dirsvc.get("GreD", Ci.nsIFile);
    const macOsDir = greDir?.parent?.parent?.path;
    if (macOsDir && macOsDir.endsWith(".app")) {
      candidates.push(PathUtils.join(macOsDir, "Contents", "MacOS", "velo-cws-bridge"));
    }
  } catch {}
  candidates.push("/Applications/Velo.app/Contents/MacOS/velo-cws-bridge");

  for (const p of candidates) {
    try {
      const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      f.initWithPath(p);
      if (f.exists() && f.isExecutable()) {
        return p;
      }
    } catch {}
  }
  return null;
}

function runBridge(args) {
  return new Promise((resolve, reject) => {
    const binPath = getBridgeBinaryPath();
    if (!binPath) {
      reject(new Error("velo-cws-bridge binary not found in Velo.app"));
      return;
    }
    try {
      const exe = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      exe.initWithPath(binPath);
      const proc = Cc["@mozilla.org/process/util;1"].createInstance(
        Ci.nsIProcess
      );
      proc.init(exe);
      proc.runwAsync(args, args.length, {
        observe(_subject, topic) {
          if (topic === "process-finished") {
            resolve(proc.exitValue);
          } else if (topic === "process-failed") {
            reject(new Error("velo-cws-bridge process failed to launch"));
          }
        },
      });
    } catch (e) {
      reject(e);
    }
  });
}

async function installXpiFile(xpiPath) {
  const nsFile = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
  nsFile.initWithPath(xpiPath);
  if (!nsFile.exists()) {
    throw new Error("Converted XPI file was not created");
  }
  if (Services.prefs.getBoolPref("xpinstall.signatures.required", true)) {
    Services.prefs.setBoolPref("xpinstall.signatures.required", false);
  }
  const install = await AddonManager.getInstallForFile(
    nsFile,
    "application/x-xpinstall"
  );
  if (!install) {
    throw new Error("AddonManager rejected the XPI package");
  }
  return await new Promise((resolve, reject) => {
    const listener = {
      onInstallEnded(_inst, addon) {
        install.removeListener(listener);
        resolve(addon);
      },
      onInstallFailed(inst) {
        install.removeListener(listener);
        reject(
          new Error(
            `Addon install failed (error ${inst.error ?? "unknown"})`
          )
        );
      },
      onInstallCancelled() {
        install.removeListener(listener);
        reject(new Error("Installation was cancelled"));
      },
      onDownloadFailed(inst) {
        install.removeListener(listener);
        reject(
          new Error(`Package load failed (error ${inst.error ?? "unknown"})`)
        );
      },
    };
    install.addListener(listener);
    install.install();
  });
}

export async function installFromCWS(rawUrlOrId, win = window) {
  const stamp = `${Date.now()}_${Math.floor(Math.random() * 10000)}`;
  const outXpi = `/tmp/velo_cws_${stamp}.xpi`;
  const outJson = `/tmp/velo_cws_${stamp}.json`;

  try {
    const exitCode = await runBridge(["fetch", String(rawUrlOrId || ""), outXpi, outJson]);
    let result = null;
    if (await IOUtils.exists(outJson)) {
      try {
        result = await IOUtils.readJSON(outJson);
      } catch {}
    }
    if (exitCode !== 0 || !result?.ok) {
      throw new Error(
        result?.error || `Chrome Web Store conversion failed (code ${exitCode})`
      );
    }

    const addon = await installXpiFile(outXpi);
    try {
      win?.gVeloExtensionSidebar?.refresh?.();
      if (result.hasSidePanel || result.hasSidebarAction) {
        win?.setTimeout?.(() => {
          win?.gVeloExtensionSidebar?.openAddonInSidebar?.(addon.id);
        }, 450);
      }
    } catch {}

    return {
      ok: true,
      addonId: addon.id,
      name: addon.name || result.name,
      version: addon.version || result.version,
      hasSidePanel: Boolean(result.hasSidePanel || result.hasSidebarAction),
      strippedPermissions: result.strippedPermissions || [],
    };
  } finally {
    await IOUtils.remove(outXpi, { ignoreAbsent: true }).catch(() => {});
    await IOUtils.remove(outJson, { ignoreAbsent: true }).catch(() => {});
  }
}

export async function installLocalCrx(crxPath, win = window) {
  const stamp = `${Date.now()}_${Math.floor(Math.random() * 10000)}`;
  const outXpi = `/tmp/velo_local_${stamp}.xpi`;
  const outJson = `/tmp/velo_local_${stamp}.json`;

  try {
    const exitCode = await runBridge(["local", String(crxPath || ""), outXpi, outJson]);
    let result = null;
    if (await IOUtils.exists(outJson)) {
      try {
        result = await IOUtils.readJSON(outJson);
      } catch {}
    }
    if (exitCode !== 0 || !result?.ok) {
      throw new Error(
        result?.error || `CRX conversion failed (code ${exitCode})`
      );
    }

    const addon = await installXpiFile(outXpi);
    try {
      win?.gVeloExtensionSidebar?.refresh?.();
      if (result.hasSidePanel || result.hasSidebarAction) {
        win?.setTimeout?.(() => {
          win?.gVeloExtensionSidebar?.openAddonInSidebar?.(addon.id);
        }, 450);
      }
    } catch {}

    return {
      ok: true,
      addonId: addon.id,
      name: addon.name || result.name,
      version: addon.version || result.version,
      hasSidePanel: Boolean(result.hasSidePanel || result.hasSidebarAction),
      strippedPermissions: result.strippedPermissions || [],
    };
  } finally {
    await IOUtils.remove(outXpi, { ignoreAbsent: true }).catch(() => {});
    await IOUtils.remove(outJson, { ignoreAbsent: true }).catch(() => {});
  }
}

export async function getInstalledCwsStatus(extId) {
  const cleanId = String(extId || "").toLowerCase().trim();
  if (!/^[a-p]{32}$/.test(cleanId)) {
    return { installed: false };
  }
  const addonId = `${cleanId}@velo-cws.addon`;
  const addon = await AddonManager.getAddonByID(addonId);
  if (!addon) {
    return { installed: false, addonId };
  }
  return {
    installed: true,
    addonId: addon.id,
    name: addon.name,
    version: addon.version,
    isActive: addon.isActive,
  };
}

export async function uninstallCwsAddon(addonId, win = window) {
  const addon = await AddonManager.getAddonByID(addonId);
  if (!addon) {
    return false;
  }
  await addon.uninstall();
  win?.gVeloExtensionSidebar?.refresh?.();
  return true;
}

export function openChromeWebStoreTab(win = window) {
  try {
    win.openTrustedLinkIn?.(CHROME_WEB_STORE_URL, "tab");
  } catch {
    win.gBrowser?.addTrustedTab?.(CHROME_WEB_STORE_URL, {
      inBackground: false,
    });
  }
}

export async function pickAndInstallLocalCrx(win = window) {
  const fp = Cc["@mozilla.org/filepicker;1"].createInstance(Ci.nsIFilePicker);
  fp.init(
    win.browsingContext,
    "Select Chrome Extension (.crx or .zip)",
    Ci.nsIFilePicker.modeOpen
  );
  fp.appendFilter("Chrome Extensions (*.crx, *.zip)", "*.crx; *.zip");
  fp.appendFilters(Ci.nsIFilePicker.filterAll);

  const rv = await new Promise(resolve => fp.open(resolve));
  if (rv !== Ci.nsIFilePicker.returnOK || !fp.file) {
    return null;
  }
  return await installLocalCrx(fp.file.path, win);
}

export function openChromeWebStoreDialog(win = window) {
  const doc = win.document;
  doc.getElementById("velo-cws-dialog-overlay")?.remove();

  const overlay = doc.createElementNS(HTML_NS, "div");
  overlay.id = "velo-cws-dialog-overlay";
  overlay.style.cssText = [
    "position:fixed",
    "inset:0",
    "z-index:2147483646",
    "background:rgba(10,12,18,0.52)",
    "backdrop-filter:blur(10px)",
    "display:flex",
    "align-items:center",
    "justify-content:center",
    "font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text',sans-serif",
  ].join(";");

  const card = doc.createElementNS(HTML_NS, "div");
  card.style.cssText = [
    "width:min(520px,92vw)",
    "border-radius:16px",
    "padding:22px 24px",
    "background:var(--zen-colors-secondary, #1c1e24)",
    "color:var(--zen-colors-text, #f3f4f6)",
    "border:1px solid rgba(255,255,255,0.14)",
    "box-shadow:0 24px 64px rgba(0,0,0,0.48)",
    "display:flex",
    "flex-direction:column",
    "gap:14px",
  ].join(";");

  const header = doc.createElementNS(HTML_NS, "div");
  header.style.cssText =
    "display:flex;align-items:center;justify-content:space-between;gap:12px;";
  const title = doc.createElementNS(HTML_NS, "div");
  title.style.cssText = "font-size:17px;font-weight:600;";
  title.textContent = "Chrome Web Store Bridge";
  const closeBtn = doc.createElementNS(HTML_NS, "button");
  closeBtn.textContent = "✕";
  closeBtn.style.cssText =
    "background:transparent;border:none;color:inherit;font-size:15px;cursor:pointer;opacity:0.7;padding:4px 8px;";
  closeBtn.addEventListener("click", () => overlay.remove());
  header.append(title, closeBtn);

  const sub = doc.createElementNS(HTML_NS, "div");
  sub.style.cssText = "font-size:12.5px;opacity:0.78;line-height:1.45;";
  sub.textContent =
    "Install extensions directly from the Chrome Web Store or from a local .crx/.zip package. Powered by Velo CORE native CRX-to-XPI conversion with chrome.sidePanel support.";

  const inputRow = doc.createElementNS(HTML_NS, "div");
  inputRow.style.cssText = "display:flex;gap:8px;";
  const input = doc.createElementNS(HTML_NS, "input");
  input.type = "text";
  input.placeholder = "Paste Chrome Web Store URL or 32-char extension ID…";
  input.style.cssText = [
    "flex:1",
    "padding:9px 12px",
    "border-radius:10px",
    "border:1px solid rgba(255,255,255,0.16)",
    "background:rgba(0,0,0,0.24)",
    "color:inherit",
    "font-size:13px",
    "outline:none",
  ].join(";");

  const installBtn = doc.createElementNS(HTML_NS, "button");
  installBtn.textContent = "Install";
  installBtn.style.cssText = [
    "padding:9px 16px",
    "border-radius:10px",
    "border:none",
    "background:#0a84ff",
    "color:#fff",
    "font-size:13px",
    "font-weight:600",
    "cursor:pointer",
  ].join(";");
  inputRow.append(input, installBtn);

  const actionRow = doc.createElementNS(HTML_NS, "div");
  actionRow.style.cssText = "display:flex;gap:8px;flex-wrap:wrap;";
  const makeSecondaryBtn = label => {
    const b = doc.createElementNS(HTML_NS, "button");
    b.textContent = label;
    b.style.cssText = [
      "padding:8px 12px",
      "border-radius:9px",
      "border:1px solid rgba(255,255,255,0.14)",
      "background:rgba(255,255,255,0.06)",
      "color:inherit",
      "font-size:12.5px",
      "cursor:pointer",
    ].join(";");
    return b;
  };
  const browseBtn = makeSecondaryBtn("Open Chrome Web Store Tab");
  const localBtn = makeSecondaryBtn("Install Local .crx / .zip…");
  const sidebarBtn = makeSecondaryBtn("Open Extension Sidebar");
  actionRow.append(browseBtn, localBtn, sidebarBtn);

  const status = doc.createElementNS(HTML_NS, "div");
  status.style.cssText =
    "font-size:12.5px;min-height:18px;opacity:0.88;line-height:1.4;";

  const setBusy = (busy, msg, isErr = false) => {
    installBtn.disabled = busy;
    localBtn.disabled = busy;
    status.textContent = msg;
    status.style.color = isErr ? "#ff6b6b" : "inherit";
  };

  installBtn.addEventListener("click", async () => {
    const val = input.value.trim();
    if (!val) {
      setBusy(false, "Enter a Chrome Web Store URL or extension ID.", true);
      return;
    }
    setBusy(true, "Downloading & converting CRX via CORE…");
    try {
      const res = await installFromCWS(val, win);
      setBusy(
        false,
        `Installed ${res.name} (${res.version})${res.hasSidePanel ? " — opened in Extension Sidebar." : "."}`
      );
    } catch (e) {
      setBusy(false, e?.message || String(e), true);
    }
  });

  localBtn.addEventListener("click", async () => {
    setBusy(true, "Waiting for file selection…");
    try {
      const res = await pickAndInstallLocalCrx(win);
      if (!res) {
        setBusy(false, "");
        return;
      }
      setBusy(
        false,
        `Installed ${res.name} (${res.version})${res.hasSidePanel ? " — opened in Extension Sidebar." : "."}`
      );
    } catch (e) {
      setBusy(false, e?.message || String(e), true);
    }
  });

  browseBtn.addEventListener("click", () => {
    openChromeWebStoreTab(win);
    overlay.remove();
  });

  sidebarBtn.addEventListener("click", () => {
    win.gVeloExtensionSidebar?.open?.();
    overlay.remove();
  });

  overlay.addEventListener("click", e => {
    if (e.target === overlay) {
      overlay.remove();
    }
  });
  win.addEventListener(
    "keydown",
    e => {
      if (e.key === "Escape") {
        overlay.remove();
      }
    },
    { once: true }
  );

  card.append(header, sub, inputRow, actionRow, status);
  overlay.appendChild(card);
  doc.documentElement.appendChild(overlay);
  input.focus();
}

window.gVeloChromeWebStore = {
  installFromCWS,
  installLocalCrx,
  pickAndInstallLocalCrx,
  openChromeWebStoreTab,
  openChromeWebStoreDialog,
  getInstalledCwsStatus,
  uninstallCwsAddon,
};
