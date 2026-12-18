/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

"use strict";

var { ExtensionParent } = ChromeUtils.importESModule(
  "resource://gre/modules/ExtensionParent.sys.mjs"
);
var { ExtensionError } = ExtensionUtils;
var { IconDetails } = ExtensionParent;

ChromeUtils.defineESModuleGetters(this, {
  SidebarManager:
    "moz-src:///browser/components/sidebar/SidebarManager.sys.mjs",
});

let sidePanelMap = new WeakMap();

this.sidePanel = class extends ExtensionAPI {
  static for(extension) {
    return sidePanelMap.get(extension);
  }

  #initialized = false;
  #registeredOwnSidebar = false;

  #ensureInitialized() {
    if (this.#initialized) {
      return;
    }
    this.#initialized = true;
    let { extension } = this;
    let manifestPath = extension.manifest.side_panel?.default_path || "";
    let resolvedDefault = manifestPath
      ? extension.baseURI.resolve(manifestPath.replace(/^\/+/, ""))
      : "";

    let widgetId = makeWidgetId(extension.id);
    let existingSidebarAction = global.sidebarActionFor?.(extension);
    this.id = existingSidebarAction
      ? existingSidebarAction.id
      : `${widgetId}-side-panel`;
    this.menuId = `menubar_menu_${this.id}`;
    this.#registeredOwnSidebar = !existingSidebarAction;

    this.defaults = {
      enabled: true,
      path: resolvedDefault,
      title: extension.name,
      icon: IconDetails.normalize({ path: extension.manifest.icons }, extension),
    };
    this.globals = Object.create(this.defaults);
    this.behavior = {
      openPanelOnActionClick: false,
    };

    this.tabContext = new TabContext(target => {
      if (ChromeUtils.getClassName(target) == "Window") {
        return this.globals;
      }
      return this.tabContext.get(target.documentGlobal);
    });

    this.tabContext.on("tab-select", (evt, tab) => {
      this.updateWindow(tab.documentGlobal);
    });

    this.windowOpenListener = window => {
      this.registerInWindow(window, this.globals);
    };
    windowTracker.addOpenListener(this.windowOpenListener);

    sidePanelMap.set(extension, this);

    for (let window of windowTracker.browserWindows()) {
      this.registerInWindow(window, this.tabContext.get(window.gBrowser.selectedTab));
    }
  }

  onManifestEntry() {
    this.#ensureInitialized();
    this.extension.once("ready", () => {
      for (let window of windowTracker.browserWindows()) {
        this.registerInWindow(
          window,
          this.tabContext.get(window.gBrowser.selectedTab)
        );
      }
    });
  }

  onShutdown(isAppShutdown) {
    if (!sidePanelMap.delete(this.extension)) {
      return;
    }
    this.tabContext?.shutdown();
    if (isAppShutdown) {
      return;
    }
    if (this.#registeredOwnSidebar) {
      for (let window of windowTracker.browserWindows()) {
        window.SidebarController?.removeExtension(this.id);
        window.dispatchEvent(new window.CustomEvent("VeloSidebarExtensionsChanged"));
      }
    }
    if (this.windowOpenListener) {
      windowTracker.removeOpenListener(this.windowOpenListener);
    }
  }

  static onUninstall(id) {
    const sidebarId = `${makeWidgetId(id)}-side-panel`;
    let installedExtensions = Services.prefs
      .getStringPref("sidebar.installed.extensions", "")
      .split(",");
    if (installedExtensions.includes(id)) {
      SidebarManager.cleanupPrefs(id);
    }
    for (let window of windowTracker.browserWindows()) {
      let { SidebarController } = window;
      if (SidebarController && SidebarController.lastOpenedId === sidebarId) {
        SidebarController.lastOpenedId = null;
      }
    }
  }

  getMenuIcon(scale) {
    let iconObj = this.defaults.icon || {};
    return IconDetails.escapeUrl(
      IconDetails.getPreferredIcon(iconObj, this.extension, 16 * scale).icon
    );
  }

  registerInWindow(window, details) {
    if (!this.extension.canAccessWindow(window)) {
      return;
    }
    let existingSidebarAction = global.sidebarActionFor?.(this.extension);
    if (existingSidebarAction) {
      this.id = existingSidebarAction.id;
      this.#registeredOwnSidebar = false;
      return;
    }
    let { SidebarController, devicePixelRatio } = window;
    if (!SidebarController) {
      return;
    }
    let activePath = details?.path || this.globals.path || "";
    this.panel = activePath;
    if (!SidebarController.sidebars.has(this.id)) {
      SidebarController.registerExtension(this.id, {
        iconUrl: this.getMenuIcon(devicePixelRatio || 1),
        menuId: this.menuId,
        title: this.extension.name,
        extensionId: this.extension.id,
        onload: () => {
          let targetUrl =
            this.tabContext.get(window.gBrowser.selectedTab)?.path ||
            this.globals.path ||
            "about:blank";
          SidebarController.browser.contentWindow.loadPanel(
            this.extension.id,
            targetUrl,
            false
          );
        },
      });
      window.dispatchEvent(new window.CustomEvent("VeloSidebarExtensionsChanged"));
    }
  }

  updateWindow(window) {
    if (!this.extension.canAccessWindow(window)) {
      return;
    }
    let nativeTab = window.gBrowser.selectedTab;
    let tabData = this.tabContext.get(nativeTab);
    this.registerInWindow(window, tabData);
    let urlChanged = tabData.path !== this.panel;
    if (urlChanged) {
      this.panel = tabData.path;
      let { SidebarController } = window;
      if (
        SidebarController?.isOpen &&
        SidebarController.currentID === this.id &&
        tabData.path
      ) {
        SidebarController.browser?.contentWindow?.loadPanel?.(
          this.extension.id,
          tabData.path,
          false
        );
      }
    }
  }

  openForWindow(window, tab = null) {
    this.#ensureInitialized();
    let { SidebarController } = window;
    if (!SidebarController || !this.extension.canAccessWindow(window)) {
      throw new ExtensionError("Cannot access target window");
    }
    let targetTab = tab || window.gBrowser.selectedTab;
    let data = this.tabContext.get(targetTab);
    if (data.enabled === false) {
      throw new ExtensionError("Side panel is disabled for this tab");
    }
    if (!data.path) {
      throw new ExtensionError("No side panel path configured");
    }
    this.registerInWindow(window, data);
    SidebarController.show(this.id);
  }

  closeForWindow(window) {
    let { SidebarController } = window;
    if (
      SidebarController?.isOpen &&
      SidebarController.currentID === this.id
    ) {
      SidebarController.hide();
    }
  }

  handleActionClick(window, tab) {
    this.#ensureInitialized();
    if (!this.behavior.openPanelOnActionClick) {
      return false;
    }
    let data = this.tabContext.get(tab || window.gBrowser.selectedTab);
    if (data.enabled === false || !data.path) {
      return false;
    }
    let { SidebarController } = window;
    if (!SidebarController || !this.extension.canAccessWindow(window)) {
      return false;
    }
    this.registerInWindow(window, data);
    if (SidebarController.isOpen && SidebarController.currentID === this.id) {
      SidebarController.hide();
    } else {
      SidebarController.show(this.id);
    }
    return true;
  }

  getAPI(context) {
    const sp = this;
    sp.#ensureInitialized();

    return {
      sidePanel: {
        async setOptions(options) {
          let target = null;
          if (options.tabId != null) {
            target = tabTracker.getTab(options.tabId);
            if (!sp.extension.canAccessWindow(target.documentGlobal)) {
              throw new ExtensionError(`Invalid tab ID: ${options.tabId}`);
            }
          }
          let data = target ? sp.tabContext.get(target) : sp.globals;
          if (options.path !== undefined) {
            let resolved = options.path
              ? context.uri.resolve(String(options.path).replace(/^\/+/, ""))
              : "";
            if (resolved && !context.checkLoadURL(resolved)) {
              throw new ExtensionError(`Access denied for URL ${resolved}`);
            }
            data.path = resolved;
          }
          if (options.enabled !== undefined) {
            data.enabled = Boolean(options.enabled);
          }
          if (target) {
            if (target.selected) {
              sp.updateWindow(target.documentGlobal);
            }
          } else {
            for (let window of windowTracker.browserWindows()) {
              sp.updateWindow(window);
            }
          }
        },

        async getOptions(options = {}) {
          let target = null;
          if (options?.tabId != null) {
            target = tabTracker.getTab(options.tabId);
          }
          let data = target ? sp.tabContext.get(target) : sp.globals;
          let relPath = data.path || "";
          let prefix = sp.extension.baseURI.spec;
          if (relPath.startsWith(prefix)) {
            relPath = relPath.slice(prefix.length);
          }
          return {
            path: relPath || undefined,
            enabled: data.enabled !== false,
          };
        },

        async setPanelBehavior(behavior) {
          if (behavior?.openPanelOnActionClick !== undefined) {
            sp.behavior.openPanelOnActionClick = Boolean(
              behavior.openPanelOnActionClick
            );
          }
        },

        async getPanelBehavior() {
          return {
            openPanelOnActionClick: Boolean(sp.behavior.openPanelOnActionClick),
          };
        },

        async open(options = {}) {
          let tab = null;
          let window = null;
          if (options?.tabId != null) {
            tab = tabTracker.getTab(options.tabId);
            window = tab.documentGlobal;
          } else if (options?.windowId != null) {
            window = windowTracker.getWindow(options.windowId, context);
          } else {
            window = windowTracker.topWindow;
          }
          if (!window) {
            throw new ExtensionError("No active window found for sidePanel.open");
          }
          sp.openForWindow(window, tab);
        },

        async close(options = {}) {
          let window = null;
          if (options?.tabId != null) {
            window = tabTracker.getTab(options.tabId).documentGlobal;
          } else if (options?.windowId != null) {
            window = windowTracker.getWindow(options.windowId, context);
          } else {
            window = windowTracker.topWindow;
          }
          if (window) {
            sp.closeForWindow(window);
          }
        },

        async getLayout() {
          let startPref = Services.prefs.getBoolPref(
            "sidebar.position_start",
            true
          );
          return {
            side: startPref ? "left" : "right",
          };
        },
      },
    };
  }
};

global.sidePanelFor = this.sidePanel.for;
