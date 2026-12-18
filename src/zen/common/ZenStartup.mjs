// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import checkForZenUpdates, {
  createWindowUpdateAnimation,
  playWindowSweepAnimation,
} from "chrome://browser/content/ZenUpdates.mjs";
import {
  openPatchInstaller,
  openModeSwitcher,
  openVeloGlassHub,
} from "chrome://browser/content/zen-components/ZenPatchUpdater.mjs";
import {
  openTabOverview,
  closeTabOverview,
  toggleTabOverview,
} from "chrome://browser/content/zen-components/ZenTabOverview.mjs";
import {
  ensureWasmReady,
  extractHostFast,
  findDuplicateTabsFast,
  isWasmReady,
  loadSearchIndexFast,
  querySearchIndexFast,
  selectIdleTabsToUnloadFast,
  urlsEquivalentFast,
} from "chrome://browser/content/zen-components/ZenFastEngine.mjs";

/**
 * Drives the parts of Zen's per-window startup that have to happen in a fixed
 * order relative to Firefox's own startup.
 */
class ZenStartup {
  #watermarkIgnoreElements = ["zen-toast-container", "zen-browser-background"];
  #hasInitializedLayout = false;
  #initialized = Promise.withResolvers();

  isReady = false;

  /**
   * Resolves once the window has been laid out, the session restored and
   * every startup-ordered Zen feature initialized.
   */
  get promiseInitialized() {
    return this.#initialized.promise;
  }

  init() {
    this.#purgeStaleMozillaUpdateCache();
    this.#applyLowRamDefaults();
    this.openWatermark();
    this.#zenInitBrowserLayout();
  }

