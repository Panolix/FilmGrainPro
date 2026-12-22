# FilmGrainPro v1.0.1

Maintenance and code-organization release.

## Changed
- Split `film-grain-generator/src-tauri/src/main.rs` into focused `data.rs`, `export.rs`, and `main_tests.rs` modules with no behavior or output changes.
- Added `rustfmt` / `cargo fmt --check` to CI, formatted the Rust backend, added a CI badge and Contributing section to `README.md`, and removed unreferenced `icon.iconset/` PNGs.
- Restored auto-generated Tauri schema files to match `v1.0.0`.
- No grain model, rendering, UI, or export changes from `v1.0.0`.

## Installers
- Windows x64: `FilmGrainPro-1.0.1-windows-x64-setup.exe`
- macOS (Apple Silicon): `FilmGrainPro_1.0.1_aarch64.dmg`
- Linux x64 (Debian/Ubuntu): `FilmGrainPro_1.0.1_amd64.deb`

Builds are unsigned or ad-hoc signed, so Windows SmartScreen and macOS Gatekeeper may ask for confirmation on first launch. See the README for platform notes.
