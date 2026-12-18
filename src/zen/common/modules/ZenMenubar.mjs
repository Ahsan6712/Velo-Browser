// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import {
  openModeSwitcher,
  openPatchInstaller,
  openVeloGlassHub,
} from "chrome://browser/content/zen-components/ZenPatchUpdater.mjs";
import {
  openChromeWebStoreDialog,
  openChromeWebStoreTab,
} from "chrome://browser/content/zen-components/ZenChromeWebStore.mjs";
import { toggleTabOverview } from "chrome://browser/content/zen-components/ZenTabOverview.mjs";

const WINDOW_SCHEME_PREF = "zen.view.window.scheme";
const WINDOW_SCHEME_MAPPING = {
  dark: 0,
  light: 1,
  auto: 2,
};

export class nsZenMenuBar {
  constructor() {
    window.addEventListener(
      "ZenKeyboardShortcutsReady",
      () => {
        this.#init();
      },
      { once: true }
    );
  }

  #init() {
    this.#initViewMenu();
    this.#initSpacesMenu();
    this.#initToolsMenu();
    this.#initUpdateMenu();
    this.#initAppMenu();
    this.#hideWindowRestoreMenus();
  }

  #initToolsMenu() {
    const toolsPopup = document.getElementById("menu_ToolsPopup");
    const addonsItem = document.getElementById("menu_openAddons");
    if (!toolsPopup || document.getElementById("velo-cws-open-menuitem")) {
      return;
    }
    const makeItem = (id, label, onCmd) => {
      const mi = document.createXULElement("menuitem");
      mi.id = id;
      mi.setAttribute("label", label);
      mi.addEventListener("command", onCmd);
      return mi;
    };
    const cwsItem = makeItem(
      "velo-cws-open-menuitem",
      "Chrome Web Store…",
      () => openChromeWebStoreTab(window)
    );
    const installItem = makeItem(
      "velo-cws-install-menuitem",
      "Install Chrome Extension (.crx / URL)…",
      () => openChromeWebStoreDialog(window)
    );
    const sidebarItem = makeItem(
      "velo-tools-ext-sidebar-menuitem",
      "Extension Sidebar (⌥⌘E)",
      () => window.gVeloExtensionSidebar?.toggle?.()
    );
    if (addonsItem && addonsItem.parentElement === toolsPopup) {
      addonsItem.after(sidebarItem);
      addonsItem.after(installItem);
      addonsItem.after(cwsItem);
    } else {
      toolsPopup.append(cwsItem, installItem, sidebarItem);
    }
  }

  #initUpdateMenu() {
    const menubar = document.getElementById("main-menubar");
    if (!menubar || document.getElementById("velo-update-menubar")) {
      return;
    }
    const updateMenu = document.createXULElement("menu");
    updateMenu.id = "velo-update-menubar";
    updateMenu.setAttribute("label", "Update");
    updateMenu.setAttribute("accesskey", "U");

    const popup = document.createXULElement("menupopup");
    const addItem = (id, label, onCmd) => {
      const mi = document.createXULElement("menuitem");
      mi.id = id;
      mi.setAttribute("label", label);
      mi.addEventListener("command", onCmd);
      popup.appendChild(mi);
    };

    addItem("velo-update-wizard-item", "Software Update…", () => {
      openPatchInstaller(window, null, { autoCheck: true });
    });
    addItem("velo-update-local-item", "Install Update Package (.zip)…", () => {
      openPatchInstaller(window, null, { pickLocal: true });
    });
    addItem("velo-update-rollback-item", "Restore Previous Version…", () => {
      openPatchInstaller(window, null, { confirmRollback: true });
    });
    popup.appendChild(document.createXULElement("menuseparator"));
    addItem("velo-glass-hub-item", "Velo Glass Hub…", () => {
      openVeloGlassHub(window);
    });
    addItem("velo-update-switch-mode-item", "Switch Velo Mode (Pro / Fast / Light)…", () => {
      openModeSwitcher(window);
    });

    updateMenu.appendChild(popup);
    const helpMenu = document.getElementById("helpMenu");
    if (helpMenu && helpMenu.parentElement === menubar) {
      menubar.insertBefore(updateMenu, helpMenu);
    } else {
      menubar.appendChild(updateMenu);
    }
  }

  #initViewMenu() {
    let appearanceMenu = window.MozXULElement.parseXULToFragment(`
      <menu data-l10n-id="zen-menubar-appearance">
        <menupopup>
          <menuitem data-l10n-id="zen-menubar-appearance-description" disabled="true" />
          <menuitem data-l10n-id="zen-menubar-appearance-auto" data-type="auto" type="radio" checked="true" />
          <menuitem data-l10n-id="zen-menubar-appearance-light" data-type="light" type="radio" />
          <menuitem data-l10n-id="zen-menubar-appearance-dark" data-type="dark" type="radio" />
        </menupopup>
      </menu>`);
    const menu = appearanceMenu.querySelector("menu");
    menu.addEventListener("command", event => {
      const type = event.target.getAttribute("data-type");
      const schemeValue = WINDOW_SCHEME_MAPPING[type];
      Services.prefs.setIntPref(WINDOW_SCHEME_PREF, schemeValue);
    });
    const viewMenu = document.getElementById("view-menu");
    const parentPopup = viewMenu.querySelector("menupopup");
    const tabOverviewItem = document.createXULElement("menuitem");
    tabOverviewItem.id = "velo-tab-overview-menuitem";
    tabOverviewItem.setAttribute("label", "Tab Overview & RAM Search… (⌥⇧T)");
    tabOverviewItem.addEventListener("command", () => {
      toggleTabOverview(window);
    });
    const extSidebarItem = document.createXULElement("menuitem");
    extSidebarItem.id = "velo-view-ext-sidebar-menuitem";
    extSidebarItem.setAttribute("label", "Extension Sidebar (⌥⌘E)");
    extSidebarItem.addEventListener("command", () => {
      window.gVeloExtensionSidebar?.toggle?.();
    });
    parentPopup.prepend(document.createXULElement("menuseparator"));
    parentPopup.prepend(extSidebarItem);
    parentPopup.prepend(tabOverviewItem);
    parentPopup.prepend(menu);

    const sibling = document.getElementById("viewSidebarMenuMenu");
    const togglePinnedItem = window.MozXULElement.parseXULToFragment(
      '<menuitem data-l10n-id="zen-menubar-toggle-pinned-tabs"' +
        ' data-l10n-args="{&quot;pinnedAreCollapsed&quot;:&quot;&quot;}" />'
    ).querySelector("menuitem");
    if (!gZenWorkspaces.privateWindowOrDisabled) {
      sibling.after(togglePinnedItem);
    }

    parentPopup.addEventListener("popupshowing", () => {
      const currentScheme = Services.prefs.getIntPref(WINDOW_SCHEME_PREF);
      for (const [type, value] of Object.entries(WINDOW_SCHEME_MAPPING)) {
        let menuItem = menu.querySelector(`menuitem[data-type="${type}"]`);
        if (value === currentScheme) {
          menuItem.setAttribute("checked", "true");
        } else {
          menuItem.removeAttribute("checked");
        }
      }
      const pinnedAreCollapsed =
        gZenWorkspaces.activeWorkspaceElement?.hasCollapsedPinnedTabs ?? false;
      const args = { pinnedAreCollapsed };
      document.l10n.setArgs(togglePinnedItem, args);
    });

    togglePinnedItem.addEventListener("command", () => {
      gZenWorkspaces.activeWorkspaceElement?.collapsiblePins.toggle();
    });
  }

  #initSpacesMenu() {
    let spacesMenubar = window.MozXULElement.parseXULToFragment(`
      <menu id="zen-spaces-menubar" data-l10n-id="zen-panel-ui-spaces-label">
        <menupopup>
          <menuitem data-l10n-id="zen-panel-ui-workspaces-create" command="cmd_zenOpenWorkspaceCreation"/>
          <menuitem data-l10n-id="zen-workspaces-change-theme" command="cmd_zenOpenZenThemePicker"/>
          <menuitem data-l10n-id="zen-workspaces-panel-change-name" command="cmd_zenChangeWorkspaceName"/>
          <menuitem data-l10n-id="zen-workspaces-panel-change-icon" command="cmd_zenChangeWorkspaceIcon"/>
          <menuseparator/>
          <menuitem 
            data-l10n-id="zen-panel-ui-workspaces-change-forward"
            command="cmd_zenWorkspaceForward"
            key="zen-workspace-forward"/>
          <menuitem
            data-l10n-id="zen-panel-ui-workspaces-change-back"
            command="cmd_zenWorkspaceBackward"
            key="zen-workspace-backward"/>
        </menupopup>
      </menu>`);
    document.getElementById("view-menu").after(spacesMenubar);
    document
      .getElementById("zen-spaces-menubar")
      .addEventListener("popupshowing", () => {
        if (AppConstants.platform === "linux") {
          // On linux, there seems to be a bug where the menu freezes up and makes the browser
          // suppiciously unresponsive if we try to update the menu while it's opening.
          // See https://github.com/zen-browser/desktop/issues/12024
          return;
        }
        gZenWorkspaces.updateWorkspacesChangeContextMenu();
      });
  }

  #initAppMenu() {
    const openUnsyncedWindowItem = window.MozXULElement.parseXULToFragment(
      `<toolbarbutton id="appMenu-new-zen-unsynced-window-button"
                class="subviewbutton"
                data-l10n-id="zen-appmenu-new-blank-window"
                key="zen-new-unsynced-window"
                command="cmd_zenNewNavigatorUnsynced"/>`
    ).querySelector("toolbarbutton");
    PanelMultiView.getViewNode(document, "appMenu-new-window-button2").after(
      openUnsyncedWindowItem
    );
    document.getElementById("menu_newNavigator").after(
      window.MozXULElement.parseXULToFragment(`
        <menuitem id="menu_new_zen_unsynced_window"
                class="subviewbutton"
                data-l10n-id="zen-menubar-new-blank-window"
                key="zen-new-unsynced-window"
                command="cmd_zenNewNavigatorUnsynced"/>`)
    );
  }

  #hideWindowRestoreMenus() {
    if (!Services.prefs.getBoolPref("zen.window-sync.enabled", true)) {
      return;
    }
    const itemsToHide = [
      "appMenuRecentlyClosedWindows",
      "historyUndoWindowMenu",
    ];
    for (const id of itemsToHide) {
      const element = PanelMultiView.getViewNode(document, id);
      element.setAttribute("hidden", "true");
    }
  }
}
