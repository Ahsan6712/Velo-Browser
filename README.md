# Velo Browser (`v1.0.0`)

**Velo** is a high-speed, distraction-free macOS browser built for pros by **NOS Creative**—combining a 10-module zero-dependency **Rust Fast Engine** (`zen_fast_engine`), the **CORE** Chrome Web Store bridge (`velo-cws-bridge`), ultra-light **Hydrogen Mode**, live **Horizontal Tabs**, native Liquid Glass styling, Chrome-style & Grid Tab Groups, and tuned Gecko performance.

## What's New in `v1.0.0`

- **Final `v1.0.0` Stability & Cleanup**: Removed broken `1.1.0` imports (`ZenVeloFeatures.mjs`, `openModeSwitcher`, `openVeloGlassHub`), dead `gZenVeloFeatures` hooks, multi-edition updater paths, and unused Setup Modal CSS; bumped About dialog to `1.0.0`.
- **CORE Chrome Web Store Bridge, `chrome.sidePanel` API & Extension Sidebar**: Added `src/zen/core-cws-bridge/` (`crx_parser_low.core`, `velo_cws_bridge.core`), `src/zen/cws/`, `ZenChromeWebStore.mjs`, and `ZenExtensionSidebar.mjs`.
- **Unified UI Cleanup**: Polished Control Panel (`⌥⇧P`) with a 2-column footer action grid, crisp Liquid Glass borders, `#0ea5e9`/`#38bdf8` focus rings, refined Horizontal Tabs spacing, and adaptive light/dark Update Wizard styling.
- **Strict `v1.0.*` Patch Track Filtering (`ZenPatchUpdater.mjs`)**: GitHub patch checks inside `1.0.0` strictly target `v1.0.*` releases so `1.0.0` never pulls `1.1.0` patches.
- **Permanent Startup & Updater Fix (`distribution/policies.json` + `ZenStartup.mjs`)**: Permanently disables Mozilla's background `.mar` updater (`DisableAppUpdate: true`, `AppAutoUpdate: false`, `BackgroundAppUpdate: false`) and automatically purges any stale `~/Library/Caches/Mozilla/updates/Applications/Velo` cache on startup and before patch restarts so Velo never exits on a missing upstream `updater.app`.
- **Menu Bar Update Wizard (`Update` → `Open Velo Update Wizard…`)**: Built-in 3-step `.zip` patch installer & rollback wizard (`Select Patch` → `Review & Verify` → `Install & Restart`) with offline SHA-256 verification and automatic browser relaunch.
- **Hydrogen Mode (`zen.hydrogen.enabled`)**: Helium-inspired ultra-light performance mode that skips loading 7 optional Zen modules (`~220.6 KB` of unused JS: Mods, Glance, Tab Renamer, View Splitter, Emoji Picker, Download Animation, Share Manager) at startup with zero-error Proxy stubs, strips all `backdrop-filter`/blur/shadow/animation overhead for flat minimal chrome, and applies aggressive 2-minute idle tab eviction + privacy defaults (cleanly restored when toggled off).
- **Horizontal Tabs (`zen.tabs.horizontal-mode`)**: Live switch in the Velo Control Panel (`⌥⇧P`) that transforms the sidebar into a sleek `38px` top horizontal tab strip with compact pinned/favorite icon tiles, inline Chrome-style tab group headers, and inline quick controls — works in both Normal and Hydrogen modes with zero restart.

## Rust Fast Engine (`v2`)

Major browser hot paths have been rewritten from JavaScript into safe, zero-dependency **Rust** (`libzen_fast_engine.dylib` via in-process arm64 C-ABI FFI + `zen_fast_engine.wasm`):

| Rust Module (`src/zen/native-engine/src/`) | Subsystem Replaced | Live arm64 Latency |
| --- | --- | --- |
| `organizer.rs` + `matcher.rs` | Aho-Corasick semantic tab classification, registrable brand extraction (`.co.uk`/`.com.au` aware), and loyal folder clustering | **`0.68 ms`** (200 tabs) |
| `search.rs` | Resident multi-token tab & workspace search index | **`14.8 µs`** (200 tabs) |
| `url_engine.rs` | RFC-3986 zero-regex URL parser, tracking-query stripper (`utm_*`, `fbclid`, `gclid`), favorite/pin URL equivalence, and one-click **Dedupe** duplicate-tab detector | **`14.1 µs`** |
| `memory_guard.rs` | Multi-factor working-set idle tab eviction scheduler (protects active Space, active group, pinned/favorite, audio, and PiP tabs) | **`< 25 µs`** |
| `emoji_index.rs` | Resident `1,915`-emoji + `84`-SVG workspace icon search engine (replaces $O(N^2)$ JS filter/find loop) | **`111 µs`** |
| `session_codec.rs` | Zero-JS-object `SessionStore` active-entry extractor, relative-time formatter, and inline-rename whitespace normalizer | **`< 15 µs`** |
| `color_engine.rs` | Perceptual sRGB ↔ OKLab color math & WCAG 2.1 contrast-checked theme token generator | **`< 10 µs`** |
| `crx_bridge.rs` + `json.rs` | Binary `CRX2`/`CRX3` (`Cr24`) header parser and Chrome MV3 → Gecko XPI manifest adapter | **`< 30 µs`** |

## Key Features

- **Rust Native Engine (`zen_fast_engine` v2)**: 12 C-ABI exports + WebAssembly target + standalone `zen-ai-organizer` CLI binary with zero external crate dependencies.
- **Chrome-Style & Grid Tab Groups**: Flush-left Chrome-colored tab group headers with live tab counts, vertical connector bars, and a **Grid Tab Groups** toggle directly in the main tab bar.
- **Velo Control Panel (`⌥⇧P` / `⌥⇧F`)**: Instant Rust-indexed tab search across all Spaces, quick actions (*Organize Tabs*, *Contract All*, *Dedupe*, *Favorite*), and live toggles.
- **Spaces & Space-Specific Favorites**: Dedicated Spaces with gesture switching and Favorites that show a one-click return-to-original-URL button on navigation.
- **Turbo Performance Mode**: Aggressive SpiderMonkey JIT/GC tuning, WebRender GPU compositing, HTTP/3 0-RTT + Apple Fast UDP datapath, and native tracker blocking.

## Building the Rust Engine

```bash
cd src/zen/native-engine
cargo test --release
cargo build --release --lib --bins
cargo build --release --lib --target wasm32-unknown-unknown
```

## License

Mozilla Public License 2.0 ([LICENSE](LICENSE)).
