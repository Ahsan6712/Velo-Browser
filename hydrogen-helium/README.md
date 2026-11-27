<div align="center">
    <img src="resources/branding/velo_hydrogen_icon.png"
        title="Velo Hydrogen" alt="Velo Hydrogen logo" width="120" />
    <h1>Velo Hydrogen (Chromium Engine)</h1>
    <p>
        Chromium-based Velo Hydrogen browser derived from Helium — lightweight, private, and built alongside Velo Normal (Gecko).
    </p>
</div>

## Overview
**Velo Hydrogen** (`hydrogen-helium/`) is the Chromium-powered sibling browser launched from **Setup → Choose Velo Normal or Velo Hydrogen** in **Velo Browser** (or directly via `/Applications/Velo Hydrogen.app`).

- **Velo Normal** runs on **Mozilla Gecko** with Liquid Glass, Spaces, Favorites, Pinned Tabs, and the 10-module Rust Fast Engine.
- **Velo Hydrogen** runs on **Chromium** (`hydrogen-helium/`), rebranded as **Velo Hydrogen** (`NOS Creative`, `com.noscreative.velo.hydrogen`) with Favorites, Pinned Tabs, and Spaces patches in [`patches/velo-hydrogen/`](patches/velo-hydrogen/).

## Building from Source
```bash
CHROMIUM_SRC=/path/to/chromium/src ./scripts/build-velo-hydrogen.sh
```

## Credits
- **The Chromium Project**
- **[ungoogled-chromium](https://github.com/ungoogled-software/ungoogled-chromium)**
- **[Helium (`imputnet/helium`)](https://github.com/imputnet/helium)** — upstream patchset foundation

## License
Original Helium patches, additions, and Velo Hydrogen modifications remain licensed under **GPL-3.0** ([LICENSE](LICENSE)). Original unmodified ungoogled-chromium code retains its **BSD 3-Clause** license ([LICENSE.ungoogled_chromium](LICENSE.ungoogled_chromium)).
