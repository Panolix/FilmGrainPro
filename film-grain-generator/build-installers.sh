#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR" || exit 1

if [ "$(uname -s)" = "Darwin" ] && [ "$(uname -m)" != "arm64" ] && [ "${ALLOW_INTEL_MAC_BUILD:-0}" != "1" ]; then
    echo "Intel Mac builds are no longer supported. Only Apple Silicon (arm64) macOS builds are produced." >&2
    echo "Set ALLOW_INTEL_MAC_BUILD=1 only if you understand this is unsupported." >&2
    exit 1
fi

echo "FilmGrainPro - Building Installers"
echo "=================================="
echo ""

# Clean previous builds
echo "Cleaning previous builds..."
rm -rf src-tauri/target/release/bundle release-assets
npm run clean 2>/dev/null || true

# Install dependencies
echo "Installing dependencies..."
if ! npm ci; then
    npm install
fi

# Build for current platform (Windows uses per-user NSIS only)
echo "Building installer for current platform..."
npm run tauri build

# Replace the DMG volume icon with a rounded-corner version so the mounted
# installer icon matches the app icon instead of showing hard square edges
if [ "$(uname -s)" = "Darwin" ]; then
    echo "Fixing DMG volume icons..."
    shopt -s nullglob
    DMGS=(src-tauri/target/release/bundle/dmg/*.dmg src-tauri/target/*/release/bundle/dmg/*.dmg)
    shopt -u nullglob
    if [ ${#DMGS[@]} -gt 0 ]; then
        for dmg in "${DMGS[@]}"; do
            bash "$SCRIPT_DIR/scripts/fix-dmg-volume-icon.sh" "$dmg"
        done
    fi
fi

echo ""
echo "Build complete!"
echo ""
echo "Installers created in:"
echo "   src-tauri/target/release/bundle/"
echo ""

# Show what was built
if [ -d "src-tauri/target/release/bundle" ]; then
    echo "Generated files:"
    find src-tauri/target/release/bundle \( -name "*.dmg" -o -name "*.exe" -o -name "*.deb" -o -name "*.AppImage" -o -name "*.rpm" \) | while read -r file; do
        size=$(du -h "$file" | cut -f1)
        echo "   $(basename "$file") ($size)"
    done
fi

case "$(uname -s)" in
    MINGW*|MSYS*)
        echo ""
        echo "For the canonical Windows release asset and SHA256SUMS.txt, run: npm run release:windows"
        ;;
esac
