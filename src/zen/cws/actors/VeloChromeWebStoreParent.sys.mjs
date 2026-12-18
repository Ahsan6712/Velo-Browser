/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

export class VeloChromeWebStoreParent extends JSWindowActorParent {
  async receiveMessage(message) {
    const win = this.browsingContext?.topChromeWindow;
    const bridge = win?.gVeloChromeWebStore;
    if (!bridge) {
      return { ok: false, error: "Chrome Web Store bridge unavailable" };
    }

    switch (message.name) {
      case "VeloChromeWebStore:GetStatus":
        return await bridge.getInstalledCwsStatus(message.data?.extId);

      case "VeloChromeWebStore:Install":
        try {
          return await bridge.installFromCWS(
            message.data?.extId || message.data?.url,
            win
          );
        } catch (e) {
          return { ok: false, error: e?.message || String(e) };
        }

      case "VeloChromeWebStore:Uninstall":
        return await bridge.uninstallCwsAddon(message.data?.addonId, win);

      case "VeloChromeWebStore:OpenSidebar":
        win?.gVeloExtensionSidebar?.openAddonInSidebar?.(message.data?.addonId);
        return true;

      default:
        return null;
    }
  }
}
