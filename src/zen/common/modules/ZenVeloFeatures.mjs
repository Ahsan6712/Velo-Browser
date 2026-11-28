// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Velo Pro Core Features (`ZenVeloFeatures.mjs`)
 * Implements Search-parity productivity & privacy features natively in Velo Pro:
 *   1. Element Zapper (`⇧⌘H` to click-and-hide any page element permanently per domain;
 *      `⇧⌘U` to restore hidden elements on the current domain) via Gecko `nsIStyleSheetService`.
 *   2. Keep Selected Site Awake (`velo.awake.hosts`) preventing idle memory eviction.
 *   3. Floating Video PiP (`⇧⌘P`) shortcut.
 *   4. 1-Click Arc & Chromium Importer (Spaces, Favorites/Pins, Folders, and Bookmarks).
 *   5. One-Time Setup Launcher for Velo Fast (`/Applications/Velo Fast.app`) and
 *      Velo Light (`/Applications/Velo Light.app`).
 */

const CURTAIN_PREF = "velo.curtain.rules";
const AWAKE_PREF = "velo.awake.hosts";

const ZAPPER_FRAME_SCRIPT = `data:application/javascript,${encodeURIComponent(`
(() => {
  if (content.__veloZapperActive) {
    content.__veloCleanupZapper?.();
    return;
  }
  content.__veloZapperActive = true;
  const doc = content.document;
  const box = doc.createElement("div");
  box.style.cssText = "position:fixed;pointer-events:none;z-index:2147483647;border:2px solid #38bdf8;background:rgba(56,189,248,0.16);border-radius:6px;transition:all 0.05s ease;";
  doc.documentElement.appendChild(box);
  let targetEl = null;

  function selectorFor(el) {
    if (!el || el === doc.body || el === doc.documentElement) return "";
    if (el.id && /^[a-zA-Z][a-zA-Z0-9_-]*$/.test(el.id)) return "#" + content.CSS.escape(el.id);
    const parts = [];
    let cur = el;
    for (let d = 0; cur && cur.nodeType === 1 && cur !== doc.body && d < 4; d++) {
      let seg = cur.tagName.toLowerCase();
      const cls = Array.from(cur.classList || []).filter(c => c && c.length < 40).slice(0, 2);
      if (cls.length) seg += "." + cls.map(c => content.CSS.escape(c)).join(".");
      parts.unshift(seg);
      cur = cur.parentElement;
    }
    return parts.join(" > ");
  }

  const onMove = e => {
    const t = doc.elementFromPoint(e.clientX, e.clientY);
    if (!t || t === box) return;
    targetEl = t;
    const r = t.getBoundingClientRect();
    box.style.left = r.left + "px";
    box.style.top = r.top + "px";
    box.style.width = r.width + "px";
    box.style.height = r.height + "px";
  };

  const cleanup = () => {
    content.__veloZapperActive = false;
    doc.removeEventListener("mousemove", onMove, true);
    doc.removeEventListener("click", onClick, true);
    doc.removeEventListener("keydown", onKey, true);
    box.remove();
  };
  content.__veloCleanupZapper = cleanup;

  const onKey = e => {
    if (e.key === "Escape") {
      e.preventDefault();
      cleanup();
    }
  };

  const onClick = e => {
    e.preventDefault();
    e.stopPropagation();
    const sel = selectorFor(targetEl || e.target);
    const host = content.location.hostname.replace(/^www\\./, "");
    cleanup();
    if (sel && host) {
      sendAsyncMessage("Velo:ElementZapped", { host, selector: sel });
    }
  };

  doc.addEventListener("mousemove", onMove, true);
  doc.addEventListener("click", onClick, true);
  doc.addEventListener("keydown", onKey, true);
})();
`)}`;

class ZenVeloFeaturesController {
  #sss = null;
  #registeredSheetURI = null;

