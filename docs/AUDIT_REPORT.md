# FilmGrainPro — Audit & Remediation Report

- **Date:** 2026-12-18
- **Baseline commit:** `3ee3b54` (`main`)
- **Status:** all numbered audit findings (F-01 to F-38) are addressed in the working tree; local verification is green (details below)
- **Tools:** AuditKit (standard mode, 10/10 adapters), `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo audit`, `npm ci`, `npm run lint`, `npm test`, `npm run build`, `npm audit`, Ruff, Bandit, Vulture, Pyright, `validate_data.py`, gitleaks

## Final verification

| Check | Result |
| --- | --- |
| AuditKit standard (`--strict-coverage`) | **0 findings, complete 10/10** (bandit, cargo-audit, clippy, eslint, gitleaks, npm-audit, pyright, ruff, semgrep, vulture) |
| `cargo test --locked` | **34 passed, 0 failed** |
| `cargo clippy --all-targets --workspace --locked -- -D warnings` | clean |
| `cargo audit` | **0 vulnerabilities, 0 warnings** |
| `npm ci && npm run lint && npm test && npm run build` | clean; **14 Vitest tests passed**; Vite 8.4.4 build |
| `npm audit --audit-level=high` | **0 vulnerabilities** |
| Ruff / Bandit / Vulture / Pyright on `tools/` | all clean |
| `validate_data.py` + regenerated docs/data | **37 films, 43 sources, 3 manual curve sets**, cross-file invariants pass |
| Workflow YAML / shell / JS syntax checks | pass |

> Windows and Linux installers were not built on this macOS host. CI now builds them on tags and runs tests/lint/data checks on PRs; run a Windows VM smoke test for fresh install, upgrade from v2.3.6 NSIS, upgrade from v2.3.6 MSI, and uninstall before publishing the next release.

---

## Remediation status by finding

### Rendering, export and preview

| ID | Status | Resolution |
| --- | --- | --- |
| F-01 | **Fixed** | Composite grain resize is now premultiplied (`resize_rgba_premultiplied`) so transparent neighbours no longer darken grain edges. Test: `resize_premultiplied_preserves_colour_on_alpha_edges`. |
| F-02 | **Fixed** | Uploads are decoded with `ImageReader`, orientation-aware `ImageDecoder::orientation()` + `DynamicImage::apply_orientation()`, and strict format/size limits; frontend `accept` and MIME checks restrict to PNG/JPEG/WebP/GIF/BMP. Test: `decode_oriented_image_applies_exif_orientation` with an EXIF Orientation=6 JPEG fixture. |
| F-03 | **Fixed** | Uploading switches the preview to `image` mode (with luminance response) and regenerates once; the duplicate auto-resize regenerate was removed. |
| F-04 | **Fixed** | Canvas sliders use `min=16`, `step=1`; `computeCanvasSize()` preserves aspect ratio for panoramas and never snaps/clamps the long side incorrectly; labels come from sanitised controls. 6 pure JS tests cover standard, small, panorama and extreme cases. |
| F-05 | **Fixed** | The last rendered result `{data,width,height,filmStock,frameId}` is stored atomically; saves use that result/frame id, and preview redraws ignore mismatched data instead of throwing `IndexSizeError`. |
| F-06 | **Fixed** | One coalescing scheduler (`scheduleRegeneration`): slider input debounces 300 ms, change/button/reset/upload cancel pending work and regenerate once. Reset All dispatches one regeneration instead of synthetic input events. |
| F-07 | **Fixed** | `updateFilmInfo` ignores stale responses via token + value check; `FileReader.onerror` and stale upload tokens are handled; static fallback option renamed `Fuji Pro 400H`. |
| F-08 | **Fixed** | Canvas uses `box-sizing: content-box`; fit calculation reserves the 2px border, so “100% — Actual Pixels” maps 1 image pixel to 1 device pixel. |
| F-36 | **Fixed** | `composite_pixel()` implements Porter-Duff source-over with alpha on both base and grain layers; transparent PNG regions now show grain correctly. Tests: `compositing_handles_base_alpha_and_overlay_response`, `composite_images_matches_dimensions`. |
| F-37 | **Fixed** | `backgroundResponse` is passed to `save_composite_image`; Rust applies the same Canvas-compatible overlay response as the preview. UI text updated accordingly; overlay math tested. |

