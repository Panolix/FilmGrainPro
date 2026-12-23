# FilmGrainPro v1.1.0

## Highlights

- **Unified Windows installer (Inno Setup 6):** Migrated from NSIS to the shared per-user Inno Setup modern wizard (`{localappdata}\Programs\FilmGrainPro`) with bundled offline Microsoft Edge WebView2 runtime.
- **Clean upgrades with no duplicate installs:** Setup stops running `FilmGrainPro.exe` / legacy `film-grain-generator.exe`, silently uninstalls previous NSIS (`FilmGrainPro` and legacy `Film Grain Generator`) or WiX MSI installations, and cleans up legacy publisher registry keys and shortcuts.
- **Hardened macOS DMG volume icon:** `fix-dmg-volume-icon.sh` now fails loudly if `SetFile`/`GetFileInfo` are missing and verifies `.VolumeIcon.icns`, creator code `icnC`, and custom-icon flag `C` on the finished DMG.
- **Standardized release asset naming:**
  - Windows x64: `FilmGrainPro-1.1.0-windows-x64-setup.exe`
  - macOS (Apple Silicon): `FilmGrainPro-1.1.0-macos-arm64.dmg`
  - Linux x64 (Debian/Ubuntu): `FilmGrainPro-1.1.0-linux-amd64.deb`
- **Workflow inputs:** `auto-release.yml` and `createInstaller.yml` now accept versions with or without a leading `v`.
