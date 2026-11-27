# Velo Hydrogen Mode — Helium Integration Guide

## Architecture
- **Built-in Velo Hydrogen (Gecko-Helium)**: Implemented in [`ZenHydrogenMode.mjs`](src/zen/common/ZenHydrogenMode.mjs), [`ZenPreloadedScripts.js`](src/zen/common/ZenPreloadedScripts.js), [`ZenStartup.mjs`](src/zen/common/ZenStartup.mjs), [`ZenWelcome.mjs`](src/zen/common/ZenWelcome.mjs), and [`zen-folders.css`](src/zen/folders/zen-folders.css). Skips 7 heavy optional Zen modules (`~220.6 KB` JS) at startup while preserving **Favorites**, **Pinned Tabs**, and **Spaces**, applies Helium's tonal Indigo/Neutral color system, centered minimal URL bar, `!bangs`, Global Privacy Control / DNT, 2-minute idle tab hibernation, and Hydrogen tab context menu items.
- **Access & Discovery (Strict Setup Gating)**: Hydrogen Mode is **not** in the Velo Control Panel (`⌥⇧P`). Users opt in during initial setup (`ZenWelcome.mjs`) or anytime via the native **Setup → Hydrogen Mode Setup…** menu item in the macOS Menu Bar.
- **Velo-Branded Helium Chromium Source (`hydrogen-helium/`)**: Contains the full upstream Helium repository (preserving GPL-3.0 `LICENSE` & `LICENSE.ungoogled_chromium`) plus custom patches in `hydrogen-helium/patches/velo-hydrogen/`:
  - `velo-hydrogen-branding.patch`: Rebrands Helium as **Velo Hydrogen** (`NOS Creative`, `com.noscreative.velo.hydrogen`).
  - `velo-hydrogen-favorites-spaces-pins.patch`: Adds `velo.hydrogen.favorites`, `velo.hydrogen.spaces`, and `velo.hydrogen.active_space` prefs on top of Helium's persistent pins service.

## Dual-Engine Setup Steps
1. To use built-in **Velo Hydrogen (Gecko-Helium)**: open **Setup → Hydrogen Mode Setup…** in the macOS Menu Bar (or select it on initial launch in Welcome Setup) and enable **Enable Velo Hydrogen Mode**.
2. To compile & attach the standalone **Velo Hydrogen Chromium Engine**:
   ```bash
   CHROMIUM_SRC=/path/to/chromium/src ./hydrogen-helium/scripts/build-velo-hydrogen.sh
   ```
   Then choose **Setup → Launch Velo Hydrogen (Chromium)…** from Velo's Menu Bar (auto-detects `/Applications/Velo Hydrogen.app`, `/Applications/Helium.app`, or a custom `.app` path).
