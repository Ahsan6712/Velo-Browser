// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// prettier-ignore
// eslint-disable-next-line no-lone-blocks
{
  ChromeUtils.defineESModuleGetters(this, {
    gZenSpaceRoutingManager:
      "resource:///modules/zen/spacerouting/ZenSpaceRoutingManager.sys.mjs",
  });

  Services.scriptloader.loadSubScript("chrome://browser/content/zen-components/ZenSpaceBookmarksStorage.js", this);

  const hydrogenMode = Services.prefs.getBoolPref("zen.hydrogen.enabled", false);
  const horizontalTabs = Services.prefs.getBoolPref("zen.tabs.horizontal-mode", false);
  const hydrogenCenteredUrlbar = Services.prefs.getBoolPref("zen.hydrogen.centered-urlbar", true);
  const hydrogenKeepWorkspace = Services.prefs.getBoolPref("zen.hydrogen.keep-workspace-features", true);
  if (document?.documentElement) {
    if (hydrogenMode) {
      document.documentElement.setAttribute("zen-hydrogen-mode", "true");
      if (hydrogenCenteredUrlbar) {
        document.documentElement.setAttribute("zen-hydrogen-centered-urlbar", "true");
      }
      if (hydrogenKeepWorkspace) {
        document.documentElement.setAttribute("zen-hydrogen-keep-workspace-features", "true");
      }
    }
    if (horizontalTabs) {
      document.documentElement.setAttribute("zen-horizontal-tabs", "true");
    }
  }

  const HYDROGEN_SKIPPED = new Set([
    "chrome://browser/content/zen-components/ZenMods.mjs",
    "chrome://browser/content/zen-components/ZenGlanceManager.mjs",
    "resource:///modules/zen/ZenTabRenamer.mjs",
    "chrome://browser/content/zen-components/ZenViewSplitter.mjs",
    "chrome://browser/content/zen-components/ZenEmojiPicker.mjs",
    "chrome://browser/content/zen-components/ZenDownloadAnimation.mjs",
    "resource:///modules/zen/share/ZenShareManager.mjs",
  ]);

  let scripts = [
    "chrome://browser/content/ZenStartup.mjs",
    "resource:///modules/zen/ZenSpaceManager.mjs",
    "chrome://browser/content/zen-components/ZenCompactMode.mjs",
    "chrome://browser/content/ZenUIManager.mjs",
    "resource:///modules/zen/ZenVerticalTabsManager.mjs",
    "chrome://browser/content/zen-components/ZenMods.mjs",
    "chrome://browser/content/zen-components/ZenKeyboardShortcuts.mjs",
    "chrome://browser/content/zen-components/ZenSessionStore.mjs",
    "chrome://browser/content/zen-components/ZenGlanceManager.mjs",
    "chrome://browser/content/zen-components/ZenPinnedTabManager.mjs",
    "resource:///modules/zen/ZenTabRenamer.mjs",
    "chrome://browser/content/zen-components/ZenViewSplitter.mjs",
    "chrome://browser/content/zen-components/ZenFolder.mjs",
    "resource:///modules/zen/ZenSpace.mjs",
    "chrome://browser/content/zen-components/ZenFolders.mjs",
    "chrome://browser/content/zen-components/ZenEmojiPicker.mjs",
    "chrome://browser/content/zen-components/ZenDownloadAnimation.mjs",
    "resource:///modules/zen/share/ZenShareManager.mjs",
    "chrome://browser/content/zen-components/ZenHydrogenMode.mjs",
  ];

  const skippedModules = [];
  for (let script of scripts) {
    if (hydrogenMode && HYDROGEN_SKIPPED.has(script)) {
      skippedModules.push(script);
      continue;
    }
    ChromeUtils.importESModule(script, { global: "current" });
  }

  if (hydrogenMode) {
    const makeNoopProxy = (base = {}) =>
      new Proxy(base, {
        get(target, prop) {
          if (prop in target) {
            return target[prop];
          }
          if (typeof prop === "symbol") {
            return undefined;
          }
          return () => {};
        },
      });

    this.__veloHydrogenSkippedModules = skippedModules;
    this.gZenGlanceManager = makeNoopProxy({
      getTabOrGlanceParent(tab) {
        return tab;
      },
      getFocusedTab() {
        return null;
      },
      manageTabClose() {
        return false;
      },
      animatingOpen: false,
      animatingFullOpen: false,
    });
    this.gZenViewSplitter = makeNoopProxy({
      currentView: -1,
      _data: [],
      splitTabs: [],
      canOpenInSplitView() {
        return false;
      },
      getTabForSplitView() {
        return null;
      },
      isTabInSplitView() {
        return false;
      },
    });
    this.gZenMods = makeNoopProxy({
      getMods() {
        return Promise.resolve({});
      },
    });
    this.gZenTabRenamer = makeNoopProxy({});
    this.gZenEmojiPicker = makeNoopProxy({
      open() {
        return Promise.resolve(null);
      },
    });
    this.gZenShareManager = makeNoopProxy({
      shareSpace() {},
      shareFolder() {},
    });
  } else {
    this.__veloHydrogenSkippedModules = [];
  }

  let customZenElements = [
    ["zen-folder", "chrome://browser/content/zen-components/ZenFolder.mjs"],
    ["zen-workspace-creation", "resource:///modules/zen/ZenSpaceCreation.mjs"],
    ["zen-workspace", "resource:///modules/zen/ZenSpace.mjs"],
    ["zen-workspace-icons", "resource:///modules/zen/ZenSpaceIcons.mjs"],
    ...(hydrogenMode
      ? []
      : [["zen-zap-bar", "chrome://browser/content/zen-components/ZenZapBar.mjs"]]),
  ];

  document.addEventListener(
    "DOMContentLoaded",
    () => {
      // Only sync-import widgets once the document has loaded. If a widget is
      // used before DOMContentLoaded it will be imported and upgraded when
      // registering the customElements.setElementCreationCallback().
      for (let [tag, script] of customZenElements) {
        customElements.setElementCreationCallback(
          tag,
          function customElementCreationCallback() {
            ChromeUtils.importESModule(script, { global: "current" });
          }
        );
      }
    },
    { once: true }
  );

  Services.scriptloader.loadSubScript("chrome://browser/content/zen-components/ZenDragAndDrop.js", this);
}
