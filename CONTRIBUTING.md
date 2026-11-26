# Contributing to Velo

Thanks for helping build **Velo**!

## Prerequisites

- **Rust** (`stable` toolchain, `cargo`) for `src/zen/native-engine`
- **Node.js** (for syntax checks `node --check`)
- **Python 3** (for Marionette / benchmark scripts)

## Building the Rust Engine

```bash
cd src/zen/native-engine
cargo test --release
cargo build --release --lib
cargo build --release --bin zen-ai-organizer
```

## Code Style & Checks

1. Run `node --check` on any modified `.mjs` / `.js` files.
2. Run `cargo test --release` in `src/zen/native-engine` if you touch Rust code.
3. Keep all existing features intact (Spaces, Favorites, >12 pinned tabs, loyal group organization, Contract All, Control Panel, and Turbo Mode).

## Submitting a Pull Request

1. Fork the repository and create a feature branch (`git checkout -b feat/my-feature`).
2. Commit your changes with clear, concise messages.
3. Open a Pull Request describing what changed and how you tested it.
