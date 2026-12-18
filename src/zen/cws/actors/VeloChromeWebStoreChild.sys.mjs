/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

export class VeloChromeWebStoreChild extends JSWindowActorChild {
  #lastUrl = "";
  #currentExtId = "";
  #hostEl = null;
  #pollTimer = null;

  handleEvent(event) {
    if (event.type === "DOMContentLoaded") {
      this.#syncForCurrentUrl();
      this.contentWindow.addEventListener("popstate", () =>
        this.#syncForCurrentUrl()
      );
      this.#pollTimer = this.contentWindow.setInterval(
        () => this.#syncForCurrentUrl(),
        800
      );
    }
  }

  didDestroy() {
    if (this.#pollTimer && this.contentWindow) {
      try {
        this.contentWindow.clearInterval(this.#pollTimer);
      } catch {}
      this.#pollTimer = null;
    }
  }

  #extractExtId(href) {
    const m = String(href || "").match(/\/detail\/(?:[^/]+\/)?([a-p]{32})(?:[/?#]|$)/i);
    return m ? m[1].toLowerCase() : "";
  }

  #guessTitle() {
    const doc = this.contentWindow.document;
    const h1 = doc.querySelector("h1");
    if (h1?.textContent?.trim()) {
      return h1.textContent.trim();
    }
    return doc.title?.replace(/\s*-\s*Chrome Web Store.*$/i, "").trim() || "Chrome Extension";
  }

  async #syncForCurrentUrl() {
    const win = this.contentWindow;
    if (!win?.location) {
      return;
    }
    const href = win.location.href;
    const extId = this.#extractExtId(href);
    if (href === this.#lastUrl && extId === this.#currentExtId) {
      return;
    }
    this.#lastUrl = href;
    this.#currentExtId = extId;

    if (!extId) {
      this.#removeOverlay();
      return;
    }

    let status = { installed: false };
    try {
      status = await this.sendQuery("VeloChromeWebStore:GetStatus", { extId });
    } catch {}

    this.#renderOverlay(extId, status);
  }

  #removeOverlay() {
    this.#hostEl?.remove();
    this.#hostEl = null;
  }

  #renderOverlay(extId, status) {
    const doc = this.contentWindow?.document;
    if (!doc?.documentElement) {
      return;
    }
    this.#removeOverlay();

    const host = doc.createElement("div");
    host.id = "velo-cws-floating-host";
    host.style.cssText =
      "position:fixed;right:20px;bottom:20px;z-index:2147483647;font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text',sans-serif;";
    const shadow = host.attachShadow({ mode: "open" });

    const wrap = doc.createElement("div");
    wrap.style.cssText = [
      "display:flex",
      "align-items:center",
      "gap:12px",
      "padding:10px 14px",
      "border-radius:14px",
      "background:rgba(24,26,32,0.92)",
      "color:#f4f4f5",
      "border:1px solid rgba(255,255,255,0.16)",
      "box-shadow:0 16px 40px rgba(0,0,0,0.38)",
      "backdrop-filter:blur(16px)",
      "max-width:440px",
    ].join(";");

    const info = doc.createElement("div");
    info.style.cssText = "display:flex;flex-direction:column;gap:2px;min-width:0;";
    const nameEl = doc.createElement("div");
    nameEl.style.cssText =
      "font-size:13px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:210px;";
    nameEl.textContent = status?.name || this.#guessTitle();

    const subEl = doc.createElement("div");
    subEl.style.cssText = "font-size:11px;color:rgba(244,244,245,0.72);";
    subEl.textContent = status?.installed
      ? `Installed in Velo (${status.version || "ready"})`
      : "Velo Chrome Web Store Bridge · CORE";
    info.append(nameEl, subEl);

    const actions = doc.createElement("div");
    actions.style.cssText = "display:flex;align-items:center;gap:6px;";

    const btnStyle = (bg, fg = "#fff") =>
      [
        "padding:7px 12px",
        "border-radius:9px",
        "border:none",
        `background:${bg}`,
        `color:${fg}`,
        "font-size:12px",
        "font-weight:600",
        "cursor:pointer",
        "white-space:nowrap",
      ].join(";");

    if (status?.installed) {
      const openBtn = doc.createElement("button");
      openBtn.textContent = "Sidebar";
      openBtn.style.cssText = btnStyle("#2563eb");
      openBtn.addEventListener("click", () => {
        this.sendAsyncMessage("VeloChromeWebStore:OpenSidebar", {
          addonId: status.addonId,
        });
      });

      const removeBtn = doc.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.style.cssText = btnStyle("rgba(255,255,255,0.12)");
      removeBtn.addEventListener("click", async () => {
        removeBtn.disabled = true;
        removeBtn.textContent = "Removing…";
        await this.sendQuery("VeloChromeWebStore:Uninstall", {
          addonId: status.addonId,
        });
        this.#renderOverlay(extId, { installed: false });
      });
      actions.append(openBtn, removeBtn);
    } else {
      const addBtn = doc.createElement("button");
      addBtn.textContent = "Add to Velo";
      addBtn.style.cssText = btnStyle("#0a84ff");
      addBtn.addEventListener("click", async () => {
        addBtn.disabled = true;
        addBtn.textContent = "Converting…";
        subEl.textContent = "Downloading CRX & building XPI…";
        try {
          const res = await this.sendQuery("VeloChromeWebStore:Install", {
            extId,
            url: this.contentWindow.location.href,
          });
          if (res?.ok) {
            this.#renderOverlay(extId, {
              installed: true,
              addonId: res.addonId,
              name: res.name,
              version: res.version,
            });
          } else {
            addBtn.disabled = false;
            addBtn.textContent = "Retry";
            subEl.style.color = "#ff7b7b";
            subEl.textContent = res?.error || "Install failed";
          }
        } catch (err) {
          addBtn.disabled = false;
          addBtn.textContent = "Retry";
          subEl.style.color = "#ff7b7b";
          subEl.textContent = err?.message || "Install failed";
        }
      });
      actions.appendChild(addBtn);
    }

    wrap.append(info, actions);
    shadow.appendChild(wrap);
    doc.documentElement.appendChild(host);
    this.#hostEl = host;
  }
}
