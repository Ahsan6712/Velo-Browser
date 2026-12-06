# Velo Browser (`v1.1.0-Beta 1`)

**Velo** is a unified, low-RAM macOS browser built by **NOS Creative**—combining **three built-in browser modes** inside a single `Velo.app` bundle, a zero-dependency **Rust core (`velo-core`)**, a native macOS **Software Update** experience, and the **Rust Fast Engine** (`zen_fast_engine`).

## What's New in `v1.1.0-Beta 1`

- **One Unified App (`Velo.app`)**: Consolidated Velo Pro, Velo Fast, and Velo Light into a single macOS application. A one-time **Welcome to Velo** setup screen (`velo-launcher`) lets you pick your default mode, and you can switch modes anytime from **Menu Bar → Update → Switch Velo Mode (Pro / Fast / Light)…**:
  - **Velo Pro** *(Mozilla Gecko)* — Full Zen workspace/sidebar experience with Liquid Glass, Horizontal Tabs, Chrome-style & Grid Tab Groups, and `zen_fast_engine`.
  - **Velo Fast** *(Chromium)* — High-speed Chromium engine with `velo-core` ad & tracker shield and capped renderer/cache memory limits.
  - **Velo Light** *(macOS WebKit in pure Rust)* — Ultra-light native WebKit shell powered by `velo-core`.
- **Native macOS Software Update UI**: Redesigned the update dialog across Velo Pro (`ZenPatchUpdater.mjs`) and `velo-updater` to match native macOS Software Update sheets with structured release notes, collapsible URL disclosure, SHA-256 verification, and 1-click rollback.
- **Low-RAM Tuning & Full Bug Sweep**:
  - Disabled background ML/ONNX workers, capped Gecko content processes, and added a 90-second active idle-tab memory guard (`ZenStartup.mjs`, `defaults/preferences/firefox.js`).
  - Fixed `WKContentRuleList` and `WKWebView` leaks, cross-host Curtain CSS leakage, and added a standard `Edit` menu in `velo-light`.
  - Moved network/unzip/patch/rollback operations off the main thread in `velo-updater`, fixed `/tmp` extract leaks and `startupCache` paths in `velo-core`, and guarded `ZenUpdates.mjs` window sweep animations.

## Building the `velo-rust` Workspace

```bash
cd velo-rust
cargo test --release -p velo-core
cargo build --release -p velo-launcher -p velo-light -p velo-updater -p velo-fast
```

## License

Mozilla Public License 2.0 ([LICENSE](LICENSE)).