  init() {
    this.#sss = Cc["@mozilla.org/content/style-sheet-service;1"].getService(
      Ci.nsIStyleSheetService
    );
    this.reloadCurtainSheet();
    this.#bindShortcuts();
    this.#bindMessageListener();
  }

  #normalizeHost(raw) {
    if (!raw || typeof raw !== "string") {
      return "";
    }
    try {
      const h = raw.includes("://") ? new URL(raw).hostname : raw;
      return h.toLowerCase().replace(/^www\./, "");
    } catch {
      return "";
    }
  }

  getCurtainMap() {
    try {
      const raw = Services.prefs.getStringPref(CURTAIN_PREF, "{}");
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === "object" ? parsed : {};
    } catch {
      return {};
    }
  }

  saveCurtainMap(map) {
    Services.prefs.setStringPref(CURTAIN_PREF, JSON.stringify(map));
    this.reloadCurtainSheet();
  }

  reloadCurtainSheet() {
    try {
      if (this.#registeredSheetURI) {
        if (
          this.#sss.sheetRegistered(
            this.#registeredSheetURI,
            this.#sss.USER_SHEET
          )
        ) {
          this.#sss.unregisterSheet(
            this.#registeredSheetURI,
            this.#sss.USER_SHEET
          );
        }
        this.#registeredSheetURI = null;
      }
      const map = this.getCurtainMap();
      const blocks = [];
      for (const [host, sels] of Object.entries(map)) {
        if (!Array.isArray(sels) || !sels.length || !/^[a-z0-9.-]+$/.test(host)) {
          continue;
        }
        const cleanSels = sels.filter(
          s => typeof s === "string" && s.length > 0 && !/[{}<>@]/.test(s)
        );
        if (cleanSels.length) {
          blocks.push(
            `@-moz-document domain("${host}") { ${cleanSels.join(", ")} { display: none !important; visibility: hidden !important; } }`
          );
        }
      }
      if (!blocks.length) {
        return;
      }
      const uri = Services.io.newURI(
        "data:text/css;charset=utf-8," + encodeURIComponent(blocks.join("\n"))
      );
      this.#sss.loadAndRegisterSheet(uri, this.#sss.USER_SHEET);
      this.#registeredSheetURI = uri;
    } catch (ex) {
      console.warn("Velo Curtain sheet reload error:", ex);
    }
  }

  toggleElementZapper() {
    const browser = window.gBrowser?.selectedBrowser;
    if (!browser?.messageManager) {
      return;
    }
    browser.messageManager.loadFrameScript(ZAPPER_FRAME_SCRIPT, false);
  }

  clearCurrentSiteZaps() {
    const spec = window.gBrowser?.selectedBrowser?.currentURI?.spec || "";
    const host = this.#normalizeHost(spec);
    if (!host) {
      return 0;
    }
    const map = this.getCurtainMap();
    const count = Array.isArray(map[host]) ? map[host].length : 0;
    delete map[host];
    this.saveCurtainMap(map);
    window.gBrowser?.selectedBrowser?.reload();
    return count;
  }

  getAwakeSet() {
    try {
      const arr = JSON.parse(Services.prefs.getStringPref(AWAKE_PREF, "[]"));
      return new Set(Array.isArray(arr) ? arr : []);
    } catch {
      return new Set();
    }
  }

  isHostAwakeLocked(urlOrHost) {
    const host = this.#normalizeHost(urlOrHost);
    return host ? this.getAwakeSet().has(host) : false;
  }

  toggleCurrentSiteAwake() {
    const spec = window.gBrowser?.selectedBrowser?.currentURI?.spec || "";
    const host = this.#normalizeHost(spec);
    if (!host) {
      return false;
    }
    const set = this.getAwakeSet();
    let locked;
    if (set.has(host)) {
      set.delete(host);
      locked = false;
    } else {
      set.add(host);
      locked = true;
    }
    Services.prefs.setStringPref(AWAKE_PREF, JSON.stringify([...set]));
    return locked;
  }

  toggleFloatingVideoPiP() {
    const cmd = document.getElementById("View:PictureInPicture");
    if (cmd) {
      cmd.doCommand();
    } else {
      window.gBrowser?.selectedBrowser?.sendAsyncMessage(
        "PictureInPicture:KeyToggle"
      );
    }
  }

  async importFromArcOrChrome() {
    const home = Services.dirsvc.get("Home", Ci.nsIFile).path;
    const arcSidebar = PathUtils.join(
      home,
      "Library",
      "Application Support",
      "Arc",
      "StorableSidebar.json"
    );
    let importedSpaces = 0;
    let importedPins = 0;
    let importedBookmarks = 0;

    if (await IOUtils.exists(arcSidebar)) {
      try {
        const data = await IOUtils.readJSON(arcSidebar);
        const containers = data?.sidebar?.containers || [];
        const itemsById = new Map();
        const spaces = [];
        for (const c of containers) {
          const items = c?.items || [];
          for (let i = 0; i < items.length; i++) {
            if (typeof items[i] === "string" && items[i + 1]) {
              itemsById.set(items[i], items[i + 1]);
              i++;
            } else if (items[i]?.id) {
              itemsById.set(items[i].id, items[i]);
            }
          }
          const sps = c?.spaces || [];
          for (let i = 0; i < sps.length; i++) {
            if (typeof sps[i] === "string" && sps[i + 1]) {
              spaces.push(sps[i + 1]);
              i++;
            } else if (sps[i]?.title) {
              spaces.push(sps[i]);
            }
          }
        }
        for (const sp of spaces) {
          if (sp?.title && window.gZenWorkspaces?.createAndSaveWorkspace) {
            await window.gZenWorkspaces.createAndSaveWorkspace(sp.title);
            importedSpaces++;
          }
        }
        for (const item of itemsById.values()) {
          const url = item?.data?.tab?.savedURL;
          if (url && /^https?:\/\//.test(url) && importedPins < 16) {
            const tab = window.gBrowser?.addTrustedTab(url, {
              inBackground: true,
            });
            if (tab) {
              window.gBrowser.pinTab(tab);
              importedPins++;
            }
          }
        }
      } catch (ex) {
        console.warn("Velo Arc sidebar import warning:", ex);
      }
    }

    const bmCandidates = [
      PathUtils.join(home, "Library", "Application Support", "Arc", "User Data", "Default", "Bookmarks"),
      PathUtils.join(home, "Library", "Application Support", "Google", "Chrome", "Default", "Bookmarks"),
      PathUtils.join(home, "Library", "Application Support", "BraveSoftware", "Brave-Browser", "Default", "Bookmarks"),
    ];
    for (const bmPath of bmCandidates) {
      if (await IOUtils.exists(bmPath)) {
        try {
          const bmJson = await IOUtils.readJSON(bmPath);
          const walk = async node => {
            if (node?.type === "url" && /^https?:\/\//.test(node.url || "")) {
              await window.PlacesUtils?.bookmarks?.insert({
                parentGuid: window.PlacesUtils.bookmarks.toolbarGuid,
                url: node.url,
                title: node.name || node.url,
              });
              importedBookmarks++;
            }
            for (const ch of node?.children || []) {
              await walk(ch);
            }
          };
          for (const rootKey of ["bookmark_bar", "other"]) {
            if (bmJson?.roots?.[rootKey]) {
              await walk(bmJson.roots[rootKey]);
            }
          }
          break;
        } catch {}
      }
    }

    return { importedSpaces, importedPins, importedBookmarks };
  }

  getVeloEditionStatus(edition) {
    if (edition === "pro") {
      return {
        edition: "pro",
        installed: true,
        active: true,
        appPath: "/Applications/Velo.app",
        statusLabel: "Active · Included",
      };
    }
    const appPath =
      edition === "fast"
        ? "/Applications/Velo Fast.app"
        : edition === "light"
          ? "/Applications/Velo Light.app"
          : null;
    if (!appPath) {
      return {
        edition,
        installed: false,
        active: false,
        appPath: null,
        statusLabel: "Unavailable",
      };
    }
    let installed = false;
    try {
      const target = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      target.initWithPath(appPath);
      installed = target.exists();
    } catch {
      installed = false;
    }
    return {
      edition,
      installed,
      active: false,
      appPath,
      statusLabel: installed ? "Installed" : "Not Installed · Optional",
    };
  }

  isVeloEditionInstalled(edition) {
    return this.getVeloEditionStatus(edition).installed;
  }

  launchVeloEdition(edition) {
    const status = this.getVeloEditionStatus(edition);
    if (!status.appPath || !status.installed || status.active) {
      return { launched: false, installed: status.installed };
    }
    try {
      const opener = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      opener.initWithPath("/usr/bin/open");
      const proc = Cc["@mozilla.org/process/util;1"].createInstance(
        Ci.nsIProcess
      );
      proc.init(opener);
      const args = ["-a", status.appPath];
      proc.run(false, args, args.length);
      return { launched: true, installed: true };
    } catch {
      return { launched: false, installed: status.installed };
    }
  }

  #bindMessageListener() {
    window.messageManager?.addMessageListener("Velo:ElementZapped", msg => {
      const { host, selector } = msg.data || {};
      if (!host || !selector) {
        return;
      }
      const map = this.getCurtainMap();
      if (!Array.isArray(map[host])) {
        map[host] = [];
      }
      if (!map[host].includes(selector)) {
        map[host].push(selector);
        this.saveCurtainMap(map);
      }
    });
  }

  #bindShortcuts() {
    window.addEventListener(
      "keydown",
      e => {
        if (!e.metaKey || !e.shiftKey || e.altKey || e.ctrlKey) {
          return;
        }
        const k = e.key.toUpperCase();
        if (k === "H") {
          e.preventDefault();
          this.toggleElementZapper();
        } else if (k === "U") {
          e.preventDefault();
          this.clearCurrentSiteZaps();
        }
      },
      true
    );
  }
}

window.gZenVeloFeatures = new ZenVeloFeaturesController();
window.addEventListener(
  "DOMContentLoaded",
  () => {
    window.gZenVeloFeatures.init();
  },
  { once: true }
);
