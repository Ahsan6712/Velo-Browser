// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import checkForZenUpdates, {
  createWindowUpdateAnimation,
  playWindowSweepAnimation,
} from "chrome://browser/content/ZenUpdates.mjs";
import { openPatchInstaller } from "chrome://browser/content/zen-components/ZenPatchUpdater.mjs";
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
      };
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

    const buildPanelDOM = () => {
      let existing = document.getElementById("zen-control-panel");
      if (existing) {
        return existing;
      }
      const HTML_NS = "http://www.w3.org/1999/xhtml";
      const h = (tag, attrs = {}, children = []) => {
        const node = document.createElementNS(HTML_NS, tag);
        for (const [k, v] of Object.entries(attrs)) {
          if (k === "class") {
            node.className = v;
          } else if (k === "text") {
            node.textContent = v;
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

      const makeSwitchRow = (labelText, { pref = null, commandToggle = null, miniAction = null } = {}) => {
        const swAttrs = {
          type: "button",
          role: "switch",
          class: "zen-cp-switch",
          "aria-checked": "false",
          "aria-label": labelText,
        };
        if (pref) {
          swAttrs["data-pref"] = pref;
        }
        if (commandToggle) {
          swAttrs["data-command-toggle"] = commandToggle;
        }
        const sw = h("button", swAttrs, [h("span", { class: "zen-cp-switch-thumb" })]);
        const rightContent = miniAction
          ? h("div", { class: "zen-cp-inline-right" }, [
              h("button", {
                type: "button",
                class: "zen-cp-mini-btn",
                "data-action": miniAction.action,
                text: miniAction.label,
              }),
              sw,
            ])
          : sw;
        return h("div", { class: "zen-cp-row" }, [
          h("span", { class: "zen-cp-label", text: labelText }),
          rightContent,
        ]);
      };

      const makeSegmentedRow = (labelText, prefInt, options) => {
        const seg = h(
          "div",
          { class: "zen-cp-segmented", "data-pref-int": prefInt },
          options.map(opt =>
            h("button", {
              type: "button",
              class: "zen-cp-seg-btn",
              "data-val": String(opt.val),
              text: opt.label,
            })
          )
        );
        return h("div", { class: "zen-cp-row zen-cp-row-stacked" }, [
          h("span", { class: "zen-cp-label", text: labelText }),
          seg,
        ]);
      };

      const CHROME_GROUP_COLORS = {
        blue: "#1a73e8",
        red: "#d93025",
        yellow: "#f9ab00",
        green: "#188038",
        pink: "#d01884",
        purple: "#9334e6",
        cyan: "#007b83",
        orange: "#e8710a",
        gray: "#5f6368",
      };

      const popupHost =
        document.getElementById("mainPopupSet") ||
        document.getElementById("zen-folder-tabs-popup")?.parentElement ||
        document.documentElement;
      const panel = document.createXULElement("panel");
      panel.id = "zen-control-panel";
      panel.setAttribute("nonnative", "");
      panel.setAttribute("type", "arrow");
      panel.setAttribute("orient", "vertical");
      panel.setAttribute("level", "top");
      panel._lastHiddenAt = 0;

      const searchInput = h("input", {
        id: "zen-cp-tab-search",
        type: "search",
        class: "zen-cp-search-input",
        placeholder: "Search tabs & groups...",
        autocomplete: "off",
      });
      const searchCount = h("span", {
        id: "zen-cp-search-count",
        class: "zen-cp-search-count",
      });
      const searchClear = h("button", {
        id: "zen-cp-search-clear",
        type: "button",
        class: "zen-cp-search-clear",
        "aria-label": "Clear search",
        text: "×",
      });
      const searchResults = h("div", {
        id: "zen-cp-search-results",
        class: "zen-cp-search-results",
      });

      const container = h("div", { class: "zen-cp-container" }, [
        h("div", { class: "zen-cp-header" }, [
          h("div", { class: "zen-cp-title-row" }, [
            h("span", { class: "zen-cp-title", text: "Velo" }),
            h("span", { class: "zen-cp-shortcut", text: "⌥⇧P · ⌥⇧F" }),
          ]),
          h("div", { class: "zen-cp-search-wrap" }, [
            h("span", { class: "zen-cp-search-icon", text: "⌕" }),
            searchInput,
            searchCount,
            searchClear,
          ]),
          searchResults,
          h("div", { class: "zen-cp-quick-actions" }, [
            h("button", {
              type: "button",
              class: "zen-cp-action-btn",
              "data-action": "organize",
              text: "Organize Tabs",
            }),
            h("button", {
              type: "button",
              class: "zen-cp-action-btn",
              "data-action": "contract",
              text: "Contract All",
            }),
            h("button", {
              type: "button",
              class: "zen-cp-action-btn",
              "data-action": "dedupe",
              text: "Dedupe",
            }),
            h("button", {
              type: "button",
              class: "zen-cp-action-btn",
              "data-action": "favorite",
              text: "☆ Favorite",
            }),
          ]),
        ]),

        h("div", { class: "zen-cp-section" }, [
          h("div", { class: "zen-cp-section-title", text: "Tab Groups & Grid Settings" }),
          makeSwitchRow("Chrome-style tab groups", {
            pref: "zen.folders.chrome-style-groups",
          }),
          makeSwitchRow("Grid tab groups in tab bar", {
            pref: "zen.folders.grid-tab-groups",
          }),
          makeSegmentedRow("Tab bar grid columns", "zen.folders.grid-tab-groups-columns", [
            { val: 2, label: "2 Columns" },
            { val: 3, label: "3 Columns" },
          ]),
          makeSwitchRow("Expand active group full-width", {
            pref: "zen.folders.grid-tab-groups-expand-full",
          }),
          makeSwitchRow("Loyal to open & closed groups", {
            pref: "zen.folders.organize-loyal-groups",
          }),
          makeSwitchRow("Auto-contract inactive groups", {
            pref: "zen.folders.organize-auto-contract",
          }),
          makeSwitchRow("Auto-delete empty groups", {
            pref: "zen.folders.auto-delete-empty",
          }),
        ]),

        h("div", { class: "zen-cp-section" }, [
          h("div", { class: "zen-cp-section-title", text: "Favorites & Pinned Tabs" }),
          makeSwitchRow("Return button on URL change", {
            pref: "zen.tabs.favorites.show-return-button",
          }),
          makeSegmentedRow("Max pinned / essential tabs", "zen.tabs.essentials.max", [
            { val: 12, label: "12" },
            { val: 24, label: "24" },
            { val: 999, label: "∞ (999)" },
          ]),
        ]),

        h("div", { class: "zen-cp-section" }, [
          h("div", { class: "zen-cp-section-title", text: "Spaces & Switching" }),
          h("div", { class: "zen-cp-spaces-row", id: "zen-cp-spaces-list" }),
          makeSwitchRow("Header & bar gesture switching", {
            pref: "zen.workspaces.gesture-switch",
          }),
          makeSwitchRow("Keep preset spaces", {
            pref: "zen.workspaces.ensure-presets",
          }),
        ]),

        h("div", { class: "zen-cp-section" }, [
          h("div", { class: "zen-cp-section-title", text: "Quick Settings" }),
          makeSegmentedRow("Theme appearance", "zen.view.window.scheme", [
            { val: 2, label: "Auto" },
            { val: 1, label: "Light" },
            { val: 0, label: "Dark" },
          ]),
          makeSwitchRow("Expanded sidebar", {
            commandToggle: "sidebar-expanded",
          }),
          makeSwitchRow("Compact mode (auto-hide)", {
            commandToggle: "compact-mode",
          }),
          makeSwitchRow("Single toolbar mode", {
            pref: "zen.view.use-single-toolbar",
          }),
          makeSwitchRow("Sidebar on right side", {
            pref: "zen.tabs.vertical.right-side",
          }),
          makeSwitchRow("Horizontal tabs (top bar)", {
            pref: "zen.tabs.horizontal-mode",
          }),
          makeSwitchRow("Turbo performance mode", {
            pref: "zen.performance.turbo-mode",
          }),
          makeSwitchRow("Block trackers (faster loads)", {
            pref: "privacy.trackingprotection.enabled",
          }),
          makeSwitchRow("Auto-unload idle tabs", {
            pref: "zen.tabs.auto-unload-idle",
            miniAction: { action: "unload-idle", label: "Now" },
          }),
        ]),

        h("div", { class: "zen-cp-footer-actions" }, [
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "new-tab",
            text: "+ New Tab",
          }),
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "split-view",
            text: "Split Tab",
          }),
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "zap-element",
            text: "Zap (⇧⌘H)",
          }),
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "keep-awake",
            text: "Keep Awake",
          }),
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "import-arc",
            text: "Arc Import",
          }),
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "install-patch",
            text: "Update Wizard",
          }),
          h("button", {
            type: "button",
            class: "zen-cp-action-btn",
            "data-action": "open-settings",
            text: "All Settings",
          }),
        ]),
      ]);

      panel.appendChild(container);
      popupHost.appendChild(panel);

      const FALSE_DEFAULT_PREFS = new Set([
        "zen.folders.grid-tab-groups",
        "zen.tabs.horizontal-mode",
      ]);

      const handleSwitchToggle = sw => {
        const prefName = sw.getAttribute("data-pref");
        if (prefName) {
          const fallbackDef = !FALSE_DEFAULT_PREFS.has(prefName);
          const nextVal = !Services.prefs.getBoolPref(prefName, fallbackDef);
          Services.prefs.setBoolPref(prefName, nextVal);
          if (prefName === "zen.tabs.favorites.show-return-button") {
            syncRootAttributes();
            for (const tab of gBrowser?.tabs || []) {
              if (tab.pinned || tab.hasAttribute("zen-favorite")) {
                if (nextVal) {
                  const baseUrl =
                    tab.getAttribute("zen-favorite-url") ||
                    tab._zenPinnedInitialState?.entry?.url;
                  const currentUrl = tab.linkedBrowser?.currentURI?.spec;
                  if (
                    baseUrl &&
                    currentUrl &&
                    !urlsEquivalentFast(currentUrl, baseUrl)
                  ) {
                    window.gZenPinnedTabManager?.pinHasChangedUrl(tab);
                  }
                } else {
                  window.gZenPinnedTabManager?.resetPinChangedUrl(tab);
                }
              }
            }
          } else if (
            prefName === "zen.folders.chrome-style-groups" ||
            prefName === "zen.folders.grid-tab-groups" ||
            prefName === "zen.folders.grid-tab-groups-expand-full" ||
            prefName === "zen.performance.turbo-mode" ||
            prefName === "zen.tabs.horizontal-mode"
          ) {
            syncRootAttributes();
          }
          refresh();
          return;
        }

        const cmdToggle = sw.getAttribute("data-command-toggle");
        if (cmdToggle === "sidebar-expanded") {
          document.getElementById("cmd_zenToggleSidebar")?.doCommand();
          setTimeout(refresh, 50);
        } else if (cmdToggle === "compact-mode") {
          document
            .getElementById("cmd_toggleCompactModeIgnoreHover")
            ?.doCommand();
          setTimeout(refresh, 50);
        }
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

      let searchSnapshot = [];
      let wasmIndexLoaded = false;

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
            wsObj,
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
        searchCount.textContent = `${searchSnapshot.length} tabs`;
        wasmIndexLoaded = loadSearchIndexFast(wasmRecords);
        if (!wasmIndexLoaded) {
          ensureWasmReady().then(ready => {
            if (ready && searchSnapshot.length === wasmRecords.length) {
              wasmIndexLoaded = loadSearchIndexFast(wasmRecords);
            }
          });
        }
      };

      const renderSearchResults = () => {
        const rawQuery = (searchInput.value || "").trim();
        searchClear.classList.toggle("visible", rawQuery.length > 0);

        if (!rawQuery.length) {
          searchResults.classList.remove("visible");
          searchResults.replaceChildren();
          searchResults._matchedTabs = [];
          searchResults._selectedIndex = 0;
          return;
        }

        let matchedEntries = null;
        if (wasmIndexLoaded) {
          const ids = querySearchIndexFast(rawQuery, 18);
          if (Array.isArray(ids)) {
            matchedEntries = [];
            for (let i = 0; i < ids.length; i++) {
              const entry = searchSnapshot[ids[i]];
              if (entry && entry.tab.isConnected && !entry.tab.closing) {
                matchedEntries.push(entry);
              }
            }
          }
        }

        if (!matchedEntries) {
          // Fast zero-URL-alloc JS fallback if WASM is still initializing
          const q = rawQuery.toLowerCase();
          const scored = [];
          for (let i = 0; i < searchSnapshot.length; i++) {
            const m = searchSnapshot[i];
            if (!m.tab.isConnected || m.tab.closing) {
              continue;
            }
            if (m.searchLower.includes(q)) {
              const score =
                (m.titleLower.startsWith(q) ? 4 : 0) +
                (m.isActiveWs ? 2 : 0) +
                (m.tab.selected ? 1 : 0);
              scored.push({ m, score });
            }
          }
          scored.sort((a, b) => b.score - a.score);
          matchedEntries = scored.slice(0, 18).map(s => s.m);
        }

        searchResults.classList.add("visible");
        searchResults._matchedTabs = matchedEntries.map(m => m.tab);
        searchResults._selectedIndex = 0;

        const frag = document.createDocumentFragment();
        if (!matchedEntries.length) {
          frag.appendChild(
            h("div", {
              class: "zen-cp-search-empty",
              text: `No tabs matching "${rawQuery}"`,
            })
          );
        } else {
          for (let idx = 0; idx < matchedEntries.length; idx++) {
            const m = matchedEntries[idx];
            const iconSrc = m.tab.getAttribute("image") || m.tab.iconImage?.src || "";
            const iconEl = iconSrc
              ? h("img", {
                  class: "zen-cp-search-favicon",
                  src: iconSrc,
                  alt: "",
                })
              : h("span", {
                  class: "zen-cp-search-favicon-fallback",
                  text: (m.title[0] || "•").toUpperCase(),
                });

            const metaChildren = [];
            if (m.grpLabel) {
              const colorKey = m.grp?.color || m.grp?.getAttribute?.("color") || "blue";
              const chipBg = CHROME_GROUP_COLORS[colorKey] || "#1a73e8";
              const chip = h("span", {
                class: "zen-cp-search-chip",
                text: m.grpLabel,
              });
              chip.style.backgroundColor = chipBg;
              metaChildren.push(chip);
            }
            if (!m.isActiveWs && m.wsObj) {
              const wsIcon =
                m.wsObj.icon && !m.wsObj.icon.endsWith(".svg")
                  ? `${m.wsObj.icon} `
                  : "";
              metaChildren.push(
                h("span", { text: `${wsIcon}${m.wsObj.name}` })
              );
            }
            if (m.domain) {
              metaChildren.push(h("span", { text: m.domain }));
            }

            const closeBtn = h("button", {
              type: "button",
              class: "zen-cp-search-close",
              title: "Close tab",
              text: "×",
            });
            closeBtn._targetTab = m.tab;

            const rowBtn = h(
              "button",
              {
                type: "button",
                class: `zen-cp-search-item${idx === 0 ? " selected" : ""}`,
              },
              [
                iconEl,
                h("div", { class: "zen-cp-search-text" }, [
                  h("span", { class: "zen-cp-search-title", text: m.title }),
                  h("div", { class: "zen-cp-search-meta" }, metaChildren),
                ]),
                closeBtn,
              ]
            );
            rowBtn._targetTab = m.tab;
            frag.appendChild(rowBtn);
          }
        }
        searchResults.replaceChildren(frag);
      };

      panel._rebuildSearch = () => {
        rebuildSearchSnapshot();
        renderSearchResults();
      };

      searchInput.addEventListener("input", () => renderSearchResults());
      searchInput.addEventListener("keydown", event => {
        const items = Array.from(
          searchResults.querySelectorAll(".zen-cp-search-item")
        );
        if (event.key === "Escape") {
          if (searchInput.value) {
            event.preventDefault();
            event.stopPropagation();
            searchInput.value = "";
            renderSearchResults();
          } else {
            panel.hidePopup();
          }
          return;
        }
        if (!items.length) {
          return;
        }
        let idx = searchResults._selectedIndex || 0;
        if (event.key === "ArrowDown") {
          event.preventDefault();
          idx = (idx + 1) % items.length;
          searchResults._selectedIndex = idx;
          items.forEach((el, i) => el.classList.toggle("selected", i === idx));
          items[idx]?.scrollIntoView({ block: "nearest" });
        } else if (event.key === "ArrowUp") {
          event.preventDefault();
          idx = (idx - 1 + items.length) % items.length;
          searchResults._selectedIndex = idx;
          items.forEach((el, i) => el.classList.toggle("selected", i === idx));
          items[idx]?.scrollIntoView({ block: "nearest" });
        } else if (event.key === "Enter") {
          event.preventDefault();
          const chosen = items[idx]?._targetTab || items[0]?._targetTab;
          if (chosen) {
            activateSearchedTab(chosen);
          }
        }
      });

      searchClear.addEventListener("click", event => {
        event.stopPropagation();
        searchInput.value = "";
        renderSearchResults();
        searchInput.focus();
      });

      panel.addEventListener("click", event => {
        const closeSearchTab = event.target.closest(".zen-cp-search-close");
        if (closeSearchTab?._targetTab) {
          event.stopPropagation();
          try {
            gBrowser.removeTab(closeSearchTab._targetTab);
          } catch {}
          setTimeout(() => {
            rebuildSearchSnapshot();
            renderSearchResults();
          }, 30);
          return;
        }

        const searchItem = event.target.closest(".zen-cp-search-item");
        if (searchItem?._targetTab) {
          activateSearchedTab(searchItem._targetTab);
          return;
        }

        const actionBtn = event.target.closest("[data-action]");
        if (actionBtn) {
          const action = actionBtn.getAttribute("data-action");
          if (action === "organize") {
            const orgBtn = document.getElementById("zen-organize-tabs-button");
            Promise.resolve(
              window.gZenFolders?.organizeTabsWithAI(
                orgBtn ? { target: orgBtn } : null
              )
            ).then(() => refresh());
          } else if (action === "contract") {
            window.gZenFolders?.contractAllGroupsExceptActive(null);
            refresh();
          } else if (action === "dedupe") {
            const closedCount = this.#dedupeTabsNow();
            actionBtn.textContent =
              closedCount > 0 ? `Closed ${closedCount}` : "No Dupes";
            refresh();
            setTimeout(() => {
              if (actionBtn.isConnected) {
                actionBtn.textContent = "Dedupe";
              }
            }, 1500);
          } else if (action === "favorite") {
            window.gZenPinnedTabManager?.toggleFavoriteTab(gBrowser.selectedTab);
            refresh();
          } else if (action === "unload-idle") {
            const count = this.#unloadIdleTabsNow();
            actionBtn.textContent = count > 0 ? `Unloaded ${count}` : "Clean";
            setTimeout(() => {
              if (actionBtn.isConnected) {
                actionBtn.textContent = "Now";
              }
            }, 1500);
          } else if (action === "new-tab") {
            panel.hidePopup();
            document.getElementById("cmd_newNavigatorTab")?.doCommand();
          } else if (action === "split-view") {
            panel.hidePopup();
            document.getElementById("cmd_zenNewEmptySplit")?.doCommand();
          } else if (action === "zap-element") {
            panel.hidePopup();
            window.gZenVeloFeatures?.toggleElementZapper?.();
          } else if (action === "keep-awake") {
            const locked = window.gZenVeloFeatures?.toggleCurrentSiteAwake?.();
            actionBtn.textContent = locked ? "★ Awake On" : "Awake Off";
            setTimeout(() => {
              if (actionBtn.isConnected) {
                actionBtn.textContent = "Keep Awake";
              }
            }, 1500);
          } else if (action === "import-arc") {
            actionBtn.textContent = "Importing…";
            Promise.resolve(
              window.gZenVeloFeatures?.importFromArcOrChrome?.()
            ).then(res => {
              if (actionBtn.isConnected) {
                const total =
                  (res?.importedSpaces || 0) +
                  (res?.importedPins || 0) +
                  (res?.importedBookmarks || 0);
                actionBtn.textContent =
                  total > 0 ? `Imported ${total}` : "Nothing Found";
                setTimeout(() => {
                  if (actionBtn.isConnected) {
                    actionBtn.textContent = "Arc Import";
                  }
                }, 1800);
              }
            });
          } else if (action === "install-patch") {
            panel.hidePopup();
            openPatchInstaller(window);
          } else if (action === "open-settings") {
            panel.hidePopup();
            if (typeof window.openPreferences === "function") {
              window.openPreferences();
            } else {
              window.switchToTabHavingURI?.("about:preferences", true);
            }
          }
          return;
        }

        const spaceBtn = event.target.closest("[data-space-id]");
        if (spaceBtn) {
          const spaceId = spaceBtn.getAttribute("data-space-id");
          if (spaceId === "__new__") {
            panel.hidePopup();
            window.gZenWorkspaces?.openWorkspaceCreation();
          } else {
            Promise.resolve(
              window.gZenWorkspaces?.changeWorkspaceWithID(spaceId)
            ).then(() => refresh());
          }
          return;
        }

        const segBtn = event.target.closest(".zen-cp-seg-btn");
        if (segBtn) {
          const group = segBtn.closest("[data-pref-int]");
          const prefName = group?.getAttribute("data-pref-int");
          const val = parseInt(segBtn.getAttribute("data-val"), 10);
          if (prefName && !Number.isNaN(val)) {
            Services.prefs.setIntPref(prefName, val);
            refresh();
          }
          return;
        }

        const sw =
          event.target.closest(".zen-cp-switch") ||
          event.target.closest(".zen-cp-row")?.querySelector(".zen-cp-switch");
        if (sw) {
          handleSwitchToggle(sw);
        }
      });

      panel.addEventListener("popupshowing", () => refresh());
      panel.addEventListener("popupshown", () => {
        searchInput.focus();
      });
      panel.addEventListener("popuphidden", () => {
        panel._lastHiddenAt = Date.now();
        if (searchInput.value) {
          searchInput.value = "";
          renderSearchResults();
        }
      });
      return panel;
    };

    const refresh = () => {
      const panel = document.getElementById("zen-control-panel");
      if (!panel) {
        return;
      }

      const selectedTab = gBrowser?.selectedTab;
      const favBtn = panel.querySelector('[data-action="favorite"]');
      if (favBtn) {
        const isFav = !!selectedTab?.hasAttribute("zen-favorite");
        favBtn.textContent = isFav ? "★ Favorited" : "☆ Favorite";
        favBtn.classList.toggle("active", isFav);
      }

      for (const sw of panel.querySelectorAll(".zen-cp-switch[data-pref]")) {
        const pref = sw.getAttribute("data-pref");
        const fallbackDef =
          pref === "zen.folders.grid-tab-groups" ||
          pref === "zen.tabs.horizontal-mode"
            ? false
            : true;
        const val = Services.prefs.getBoolPref(pref, fallbackDef);
        sw.setAttribute("aria-checked", val ? "true" : "false");
        sw.classList.toggle("checked", val);
      }

      const sidebarSwitch = panel.querySelector(
        '[data-command-toggle="sidebar-expanded"]'
      );
      if (sidebarSwitch) {
        const expanded = document.documentElement.hasAttribute(
          "zen-sidebar-expanded"
        );
        sidebarSwitch.setAttribute("aria-checked", expanded ? "true" : "false");
        sidebarSwitch.classList.toggle("checked", expanded);
      }
      const compactSwitch = panel.querySelector(
        '[data-command-toggle="compact-mode"]'
      );
      if (compactSwitch) {
        const compact = !!window.gZenCompactModeManager?.preference;
        compactSwitch.setAttribute("aria-checked", compact ? "true" : "false");
        compactSwitch.classList.toggle("checked", compact);
      }

      for (const segGroup of panel.querySelectorAll("[data-pref-int]")) {
        const pref = segGroup.getAttribute("data-pref-int");
        const cur = String(Services.prefs.getIntPref(pref, 0));
        for (const btn of segGroup.querySelectorAll(".zen-cp-seg-btn")) {
          btn.classList.toggle("active", btn.getAttribute("data-val") === cur);
        }
      }

      const spacesList = panel.querySelector("#zen-cp-spaces-list");
      if (spacesList && window.gZenWorkspaces) {
        const frag = document.createDocumentFragment();
        const activeId = window.gZenWorkspaces.activeWorkspace;
        for (const ws of window.gZenWorkspaces.getWorkspaces() || []) {
          const btn = document.createElementNS(
            "http://www.w3.org/1999/xhtml",
            "button"
          );
          btn.type = "button";
          btn.className = "zen-cp-space-pill";
          if (ws.uuid === activeId) {
            btn.classList.add("active");
          }
          btn.setAttribute("data-space-id", ws.uuid);
          const icon =
            ws.icon && !ws.icon.endsWith(".svg") ? `${ws.icon} ` : "";
          btn.textContent = `${icon}${ws.name || "Space"}`;
          frag.appendChild(btn);
        }
        const addBtn = document.createElementNS(
          "http://www.w3.org/1999/xhtml",
          "button"
        );
        addBtn.type = "button";
        addBtn.className = "zen-cp-space-pill zen-cp-space-add";
        addBtn.setAttribute("data-space-id", "__new__");
        addBtn.textContent = "+ New";
        frag.appendChild(addBtn);
        spacesList.replaceChildren(frag);
      }

      panel._rebuildSearch?.();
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

    window.addEventListener("keydown", event => {
      if (
        event.altKey &&
        event.shiftKey &&
        (event.code === "KeyP" || event.code === "KeyF")
      ) {
        event.preventDefault();
        window.gZenControlPanel?.toggle(event);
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
