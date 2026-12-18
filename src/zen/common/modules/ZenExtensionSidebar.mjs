// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Velo Accessible Extension Sidebar (`ZenExtensionSidebar.mjs`)
 *   - Registers the Extensions Hub (`viewVeloExtensionsSidebar`) inside `#sidebar-box`
 *   - Adds `#velo-extension-sidebar-button` to `#zen-sidebar-foot-buttons` (⌥⌘E)
 *   - Injects a compact `#velo-ext-dock-bar` into `#sidebar-header` for 1-click
 *     switching between sidebar-enabled extensions, flipping sides, and Chrome Web Store
 *   - Allows opening any extension's `side_panel`, `sidebar_action`, popup, or options page
 */

const { AddonManager } = ChromeUtils.importESModule(
  "resource://gre/modules/AddonManager.sys.mjs"
);
const { CustomizableUI } = ChromeUtils.importESModule(
  "moz-src:///browser/components/customizableui/CustomizableUI.sys.mjs"
);
const { ExtensionCommon } = ChromeUtils.importESModule(
  "resource://gre/modules/ExtensionCommon.sys.mjs"
);

const HUB_VIEW_ID = "viewVeloExtensionsSidebar";
const HUB_URL = "chrome://browser/content/velo-extension-sidebar.xhtml";
const BUTTON_ID = "velo-extension-sidebar-button";

class ZenExtensionSidebarController {
  #initialized = false;
  #addonListener = null;

  init() {
    if (this.#initialized) {
      return;
    }
    this.#initialized = true;

    this.#registerHubSidebar();
    this.#injectSidebarButton();
    this.#injectHeaderDock();
    this.#bindEvents();
    this.refresh();
  }