### Performance, security and robustness

| ID | Status | Resolution |
| --- | --- | --- |
| F-09 | **Fixed** | `generate_grain` returns a compact 32-byte binary header + raw RGBA via `tauri::ipc::Response` (JS receives an `ArrayBuffer`; `parseGrainResponse` in `src/utils.js`). Generated frames live in a bounded Rust `FrameStore` keyed by `frameId`; save commands write directly from the store and never send pixel arrays back over IPC. Tests: `ipc_grain_payload_roundtrip`, `frame_store_keeps_recent_frames…`, JS `parseGrainResponse` tests. |
| F-10 | **Fixed** | Parallel chunks now return flat-index pixel lists merged sequentially without row copies/sorts; `apply_pixels_simd_optimized` removed. CPU work runs in `tauri::async_runtime::spawn_blocking`. A generation token cancels superseded runs in grain generation, chunk rendering, fog and merge checks. Test: `superseded_generation_is_cancelled`, `full_generation_blocking_pipeline`. |
| F-11 | **Fixed** | Thread-local colour cache removed. Deterministic per-film base tints are cached globally (`film_base_tints`), while per-grain jitter from `color.json` and colour-layer ±8% variation are sampled per grain. Test: `film_tint_is_deterministic_across_threads_and_varies_per_grain`. |
| F-12 | **Fixed** | Added a restrictive CSP in `tauri.conf.json`; `GrainParams::validate()` bounds/checks all numeric inputs (canvas 16–2048, density 500–5000, contrast 20–100, exposure ±2, age/temperature); uploads are capped (48 MB base64, 16384 px edge, 100 MP) and saved paths are restricted to a single visible `.png` filename with non-overwriting unique names. Tests: `params_validation_rejects_unsafe_inputs`, `sanitize_png_filename_rejects_paths_and_non_png`, `write_png_unique_does_not_overwrite`. |
| F-13 | **Fixed** | Removed dead SIMD/regular/Poisson/pattern code, unreachable shape branches, debug `println!` calls and the 140-line hardcoded fallback block; `GrainParams.background` removed; halation/ISO/type data now consumed from `grain_model.json`; legacy provenance-only files are documented in `SIMULATION_MODEL.md`. |
| F-38 | **Fixed** | `parse_json_cluster_size_range` validates tokens before slicing (malformed strings fall back safely; test added). All JSON caches/film loaders now return `Result` instead of `unwrap_or_default` or silently skipping entries; parse errors propagate. CSP added and the unused shell plugin removed, so no plugin capability ACL is needed; app commands remain local-origin only. |

### Data, model provenance and tooling

