# FilmGrainPro v2.3.7

Packaging, licensing, documentation and release-tooling release. No changes to
grain rendering or the film database beyond regenerated provenance docs.

## Installer & Upgrades

- Windows releases now ship a **per-user NSIS `.exe` installer only** (no MSI),
  with the app icon for installer/uninstaller, the license page enabled,
  publisher `Panagiotis Smponias`, homepage/ARP URLs, a Start Menu folder
  `Programs\FilmGrainPro\` containing the app and Uninstall shortcuts, and an
  optional desktop shortcut.
- Clean upgrades from earlier installs: legacy `filmgrain` publisher registry
  keys are migrated, legacy NSIS `Film Grain Generator` and legacy WiX MSI
  installs (`FilmGrainPro` / `Film Grain Generator`) are detected and removed,
  a running legacy `film-grain-generator.exe` is closed, and stale shortcuts,
  binaries and registry entries are cleaned up.
- Standardized Windows release asset naming:
  `FilmGrainPro-<version>-windows-x64-setup.exe` plus `SHA256SUMS.txt`.

## Licensing & Metadata

- Standardized copyright notices to `© 2025-2026 Panagiotis Smponias` in
  `LICENSE`, `NOTICE` and the app metadata (upstream Inter OFL license text
  unchanged).
- Added `THIRD_PARTY_LICENSES.md` and bundled `LICENSE`, `NOTICE`,
  `COMMERCIAL.md`, `CLA.md`, `THIRD_PARTY_LICENSES.md` and the Inter font
  license under `resources/licenses/` in the installer.
- Added full metadata to `package.json` and `Cargo.toml`, committed
  `package-lock.json`, and added `sync-version.mjs` plus `release-assets.mjs`.

## Documentation & Tooling

- README: added Installation (Windows SmartScreen + `SHA256SUMS.txt`, macOS
  Gatekeeper), Building from source, Releases and Documentation sections;
  corrected feature claims and documentation paths; removed the broken
  Discussions link.
- Regenerated data coverage docs from the current 21/37 manufacturer-datasheet
  granularity data and synced the data generator scripts.
- Updated estimation, measurement and simulation-model docs; consolidated
  superseded audits/history into `docs/HISTORY.md` and removed the stale
  standalone `data_audit.md`.
- Updated build helper scripts for NSIS, and fixed both GitHub workflows
  (NSIS-only Windows build, canonical asset/checksum upload, no duplicate
  triggers, `sync-version` in Auto Release).
- Upgraded the Tauri stack to 2.13.x / `tauri-build` 2.8.x /
  `tauri-plugin-shell` 2.6.0 for the canonical NSIS configuration support.