  #registerHubSidebar() {
    const sc = window.SidebarController;
    if (!sc?.sidebars) {
      return;
    }
    if (!sc.sidebars.has(HUB_VIEW_ID)) {
      sc.sidebars.set(HUB_VIEW_ID, {
        title: "Extensions",
        url: HUB_URL,
        menuId: "menu_veloExtensionsSidebar",
        triggerButtonId: BUTTON_ID,
      });
    }
  }

  #injectSidebarButton() {
    const footer = document.getElementById("zen-sidebar-foot-buttons");
    const area = "zen-sidebar-foot-buttons";
    let btn = document.getElementById(BUTTON_ID);
    if (!btn && footer) {
      btn = document.createXULElement("toolbarbutton");
      btn.id = BUTTON_ID;
      btn.className =
        "chromeclass-toolbar-additional toolbarbutton-1 zen-sidebar-action-button";
      btn.setAttribute("removable", "true");
      btn.setAttribute("label", "Extensions Sidebar");
      btn.setAttribute("tooltiptext", "Extension Sidebar (⌥⌘E)");
      const createNewBtn = document.getElementById("zen-create-new-button");
      if (createNewBtn && createNewBtn.parentElement === footer) {
        createNewBtn.before(btn);
      } else {
        footer.appendChild(btn);
      }
    }
    if (btn) {
      btn.removeAttribute("hidden");
      btn.setAttribute("label", "Extensions Sidebar");
      btn.setAttribute("tooltiptext", "Extension Sidebar (⌥⌘E)");
      if (!btn._veloExtSidebarBound) {
        btn._veloExtSidebarBound = true;
        btn.addEventListener("command", () => this.toggle());
      }
    }
    try {
      const placements = CustomizableUI.getWidgetIdsInArea(area) || [];
      if (!placements.includes(BUTTON_ID)) {
        const idx = placements.indexOf("zen-create-new-button");
        CustomizableUI.addWidgetToArea(
          BUTTON_ID,
          area,
          idx >= 0 ? idx : Math.max(0, placements.length)
        );
      }
    } catch {}
  }

  #injectHeaderDock() {
    const header = document.getElementById("sidebar-header");
    if (!header || document.getElementById("velo-ext-dock-bar")) {
      return;
    }
    const dock = document.createXULElement("hbox");
    dock.id = "velo-ext-dock-bar";
    dock.setAttribute("align", "center");

    const closeBtn = document.getElementById("sidebar-close");
    if (closeBtn && closeBtn.parentElement === header) {
      header.insertBefore(dock, closeBtn);
    } else {
      header.appendChild(dock);
    }
  }

  #bindEvents() {
    window.addEventListener("VeloSidebarExtensionsChanged", () => {
      this.refresh();
    });
    window.addEventListener("SidebarShown", () => {
      this.#syncButtonState();
      this.refresh();
    });
    window.addEventListener("SidebarHidden", () => {
      this.#syncButtonState();
    });
    window.addEventListener(
      "keydown",
      e => {
        if (
          e.metaKey &&
          e.altKey &&
          !e.ctrlKey &&
          !e.shiftKey &&
          e.code === "KeyE"
        ) {
          e.preventDefault();
          this.toggle();
        }
      },
      true
    );

    this.#addonListener = {
      onInstalled: () => this.refreshSoon(),
      onUninstalled: () => this.refreshSoon(),
      onEnabled: () => this.refreshSoon(),
      onDisabled: () => this.refreshSoon(),
    };
    AddonManager.addAddonListener(this.#addonListener);
  }

  refreshSoon() {
    window.setTimeout(() => this.refresh(), 180);
  }

  #syncButtonState() {
    const btn = document.getElementById(BUTTON_ID);
    const sc = window.SidebarController;
    if (!btn || !sc) {
      return;
    }
    if (sc.isOpen) {
      btn.setAttribute("checked", "true");
    } else {
      btn.removeAttribute("checked");
    }
  }

  getSidebarExtensions() {
    const sc = window.SidebarController;
    if (!sc?.sidebars) {
      return [];
    }
    const list = [];
    for (const [commandId, entry] of sc.sidebars.entries()) {
      if (entry?.extensionId) {
        list.push({
          commandId,
          extensionId: entry.extensionId,
          title: entry.title || entry.label || entry.extensionId,
          iconUrl: entry.iconUrl || "",
        });
      }
    }
    return list;
  }

  refresh() {
    this.#registerHubSidebar();
    this.#injectHeaderDock();
    this.#syncButtonState();

    const dock = document.getElementById("velo-ext-dock-bar");
    const sc = window.SidebarController;
    if (!dock) {
      return;
    }
    while (dock.firstChild) {
      dock.firstChild.remove();
    }

    const activeId = sc?.isOpen ? sc.currentID : "";

    const hubBtn = document.createXULElement("toolbarbutton");
    hubBtn.className = "velo-ext-dock-btn velo-ext-dock-hub";
    hubBtn.setAttribute("label", "All");
    hubBtn.setAttribute("tooltiptext", "All Extensions & Sidebars");
    if (activeId === HUB_VIEW_ID) {
      hubBtn.setAttribute("checked", "true");
    }
    hubBtn.addEventListener("command", () => this.openHub());
    dock.appendChild(hubBtn);

    for (const ext of this.getSidebarExtensions()) {
      const btn = document.createXULElement("toolbarbutton");
      btn.className = "velo-ext-dock-btn";
      btn.setAttribute("tooltiptext", ext.title);
      btn.setAttribute("label", ext.title.slice(0, 2).toUpperCase());
      if (ext.iconUrl) {
        btn.setAttribute("image", ext.iconUrl);
      }
      if (activeId === ext.commandId) {
        btn.setAttribute("checked", "true");
      }
      btn.addEventListener("command", () => {
        sc?.show?.(ext.commandId);
      });
      dock.appendChild(btn);
    }

    const flipBtn = document.createXULElement("toolbarbutton");
    flipBtn.className = "velo-ext-dock-btn velo-ext-dock-flip";
    flipBtn.setAttribute("label", "⇄");
    flipBtn.setAttribute("tooltiptext", "Move Sidebar Left / Right");
    flipBtn.addEventListener("command", () => {
      sc?.reversePosition?.();
    });
    dock.appendChild(flipBtn);

    const cwsBtn = document.createXULElement("toolbarbutton");
    cwsBtn.className = "velo-ext-dock-btn velo-ext-dock-cws";
    cwsBtn.setAttribute("label", "+");
    cwsBtn.setAttribute("tooltiptext", "Chrome Web Store…");
    cwsBtn.addEventListener("command", () => {
      window.gVeloChromeWebStore?.openChromeWebStoreDialog?.(window);
    });
    dock.appendChild(cwsBtn);
  }

  openHub() {
    this.#registerHubSidebar();
    window.SidebarController?.show?.(HUB_VIEW_ID);
  }

  open() {
    this.#registerHubSidebar();
    const sc = window.SidebarController;
    if (!sc) {
      return;
    }
    const target =
      sc.lastOpenedId && sc.sidebars.has(sc.lastOpenedId)
        ? sc.lastOpenedId
        : HUB_VIEW_ID;
    sc.show(target);
  }

  toggle() {
    const sc = window.SidebarController;
    if (!sc) {
      return;
    }
    if (sc.isOpen) {
      sc.hide();
    } else {
      this.open();
    }
  }

  openExtensionUrlInSidebar(addonId, title, iconUrl, pageUrl) {
    const sc = window.SidebarController;
    if (!sc) {
      return false;
    }
    const widgetId = ExtensionCommon.makeWidgetId(addonId);
    const commandId = `velo-ext-popup-${widgetId}`;
    if (!sc.sidebars.has(commandId)) {
      sc.registerExtension(commandId, {
        iconUrl: iconUrl || "",
        menuId: `menubar_menu_${commandId}`,
        title: title || addonId,
        extensionId: addonId,
        onload: () => {
          sc.browser.contentWindow.loadPanel(addonId, pageUrl, true);
        },
      });
      this.refresh();
    }
    sc.show(commandId);
    return true;
  }

  openAddonInSidebar(addonId) {
    const sc = window.SidebarController;
    if (!sc || !addonId) {
      this.openHub();
      return;
    }
    const widgetId = ExtensionCommon.makeWidgetId(addonId);
    const candidates = [
      `${widgetId}-sidebar-action`,
      `${widgetId}-side-panel`,
      `velo-ext-popup-${widgetId}`,
    ];
    for (const cid of candidates) {
      if (sc.sidebars.has(cid)) {
        sc.show(cid);
        return;
      }
    }

    try {
      const policy = WebExtensionPolicy.getByID(addonId);
      const manifest = policy?.extension?.manifest;
      const relPage =
        manifest?.side_panel?.default_path ||
        manifest?.action?.default_popup ||
        manifest?.browser_action?.default_popup ||
        manifest?.options_ui?.page ||
        manifest?.options_page;
      if (relPage && policy) {
        const cleanRel = String(relPage).replace(/^\/+/, "");
        const resolvedUrl = policy.getURL(cleanRel);
        this.openExtensionUrlInSidebar(
          addonId,
          policy.name || addonId,
          "",
          resolvedUrl
        );
        return;
      }
    } catch {}

    this.openHub();
  }
}

window.gVeloExtensionSidebar = new ZenExtensionSidebarController();

window.addEventListener(
  "DOMContentLoaded",
  () => {
    window.setTimeout(() => {
      window.gVeloExtensionSidebar.init();
    }, 350);
  },
  { once: true }
);