| ID | Status | Resolution |
| --- | --- | --- |
| F-14 | **Fixed** | Added `kodak_mp_neg_rms_48um` scale (5.5–7.5) for Vision3/CineStill colour-negative curve reads; `grain_index` and `fmt_graininess` label it “Kodak motion-picture colour negative”. PGI range now 24–48. Tests verify 800T > Velvia 50, 800T > Fuji C200, Portra 800 > 800T, CineStill 50D > Ektar 100, and UI label. |
| F-15 | **Fixed** | `push_latitude_stops` returns 0 when an EI range does not exceed box speed (Pan F 25–50); `push_response` no longer floors latitude to 0.5. Added sourced CineStill 400D push/EI data and corrected Ektachrome E100 push source to E-4000. `build_grain_data.py` synchronises `fixed.json` processing text from push/EI data. Tests cover Pan F, CineStill 400D and ordering. |
| F-16 | **Fixed** | Morphology confidence is `documented_general` (Wikipedia source), halation disabled entries use `confidence: "assumed"`, enabled CineStill entries carry `soft`/`strong` intensity + radius, and clustering is consistently `unverified`/`app_baseline` across data and docs. |
| F-17 | **Fixed** | `estimation_audit.py` rewritten to emit the current `ESTIMATION.md` deterministically (no stale errors section, no signed-size bug, real clustering/halation/push facts); `data_requirements.py` computes the push count and emits current wording. Both outputs are reproducible and checked in CI via `git diff --exit-code`. |
| F-18 | **Fixed** | Added real Ilford datasheet + reciprocity sources, mapped all EI/resolving sources to keys, corrected Ektachrome push source, changed manual-curve sources to catalogue keys, added cycle/top-level methodology references; `build_grain_data.py` and `validate_data.py` reject dangling references. Also corrected Ilford reciprocity factors to the published 2024 values (Pan F 1.33, Delta 100 1.26, Delta 400 1.41, Delta 3200 1.33, FP4 1.26, HP5 1.31). |
| F-19 | **Fixed** | `build_grain_data.py` synchronises `fixed.json` (shape, crystal text, size, processing, halation text, cluster sizes, single_grains) from `grain_model.json`. Halation is consumed from the sourced model (`enabled`, `intensity`, `radius_um`) with soft CineStill 50D/400D and strong 800T; non-CineStill films get none. Tests cover metadata sync and strong/soft/none halation. |
| F-20 | **Fixed** | ISO, film type and emulsion class come from `grain_model.json` instead of name substrings; `get_categorized_film_stocks` uses the sourced emulsion class and sorted `BTreeMap`s. Tests verify all 37 films (Vision3 250D = 250, FP4 = 125, categories/order). |
| F-21 | **Fixed** | `digitize_curve.py`: y-axis is upward-increasing by default (`--no-invert-y` to disable), masked PNG used for single overlay, temp files via `tempfile` and cleaned, PNM header/payload validation, O(n²) set rebuild removed, friendly missing-tool errors, no unused code. `build_grain_data.py`: no `generated` date, no duplicated `RESOLVING`/`rp`, fixed `color_cast` lookup, corrected CineStill 400D anti-halation wording, all Ruff/Bandit/Vulture/Pyright issues cleared (`# nosec` justified for fixed gs/magick argv calls). |

### Build, CI, release and packaging

| ID | Status | Resolution |
| --- | --- | --- |
| F-22 | **Fixed** | Linux CI uses `libayatana-appindicator3-dev`, `libxdo-dev`, `libssl-dev` on Ubuntu 24.04. |
| F-23 | **Fixed** | Release workflow targets `aarch64-apple-darwin` only; README documents Apple Silicon-only assets; `build-installers.sh` refuses Intel Mac builds unless explicitly overridden. |
| F-24 | **Fixed** | Auto-release creates a **draft** release with generated notes written to `RELEASE_NOTES.md` and committed with the bump, passes inputs via `env`, validates SemVer, fails if pushes all fail, targets the bumped commit, and uses concurrency. `createInstaller.yml` keeps the release draft (`releaseDraft: true`); a final `publish` job waits for all matrix builds, writes an all-asset `SHA256SUMS.txt`, uploads it, then publishes (`--latest` or `--prerelease`). |
| F-25 | **Fixed** | Added `.github/workflows/ci.yml` running frontend lint/tests/build/audit, Rust tests/clippy/audit on Linux, Python linters + data/doc reproducibility check. |
| F-26 | **Fixed** | Added `eslint.config.js` (ESLint 10 flat config), Vitest tests for density mapping, canvas sizing, IPC parsing, alpha matte, filenames, upload types and category ordering; `npm run lint` / `npm test` scripts; AuditKit now plans and passes ESLint (10 adapters). |
| F-27 | **Fixed** | Final publish job hashes every release asset (Windows, macOS DMG, Linux packages, etc.) into one `SHA256SUMS.txt`; README states full coverage. |
| F-28 | **Fixed** | `build-installers.sh` uses `set -euo pipefail`, checks installs/builds and guards empty DMG arrays (bash 3.2-safe); `build-installers.bat` changes directory and checks `npm install`; `npm run clean` uses Node `fs.rmSync`. |
| F-29 | **Fixed** | Added `NormalizeMsiUninstallCommand` (lowercase copy, `/I` → `/X`, append `/qn /norestart`) used by both reinstall page and silent preinstall fallback; exit codes 1605/3010 accepted as success. Needs Windows VM validation. |
| F-30 | **Fixed** | All GitHub Actions pinned to full commit SHAs (current major releases); `fix-dmg-volume-icon.sh` refuses signed DMGs unless `ALLOW_SIGNED_DMG=1` (re-sign or override); Node scripts resolve project root via `import.meta.url`; prerelease releases derived from version/tag; README release-notes link made generic; release-notes parser simplified; HISTORY installer pointer updated. |
| F-31 | **Fixed** | NSIS `StrLoc` check now skips only when `$WixMsiexecOffset` is empty (`""`), so real MSI entries (offset `0`) are found and legacy NSIS entries are not misclassified. |
| F-32 | **Fixed** | `NSIS_HOOK_POSTINSTALL` creates the folder app shortcut if missing (with AppUserModelID) so upgrades from pre-2.3.7 releases keep an app shortcut; `/NS` and `/UPDATE` skip shortcut creation. |
| F-33 | **Fixed** | Windows “Read release notes” step uses `shell: bash`, so `releaseBody` is populated correctly. |
| F-34 | **Fixed** | Push retry loop fails the job on exhaustion, no-op dirty-tree pull removed, `target_commitish` pinned to the bumped commit; draft release flow added. |
| F-35 | **Fixed** | Legacy NSIS uninstall runs in place with `/S _?=$FilmGrainProLegacyDir` so `ExecWait` waits before cleanup; a non-zero exit code (or `ExecWait` error) stops the installer with a clear message before any files are changed. |

