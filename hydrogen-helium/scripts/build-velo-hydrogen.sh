#!/usr/bin/env bash
# Build script for Velo Hydrogen (Chromium-based Helium fork with Velo branding,
# Favorites, Pinned Tabs, and Spaces patches).
# Usage: CHROMIUM_SRC=/path/to/chromium/src ./build-velo-hydrogen.sh [out_dir]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HELIUM_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="${1:-${CHROMIUM_SRC:-$HOME/chromium/src}/out/VeloHydrogen}"

if [[ -z "${CHROMIUM_SRC:-}" ]] || [[ ! -d "$CHROMIUM_SRC/.git" && ! -d "$CHROMIUM_SRC/chrome" ]]; then
  echo "Set CHROMIUM_SRC to an extracted Chromium $(cat "$HELIUM_ROOT/chromium_version.txt") source tree."
  echo "Patch series ready at: $HELIUM_ROOT/patches/series (includes patches/velo-hydrogen/*)."
  exit 1
fi

export QUILT_PATCHES="$HELIUM_ROOT/patches"
export QUILT_SERIES="series"

echo "Applying Velo Hydrogen + Helium patches in $CHROMIUM_SRC..."
pushd "$CHROMIUM_SRC" >/dev/null
quilt push -a

cp "$HELIUM_ROOT/resources/branding/velo_hydrogen_icon.png" \
   "$CHROMIUM_SRC/chrome/app/theme/chromium/mac/app.icns.png" 2>/dev/null || true

gn gen "$OUT_DIR" --args='is_official_build=true is_debug=false symbol_level=0 enable_nacl=false proprietary_codecs=true ffmpeg_branding="Chrome"'
autoninja -C "$OUT_DIR" chrome

if [[ -d "$OUT_DIR/Velo Hydrogen.app" ]]; then
  cp -R "$OUT_DIR/Velo Hydrogen.app" "/Applications/Velo Hydrogen.app"
  echo "Installed /Applications/Velo Hydrogen.app"
fi
popd >/dev/null
