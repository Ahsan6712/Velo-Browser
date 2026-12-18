# Velo Browser (`v1.1.0-Beta 2`)

**Velo** is a unified, low-RAM macOS browser built by **NOS Creative**—combining **three built-in browser modes** inside a single `Velo.app` bundle, a **CORE (`#HIGH`/`#LOW`)** native engine & tooling stack (with `velo-core` shared library, `velo-launcher`, `velo-fast`, `zen_fast_engine`, `zen-ai-organizer`, and `ffprefs`), and a native macOS **Software Update** experience.

## What's New in `v1.1.0-Beta 2`

- **Migrated C, Standalone Python, and Core Rust Components to CORE (`.core`)**:
  - Replaced `ZenSwiftUIEngineInit.c` with `src/zen/urlbar/ZenSwiftUIEngineInit.core` (`Constructor Action`, compiled with `corec build --object`).
  - Replaced all 15 standalone Python build/utility scripts with native CORE binaries (`scripts/*.core`, `scripts/bin/*`).
  - Replaced `libvelo_core.dylib` (3/3 C-ABI exports), `libzen_fast_engine.dylib` (16/16 C-ABI exports), `velo-launcher` (unified Pro/Fast/Light launcher with `Sys.ExecReplace` and Objective-C `--self-test`), `velo-fast` (Chromium DataPack v5 `.pak` binary rebrander), `zen-ai-organizer`, and `ffprefs` with CORE native builds.
  - Kept `velo-light` and `velo-updater` (plus `velo-core` `rlib`) in Rust for multi-arity/struct-by-value Objective-C AppKit/WKWebView GUIs.
- **Verified Across All Modes**:
  - `velo-launcher --self-test` (`LAUNCHER_SELF_TEST_OK`) and `codesign --verify /Applications/Velo.app` passed.
  - Velo Pro (Gecko), Velo Fast (Chromium), and Velo Light (WebKit) all launch and pass verification cleanly via the CORE launcher.
  - All 19 C-ABI exports across `libvelo_core.dylib` and `libzen_fast_engine.dylib` verified live via `dlopen`/`ctypes`.

## Building

- **Remaining Rust GUI workspace (`velo-light`, `velo-updater`):**
  ```bash
  cd velo-rust
  cargo build --release -p velo-light -p velo-updater
  ```
- **CORE native artifacts:**
  ```bash
  corec build --shared velo-rust/crates/velo-core/velo_core.core -o velo-rust/crates/velo-core/libvelo_core.dylib
  corec build --shared src/zen/native-engine/zen_fast_engine.core -o src/zen/native-engine/libzen_fast_engine.dylib
  corec build --link AppKit --link WebKit --link Foundation velo-rust/crates/velo-launcher/velo_launcher.core -o velo-rust/crates/velo-launcher/velo-launcher
  corec build velo-rust/crates/velo-fast/velo_fast.core -o velo-rust/crates/velo-fast/velo-fast
  corec build src/zen/native-engine/zen_ai_organizer.core -o src/zen/native-engine/zen-ai-organizer
  ```

## License

Mozilla Public License 2.0 ([LICENSE](LICENSE)).