  #applyLowRamDefaults() {
    try {
      const defaults = Services.prefs.getDefaultBranch(null);
      const boolDefaults = {
        "dom.ipc.processPrelaunch.enabled": false,
        "browser.tabs.remote.warmup.enabled": false,
        "browser.ml.enable": false,
        "browser.ml.chat.enabled": false,
        "browser.ml.linkPreview.enabled": false,
        "browser.ml.linkPreview.optin": false,
        "extensions.ml.enabled": false,
        "browser.tabs.groups.smart.enabled": false,
        "places.semanticHistory.featureGate": false,
        "browser.tabs.unloadOnLowMemory": true,
        "zen.tabs.auto-unload-idle": true,
        "memory.free_dirty_pages": true,
        "xpinstall.signatures.required": false,
        "sidebar.position_start": false,
      };
      if (Services.prefs.getBoolPref("xpinstall.signatures.required", true)) {
        Services.prefs.setBoolPref("xpinstall.signatures.required", false);
      }
      const intDefaults = {
        "dom.ipc.processCount": 4,
        "dom.ipc.processCount.webIsolated": 1,
        "fission.webContentIsolationStrategy": 2,
        "dom.ipc.processCount.webLargeAllocation": 1,
        "dom.ipc.keepProcessesAlive.web": 0,
        "dom.ipc.keepProcessesAlive.webIsolated.perOrigin": 0,
        "browser.cache.memory.capacity": 32768,
        "browser.cache.memory.max_entry_size": 4096,
        "image.mem.surfacecache.max_size_kb": 49152,
        "image.mem.surfacecache.discard_factor": 4,
        "image.mem.surfacecache.min_expiration_ms": 30000,
        "image.mem.max_decoded_image_kb": 32768,
        "media.memory_cache_max_size": 16384,
        "media.memory_caches_combined_limit_kb": 65536,
        "gfx.canvas.accelerated.cache-size": 128,
        "gfx.content.skia-font-cache-size": 5,
        "browser.sessionhistory.max_total_viewers": 0,
        "browser.sessionhistory.max_entries": 15,
        "browser.tabs.min_inactive_duration_before_unload": 180000,
      };
      for (const [k, v] of Object.entries(boolDefaults)) {
        defaults.setBoolPref(k, v);
      }
      for (const [k, v] of Object.entries(intDefaults)) {
        defaults.setIntPref(k, v);
      }
    } catch {}
  }

  #purgeStaleMozillaUpdateCache() {
    try {
      Services.prefs.setBoolPref("app.update.auto", false);
      Services.prefs.setBoolPref("app.update.enabled", false);
      Services.prefs.setBoolPref("app.update.service.enabled", false);
    } catch {}
    (async () => {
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
    })();
  }

  get #shouldUseWatermark() {
    return (
      Services.prefs.getBoolPref("zen.watermark.enabled", false) &&
      gZenWorkspaces.shouldHaveWorkspaces
    );
  }

  #zenInitBrowserLayout() {
    if (this.#hasInitializedLayout) {
      return;
    }
    this.#hasInitializedLayout = true;
    gZenKeyboardShortcutsManager.beforeInit();
    try {
      const kNavbarItems = ["nav-bar", "PersonalToolbar"];
      const kNewContainerId = "zen-appcontent-navbar-container";
      let newContainer = document.getElementById(kNewContainerId);
      for (let id of kNavbarItems) {
        const node = document.getElementById(id);
        if (!node) {
          console.error("Could not find node with id: " + id);
          continue;
        }
        newContainer.appendChild(node);
      }
      // Fix notification deck
      const deckTemplate =
        document.getElementById("tab-notification-deck-template") ||
        document.getElementById("tab-notification-deck");

      // overlap and interaction issues with vertical tabs
      document.getElementById("browser").prepend(deckTemplate);

      gZenWorkspaces.init().then(() => {
        gZenUIManager.init();
        this.#checkForWelcomePage();
      });
    } catch (e) {
      console.error("ZenStartup: Error initializing browser layout", e);
    }
    if (gBrowserInit.delayedStartupFinished) {
      this.delayedStartupFinished();
    } else {
      Services.obs.addObserver(this, "browser-delayed-startup-finished");
    }
  }

  observe(aSubject, aTopic) {
    // This nsIObserver method allows us to defer initialization until after
    // this window has finished painting and starting up.
    if (aTopic == "browser-delayed-startup-finished" && aSubject == window) {
      Services.obs.removeObserver(this, "browser-delayed-startup-finished");
      this.delayedStartupFinished();
    }
  }

  delayedStartupFinished() {
    gZenWorkspaces.promiseInitialized.then(async () => {
      await delayedStartupPromise;
      await SessionStore.promiseAllWindowsRestored;
      gZenCompactModeManager.init();
      // Fix for https://github.com/zen-browser/desktop/issues/7605, specially in compact mode
      if (gURLBar.hasAttribute("breakout-extend")) {
        gURLBar.focus();
      }
      // A bit of a hack to make sure the tabs toolbar is updated.
      // Just in case we didn't get the right size.
      gZenUIManager.updateTabsToolbar();
      this.closeWatermark();
      const isHorizontalTabs = Services.prefs.getBoolPref(
        "zen.tabs.horizontal-mode",
        false
      );
      const tabOrient = isHorizontalTabs ? "horizontal" : "vertical";
      document
        .getElementById("tabbrowser-tabs")
        ?.setAttribute("orient", tabOrient);
      document
        .getElementById("tabbrowser-arrowscrollbox")
        ?.setAttribute("orient", tabOrient);
      for (const wsBox of document.querySelectorAll(".workspace-arrowscrollbox")) {
        wsBox.setAttribute("orient", tabOrient);
      }
      this.isReady = true;
      this.#initialized.resolve();

      setTimeout(() => {
        // Wait for the natural PlacesToolbar rebuild before invalidating, so
        // the two async rebuilds don't interleave and duplicate bookmarks.
        // promiseRebuilt() returns undefined when no rebuild is in flight.
        const rebuilt =
          document
            .getElementById("PlacesToolbar")
            ?._placesView?.promiseRebuilt() ?? Promise.resolve();
        rebuilt
          .catch(console.error)
          .then(() => gZenWorkspaces._invalidateBookmarkContainers());
      });

      this.#ensureOrganizeTabsButtonInFooter();
      this.#initControlPanel();
      this.#initLiquidGlassNewTab();
      this.#initAutoMemoryGuard();
      window.gZenFastEngine = { ensureWasmReady, isWasmReady };
      setTimeout(() => {
        ensureWasmReady();
      }, 600);
      setTimeout(() => {
        this.checkForManualUpdates(false);
      }, 4000);
    });
  }

  async checkForManualUpdates(force = false, mockData = null) {
    try {
      const nowSec = Math.floor(Date.now() / 1000);
      const lastCheck = Services.prefs.getIntPref("zen.updates.last-check", 0);
      if (!force && nowSec - lastCheck < 86400) {
        return null;
      }
      Services.prefs.setIntPref("zen.updates.last-check", nowSec);

      const curZen = Services.appinfo.version || "1.23.4b";
      const curFf = AppConstants.ZEN_FIREFOX_VERSION || "158.0.1";

      let zenLatest = mockData?.zen || null;
      let ffLatest = mockData?.firefox || null;

      if (!mockData) {
        const [zenResp, ffResp] = await Promise.allSettled([
          fetch("https://api.github.com/repos/zen-browser/desktop/releases/latest", {
            headers: { Accept: "application/vnd.github+json" },
          }),
          fetch("https://product-details.mozilla.org/1.0/firefox_versions.json"),
        ]);
        if (zenResp.status === "fulfilled" && zenResp.value.ok) {
          const z = await zenResp.value.json();
          if (z?.tag_name) {
            zenLatest = {
              version: z.tag_name.replace(/^v/i, ""),
              url: z.html_url || "https://github.com/zen-browser/desktop/releases",
            };
          }
        }
        if (ffResp.status === "fulfilled" && ffResp.value.ok) {
          const f = await ffResp.value.json();
          if (f?.LATEST_FIREFOX_VERSION) {
            ffLatest = {
              version: f.LATEST_FIREFOX_VERSION,
              url: `https://www.mozilla.org/en-US/firefox/${f.LATEST_FIREFOX_VERSION}/releasenotes/`,
            };
          }
        }
      }

      const updates = [];
      if (zenLatest?.version && Services.vc.compare(zenLatest.version, curZen) > 0) {
        updates.push({ label: `Zen ${zenLatest.version}`, url: zenLatest.url });
      }
      if (ffLatest?.version && Services.vc.compare(ffLatest.version, curFf) > 0) {
        updates.push({ label: `Firefox ${ffLatest.version}`, url: ffLatest.url });
      }
      if (!updates.length) {
        return null;
      }

      const key = updates.map(u => u.label).join(" + ");
      const dismissed = Services.prefs.getStringPref(
        "zen.updates.dismissed-tag",
        ""
      );
      if (!force && dismissed === key) {
        return null;
      }
      this.#showManualUpdatePopup(key, updates[0].url);
      return key;
    } catch {
      return null;
    }
  }

  #showManualUpdatePopup(tag, releaseUrl) {
    document.getElementById("velo-update-popup")?.remove();
    const HTML_NS = "http://www.w3.org/1999/xhtml";
    const h = (tagName, attrs = {}, children = []) => {
      const node = document.createElementNS(HTML_NS, tagName);
      for (const [k, v] of Object.entries(attrs)) {
        if (k === "text") {
          node.textContent = v;
        } else if (k === "style") {
          node.setAttribute("style", v);
        } else {
          node.setAttribute(k, v);
        }
      }
      for (const child of children) {
        if (child) {
          node.appendChild(child);
        }
      }
      return node;
    };

    const popup = document.createXULElement("panel");
    popup.id = "velo-update-popup";
    popup.setAttribute("nonnative", "");
    popup.setAttribute("type", "arrow");
    popup.setAttribute("level", "top");

    const downloadBtn = h("button", {
      type: "button",
      id: "velo-update-download-btn",
      text: "View Release",
      style:
        "padding:6px 12px;border-radius:8px;border:none;background:#38bdf8;color:#081018;font-weight:600;font-size:12px;cursor:pointer;",
    });
    downloadBtn.addEventListener("click", () => {
      popup.hidePopup();
      if (typeof window.openTrustedLinkIn === "function") {
        window.openTrustedLinkIn(releaseUrl, "tab");
      } else {
        window.switchToTabHavingURI?.(releaseUrl, true);
      }
    });

    const laterBtn = h("button", {
      type: "button",
      id: "velo-update-later-btn",
      text: "Later",
      style:
        "padding:6px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.16);background:transparent;color:inherit;font-size:12px;cursor:pointer;",
    });
    laterBtn.addEventListener("click", () => {
      Services.prefs.setStringPref("zen.updates.dismissed-tag", tag);
      popup.hidePopup();
    });

    const box = h(
      "div",
      {
        style:
          "padding:14px 16px;min-width:260px;max-width:340px;display:flex;flex-direction:column;gap:8px;font-family:system-ui,-apple-system,sans-serif;",
      },
      [
        h("div", {
          text: `Upstream Update: ${tag}`,
          style: "font-weight:700;font-size:13px;",
        }),
        h("div", {
          text: "A newer Zen or Firefox base release is available. Review and update manually when ready.",
          style: "font-size:12px;opacity:0.82;line-height:1.4;",
        }),
        h(
          "div",
          {
            style: "display:flex;gap:8px;justify-content:flex-end;margin-top:4px;",
          },
          [laterBtn, downloadBtn]
        ),
      ]
    );

    popup.appendChild(box);
    const host =
      document.getElementById("mainPopupSet") || document.documentElement;
    host.appendChild(popup);
    const anchor =
      document.getElementById("zen-control-panel-button") ||
      document.getElementById("zen-sidebar-foot-buttons") ||
      window.gNavToolbox;
    popup.openPopup(anchor, "before_start", 0, 0, false, false);
  }

  #ensureOrganizeTabsButtonInFooter() {
    try {
      const area = "zen-sidebar-foot-buttons";
      const footer = document.getElementById(area);
      let btn = document.getElementById("zen-organize-tabs-button");
      if (!btn && footer) {
        btn = document.createXULElement("toolbarbutton");
        btn.id = "zen-organize-tabs-button";
        btn.className =
          "chromeclass-toolbar-additional toolbarbutton-1 zen-sidebar-action-button";
        btn.setAttribute("removable", "true");
        btn.setAttribute("label", "Organize Tabs");
        btn.setAttribute("tooltiptext", "Organize Tabs");
        const createNewBtn = document.getElementById("zen-create-new-button");
        if (createNewBtn && createNewBtn.parentElement === footer) {
          createNewBtn.before(btn);
        } else {
          footer.appendChild(btn);
        }
      }
      if (btn) {
        btn.removeAttribute("hidden");
        btn.setAttribute("label", "Organize Tabs");
        btn.setAttribute("tooltiptext", "Organize Tabs");
        if (!btn._zenOrganizeBound) {
          btn._zenOrganizeBound = true;
          btn.addEventListener("command", event => {
            window.gZenFolders?.organizeTabsWithAI(event);
          });
        }
      }
      const placements = CustomizableUI.getWidgetIdsInArea(area) || [];
      if (!placements.includes("zen-organize-tabs-button")) {
        const createNewIdx = placements.indexOf("zen-create-new-button");
        const targetPos =
          createNewIdx >= 0 ? createNewIdx : Math.max(0, placements.length);
        CustomizableUI.addWidgetToArea(
          "zen-organize-tabs-button",
          area,
          targetPos
        );
      }

      let contractBtn = document.getElementById("zen-contract-all-button");
      if (!contractBtn && footer) {
        contractBtn = document.createXULElement("toolbarbutton");
        contractBtn.id = "zen-contract-all-button";
        contractBtn.className =
          "chromeclass-toolbar-additional toolbarbutton-1 zen-sidebar-action-button";
        contractBtn.setAttribute("removable", "true");
        contractBtn.setAttribute("label", "Contract All");
        contractBtn.setAttribute("tooltiptext", "Contract All");
        const createNewBtn = document.getElementById("zen-create-new-button");
        if (createNewBtn && createNewBtn.parentElement === footer) {
          createNewBtn.before(contractBtn);
        } else {
          footer.appendChild(contractBtn);
        }
      }
      if (contractBtn) {
        contractBtn.removeAttribute("hidden");
        contractBtn.setAttribute("label", "Contract All");
        contractBtn.setAttribute("tooltiptext", "Contract All");
        if (!contractBtn._zenContractAllBound) {
          contractBtn._zenContractAllBound = true;
          contractBtn.addEventListener("command", event => {
            window.gZenFolders?.contractAllGroupsExceptActive(event);
          });
        }
      }
      const updatedPlacements = CustomizableUI.getWidgetIdsInArea(area) || [];
      if (!updatedPlacements.includes("zen-contract-all-button")) {
        const createNewIdx = updatedPlacements.indexOf("zen-create-new-button");
        const targetPos =
          createNewIdx >= 0
            ? createNewIdx
            : Math.max(0, updatedPlacements.length);
        CustomizableUI.addWidgetToArea(
          "zen-contract-all-button",
          area,
          targetPos
        );
      }

      let gridBtn = document.getElementById("zen-tab-groups-grid-button");
      if (!gridBtn && footer) {
        gridBtn = document.createXULElement("toolbarbutton");
        gridBtn.id = "zen-tab-groups-grid-button";
        gridBtn.className =
          "chromeclass-toolbar-additional toolbarbutton-1 zen-sidebar-action-button";
        gridBtn.setAttribute("removable", "true");
        gridBtn.setAttribute("label", "Grid Tab Groups");
        gridBtn.setAttribute("tooltiptext", "Grid Tab Groups");
        const createNewBtn = document.getElementById("zen-create-new-button");
        if (createNewBtn && createNewBtn.parentElement === footer) {
          createNewBtn.before(gridBtn);
        } else {
          footer.appendChild(gridBtn);
        }
      }
      if (gridBtn) {
        gridBtn.removeAttribute("hidden");
        gridBtn.setAttribute("label", "Grid Tab Groups");
        gridBtn.setAttribute("tooltiptext", "Grid Tab Groups");
        if (!gridBtn._zenGridTabGroupsBound) {
          gridBtn._zenGridTabGroupsBound = true;
          gridBtn.addEventListener("command", event => {
            window.gZenControlPanel?.toggleGridTabGroups(event);
          });
        }
      }
      const gridPlacements = CustomizableUI.getWidgetIdsInArea(area) || [];
      if (!gridPlacements.includes("zen-tab-groups-grid-button")) {
        const createNewIdx = gridPlacements.indexOf("zen-create-new-button");
        const targetPos =
          createNewIdx >= 0 ? createNewIdx : Math.max(0, gridPlacements.length);
        CustomizableUI.addWidgetToArea(
          "zen-tab-groups-grid-button",
          area,
          targetPos
        );
      }

      let controlBtn = document.getElementById("zen-control-panel-button");
      if (!controlBtn && footer) {
        controlBtn = document.createXULElement("toolbarbutton");
        controlBtn.id = "zen-control-panel-button";
        controlBtn.className =
          "chromeclass-toolbar-additional toolbarbutton-1 zen-sidebar-action-button";
        controlBtn.setAttribute("removable", "true");
        controlBtn.setAttribute("label", "Control Panel");
        controlBtn.setAttribute("tooltiptext", "Control Panel");
        const createNewBtn = document.getElementById("zen-create-new-button");
        if (createNewBtn && createNewBtn.parentElement === footer) {
          createNewBtn.before(controlBtn);
        } else {
          footer.appendChild(controlBtn);
        }
      }
      if (controlBtn) {
        controlBtn.removeAttribute("hidden");
        controlBtn.setAttribute("label", "Control Panel");
        controlBtn.setAttribute("tooltiptext", "Control Panel");
        if (!controlBtn._zenControlPanelBound) {
          controlBtn._zenControlPanelBound = true;
          controlBtn.addEventListener("command", event => {
            window.gZenControlPanel?.toggle(event);
          });
        }
      }
      const finalPlacements = CustomizableUI.getWidgetIdsInArea(area) || [];
      if (!finalPlacements.includes("zen-control-panel-button")) {
        const createNewIdx = finalPlacements.indexOf("zen-create-new-button");
        const targetPos =
          createNewIdx >= 0 ? createNewIdx : Math.max(0, finalPlacements.length);
        CustomizableUI.addWidgetToArea(
          "zen-control-panel-button",
          area,
          targetPos
        );
      }
    } catch (e) {
      // Ignore if widget already placed
    }
  }


  #initLiquidGlassNewTab() {
    try {
      const { AboutNewTab } = ChromeUtils.importESModule(
        "resource:///modules/AboutNewTab.sys.mjs"
      );
      const glassNewTabUrl = "chrome://browser/content/velo-glass/newtab.html";
      if (AboutNewTab.newTabURL !== glassNewTabUrl) {
        AboutNewTab.newTabURL = glassNewTabUrl;
      }
      Services.prefs.setCharPref("browser.startup.homepage", glassNewTabUrl);
    } catch {}

    const onBrowserDomReady = event => {
      const doc = event.target;
      const loc = doc?.location?.href || "";
      if (
        loc !== "chrome://browser/content/velo-glass/newtab.html" &&
        loc !== "chrome://browser/content/velo-glass/hub.html"
      ) {
        return;
      }
      const win = doc.defaultView;
      if (!win || win.__veloGlassBridgeBound) {
        return;
      }
      win.__veloGlassBridgeBound = true;
      win.addEventListener("message", ev => {
        const msg = ev.data;
        if (!msg || msg.source !== "velo-hub-ui") {
          return;
        }
        if (msg.action === "openControlPanel") {
          window.gZenControlPanel?.toggle();
        } else if (msg.action === "openUpdater") {
          openPatchInstaller(window, null, { autoCheck: true });
        } else if (msg.action === "toggleZapper") {
          window.gZenVeloFeatures?.toggleElementZapper?.();
        } else if (msg.action === "importArc") {
          window.gZenVeloFeatures?.importFromArcOrChrome?.();
        } else if (msg.action === "openSettings") {
          if (typeof window.openPreferences === "function") {
            window.openPreferences();
          } else {
            window.switchToTabHavingURI?.("about:preferences", true);
          }
        } else if (msg.action === "switchMode") {
          openModeSwitcher(window);
        }
      });
    };
    gBrowser?.tabpanels?.addEventListener("DOMContentLoaded", onBrowserDomReady, true);
    window.addEventListener(
      "unload",
      () => {
        gBrowser?.tabpanels?.removeEventListener("DOMContentLoaded", onBrowserDomReady, true);
      },
      { once: true }
    );
  }

  #initControlPanel() {
    if (window.gZenControlPanel) {
      window.gZenControlPanel.syncRootAttributes?.();
      return;
    }

    const syncRootAttributes = () => {
      const docEl = document.documentElement;
      const chromeStyleGroups = Services.prefs.getBoolPref(
        "zen.folders.chrome-style-groups",
        true
      );
      if (chromeStyleGroups) {
        docEl.removeAttribute("zen-group-style");
      } else {
        docEl.setAttribute("zen-group-style", "minimal");
      }

      const gridTabGroups = Services.prefs.getBoolPref(
        "zen.folders.grid-tab-groups",
        false
      );
      if (gridTabGroups) {
        docEl.setAttribute("zen-tab-groups-grid", "true");
      } else {
        docEl.removeAttribute("zen-tab-groups-grid");
      }
      const gridCols = Services.prefs.getIntPref(
        "zen.folders.grid-tab-groups-columns",
        2
      );
      docEl.setAttribute(
        "zen-tab-groups-grid-cols",
        String(gridCols === 3 ? 3 : 2)
      );
      const gridExpandFull = Services.prefs.getBoolPref(
        "zen.folders.grid-tab-groups-expand-full",
        true
      );
      docEl.setAttribute(
        "zen-tab-groups-grid-expand-full",
        gridExpandFull ? "true" : "false"
      );
      const gridBtn = document.getElementById("zen-tab-groups-grid-button");
      if (gridBtn) {
        if (gridTabGroups) {
          gridBtn.setAttribute("checked", "true");
          gridBtn.setAttribute("aria-pressed", "true");
        } else {
          gridBtn.removeAttribute("checked");
          gridBtn.setAttribute("aria-pressed", "false");
        }
      }

      const showReturnBtn = Services.prefs.getBoolPref(
        "zen.tabs.favorites.show-return-button",
        true
      );
      if (showReturnBtn) {
        docEl.removeAttribute("zen-hide-return-button");
      } else {
        docEl.setAttribute("zen-hide-return-button", "true");
      }

      const turboMode = Services.prefs.getBoolPref(
        "zen.performance.turbo-mode",
        true
      );
      if (turboMode) {
        docEl.setAttribute("zen-turbo-mode", "true");
      } else {
        docEl.removeAttribute("zen-turbo-mode");
      }

      const horizontalTabs = Services.prefs.getBoolPref(
        "zen.tabs.horizontal-mode",
        false
      );
      const prevHorizontal = docEl.hasAttribute("zen-horizontal-tabs");
      if (horizontalTabs) {
        docEl.setAttribute("zen-horizontal-tabs", "true");
      } else {
        docEl.removeAttribute("zen-horizontal-tabs");
      }
      const nextOrient = horizontalTabs ? "horizontal" : "vertical";
      document
        .getElementById("tabbrowser-tabs")
        ?.setAttribute("orient", nextOrient);
      document
        .getElementById("tabbrowser-arrowscrollbox")
        ?.setAttribute("orient", nextOrient);
      for (const wsBox of document.querySelectorAll(".workspace-arrowscrollbox")) {
        wsBox.setAttribute("orient", nextOrient);
      }
      if (prevHorizontal !== horizontalTabs) {
        window.requestAnimationFrame(() => {
          window.dispatchEvent(new window.Event("resize"));
        });
      }
    };
    syncRootAttributes();

    const observedPrefs = [
      "zen.folders.chrome-style-groups",
      "zen.folders.grid-tab-groups",
      "zen.folders.grid-tab-groups-columns",
      "zen.folders.grid-tab-groups-expand-full",
      "zen.tabs.favorites.show-return-button",
      "zen.performance.turbo-mode",
      "zen.tabs.horizontal-mode",
    ];
    const prefObserver = () => syncRootAttributes();
    for (const p of observedPrefs) {
      Services.prefs.addObserver(p, prefObserver);
    }
    window.addEventListener(
      "unload",
      () => {
        for (const p of observedPrefs) {
          Services.prefs.removeObserver(p, prefObserver);
        }
      },
      { once: true }
    );

    const FALSE_DEFAULT_PREFS = new Set([
      "zen.folders.grid-tab-groups",
      "zen.tabs.horizontal-mode",
    ]);

    const BOOL_PREFS = [
      "zen.folders.chrome-style-groups",
      "zen.folders.grid-tab-groups",
      "zen.folders.grid-tab-groups-expand-full",
      "zen.folders.organize-loyal-groups",
      "zen.folders.organize-auto-contract",
      "zen.folders.auto-delete-empty",
      "zen.tabs.favorites.show-return-button",
      "zen.workspaces.gesture-switch",
      "zen.workspaces.ensure-presets",
      "zen.view.use-single-toolbar",
      "zen.tabs.vertical.right-side",
      "zen.tabs.horizontal-mode",
      "zen.performance.turbo-mode",
      "privacy.trackingprotection.enabled",
      "zen.tabs.auto-unload-idle",
    ];

    const INT_PREFS = [
      "zen.folders.grid-tab-groups-columns",
      "zen.tabs.essentials.max",
      "zen.view.window.scheme",
    ];

    const buildPanelDOM = () => {
      let existing = document.getElementById("zen-control-panel");
      if (existing) {
        return existing;
      }
      const HTML_NS = "http://www.w3.org/1999/xhtml";
      const popupHost = document.getElementById("mainPopupSet") || document.documentElement;
      const panel = document.createXULElement("panel");
      panel.id = "zen-control-panel";
      panel.setAttribute("type", "arrow");
      panel.setAttribute("noautohide", "false");
      panel.setAttribute("consumeoutsideclicks", "true");
      panel.setAttribute("side", "top");
      panel.style.cssText =
        "--panel-background: transparent; --panel-border-color: transparent; --panel-padding: 0;";

      const iframe = document.createElementNS(HTML_NS, "iframe");
      iframe.id = "zen-cp-glass-frame";
      iframe.setAttribute(
        "src",
        "chrome://browser/content/velo-glass/control-panel.html"
      );
      iframe.style.cssText =
        "width: 420px; height: 600px; border: 0; border-radius: 16px; background: transparent;";
      panel.appendChild(iframe);
      popupHost.appendChild(panel);

      let searchSnapshot = [];
      let wasmIndexLoaded = false;

      const postToFrame = payload => {
        iframe.contentWindow?.postMessage(
          { source: "velo-cp-host", ...payload },
          "*"
        );
      };

      const rebuildSearchSnapshot = () => {
        const activeWsId = window.gZenWorkspaces?.activeWorkspace;
        const workspaces = window.gZenWorkspaces?.getWorkspaces?.() || [];
        const wsById = new Map(workspaces.map(w => [w.uuid, w]));
        const rawTabs =
          window.gZenWorkspaces?.allStoredTabs || Array.from(gBrowser?.tabs || []);
        const seen = new Set();
        const nextSnapshot = [];
        const wasmRecords = [];

        for (let i = 0; i < rawTabs.length; i++) {
          const tab = rawTabs[i];
          if (
            !tab ||
            seen.has(tab) ||
            !tab.isConnected ||
            tab.closing ||
            tab.hasAttribute("zen-empty-tab")
          ) {
            continue;
          }
          seen.add(tab);
          const title = (tab.label || tab.getAttribute("label") || "").trim();
          const url =
            tab.linkedBrowser?.currentURI?.spec ||
            tab._zenPinnedInitialState?.entry?.url ||
            tab.getAttribute("zen-favorite-url") ||
            tab.getAttribute("zen-pinned-url") ||
            "";
          const domain = extractHostFast(url);
          const grp = tab.group?.hasAttribute?.("split-view-group")
            ? tab.group.group
            : tab.group;
          const grpLabel =
            grp && grp.tagName?.toLowerCase() !== "zen-workspace-collapsible-pins"
              ? (grp.label || grp.name || "").trim()
              : "";
          const wsId = tab.getAttribute("zen-workspace-id") || activeWsId;
          const wsObj = wsById.get(wsId);
          const wsName = wsObj?.name || "";
          const id = nextSnapshot.length;

          nextSnapshot.push({
            id,
            tab,
            title: title || domain || "Tab",
            domain: domain || url,
            url,
            grp,
            grpLabel,
            wsName,
            isActiveWs: wsId === activeWsId,
            searchLower: `${title} ${domain} ${grpLabel} ${url} ${wsName}`.toLowerCase(),
            titleLower: (title || domain || "Tab").toLowerCase(),
          });
          wasmRecords.push({
            id,
            title: title || domain || "Tab",
            domain,
            url,
            group: grpLabel,
            space: wsName,
            activeWs: wsId === activeWsId,
            selected: !!tab.selected,
          });
        }

        searchSnapshot = nextSnapshot;
        wasmIndexLoaded = loadSearchIndexFast(wasmRecords);
        if (!wasmIndexLoaded) {
          ensureWasmReady().then(ready => {
            if (ready && searchSnapshot.length === wasmRecords.length) {
              wasmIndexLoaded = loadSearchIndexFast(wasmRecords);
            }
          });
        }
      };

      const runSearch = rawQuery => {
        const qStr = String(rawQuery || "").trim();
        if (!qStr) {
          postToFrame({ type: "searchResults", results: [] });
          return;
        }
        let matched = null;
        if (wasmIndexLoaded) {
          const ids = querySearchIndexFast(qStr, 18);
          if (Array.isArray(ids)) {
            matched = [];
            for (const id of ids) {
              const entry = searchSnapshot[id];
              if (entry && entry.tab.isConnected && !entry.tab.closing) {
                matched.push(entry);
              }
            }
          }
        }
        if (!matched) {
          const q = qStr.toLowerCase();
          matched = searchSnapshot
            .filter(m => m.tab.isConnected && !m.tab.closing && m.searchLower.includes(q))
            .slice(0, 18);
        }
        postToFrame({
          type: "searchResults",
          results: matched.map(m => ({
            id: m.id,
            title: m.title,
            domain: m.domain,
            group: m.grpLabel,
            space: m.wsName,
            isActiveWs: m.isActiveWs,
            selected: !!m.tab.selected,
          })),
        });
      };

      const activateSearchedTab = async tab => {
        if (!tab || !tab.isConnected || tab.closing) {
          return;
        }
        panel.hidePopup();
        const grp = tab.group?.hasAttribute?.("split-view-group")
          ? tab.group.group
          : tab.group;
        if (grp && grp.collapsed) {
          grp.collapsed = false;
        }
        if (window.gZenWorkspaces?.switchTabIfNeeded) {
          await window.gZenWorkspaces.switchTabIfNeeded(tab);
        } else {
          gBrowser.selectedTab = tab;
        }
      };

      const pushState = () => {
        rebuildSearchSnapshot();
        const prefs = {};
        for (const p of BOOL_PREFS) {
          prefs[p] = Services.prefs.getBoolPref(p, !FALSE_DEFAULT_PREFS.has(p));
        }
        const ints = {};
        for (const p of INT_PREFS) {
          ints[p] = Services.prefs.getIntPref(p, 0);
        }
        const spaces = (window.gZenWorkspaces?.getWorkspaces?.() || []).map(ws => ({
          uuid: ws.uuid,
          name: ws.name || "Space",
        }));
        postToFrame({
          type: "state",
          state: {
            tabCount: searchSnapshot.length,
            isFavorite: !!gBrowser?.selectedTab?.hasAttribute("zen-favorite"),
            activeWorkspace: window.gZenWorkspaces?.activeWorkspace || "",
            spaces,
            prefs,
            ints,
            sidebarExpanded: document.documentElement.hasAttribute("zen-sidebar-expanded"),
            compactMode: !!window.gZenCompactModeManager?.preference,
          },
        });
      };

      panel._pushState = pushState;

      const onFrameMessage = event => {
        if (event.source !== iframe.contentWindow) {
          return;
        }
        const msg = event.data;
        if (!msg || msg.source !== "velo-cp") {
          return;
        }
        if (msg.type === "ready") {
          pushState();
        } else if (msg.type === "search") {
          runSearch(msg.query);
        } else if (msg.type === "activateTab") {
          const entry = searchSnapshot[msg.id];
          if (entry?.tab) {
            activateSearchedTab(entry.tab);
          }
        } else if (msg.type === "closeTab") {
          const entry = searchSnapshot[msg.id];
          if (entry?.tab) {
            try {
              gBrowser.removeTab(entry.tab);
            } catch {}
            setTimeout(() => pushState(), 40);
          }
        } else if (msg.type === "togglePref" && msg.pref) {
          const nextVal = !Services.prefs.getBoolPref(
            msg.pref,
            !FALSE_DEFAULT_PREFS.has(msg.pref)
          );
          Services.prefs.setBoolPref(msg.pref, nextVal);
          syncRootAttributes();
          pushState();
        } else if (msg.type === "setIntPref" && msg.pref) {
          const val = parseInt(msg.value, 10);
          if (!Number.isNaN(val)) {
            Services.prefs.setIntPref(msg.pref, val);
            syncRootAttributes();
            pushState();
          }
        } else if (msg.type === "toggleCommand") {
          if (msg.command === "sidebar-expanded") {
            document.getElementById("cmd_zenToggleSidebar")?.doCommand();
          } else if (msg.command === "compact-mode") {
            document.getElementById("cmd_toggleCompactModeIgnoreHover")?.doCommand();
          }
          setTimeout(pushState, 60);
        } else if (msg.type === "switchSpace") {
          if (msg.id === "__new__") {
            panel.hidePopup();
            window.gZenWorkspaces?.openWorkspaceCreation();
          } else if (msg.id) {
            Promise.resolve(
              window.gZenWorkspaces?.changeWorkspaceWithID(msg.id)
            ).then(() => pushState());
          }
        } else if (msg.type === "action") {
          const act = msg.action;
          if (act === "close") {
            panel.hidePopup();
          } else if (act === "organize") {
            const orgBtn = document.getElementById("zen-organize-tabs-button");
            Promise.resolve(
              window.gZenFolders?.organizeTabsWithAI(orgBtn ? { target: orgBtn } : null)
            ).then(() => pushState());
          } else if (act === "contract") {
            window.gZenFolders?.contractAllGroupsExceptActive(null);
            pushState();
          } else if (act === "dedupe") {
            const closedCount = this.#dedupeTabsNow();
            postToFrame({
              type: "toast",
              message:
                closedCount > 0 ? `Closed ${closedCount} duplicate tabs` : "No duplicate tabs",
            });
            pushState();
          } else if (act === "favorite") {
            window.gZenPinnedTabManager?.toggleFavoriteTab(gBrowser.selectedTab);
            pushState();
          } else if (act === "unload-idle") {
            const count = this.#unloadIdleTabsNow();
            postToFrame({
              type: "toast",
              message: count > 0 ? `Unloaded ${count} idle tabs` : "All tabs already clean",
            });
          } else if (act === "new-tab") {
            panel.hidePopup();
            document.getElementById("cmd_newNavigatorTab")?.doCommand();
          } else if (act === "split-view") {
            panel.hidePopup();
            document.getElementById("cmd_zenNewEmptySplit")?.doCommand();
          } else if (act === "zap-element") {
            panel.hidePopup();
            window.gZenVeloFeatures?.toggleElementZapper?.();
          } else if (act === "keep-awake") {
            const locked = window.gZenVeloFeatures?.toggleCurrentSiteAwake?.();
            postToFrame({
              type: "toast",
              message: locked ? "Site kept awake" : "Site sleep restored",
            });
          } else if (act === "import-arc") {
            Promise.resolve(
              window.gZenVeloFeatures?.importFromArcOrChrome?.()
            ).then(res => {
              const total =
                (res?.importedSpaces || 0) +
                (res?.importedPins || 0) +
                (res?.importedBookmarks || 0);
              postToFrame({
                type: "toast",
                message: total > 0 ? `Imported ${total} items` : "No Arc/Chrome items found",
              });
            });
          } else if (act === "install-patch") {
            panel.hidePopup();
            openPatchInstaller(window);
          } else if (act === "open-hub") {
            panel.hidePopup();
            openVeloGlassHub(window);
          } else if (act === "open-settings") {
            panel.hidePopup();
            if (typeof window.openPreferences === "function") {
              window.openPreferences();
            } else {
              window.switchToTabHavingURI?.("about:preferences", true);
            }
          }
        }
      };

      window.addEventListener("message", onFrameMessage);
      window.addEventListener(
        "unload",
        () => {
          window.removeEventListener("message", onFrameMessage);
        },
        { once: true }
      );

      panel.addEventListener("popupshowing", () => pushState());
      panel.addEventListener("popuphidden", () => {
        panel._lastHiddenAt = Date.now();
        postToFrame({ type: "resetSearch" });
      });

      return panel;
    };

    const refresh = () => {
      document.getElementById("zen-control-panel")?._pushState?.();
    };

    window.gZenControlPanel = {
      syncRootAttributes,
      refresh,
      toggleGridTabGroups(event = null) {
        event?.stopPropagation?.();
        const cur = Services.prefs.getBoolPref(
          "zen.folders.grid-tab-groups",
          false
        );
        Services.prefs.setBoolPref("zen.folders.grid-tab-groups", !cur);
        syncRootAttributes();
        refresh();
      },
      toggle(event = null) {
        const panel = buildPanelDOM();
        if (panel.state === "open" || panel.state === "showing") {
          panel.hidePopup();
          return;
        }
        if (
          event?.type === "command" &&
          Date.now() - (panel._lastHiddenAt || 0) < 250
        ) {
          return;
        }
        refresh();
        const sidebarBtn = document.getElementById("zen-control-panel-button");
        const target = event?.target;
        const anchor =
          target &&
          target.tagName !== "menuitem" &&
          typeof target.getBoundingClientRect === "function" &&
          target.getBoundingClientRect().width > 0
            ? target
            : sidebarBtn ||
              document.getElementById("zen-sidebar-foot-buttons") ||
              window.gNavToolbox;
        const isHorizontal =
          document.documentElement.hasAttribute("zen-horizontal-tabs");
        const isRightSide =
          document.documentElement.hasAttribute("zen-right-side");
        const popupPosition = isHorizontal
          ? "after_end"
          : isRightSide
            ? "before_end"
            : "before_start";
        const nativeEvent = event instanceof window.Event ? event : null;
        panel.openPopup(
          anchor,
          popupPosition,
          0,
          0,
          false,
          false,
          nativeEvent
        );
      },
    };

    window.gZenTabOverview = {
      open: () => openTabOverview(window),
      close: () => closeTabOverview(window),
      toggle: () => toggleTabOverview(window),
    };

    window.addEventListener("keydown", event => {
      if (
        event.altKey &&
        event.shiftKey &&
        (event.code === "KeyP" || event.code === "KeyF")
      ) {
        event.preventDefault();
        window.gZenControlPanel?.toggle(event);
      } else if (
        (event.altKey && event.shiftKey && event.code === "KeyT") ||
        ((event.metaKey || event.ctrlKey) &&
          event.shiftKey &&
          !event.altKey &&
          event.code === "KeyE")
      ) {
        event.preventDefault();
        toggleTabOverview(window);
      }
    });
  }

  #collectIdleCandidateTabs() {
    const now = Date.now();
    const keepWarmCount = 3;
    const maxIdleMs = Services.prefs.getIntPref(
      "browser.tabs.min_inactive_duration_before_unload",
      300000
    );
    const allTabs = Array.from(gBrowser?.tabs || []);
    const activeWs = window.gZenWorkspaces?.activeWorkspace || "";
    const selectedGrp = gBrowser?.selectedTab?.group;
    const rustPayload = {
      nowMs: now,
      minInactiveMs: maxIdleMs,
      keepWarmCount,
      tabs: allTabs.map((tab, id) => ({
        id,
        lastAccessed: tab?.lastAccessed || 0,
        selected: !!tab?.selected,
        closing: !tab || !!tab.closing,
        pinned: !!tab?.pinned,
        favorite: !!tab?.hasAttribute?.("zen-favorite"),
        essential: !!tab?.hasAttribute?.("zen-essential"),
        pending: !!tab?.hasAttribute?.("pending"),
        empty: !!tab?.hasAttribute?.("zen-empty-tab"),
        soundPlaying: !!tab?.soundPlaying,
        pip: !!tab?.hasAttribute?.("pictureinpicture"),
        busy: !!tab?.hasAttribute?.("busy"),
        activeWs:
          !activeWs ||
          (tab?.getAttribute?.("zen-workspace-id") || activeWs) === activeWs,
        inActiveGroup: !!(selectedGrp && tab?.group === selectedGrp),
      })),
    };
    const rustIds = selectIdleTabsToUnloadFast(rustPayload);
    if (Array.isArray(rustIds)) {
      return rustIds.map(id => allTabs[id]).filter(Boolean);
    }

    const candidates = allTabs.filter(tab => {
      if (
        !tab ||
        tab.selected ||
        tab.closing ||
        tab.pinned ||
        tab.hasAttribute("zen-favorite") ||
        tab.hasAttribute("zen-essential") ||
        tab.hasAttribute("pending") ||
        tab.hasAttribute("zen-empty-tab") ||
        tab.soundPlaying ||
        tab.hasAttribute("pictureinpicture")
      ) {
        return false;
      }
      const lastAccessed = tab.lastAccessed || 0;
      return lastAccessed > 0 && now - lastAccessed > maxIdleMs;
    });
    candidates.sort((a, b) => (b.lastAccessed || 0) - (a.lastAccessed || 0));
    return candidates.slice(keepWarmCount);
  }

  #dedupeTabsNow() {
    const rawTabs = Array.from(gBrowser?.tabs || []);
    if (rawTabs.length < 2) {
      return 0;
    }
    const activeWs = window.gZenWorkspaces?.activeWorkspace || "";
    const descriptors = rawTabs.map((tab, id) => ({
      id,
      url:
        tab?.linkedBrowser?.currentURI?.spec ||
        tab?._zenPinnedInitialState?.entry?.url ||
        tab?.getAttribute?.("zen-favorite-url") ||
        tab?.getAttribute?.("zen-pinned-url") ||
        "",
      workspace: tab?.getAttribute?.("zen-workspace-id") || activeWs,
      selected: !!tab?.selected,
      pinned: !!tab?.pinned || !!tab?.hasAttribute?.("zen-essential"),
      favorite: !!tab?.hasAttribute?.("zen-favorite"),
    }));
    const dupIds = findDuplicateTabsFast(descriptors);
    let closed = 0;
    for (const id of dupIds) {
      const tab = rawTabs[id];
      if (tab && tab.isConnected && !tab.closing && !tab.pinned) {
        try {
          gBrowser.removeTab(tab);
          closed++;
        } catch {}
      }
    }
    return closed;
  }

  #unloadIdleTabsNow() {
    const toUnload = this.#collectIdleCandidateTabs().filter(tab => {
      const spec = tab?.linkedBrowser?.currentURI?.spec || "";
      return !window.gZenVeloFeatures?.isHostAwakeLocked?.(spec);
    });
    if (toUnload.length > 0) {
      gBrowser.explicitUnloadTabs(toUnload);
    }
    return toUnload.length;
  }

  #initAutoMemoryGuard() {
    if (this._memoryGuardTimer) {
      return;
    }
    // Every 90 seconds, unload idle tabs and actively trim GPU/content memory.
    this._memoryGuardTimer = setInterval(() => {
      try {
        if (!Services.prefs.getBoolPref("zen.tabs.auto-unload-idle", true)) {
          return;
        }
        const unloaded = this.#unloadIdleTabsNow();
        if (unloaded > 0 || document.hidden) {
          Services.obs.notifyObservers(null, "child-mmu-request");
          try {
            Cc["@mozilla.org/memory-reporter-manager;1"]
              ?.getService(Ci.nsIMemoryReporterManager)
              ?.minimizeMemoryUsage(() => {});
          } catch {}
        }
      } catch (e) {
        // Ignore transient tab state errors
      }
    }, 90000);
    window.addEventListener(
      "unload",
      () => {
        if (this._memoryGuardTimer) {
          clearInterval(this._memoryGuardTimer);
          this._memoryGuardTimer = null;
        }
      },
      { once: true }
    );
  }

  openWatermark() {
    if (!this.#shouldUseWatermark) {
      document.documentElement.removeAttribute("zen-before-loaded");
      return;
    }
    for (let elem of document.querySelectorAll(
      `#browser > *:not(${this.#watermarkIgnoreElements.map(id => "#" + id).join(", ")}), #urlbar`
    )) {
      elem.style.opacity = 0;
    }
  }

  closeWatermark() {
    document.documentElement.removeAttribute("zen-before-loaded");
    if (this.#shouldUseWatermark) {
      let elementsToIgnore = this.#watermarkIgnoreElements
        .map(id => "#" + id)
        .join(", ");
      gZenUIManager.motion
        .animate(
          "#browser > *:not(" +
            elementsToIgnore +
            "), #urlbar, #tabbrowser-tabbox > *",
          {
            opacity: [0, 1],
          },
          {
            duration: 0.1,
          }
        )
        .then(() => {
          for (let elem of document.querySelectorAll(
            "#browser > *, #urlbar, #tabbrowser-tabbox > *"
          )) {
            elem.style.removeProperty("opacity");
          }
        });
    }
    window.requestAnimationFrame(() => {
      window.dispatchEvent(new window.Event("resize")); // To recalculate the layout
    });
  }

  #checkForWelcomePage() {
    const kWelcomeScreenSeenPref = "zen.welcome-screen.seen";
    if (Services.env.get("MOZ_HEADLESS")) {
      Services.prefs.setBoolPref(kWelcomeScreenSeenPref, true);
      return;
    }
    // The welcome wizard resizes and locks the window, which breaks the fullscreen
    // kiosk window. Firefox's ASRouter stays off in kiosk mode too (gh-15976).
    if (BrowserHandler.kiosk) {
      return;
    }
    if (!Services.prefs.getBoolPref(kWelcomeScreenSeenPref, false)) {
      Services.prefs.setBoolPref(kWelcomeScreenSeenPref, true);
      Services.prefs.setStringPref(
        "zen.updates.last-build-id",
        Services.appinfo.appBuildID
      );
      Services.prefs.setStringPref(
        "zen.updates.last-version",
        Services.appinfo.version
      );
      Services.scriptloader.loadSubScript(
        "chrome://browser/content/zen-components/ZenWelcome.mjs",
        window
      );
    } else {
      this.#createUpdateAnimation();
    }
  }

  async #createUpdateAnimation() {
    checkForZenUpdates();
    return await createWindowUpdateAnimation();
  }

  /**
   * Entry point for privileged modules (e.g. the sync applier) to play the
   * update sweep animation in this window.
   */
  playWindowSweepAnimation() {
    return playWindowSweepAnimation();
  }
}

window.gZenStartup = new ZenStartup();

window.addEventListener(
  "MozBeforeInitialXULLayout",
  () => {
    gZenStartup.init();
  },
  { once: true }
);
