# FilmGrainPro v2.3.8

Application icon refresh and macOS icon bundle fix.

## Changed

- **New app icon:** replaced the FilmGrainPro artwork with the new halation-frame design across the full bundled icon set:
  - `film-grain-generator/src-tauri/icons/icon.png` (1024×1024 RGBA master)
  - `icon.icns` and the DMG volume icon `icon_volume.icns` (rebuilt with all 10 macOS icon sizes, 16–1024 px, for crisp Finder, Dock and installer rendering)
  - `icon.ico` (multi-resolution 16–256 px, used by the app, installer and uninstaller)
  - `icon.iconset/` (all 10 macOS iconset sizes), `32x32.png`, `128x128.png`, and `128x128@2x.png`
- **Version:** synchronized to `2.3.8` across `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, and `src-tauri/Cargo.lock`.

## Notes

- Windows installers are not code-signed, so SmartScreen may show an unknown-publisher warning. Download only from this repository's Releases page and verify the asset's SHA-256 hash against `SHA256SUMS.txt`.
