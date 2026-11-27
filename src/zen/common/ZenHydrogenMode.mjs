// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//
// Velo Hydrogen Mode — incorporates Helium design tokens, !bangs, privacy/memory
// tuning, and dual-engine integration (Helium upstream: GPL-3.0, imputnet/helium).

const BANG_PROVIDERS = {
  g: q => `https://www.google.com/search?q=${encodeURIComponent(q)}`,
  ddg: q => `https://duckduckgo.com/?q=${encodeURIComponent(q)}`,
  yt: q => `https://www.youtube.com/results?search_query=${encodeURIComponent(q)}`,
  gh: q => `https://github.com/search?q=${encodeURIComponent(q)}`,
  w: q => `https://en.wikipedia.org/w/index.php?search=${encodeURIComponent(q)}`,
  r: q => `https://www.reddit.com/search/?q=${encodeURIComponent(q)}`,
  k: q => `https://kagi.com/search?q=${encodeURIComponent(q)}`,
  mdn: q => `https://developer.mozilla.org/en-US/search?q=${encodeURIComponent(q)}`,
  npm: q => `https://www.npmjs.com/search?q=${encodeURIComponent(q)}`,
  crate: q => `https://crates.io/search?q=${encodeURIComponent(q)}`,
  so: q => `https://stackoverflow.com/search?q=${encodeURIComponent(q)}`,
  maps: q => `https://www.google.com/maps/search/${encodeURIComponent(q)}`,
  bing: q => `https://www.bing.com/search?q=${encodeURIComponent(q)}`,
  brave: q => `https://search.brave.com/search?q=${encodeURIComponent(q)}`,
};

class ZenHydrogenController {
  #initialized = false;
  #lastLaunchStatus = "";

  init() {
    if (this.#initialized) {
      this.#syncAttributes();
      return;
    }
    this.#initialized = true;

    this.#syncAttributes();
    this.#injectSetupMenu();
    this.#injectTabContextMenu();
    this.#hookUrlbarBangs();

    const watchedPrefs = [
      "zen.hydrogen.enabled",
      "zen.hydrogen.centered-urlbar",
      "zen.hydrogen.keep-workspace-features",
      "zen.hydrogen.engine",
    ];
    const onPrefChange = () => this.#syncAttributes();
    for (const pref of watchedPrefs) {
      Services.prefs.addObserver(pref, onPrefChange);
    }
    window.addEventListener(
      "unload",
      () => {
        for (const pref of watchedPrefs) {
          Services.prefs.removeObserver(pref, onPrefChange);
        }
      },
      { once: true }
    );
  }

  #syncAttributes() {
    const docEl = document.documentElement;
    if (!docEl) {
      return;
    }
    const enabled = Services.prefs.getBoolPref("zen.hydrogen.enabled", false);
    const centered = Services.prefs.getBoolPref(
      "zen.hydrogen.centered-urlbar",
      true
    );
    const keepWs = Services.prefs.getBoolPref(
      "zen.hydrogen.keep-workspace-features",
      true
    );

    if (enabled && centered) {
      docEl.setAttribute("zen-hydrogen-centered-urlbar", "true");
    } else {
      docEl.removeAttribute("zen-hydrogen-centered-urlbar");
    }

    if (enabled && keepWs) {
      docEl.setAttribute("zen-hydrogen-keep-workspace-features", "true");
    } else {
      docEl.removeAttribute("zen-hydrogen-keep-workspace-features");
    }

