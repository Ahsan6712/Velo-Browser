# Velo

**Velo** is a high-speed, distraction-free browser built for the **Velo** ecosystem—combining a custom Rust native engine (`zen_fast_engine`), an Arc-inspired vertical sidebar, and tuned Gecko performance.

## Key Features

- **Rust Native Engine (`zen_fast_engine`)**: In-process arm64 shared library (`libzen_fast_engine`) via FFI for sub-millisecond Aho-Corasick tab organization and resident multi-token tab search.
- **Chrome-Style & Grid Tab Groups**: Flush-left Chrome-colored tab group headers with live tab counts, vertical connector bars, and a **Grid Tab Groups** toggle directly in the main tab bar.
- **Spaces & Space-Specific Favorites**: Dedicated Spaces (Personal, Work, School, Focus) with gesture switching and Favorites that show a one-click return-to-original-URL button on navigation.
- **Velo Control Panel (`⌥⇧P` / `⌥⇧F`)**: Instant keyboard-driven tab search across all Spaces, quick actions (*Organize Tabs*, *Contract All*, *Favorite*), and live toggles.
- **Turbo Performance Mode**: Aggressive SpiderMonkey JIT/GC tuning, WebRender GPU compositing, HTTP/3 0-RTT + Apple Fast UDP datapath, native tracker blocking, and zero-overdraw UI containment.

## Repository Structure

```text
src/zen/
├── common/
│   ├── ZenStartup.mjs          # Control Panel, Tab Search, Grid toggle, Turbo attributes
│   ├── ZenFastEngine.sys.mjs   # Process-wide Rust FFI bridge (js-ctypes)
│   └── ZenCustomizableUI.sys.mjs
├── folders/
│   ├── ZenFolders.mjs          # Loyal tab organization & Contract All
│   └── zen-folders.css         # Chrome-style & Main Tab Bar Grid Tab Groups CSS
├── native-engine/              # Rust crate (libzen_fast_engine + zen-ai-organizer + wasm32)
│   ├── Cargo.toml
│   └── src/
└── tabs/
    └── ZenPinnedTabManager.mjs # Space-specific Favorites & return-to-URL button
```

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for local setup, Rust engine builds, and pull request guidelines.

## License

Mozilla Public License 2.0 ([LICENSE](LICENSE)).