## Other improvements made

- **Dependency refresh:** Tauri 2.13.1 / tauri-build 2.8.1, serde 1.0.230, serde_json 1.0.157, rand 0.8.8, rayon 1.12.0, dirs 7.0.0, base64 0.23.1, image 0.25.10 with only `bmp/gif/jpeg/png/webp` features (drops AVIF/rav1e/`paste`, resolving the last advisory and cutting build/binary size). Frontend: Vite 8.4.4, ESLint 10.17.0, Vitest 4.1.12, Node engine aligned with all tools (`^20.19.0 || ^22.13.0 || >=24.0.0`). Unused `tauri-plugin-shell` removed.
- **Installer runtime packaging:** Windows NSIS now uses `webviewInstallMode: offlineInstaller` (bundles Microsoft WebView2 standalone installer); README explains that Rust deps, film data, UI and fonts are embedded and no Node/Python/ImageMagick/models are needed at runtime. WebView2 note added to `THIRD_PARTY_LICENSES.md`.
- **macOS bundle integrity:** `bundle.macOS.signingIdentity` is set to `-` so Tauri ad-hoc signs the `.app` bundle (sealing resources). The previous v2.3.8 app bundle was unsigned at bundle level (`codesign --verify` failed; only the linker-signed executable existed), which is what causes Gatekeeper's “damaged” dialog on downloaded copies. The app is still not notarized; first launch requires normal Gatekeeper approval.
- **Secret scanning:** `.gitleaks.toml` allowlists ignored build/dependency output; gitleaks is clean.
- **Tests:** Rust suite expanded 18 → 34; frontend 0 → 14; CI added; PR template checklist updated.
- **Docs:** README updated (macOS arm64-only, self-contained/offline notes, Node engines, canvas 16–2048, checksums); `SIMULATION_MODEL.md`, `ESTIMATION.md`, `DATA_REQUIREMENTS.md`, `SOURCES.md`, `HISTORY.md` aligned with the code/data.

## Remaining operational notes

- **Not executed locally:** Windows NSIS/offline-WebView2 bundling, Linux packaging, DMG icon patch on CI runners, and legacy MSI/NSIS upgrade flows. Workflows now cover builds on tags; verify with a Windows VM smoke test (fresh install, 2.3.6 NSIS upgrade, 2.3.6 MSI upgrade, uninstall) before shipping the next release.
- AuditKit reports from the original audit and final clean run are in `/tmp/auditkit-filmgrainpro/`; no `.audit/` directory or baseline was written into the repository.
- The repository has no committed release-signing keys; macOS/Windows builds remain unsigned as documented in README.