    const ctxIds = [
      "velo-hydrogen-ctx-separator",
      "velo-hydrogen-ctx-copy-url",
      "velo-hydrogen-ctx-hibernate-tab",
      "velo-hydrogen-ctx-close-left",
      "velo-hydrogen-ctx-toggle-favorite",
    ];
    for (const id of ctxIds) {
      const el = document.getElementById(id);
      if (el) {
        el.hidden = !enabled;
      }
    }
  }

  #injectSetupMenu() {
    const menubar = document.getElementById("main-menubar");
    if (!menubar || document.getElementById("velo-setup-menu")) {
      return;
    }

    const setupMenu = document.createXULElement("menu");
    setupMenu.id = "velo-setup-menu";
    setupMenu.setAttribute("label", "Setup");
    setupMenu.setAttribute("accesskey", "S");

    const popup = document.createXULElement("menupopup");
    popup.id = "velo-setup-popup";

    const hydrogenItem = document.createXULElement("menuitem");
    hydrogenItem.id = "velo-setup-hydrogen-item";
    hydrogenItem.setAttribute("label", "Hydrogen Mode Setup…");
    hydrogenItem.addEventListener("command", () => {
      this.openSetupModal();
    });

    const chromiumItem = document.createXULElement("menuitem");
    chromiumItem.id = "velo-setup-launch-chromium-item";
    chromiumItem.setAttribute("label", "Launch Velo Hydrogen (Chromium)…");
    chromiumItem.addEventListener("command", () => {
      this.launchChromiumEngine();
    });

    const sep = document.createXULElement("menuseparator");

    const welcomeItem = document.createXULElement("menuitem");
    welcomeItem.id = "velo-setup-welcome-item";
    welcomeItem.setAttribute("label", "Run Initial Velo Welcome Setup…");
    welcomeItem.addEventListener("command", () => {
      this.runWelcomeSetup();
    });

    popup.appendChild(hydrogenItem);
    popup.appendChild(chromiumItem);
    popup.appendChild(sep);
    popup.appendChild(welcomeItem);
    setupMenu.appendChild(popup);

    const helpMenu = document.getElementById("helpMenu");
    if (helpMenu && helpMenu.parentElement === menubar) {
      menubar.insertBefore(setupMenu, helpMenu);
    } else {
      menubar.appendChild(setupMenu);
    }
  }

  runWelcomeSetup() {
    try {
      Services.scriptloader.loadSubScript(
        "chrome://browser/content/zen-components/ZenWelcome.mjs",
        window
      );
    } catch (ex) {
      console.error("Velo: failed to launch ZenWelcome", ex);
    }
  }

  #injectTabContextMenu() {
    const tabContext = document.getElementById("tabContextMenu");
    if (!tabContext || document.getElementById("velo-hydrogen-ctx-copy-url")) {
      return;
    }

    const isHydrogen = Services.prefs.getBoolPref("zen.hydrogen.enabled", false);

    const sep = document.createXULElement("menuseparator");
    sep.id = "velo-hydrogen-ctx-separator";
    sep.hidden = !isHydrogen;

    const getTargetTab = () =>
      window.TabContextMenu?.contextTab || window.gBrowser?.selectedTab || null;

    const copyItem = document.createXULElement("menuitem");
    copyItem.id = "velo-hydrogen-ctx-copy-url";
    copyItem.setAttribute("label", "Copy Tab URL");
    copyItem.hidden = !isHydrogen;
    copyItem.addEventListener("command", () => {
      const tab = getTargetTab();
      const spec =
        tab?.linkedBrowser?.currentURI?.spec ||
        tab?.getAttribute?.("zen-favorite-url") ||
        tab?.getAttribute?.("zen-pinned-url") ||
        "";
      if (spec) {
        const clipboard = Cc["@mozilla.org/widget/clipboardhelper;1"].getService(
          Ci.nsIClipboardHelper
        );
        clipboard.copyString(spec);
      }
    });

    const hibernateItem = document.createXULElement("menuitem");
    hibernateItem.id = "velo-hydrogen-ctx-hibernate-tab";
    hibernateItem.setAttribute("label", "Hibernate Tab");
    hibernateItem.hidden = !isHydrogen;
    hibernateItem.addEventListener("command", () => {
      const tab = getTargetTab();
      if (tab && !tab.selected && window.gBrowser?.explicitUnloadTabs) {
        window.gBrowser.explicitUnloadTabs([tab]);
      }
    });

    const closeLeftItem = document.createXULElement("menuitem");
    closeLeftItem.id = "velo-hydrogen-ctx-close-left";
    closeLeftItem.setAttribute("label", "Close Tabs to the Left");
    closeLeftItem.hidden = !isHydrogen;
    closeLeftItem.addEventListener("command", () => {
      const targetTab = getTargetTab();
      if (!targetTab || !window.gBrowser) {
        return;
      }
      const wsId = targetTab.getAttribute("zen-workspace-id") || "";
      const toClose = [];
      for (const tab of window.gBrowser.tabs) {
        if (tab === targetTab) {
          break;
        }
        if (
          tab &&
          !tab.pinned &&
          !tab.closing &&
          !tab.hasAttribute("zen-empty-tab") &&
          (!wsId || (tab.getAttribute("zen-workspace-id") || wsId) === wsId)
        ) {
          toClose.push(tab);
        }
      }
      for (const tab of toClose) {
        try {
          window.gBrowser.removeTab(tab);
        } catch {}
      }
    });

    const favItem = document.createXULElement("menuitem");
    favItem.id = "velo-hydrogen-ctx-toggle-favorite";
    favItem.setAttribute("label", "Toggle Favorite");
    favItem.hidden = !isHydrogen;
    favItem.addEventListener("command", () => {
      const tab = getTargetTab();
      if (tab) {
        window.gZenPinnedTabManager?.toggleFavoriteTab?.(tab);
      }
    });

    tabContext.appendChild(sep);
    tabContext.appendChild(copyItem);
    tabContext.appendChild(hibernateItem);
    tabContext.appendChild(closeLeftItem);
    tabContext.appendChild(favItem);
  }

  resolveBang(input) {
    if (typeof input !== "string") {
      return null;
    }
    const trimmed = input.trim();
    if (!trimmed) {
      return null;
    }
    let match = trimmed.match(/^!([a-z0-9]+)(?:\s+(.+))?$/i);
    let key = null;
    let query = "";
    if (match) {
      key = match[1].toLowerCase();
      query = (match[2] || "").trim();
    } else {
      match = trimmed.match(/^(.+?)\s+!([a-z0-9]+)$/i);
      if (!match) {
        return null;
      }
      query = match[1].trim();
      key = match[2].toLowerCase();
    }
    const builder = BANG_PROVIDERS[key];
    if (!builder) {
      return null;
    }
    return builder(query);
  }

  #hookUrlbarBangs() {
    const urlbarInput = window.gURLBar?.inputField || document.getElementById("urlbar-input");
    if (!urlbarInput || urlbarInput._veloHydrogenBangsBound) {
      return;
    }
    urlbarInput._veloHydrogenBangsBound = true;
    urlbarInput.addEventListener(
      "keydown",
      event => {
        if (
          event.key !== "Enter" ||
          !Services.prefs.getBoolPref("zen.hydrogen.enabled", false) ||
          !Services.prefs.getBoolPref("zen.hydrogen.bangs.enabled", true)
        ) {
          return;
        }
        const resolved = this.resolveBang(urlbarInput.value || "");
        if (!resolved) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        window.gURLBar?.handleRevert?.();
        if (typeof window.openTrustedLinkIn === "function") {
          window.openTrustedLinkIn(resolved, "current");
        } else if (window.gBrowser?.selectedBrowser) {
          window.gBrowser.loadURI(Services.io.newURI(resolved), {
            triggeringPrincipal:
              Services.scriptSecurityManager.getSystemPrincipal(),
          });
        }
      },
      true
    );
  }

  detectChromiumBinary() {
    const homeDir = Services.dirsvc.get("Home", Ci.nsIFile).path;
    const customPath = Services.prefs
      .getStringPref("zen.hydrogen.chromium-app-path", "")
      .trim();
    const candidates = [
      ...(customPath ? [{ path: customPath, name: customPath.split("/").pop() || "Custom App" }] : []),
      { path: "/Applications/Velo Hydrogen.app", name: "Velo Hydrogen.app" },
      { path: "/Applications/Helium.app", name: "Helium.app" },
      { path: `${homeDir}/Applications/Velo Hydrogen.app`, name: "Velo Hydrogen.app" },
      { path: `${homeDir}/Applications/Helium.app`, name: "Helium.app" },
    ];

    for (const candidate of candidates) {
      try {
        const file = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
        file.initWithPath(candidate.path);
        if (file.exists()) {
          return { found: true, path: candidate.path, name: candidate.name };
        }
      } catch {}
    }
    return {
      found: false,
      path: "",
      name: "Not built/installed yet",
    };
  }

  launchChromiumEngine(url = null) {
    const detected = this.detectChromiumBinary();
    if (!detected.found) {
      this.#lastLaunchStatus =
        "No compiled Velo Hydrogen Chromium binary found at /Applications/Velo Hydrogen.app or /Applications/Helium.app. Build via hydrogen-helium/scripts/build-velo-hydrogen.sh or select a custom .app path.";
      this.openSetupModal(this.#lastLaunchStatus);
      return false;
    }

    const activeSpec =
      url ||
      window.gBrowser?.selectedBrowser?.currentURI?.spec ||
      "";
    const passUrl = /^https?:\/\//i.test(activeSpec) ? activeSpec : null;

    try {
      const opener = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      opener.initWithPath("/usr/bin/open");
      const proc = Cc["@mozilla.org/process/util;1"].createInstance(
        Ci.nsIProcess
      );
      proc.init(opener);
      const args = passUrl ? ["-a", detected.path, passUrl] : ["-a", detected.path];
      proc.run(false, args, args.length);
      this.#lastLaunchStatus = `Launched ${detected.name}.`;
      return true;
    } catch (ex) {
      console.error("Velo Hydrogen: Chromium launch failed", ex);
      this.#lastLaunchStatus = `Launch error: ${ex.message}`;
      this.openSetupModal(this.#lastLaunchStatus);
      return false;
    }
  }

  openSetupModal(statusMessage = "") {
    const existing = document.getElementById("velo-hydrogen-setup-overlay");
    if (existing) {
      existing.remove();
    }

    const HTML_NS = "http://www.w3.org/1999/xhtml";
    const h = (tag, attrs = {}, children = []) => {
      const el = document.createElementNS(HTML_NS, tag);
      for (const [k, v] of Object.entries(attrs)) {
        if (k === "class") {
          el.className = v;
        } else if (k === "text") {
          el.textContent = v;
        } else if (k === "checked") {
          el.checked = Boolean(v);
        } else {
          el.setAttribute(k, v);
        }
      }
      for (const child of children) {
        if (child) {
          el.appendChild(child);
        }
      }
      return el;
    };

    const wasEnabled = Services.prefs.getBoolPref("zen.hydrogen.enabled", false);
    const curEngine = Services.prefs.getStringPref(
      "zen.hydrogen.engine",
      wasEnabled ? "chromium" : "gecko"
    );
    const isHydrogenActive = wasEnabled || curEngine === "chromium";
    const detected = this.detectChromiumBinary();

    const overlay = h("div", { id: "velo-hydrogen-setup-overlay" });
    const dialog = h("div", {
      id: "velo-hydrogen-setup-dialog",
      role: "dialog",
      "aria-modal": "true",
      "aria-labelledby": "velo-hs-title",
    });

    const headerBadge = h("span", {
      id: "velo-hs-active-badge",
      class: "velo-hs-badge",
      text: isHydrogenActive
        ? "Active: Hydrogen Mode (Chromium Engine)"
        : "Active: Normal Mode (Gecko Engine)",
    });

    const header = h("div", { class: "velo-hs-header" }, [
      h("div", { class: "velo-hs-title-wrap" }, [
        h("h2", { id: "velo-hs-title", text: "Velo Engine & Mode Setup" }),
        headerBadge,
      ]),
      h("p", {
        class: "velo-hs-subtitle",
        text: "Normal Mode runs on Mozilla Gecko. Hydrogen Mode runs on the Helium-powered Chromium engine (with Velo branding, Favorites, Pinned Tabs & Spaces).",
      }),
    ]);

    const statusBanner = h("div", {
      id: "velo-hs-status",
      class: `velo-hs-status${statusMessage ? " visible" : ""}`,
      text: statusMessage || "",
    });

    const engineSection = h("div", { class: "velo-hs-section" }, [
      h("div", { class: "velo-hs-section-title", text: "Browser Mode & Engine" }),
      h("div", { class: "velo-hs-engine-grid" }, [
        h("label", { class: "velo-hs-engine-card" }, [
          h("input", {
            type: "radio",
            name: "velo-hs-engine",
            value: "gecko",
            checked: !isHydrogenActive,
          }),
          h("div", { class: "velo-hs-engine-copy" }, [
            h("strong", { text: "Normal Mode — Gecko Engine" }),
            h("span", {
              text: "Mozilla Gecko engine with Liquid Glass, 10-module Rust Fast Engine, Spaces, Favorites, and Pinned Tabs.",
            }),
          ]),
        ]),
        h("label", { class: "velo-hs-engine-card" }, [
          h("input", {
            type: "radio",
            name: "velo-hs-engine",
            value: "chromium",
            checked: isHydrogenActive,
          }),
          h("div", { class: "velo-hs-engine-copy" }, [
            h("strong", { text: "Hydrogen Mode — Chromium Engine (Helium)" }),
            h("span", {
              text: detected.found
                ? `Chromium binary detected: ${detected.path}`
                : "Chromium engine (Helium) — build via hydrogen-helium/scripts/build-velo-hydrogen.sh or select .app path below (uses ultra-light Gecko-Helium fallback until installed).",
            }),
          ]),
        ]),
      ]),
      h("div", { class: "velo-hs-path-row" }, [
        h("input", {
          id: "velo-hs-chromium-path",
          type: "text",
          class: "velo-hs-input",
          placeholder: "/Applications/Velo Hydrogen.app",
          value: Services.prefs.getStringPref("zen.hydrogen.chromium-app-path", ""),
        }),
        h("button", {
          id: "velo-hs-launch-chromium",
          type: "button",
          class: "velo-hs-btn",
          text: "Launch Chromium",
        }),
      ]),
    ]);

    const makeToggle = (pref, labelText, fallback) => {
      const checked = Services.prefs.getBoolPref(pref, fallback);
      return h("label", { class: "velo-hs-toggle-row" }, [
        h("span", { text: labelText }),
        h("input", {
          type: "checkbox",
          class: "velo-hs-checkbox",
          "data-pref": pref,
          checked,
        }),
      ]);
    };

    const optionsSection = h("div", { class: "velo-hs-section" }, [
      h("div", { class: "velo-hs-section-title", text: "Hydrogen Options" }),
      makeToggle("zen.tabs.horizontal-mode", "Horizontal Tabs (Top Bar)", false),
      makeToggle("zen.hydrogen.centered-urlbar", "Centered Minimal URL Bar", true),
      makeToggle(
        "zen.hydrogen.keep-workspace-features",
        "Keep Favorites, Pinned Tabs & Spaces",
        true
      ),
      makeToggle("zen.hydrogen.bangs.enabled", "Native !bangs in URL Bar (!yt, !gh, !ddg…)", true),
      makeToggle(
        "zen.hydrogen.strict-privacy",
        "Helium Privacy (GPC/DNT) & 2-Min Tab Hibernation",
        true
      ),
    ]);

    const cancelBtn = h("button", {
      id: "velo-hs-cancel",
      type: "button",
      class: "velo-hs-btn",
      text: "Cancel",
    });
    const saveBtn = h("button", {
      id: "velo-hs-save",
      type: "button",
      class: "velo-hs-btn primary",
      text: "Save & Apply",
    });
    const footer = h("div", { class: "velo-hs-footer" }, [cancelBtn, saveBtn]);

    dialog.appendChild(header);
    dialog.appendChild(statusBanner);
    dialog.appendChild(engineSection);
    dialog.appendChild(optionsSection);
    dialog.appendChild(footer);
    overlay.appendChild(dialog);
    document.documentElement.appendChild(overlay);

    const closeModal = () => {
      window.removeEventListener("keydown", onKeyDown, true);
      overlay.remove();
    };
    const onKeyDown = event => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        closeModal();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);

    overlay.addEventListener("click", event => {
      if (event.target === overlay) {
        closeModal();
      }
    });
    cancelBtn.addEventListener("click", closeModal);

    dialog.querySelector("#velo-hs-launch-chromium")?.addEventListener("click", () => {
      const pathVal = dialog.querySelector("#velo-hs-chromium-path")?.value?.trim() || "";
      Services.prefs.setStringPref("zen.hydrogen.chromium-app-path", pathVal);
      const ok = this.launchChromiumEngine();
      if (ok) {
        closeModal();
      }
    });

    saveBtn.addEventListener("click", () => {
      const selectedEngine =
        dialog.querySelector('input[name="velo-hs-engine"]:checked')?.value || "gecko";
      const nowEnabled = selectedEngine === "chromium";
      const pathVal = dialog.querySelector("#velo-hs-chromium-path")?.value?.trim() || "";
      Services.prefs.setStringPref("zen.hydrogen.engine", selectedEngine);
      Services.prefs.setStringPref("zen.hydrogen.chromium-app-path", pathVal);
      Services.prefs.setBoolPref("zen.hydrogen.enabled", nowEnabled);

      for (const cb of dialog.querySelectorAll("input[data-pref]")) {
        const pref = cb.getAttribute("data-pref");
        Services.prefs.setBoolPref(pref, Boolean(cb.checked));
      }

      headerBadge.textContent = nowEnabled
        ? "Active: Hydrogen Mode (Chromium Engine)"
        : "Active: Normal Mode (Gecko Engine)";

      window.gZenControlPanel?.syncRootAttributes?.();
      this.#syncAttributes();

      let launched = false;
      if (nowEnabled) {
        const latestDetected = this.detectChromiumBinary();
        if (latestDetected.found) {
          launched = this.launchChromiumEngine();
        }
      }

      if (launched) {
        closeModal();
      } else if (nowEnabled !== wasEnabled || nowEnabled) {
        if (nowEnabled) {
          const latestDetected = this.detectChromiumBinary();
          statusBanner.textContent = latestDetected.found
            ? `Switched to Hydrogen Mode (Chromium Engine: ${latestDetected.path}).`
            : "Switched to Hydrogen Mode (Chromium Engine). No Chromium .app binary found yet — build via hydrogen-helium/scripts/build-velo-hydrogen.sh; using ultra-light Gecko-Helium mode meanwhile.";
        } else {
          statusBanner.textContent =
            "Switched to Normal Mode (Gecko Engine) & restored prior prefs.";
        }
        statusBanner.classList.add("visible");
        saveBtn.textContent = "Done";
        saveBtn.onclick = closeModal;
      } else {
        closeModal();
      }
    });
  }
}

window.gZenHydrogen = new ZenHydrogenController();
