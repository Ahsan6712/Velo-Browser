"use strict";

(() => {
  const { AddonManager } = ChromeUtils.importESModule(
    "resource://gre/modules/AddonManager.sys.mjs"
  );

  function getChromeWindow() {
    try {
      return window.browsingContext?.topChromeWindow || window.top;
    } catch {
      return window.top;
    }
  }

  function setStatus(msg, isError = false) {
    const el = document.getElementById("cws-status");
    if (!el) return;
    el.textContent = msg || "";
    el.classList.toggle("error", Boolean(isError));
  }

  function makeRow({ name, subtitle, iconUrl, buttonLabel, onClick }) {
    const row = document.createElement("div");
    row.className = "velo-sb-item";

    const icon = document.createElement("img");
    icon.className = "velo-sb-icon";
    icon.src = iconUrl || "chrome://mozapps/skin/extensions/extensionGeneric.svg";
    icon.alt = "";

    const meta = document.createElement("div");
    meta.className = "velo-sb-meta";

    const title = document.createElement("div");
    title.className = "velo-sb-name";
    title.textContent = name;

    const sub = document.createElement("div");
    sub.className = "velo-sb-sub";
    sub.textContent = subtitle || "";

    meta.append(title, sub);

    const btn = document.createElement("button");
    btn.className = "velo-btn-secondary";
    btn.textContent = buttonLabel;
    btn.addEventListener("click", onClick);

    row.append(icon, meta, btn);
    return row;
  }

  async function renderLists() {
    const chromeWin = getChromeWindow();
    const sidebarListEl = document.getElementById("sidebar-ext-list");
    const otherListEl = document.getElementById("other-ext-list");
    if (!sidebarListEl || !otherListEl) return;

    sidebarListEl.textContent = "";
    otherListEl.textContent = "";

    const sidebarExts =
      chromeWin?.gVeloExtensionSidebar?.getSidebarExtensions?.() || [];
    const registeredAddonIds = new Set(sidebarExts.map(e => e.extensionId));

    if (sidebarExts.length === 0) {
      const empty = document.createElement("div");
      empty.className = "velo-sb-empty";
      empty.textContent =
        "No sidebar extensions yet. Install one from the Chrome Web Store above.";
      sidebarListEl.appendChild(empty);
    } else {
      for (const item of sidebarExts) {
        sidebarListEl.appendChild(
          makeRow({
            name: item.title,
            subtitle: item.extensionId,
            iconUrl: item.iconUrl,
            buttonLabel: "Open",
            onClick: () => {
              chromeWin?.SidebarController?.show?.(item.commandId);
            },
          })
        );
      }
    }

    const addons = await AddonManager.getAddonsByTypes(["extension"]);
    const userAddons = addons.filter(
      a => a.isActive && !a.isBuiltin && !a.isSystem && !registeredAddonIds.has(a.id)
    );

    if (userAddons.length === 0) {
      const empty = document.createElement("div");
      empty.className = "velo-sb-empty";
      empty.textContent = "No additional active extensions.";
      otherListEl.appendChild(empty);
    } else {
      for (const addon of userAddons) {
        let policy = null;
        try {
          policy = WebExtensionPolicy.getByID(addon.id);
        } catch {}
        const manifest = policy?.extension?.manifest;
        const page =
          manifest?.side_panel?.default_path ||
          manifest?.action?.default_popup ||
          manifest?.browser_action?.default_popup ||
          manifest?.options_ui?.page ||
          manifest?.options_page;

        otherListEl.appendChild(
          makeRow({
            name: addon.name,
            subtitle: `${addon.version || ""}${page ? " · popup/options" : ""}`,
            iconUrl: addon.iconURL || "",
            buttonLabel: page ? "Open Panel" : "Manage",
            onClick: () => {
              if (page && policy) {
                const resolved = policy.getURL(String(page).replace(/^\/+/, ""));
                chromeWin?.gVeloExtensionSidebar?.openExtensionUrlInSidebar?.(
                  addon.id,
                  addon.name,
                  addon.iconURL || "",
                  resolved
                );
              } else {
                chromeWin?.BrowserAddonUI?.openAddonsMgr?.("addons://list/extension");
              }
            },
          })
        );
      }
    }
  }

  function bindUi() {
    const chromeWin = getChromeWindow();

    document.getElementById("btn-flip-side")?.addEventListener("click", () => {
      chromeWin?.SidebarController?.reversePosition?.();
    });

    document.getElementById("btn-open-addons")?.addEventListener("click", () => {
      chromeWin?.BrowserAddonUI?.openAddonsMgr?.("addons://list/extension");
    });

    document.getElementById("btn-browse-cws")?.addEventListener("click", () => {
      chromeWin?.gVeloChromeWebStore?.openChromeWebStoreTab?.(chromeWin);
    });

    document.getElementById("btn-local-crx")?.addEventListener("click", async () => {
      setStatus("Selecting local .crx / .zip…");
      try {
        const res = await chromeWin?.gVeloChromeWebStore?.pickAndInstallLocalCrx?.(
          chromeWin
        );
        if (!res) {
          setStatus("");
          return;
        }
        setStatus(`Installed ${res.name} (${res.version}).`);
        renderLists();
      } catch (e) {
        setStatus(e?.message || String(e), true);
      }
    });

    document.getElementById("btn-cws-install")?.addEventListener("click", async () => {
      const input = document.getElementById("cws-input");
      const val = input?.value?.trim() || "";
      if (!val) {
        setStatus("Paste a Chrome Web Store URL or extension ID.", true);
        return;
      }
      setStatus("Downloading & converting CRX via CORE…");
      try {
        const res = await chromeWin?.gVeloChromeWebStore?.installFromCWS?.(
          val,
          chromeWin
        );
        if (input) input.value = "";
        setStatus(`Installed ${res.name} (${res.version}).`);
        renderLists();
      } catch (e) {
        setStatus(e?.message || String(e), true);
      }
    });

    for (const btn of document.querySelectorAll("[data-sidebar-id]")) {
      btn.addEventListener("click", () => {
        const id = btn.getAttribute("data-sidebar-id");
        chromeWin?.SidebarController?.show?.(id);
      });
    }

    chromeWin?.addEventListener("VeloSidebarExtensionsChanged", renderLists);
  }

  document.addEventListener("DOMContentLoaded", () => {
    bindUi();
    renderLists();
  });
})();
