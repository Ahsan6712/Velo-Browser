# Velo Normal & Velo Hydrogen Integration Guide

## Architecture
- **Velo Normal (Gecko Engine)**: Standard Velo browser experience on Mozilla Gecko with Liquid Glass, 10-module Rust Fast Engine (`libzen_fast_engine` v2), Spaces, Favorites, Pinned Tabs, and Horizontal Tabs. All Gecko "Hydrogen Mode" overrides have been removed.
- **Velo Hydrogen (Chromium Engine)**: Standalone Chromium-based browser (`hydrogen-helium/`, derived from `imputnet/helium`), rebranded as **Velo Hydrogen** (`NOS Creative`, `com.noscreative.velo.hydrogen`) across both `/Applications/Velo Hydrogen.app` (`InfoPlist.strings`, `locale.pak`) and the `hydrogen-helium/` source tree (`i18n/translations/*.json`, `patches/helium/`, `patches/velo-hydrogen/`).
- **Setup Chooser Only**: Choosing between **Velo Normal** and **Velo Hydrogen** lives exclusively in Initial Setup ([`ZenWelcome.mjs`](src/zen/welcome/ZenWelcome.mjs)) and the macOS Menu Bar **Setup** menu ([`ZenHydrogenMode.mjs`](src/zen/common/ZenHydrogenMode.mjs)).

## Building Velo Hydrogen from Source
```bash
CHROMIUM_SRC=/path/to/chromium/src ./hydrogen-helium/scripts/build-velo-hydrogen.sh
```
