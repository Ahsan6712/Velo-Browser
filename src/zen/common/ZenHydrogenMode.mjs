// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Controls the Velo Normal (Gecko) vs Velo Hydrogen (Chromium) Setup chooser,
 * exposed exclusively through Initial Setup (ZenWelcome) and Menu Bar -> Setup.
 */
class ZenHydrogenController {
  #initialized = false;
  #lastLaunchStatus = "";

  init() {
    if (this.#initialized) {
      return;
    }
    this.#initialized = true;
    this.#injectSetupMenu();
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

    const chooserItem = document.createXULElement("menuitem");
    chooserItem.id = "velo-setup-chooser-item";
    chooserItem.setAttribute("label", "Velo Normal / Velo Hydrogen Setup…");
    chooserItem.addEventListener("command", () => {
      this.openSetupModal();
    });

    const chromiumItem = document.createXULElement("menuitem");
    chromiumItem.id = "velo-setup-launch-chromium-item";
    chromiumItem.setAttribute("label", "Launch Velo Hydrogen (Chromium)");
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

    popup.appendChild(chooserItem);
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

  detectChromiumBinary() {
    const homeDir = Services.dirsvc.get("Home", Ci.nsIFile).path;
    const customPath = Services.prefs
      .getStringPref("zen.hydrogen.chromium-app-path", "")
      .trim();
    const candidates = [
      ...(customPath
        ? [{ path: customPath, name: customPath.split("/").pop() || "Custom App" }]
        : []),
      { path: "/Applications/Velo Hydrogen.app", name: "Velo Hydrogen.app" },
      { path: `${homeDir}/Applications/Velo Hydrogen.app`, name: "Velo Hydrogen.app" },
      { path: "/Applications/Helium.app", name: "Helium.app" },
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
      name: "Not installed",
    };
  }

  launchChromiumEngine(url = null) {
    const detected = this.detectChromiumBinary();
    if (!detected.found) {
      this.#lastLaunchStatus =
        "No Velo Hydrogen (Chromium) binary found at /Applications/Velo Hydrogen.app. Build via hydrogen-helium/scripts/build-velo-hydrogen.sh or choose a custom .app path.";
      this.openSetupModal(this.#lastLaunchStatus);
      return false;
    }

    const activeSpec =
      url || window.gBrowser?.selectedBrowser?.currentURI?.spec || "";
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

    const curEngine = Services.prefs.getStringPref("zen.hydrogen.engine", "gecko");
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
      text: "Running: Velo Normal (Gecko Engine)",
    });

    const header = h("div", { class: "velo-hs-header" }, [
      h("div", { class: "velo-hs-title-wrap" }, [
        h("h2", { id: "velo-hs-title", text: "Choose Velo Normal or Velo Hydrogen" }),
        headerBadge,
      ]),
      h("p", {
        class: "velo-hs-subtitle",
        text: "Velo Normal runs on Mozilla Gecko. Velo Hydrogen runs on Chromium. Switch anytime from Setup in the menu bar.",
      }),
    ]);

    const statusBanner = h("div", {
      id: "velo-hs-status",
      class: `velo-hs-status${statusMessage ? " visible" : ""}`,
      text: statusMessage || "",
    });

    const engineSection = h("div", { class: "velo-hs-section" }, [
      h("div", { class: "velo-hs-section-title", text: "Browser Selection" }),
      h("div", { class: "velo-hs-engine-grid" }, [
        h("label", { class: "velo-hs-engine-card" }, [
          h("input", {
            type: "radio",
            name: "velo-hs-engine",
            value: "gecko",
            checked: curEngine !== "chromium",
          }),
          h("div", { class: "velo-hs-engine-copy" }, [
            h("strong", { text: "Velo Normal — Gecko Engine" }),
            h("span", {
              text: "Full Velo on Mozilla Gecko with Liquid Glass, Rust Fast Engine, Spaces, Favorites, and Pinned Tabs.",
            }),
          ]),
        ]),
        h("label", { class: "velo-hs-engine-card" }, [
          h("input", {
            type: "radio",
            name: "velo-hs-engine",
            value: "chromium",
            checked: curEngine === "chromium",
          }),
          h("div", { class: "velo-hs-engine-copy" }, [
            h("strong", { text: "Velo Hydrogen — Chromium Engine" }),
            h("span", {
              text: detected.found
                ? `Lightweight Velo Hydrogen on Chromium (Detected: ${detected.path}).`
                : "Lightweight Velo Hydrogen on Chromium (Not installed yet — build via hydrogen-helium/scripts/build-velo-hydrogen.sh).",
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
      ]),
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
      text: "Apply / Launch",
    });
    const footer = h("div", { class: "velo-hs-footer" }, [cancelBtn, saveBtn]);

    dialog.appendChild(header);
    dialog.appendChild(statusBanner);
    dialog.appendChild(engineSection);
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

    saveBtn.addEventListener("click", () => {
      const selectedEngine =
        dialog.querySelector('input[name="velo-hs-engine"]:checked')?.value || "gecko";
      const pathVal =
        dialog.querySelector("#velo-hs-chromium-path")?.value?.trim() || "";
      Services.prefs.setStringPref("zen.hydrogen.engine", selectedEngine);
      Services.prefs.setStringPref("zen.hydrogen.chromium-app-path", pathVal);

      if (selectedEngine === "chromium") {
        const ok = this.launchChromiumEngine();
        if (ok) {
          closeModal();
        }
      } else {
        closeModal();
      }
    });
  }
}

window.gZenHydrogen = new ZenHydrogenController();
