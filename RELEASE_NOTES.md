# FilmGrainPro v2.3.9

Comprehensive audit fixes, packaging improvements and a macOS Apple Silicon release.

## Highlights

- **Fixed composite export quality:** grain resizing now uses premultiplied alpha (no dark/desaturated grain edges), EXIF orientation is applied before compositing, transparent PNG regions keep grain, and the optional Background Response is applied to composite export so output matches the preview.
- **Fixed image upload preview:** uploading an image switches the preview to the uploaded image immediately and regenerates only once.
- **Faster, lighter rendering:** the generated frame crosses IPC as compact binary data instead of a huge JSON integer array; saves write directly from a bounded native frame store; renders use lower-memory flat pixel lists, run in a blocking worker pool, and cancel superseded generations.
- **More accurate film model data:** Kodak Vision3 and CineStill colour-negative stocks now use a dedicated motion-picture-negative scale and label; Ektar PGI range includes 24; Pan F no longer receives a 3-stop push latitude; CineStill 400D has sourced push data; halation uses the sourced soft/strong intensity; film tints are deterministic with per-grain variation.
- **Canvas and saving fixes:** canvas sizing preserves aspect ratio for any image (including panoramas), slider labels match actual dimensions, saves use the exact rendered frame, filenames are validated/sanitised, and existing files are never overwritten.
- **Security hardening:** added a Content-Security-Policy, validated all grain parameters, capped uploaded-image size/format, removed the unused shell plugin, and restricted save paths to Downloads `.png` files.
- **Windows installer fixes:** corrected legacy WiX/MSI detection (which previously skipped real MSI installs and misidentified old NSIS installs), fixed Start Menu shortcuts when upgrading from older releases, normalised legacy MSI uninstall commands, and bundled Microsoft's WebView2 offline installer so the installer works without an internet connection.
- **macOS is now Apple Silicon (arm64) only:** new releases ship `FilmGrainPro_<version>_aarch64.dmg`. Intel Macs can continue using v2.3.8. The macOS app bundle is now ad-hoc signed, so Gatekeeper no longer reports the app as damaged; first launch still requires normal approval for an unnotarized app.
- **Dependency refresh:** Tauri 2.13.1, image 0.25.10 (trimmed to BMP/GIF/JPEG/PNG/WebP support), rand 0.8.8, rayon 1.12.0, dirs 7.0.0, base64 0.23.1, Vite 8.4.4, ESLint 10, Vitest 4; unused `tauri-plugin-shell` removed.
- **CI and release reliability:** added PR/push CI (frontend lint/tests/build/audit, Rust tests/clippy/audit, Python tools/data validation), pinned all GitHub Actions to commit SHAs, and changed releases to draft-first with an all-asset `SHA256SUMS.txt` generated before publishing.

## Verification

- 34 Rust unit tests, 14 frontend unit tests, ESLint, Clippy (`-D warnings`), Ruff, Bandit, Vulture, Pyright, `cargo audit`, `npm audit`, gitleaks and AuditKit all pass locally.
- AuditKit standard run: 0 findings, 10/10 tools complete.

## Notes

- Windows installers and the macOS app are not code-signed with paid certificates, so SmartScreen/Gatekeeper warnings are expected. Verify every asset against the release's `SHA256SUMS.txt` (Windows, macOS and Linux assets are all listed).
- On macOS, move `FilmGrainPro.app` to `/Applications` and approve it in **System Settings → Privacy & Security → Open Anyway** if Gatekeeper prompts. If your browser still blocks it as damaged, run `xattr -cr /Applications/FilmGrainPro.app` once.
- Linux `.deb`/`.rpm` packages declare their WebKitGTK/GTK runtime dependencies; AppImages may require FUSE.
