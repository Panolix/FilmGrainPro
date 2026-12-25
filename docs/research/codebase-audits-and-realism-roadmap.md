# Codebase audits and realism roadmap

- [Legacy v2.3.x remediation](#legacy-remediation) records the project audit of 18 December 2026, before the native rewrite.
- [Native v1.2.0 roadmap](#native-roadmap) preserves the user-supplied audit, mathematical reference and priorities for the rewritten app.

For current implementation status, see the [project handoff](../../HANDOFF.md).

## Legacy remediation

### FilmGrainPro — Audit & Remediation Report

- **Date:** 2026-12-18
- **Baseline commit:** `3ee3b54` (`main`)
- **Status:** all numbered audit findings (F-01 to F-38) are addressed in the working tree; local verification is green (details below)
- **Tools:** AuditKit (standard mode, 10/10 adapters), `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo audit`, `npm ci`, `npm run lint`, `npm test`, `npm run build`, `npm audit`, Ruff, Bandit, Vulture, Pyright, `validate_data.py`, gitleaks

#### Final verification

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

#### Remediation status by finding

##### Rendering, export and preview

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

##### Performance, security and robustness

| ID | Status | Resolution |
| --- | --- | --- |
| F-09 | **Fixed** | `generate_grain` returns a compact 32-byte binary header + raw RGBA via `tauri::ipc::Response` (JS receives an `ArrayBuffer`; `parseGrainResponse` in `src/utils.js`). Generated frames live in a bounded Rust `FrameStore` keyed by `frameId`; save commands write directly from the store and never send pixel arrays back over IPC. Tests: `ipc_grain_payload_roundtrip`, `frame_store_keeps_recent_frames…`, JS `parseGrainResponse` tests. |
| F-10 | **Fixed** | Parallel chunks now return flat-index pixel lists merged sequentially without row copies/sorts; `apply_pixels_simd_optimized` removed. CPU work runs in `tauri::async_runtime::spawn_blocking`. A generation token cancels superseded runs in grain generation, chunk rendering, fog and merge checks. Test: `superseded_generation_is_cancelled`, `full_generation_blocking_pipeline`. |
| F-11 | **Fixed** | Thread-local colour cache removed. Deterministic per-film base tints are cached globally (`film_base_tints`), while per-grain jitter from `color.json` and colour-layer ±8% variation are sampled per grain. Test: `film_tint_is_deterministic_across_threads_and_varies_per_grain`. |
| F-12 | **Fixed** | Added a restrictive CSP in `tauri.conf.json`; `GrainParams::validate()` bounds/checks all numeric inputs (canvas 16–2048, density 500–5000, contrast 20–100, exposure ±2, age/temperature); uploads are capped (48 MB base64, 16384 px edge, 100 MP) and saved paths are restricted to a single visible `.png` filename with non-overwriting unique names. Tests: `params_validation_rejects_unsafe_inputs`, `sanitize_png_filename_rejects_paths_and_non_png`, `write_png_unique_does_not_overwrite`. |
| F-13 | **Fixed** | Removed dead SIMD/regular/Poisson/pattern code, unreachable shape branches, debug `println!` calls and the 140-line hardcoded fallback block; `GrainParams.background` removed; halation/ISO/type data now consumed from `grain_model.json`; legacy provenance-only files are documented in `SIMULATION_MODEL.md`. |
| F-38 | **Fixed** | `parse_json_cluster_size_range` validates tokens before slicing (malformed strings fall back safely; test added). All JSON caches/film loaders now return `Result` instead of `unwrap_or_default` or silently skipping entries; parse errors propagate. CSP added and the unused shell plugin removed, so no plugin capability ACL is needed; app commands remain local-origin only. |

##### Data, model provenance and tooling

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

##### Build, CI, release and packaging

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

#### Other improvements made

- **Dependency refresh:** Tauri 2.13.1 / tauri-build 2.8.1, serde 1.0.230, serde_json 1.0.157, rand 0.8.8, rayon 1.12.0, dirs 7.0.0, base64 0.23.1, image 0.25.10 with only `bmp/gif/jpeg/png/webp` features (drops AVIF/rav1e/`paste`, resolving the last advisory and cutting build/binary size). Frontend: Vite 8.4.4, ESLint 10.17.0, Vitest 4.1.12, Node engine aligned with all tools (`^20.19.0 || ^22.13.0 || >=24.0.0`). Unused `tauri-plugin-shell` removed.
- **Installer runtime packaging:** Windows NSIS now uses `webviewInstallMode: offlineInstaller` (bundles Microsoft WebView2 standalone installer); README explains that Rust deps, film data, UI and fonts are embedded and no Node/Python/ImageMagick/models are needed at runtime. WebView2 note added to `THIRD_PARTY_LICENSES.md`.
- **macOS bundle integrity:** `bundle.macOS.signingIdentity` is set to `-` so Tauri ad-hoc signs the `.app` bundle (sealing resources). The previous v2.3.8 app bundle was unsigned at bundle level (`codesign --verify` failed; only the linker-signed executable existed), which is what causes Gatekeeper's “damaged” dialog on downloaded copies. The app is still not notarized; first launch requires normal Gatekeeper approval.
- **Secret scanning:** `.gitleaks.toml` allowlists ignored build/dependency output; gitleaks is clean.
- **Tests:** Rust suite expanded 18 → 34; frontend 0 → 14; CI added; PR template checklist updated.
- **Docs:** README updated (macOS arm64-only, self-contained/offline notes, Node engines, canvas 16–2048, checksums); `SIMULATION_MODEL.md`, `ESTIMATION.md`, `DATA_REQUIREMENTS.md`, `SOURCES.md`, `HISTORY.md` aligned with the code/data.

#### Remaining operational notes

- **Not executed locally:** Windows NSIS/offline-WebView2 bundling, Linux packaging, DMG icon patch on CI runners, and legacy MSI/NSIS upgrade flows. Workflows now cover builds on tags; verify with a Windows VM smoke test (fresh install, 2.3.6 NSIS upgrade, 2.3.6 MSI upgrade, uninstall) before shipping the next release.
- AuditKit reports from the original audit and final clean run are in `/tmp/auditkit-filmgrainpro/`; no `.audit/` directory or baseline was written into the repository.
- The repository has no committed release-signing keys; macOS/Windows builds remain unsigned as documented in README.


---

## Native roadmap

### FilmGrainPro — Realism Roadmap, Math Reference & Codebase Audit (v1.2.0)

**Date:** 2026-12-24  
**Repository:** `Panolix/FilmGrainPro`  
**Goal:** Bring all 50 film stocks to a uniformly high perceptual realism bar without inventing unverified measurements or requiring manual film scanning.

---

#### 1. Executive Summary: Data Ceiling vs. Engine Upgrades

- **Perceptual Realism (YES, achievable now across all 50 stocks):** Every stock can look convincingly like real scanned 35 mm film by upgrading the shared simulation physics (optical coupling, density-space H&D slope modulation, monotonic non-Gaussian shaping, dye-overlap matrices, and larger-support coarse kernels).
- **1:1 Stock-Specific Fidelity (NO without flat-field scans):** Manufacturers do not publish 2D spatial grain power spectra, measured RGB noise covariance, or matched push/pull series (except Kodak Aerocolor IV). Keeping your `Provenance` labels (`Measured` vs. `Datasheet` vs. `Modelled`) preserves scientific honesty.
- **Recommended Order of Attack:**
  1. **B&W + Color Negative first** (largest share of the 50-stock catalogue; shared positive-polarity density physics).
  2. **Reversal pass second** (dedicated steep-gamma, shadow-heavy inverted-polarity model that upgrades all 8 E-6 slide stocks and unlocks B&W reversal like `Agfa Scala 200x`).

---

#### 2. Current Data Coverage (50 Stocks, v1.2.0)

From `tools/DATA_REQUIREMENTS.md` and `HANDOFF.md`:
- **Datasheet granularity:** 35/50 stocks (Colour slide: 8/8, Colour negative: 19/27, B&W: 8/15).
- **48 µm RMS calibration targets:** 27/50 stocks.
- **Empirical scan spectra (`scan_kernels.json`):** 2 stocks at 3 settings (`Ilford HP5 Plus` +2, `CineStill BwXX` box & +2).
- **Digitized RGB granularity + dye overlap (`dye_response.json`):** 3 `Vision3` stocks (+ 3 `CineStill` proxies).
- **Digitized H&D characteristic curves (`c41_response.json`):** 6 Kodak C-41 stocks (`Ektar 100`, `Gold 200`, `UltraMax 400`, `Portra 160/400/800`).
- **Remaining purely `"estimated"` graininess (6 B&W stocks):** `Fuji Neopan 400`, `Fuji Neopan 1600`, `Ilford Delta 100`, `Ilford Delta 400`, `Ilford Delta 3200`, `Ilford Pan F Plus 50` (note: Delta 100/400 and Pan F Plus already have Schmidt microscope fits in `developer_rms.json`).

##### Verified Manufacturer Sources Found During Research
- **Fomapan 100 Classic:** RMS 13.5, 110 lines/mm (Microphen 20 °C, γ = 0.6, D = 1.0; aperture/density basis still needs primary-sheet confirmation).
- **Fomapan 200 Creative:** RMS 14.0, 110 lines/mm (T-crystal emulsion; same caveat).
- **Fomapan 400 Action:** RMS 17.5, 90 lines/mm (same caveat).
- **Fujichrome Provia 100F (RDP III):** RMS 8; resolving power 60 lines/mm (1.6:1), 140 lines/mm (1000:1).
- **Fujichrome Velvia 50 (RVP 50):** RMS 9 (48 µm, net D = 1.0); 80 lines/mm (1.6:1), 160 lines/mm (1000:1).
- **Fujicolor Superia X-TRA 400 / 800:** RMS 4 / 5 (48 µm, net D = 1.0); archived Fujifilm Professional Data Guide contains full H&D, spectral dye-density, and MTF plots.
- **Ilford Delta 100 & Delta 400:** Official Ilford technical sheets contain full H&D characteristic curves (ID-11 stock, G-bar = 0.62 for Delta 400) and contrast-vs-time graphs.
- **Kodak Vision3 500T:** Resolving power 32 lines/mm (TOC 1.6:1), 100 lines/mm (TOC 1000:1).

---

#### 3. Mathematical Upgrades (No Unpublished Data Required)

##### A. Local H&D Slope (γ) Modulation (Verified on `c41_response.json`)
Computing central differences $\gamma(\log H) = dD / d\log H$ directly from your existing `c41_response.json` reveals real physical behavior:
- **Portra 400 at -4 EV (deep shadow):** $\gamma_R = 0.177$, $\gamma_G = 0.211$, $\gamma_B = 0.410$ (Blue layer is ~2× steeper than Red/Green in the toe, explaining real Portra shadow grain).
- **Portra 400 vs. Ektar 100:** Portra 400 stays flat (`1.00–1.03`) from -2 EV to +3 EV, while Ektar 100 rolls off faster in deep shadows (`0.297` vs `0.384`) and bright highlights (`0.922` vs `1.009`).

**Drop-in Rust helper for `simulation/layers.rs`:**
```rust
impl Chart {
    pub(super) fn gamma(&self, tone: f32) -> [f32; 3] {
        let log_h = (linear(tone) / 0.18).max(1e-6).log10();
        let last = self.rgb.len() - 1;
        let u = ((log_h - self.first_log_h) * 10.).clamp(0., last as f32);
        let i = u as usize;
        let lo = i.saturating_sub(1);
        let hi = (i + 1).min(last);
        let span = (hi - lo) as f32 * 0.1;
        std::array::from_fn(|ch| ((self.rgb[hi][ch] - self.rgb[lo][ch]) / span).max(0.05))
    }

    pub(super) fn gamma_ratio(&self, tone: f32) -> [f32; 3] {
        let g = self.gamma(tone);
        let g0 = self.gamma(srgb(0.18));
        std::array::from_fn(|ch| (g[ch] / g0[ch].max(0.05)).clamp(0.15, 1.5))
    }
}
```

For stocks without digitized H&D curves, use a class-parameterized logistic slope fallback:
- **B&W Negative:** $\gamma_0 = 0.62$, $D_{\max} - D_{\min} = 2.3$
- **Color Negative:** $\gamma_0 = 0.58$, $D_{\max} - D_{\min} = 2.2$
- **Color Slide (E-6):** $\gamma_0 = 2.0$, $D_{\max} - D_{\min} = 3.4$ (inverted polarity)

##### B. Monotonic Non-Gaussian Shaping (SHASH)
Replace the cubic Hermite expansion `z + skew*(z^2 - 1) + tail*z*(z^2 - 3)` (which can fold back at extreme `z`) with the strictly monotonic **Sinh-Arcsinh (SHASH)** transform:
$$y = \sinh(\delta \cdot \operatorname{asinh}(z) - \epsilon)$$
Normalize $y$ by its precomputed variance so 48 µm RMS calibration stays exact.

##### C. Class-Level Spectral Dye-Overlap Matrices
Replace the hardcoded `COMMON = 0.8 / INDEPENDENT = 0.6` (`0.64` correlation) for non-VISION3 color stocks with a 3×3 cyan/magenta/yellow dye-absorption matrix (labeled `derived_from_spectral_model`) plus slight per-layer spatial scale offsets in `cloud_spectrum` (Blue slightly coarser, Red slightly softer from emulsion depth).

##### D. Engine-Level Optical & Morphological Upgrades
1. **Optical Coupling (Emulsion MTF + Shared Scanner PSF):** Pre-soften the underlying photo slightly by emulsion depth (strongest in Red) before grain synthesis, and apply a tiny shared post-composite scanner PSF so image and grain live on the same optical plane.
2. **Unclip Coarse Kernels:** Expand `SIDE = 7` to `11` (or separable 2-Gaussian IIR) so `SCALES[0] = 1.5` clusters and `optics()` aren't truncated.
3. **GPU Boolean / Shot-Noise Mode (`wgpu`):** Port the Newson et al. (2017) disc model in `stochastic_grain.rs` to `wgpu` compute shaders for real-time discrete crystal/dye-cloud morphology at 100% zoom.
4. **Development Adjacency Effects (Acutance):** Couple subtle micro-contrast edge acutance to `scan.developer` (`Rodinal` > `D-76` > `XTOL`).

---

#### 4. Codebase Audit — Batch 1 (Completed)

| File | Current Strength | Actionable Improvements |
| :--- | :--- | :--- |
| `src-tauri/src/simulation.rs` | Film-plane micron pitch, 48 µm `aperture_gain`, stationary `Resampled<C>` + `fast_white`, Aerocolor measured push series. | Expand `SIDE = 7` for coarse clusters; add optional emulsion MTF + shared post-composite scanner PSF; replace hardcoded `0.64` RGB correlation. |
| `src-tauri/src/simulation/layers.rs` | Clean 3-population variance-preserving mix; uses `c41_response.json`. | Add `Chart::gamma_ratio(tone)` for tone-dependent modulation; swap cubic Hermite `Mix::shape` for monotonic SHASH; add dedicated reversal H&D curve for E-6 / B&W reversal. |
| `src-tauri/src/simulation/halation.rs` | Linear-light dual-Gaussian scatter with local emission subtraction. | Solid as-is; keep labelled as modelled until an independent CineStill halo PSF is measured. |
| `src-tauri/src/stochastic_grain.rs` | Clean Newson et al. (2017) Boolean reference model. | Currently `#[cfg(test)]` only; candidate for a `wgpu` compute shader "High-Accuracy / Print" mode. |
| `src-tauri/src/studio.rs` | 16-bit `Photo` cache, `AtomicU32` cancellation, symmetric `FilterType::Triangle` Fit preview, exact crop/export parity. | Very clean; no realism blockers. |
| `src-tauri/src/data.rs` | Strongly typed `GrainModel` + `OnceLock` caching. | **Missing field:** `GrainModel` does not yet deserialize `resolving_power_lines_mm` (needed for MTF coupling). Also parses `fixed.json` and `grain_model.json` twice (typed + raw `Value`). |

---

#### 5. Codebase Audit — Batch 2 (`main.rs` & `export.rs`)

| File | Current Strength | Actionable Improvements |
| :--- | :--- | :--- |
| `src-tauri/src/main.rs` | Clean `FGP1` binary IPC protocol, `AtomicU32` cancellation, Thomas (Neyman-Scott) clustering, premultiplied `blur_rgba`. | **Bug:** `grain_index()` normalizes `fuji_colneg_rms_48um` and `agfa_colneg_rms_48um` to `(3.0, 5.0)`, which silently clamps `Fuji Natura 1600` (RMS 7.0) and `Agfa Aviphot X100` (RMS 6.0) to `1.0` alongside `Superia 800` (RMS 5.0) — widen upper bound to `7.0` or `8.0`. Differentiate `push_response()` slightly by `morphology.family` (cubic vs. tabular). Parallelize `blur_rgba()` with `rayon`. |
| `src-tauri/src/export.rs` | Strict path-traversal rejection (`sanitize_png_filename`), atomic non-overwriting writes (`create_new(true)`), EXIF orientation handling, 100 MP / 512 MiB limits, premultiplied Lanczos3 resizing. | Parallelize `composite_images()` with `rayon` for large 24–100 MP overlay composites. Remove legacy `#[cfg(test)] apply_composite_halation()` once no longer needed for regression tests. |

---

#### 6. Codebase Audit — Batch 3 (`main.js`)

| File | Current Strength | Actionable Improvements |
| :--- | :--- | :--- |
| `film-grain-generator/main.js` | Lightweight vanilla JS, request-ID staleness guards, debounced sliders, accessible click-to-edit numeric values, clear Left/Right provenance cards. | Replace hardcoded `/^CineStill (50D|400D|800T)$/` regex for `halo` enablement with backend stock metadata (`halation.enabled`). Replace `<optgroup>` label check for `cloudControl` with `emulsion_type` (`color_neg` / `color_rev`). Replace blocking `alert()` calls in `save()` / `open()` with a non-blocking status toast inside `#previewViewport`. |

---

#### 7. Codebase Audit — Batch 4 (`tools/SIMULATION_MODEL.md` & Data Pipeline)

| File / Tool | Current Strength | Actionable Improvements |
| :--- | :--- | :--- |
| `tools/SIMULATION_MODEL.md`, `tools/digitize_curve.py`, `tools/build_dye_response.py` | Existing Ghostscript + ImageMagick curve digitizer and Status M dye-absorption Jacobian solver (`J diag(√v)`) already built and verified. | Reuse `digitize_curve.py` on Ilford (`Delta 100/400`) and archived Fujifilm (`Superia`, `Provia`) PDFs to expand `c41_response.json` into a general characteristic-curve table. Reuse `build_dye_response.py` on C-41 spectral dye-density plots to replace the hardcoded `0.64` RGB correlation. |

---

#### 8. Final Prioritized Action List

| Priority | File(s) | Change | Impact |
| :--- | :--- | :--- | :--- |
| **1. Quick bug fix** | `src-tauri/src/main.rs` | Widen `grain_index()` upper bound for `fuji_colneg_rms_48um` / `agfa_colneg_rms_48um` from `5.0` to `7.0` (or `8.0`). | Fixes silent clamping of `Natura 1600` and `Aviphot X100` to `1.0`. |
| **2. Tone realism** | `src-tauri/src/simulation/layers.rs` | Add `Chart::gamma_ratio(tone)` for `c41_response.json` + class-level logistic H&D fallback (and dedicated steep-gamma reversal curve for E-6 / `Scala 200x`). | Real toe/shoulder grain rolloff across all 50 stocks. |
| **3. Optical coupling** | `src-tauri/src/data.rs`, `simulation.rs` | Deserialize `resolving_power_lines_mm` into `GrainModel`; add optional subtle emulsion MTF pre-blur + shared post-composite scanner PSF. | Eliminates the "grain pasted over a razor-sharp digital file" look. |
| **4. Texture & colour** | `simulation.rs`, `layers.rs`, `tools/` | Swap cubic Hermite `Mix::shape` for monotonic SHASH; expand `SIDE = 7` to `11` for coarse clusters; run `build_dye_response.py` on C-41 dye plots. | Removes tail folding, coarse-cluster truncation, and fixed `0.64` chroma noise. |
| **5. UI & perf polish** | `main.js`, `main.rs`, `export.rs` | Drive `halo` / `cloudControl` from backend metadata; parallelize `blur_rgba()` and `composite_images()` with `rayon`; replace `alert()` with a viewport toast. | Keeps UI synced with `grain_model.json` and speeds up large overlays. |

---

#### 9. Verified Numerical Checks (SHASH Monotonicity & Thin-Film Halation Optics)

##### A. Monotonicity Check on Current `layers.rs::Mix::shape`
- At `layers.rs`'s maximum current skewness (`skew = 0.095`, `tail = 1.25 * skew^2 = 0.01128`), the cubic Hermite polynomial has a minimum derivative of **`0.6995` at `z = -2.81`** — meaning it is **strictly monotonic** at current parameters and does not fold back.
- SHASH (`y = sinh(delta * asinh(z) - eps)`) is only needed if you later push skewness/kurtosis stronger (e.g., heavy-tailed B&W push or reversal shadows).

| `eps` | `delta` | `mean_raw` | `std_raw` | Normalized Skew | Excess Kurtosis |
|---:|---:|---:|---:|---:|---:|
| `+0.08` | `1.00` | `-0.10902` | `1.00449` | `-0.1314` | `+0.0214` |
| `+0.16` | `1.05` | `-0.22483` | `1.09223` | `-0.2828` | `+0.1942` |
| `-0.08` | `1.00` | `+0.10800` | `1.00457` | `+0.1395` | `+0.0269` |
| `-0.16` | `1.05` | `+0.22376` | `1.09242` | `+0.2917` | `+0.2071` |
| `0.00` | `1.15` | `-0.00057` | `1.24015` | `+0.0052` | `+0.3811` |

##### B. Thin-Film Total Internal Reflection (TIR) Halation Geometry
For light reflecting off the back of a clear film base of thickness $d$ and refractive index $n$, total internal reflection begins at $\theta_c = \arcsin(1/n)$, giving a physical first-bounce lateral ring radius of $r_{\text{TIR}} = 2 d \tan(\theta_c) = 2 d / \sqrt{n^2 - 1}$:

| Film Base | Thickness $d$ | Index $n$ | Critical Angle $\theta_c$ | First-Bounce $r_{\text{TIR}}$ |
| :--- |---:|---:|---:|---:|
| **35 mm Triacetate** (`CineStill` / `VISION3`) | `125 µm` | `1.48` | `42.5°` | **`229.1 µm`** |
| **120 Triacetate** (roll film) | `110 µm` | `1.48` | `42.5°` | **`201.6 µm`** |
| **35 mm Estar PET** (`Aerocolor IV 2460`) | `100 µm` | `1.65` | `37.3°` | **`152.4 µm`** |

**Takeaway:** Your current `halation.rs` `spread` Gaussian (`1.6 * 120 = 192 µm`) is already remarkably close to the physical first-bounce TIR radius of 35 mm triacetate (`229 µm`), and if you ever enable halation for `Aerocolor IV 2460`, its thinner, higher-index PET base physically produces a tighter ~`152 µm` halo.

##### C. `SIDE = 7` Kernel Truncation Check (`cloud_spectrum`, Worst Case)
Comparing `cloud_spectrum` against an untruncated `31×31` reference for `heavy` clustering (`0.84 / 0.72`) and the coarse layer (`scale = 1.5`):

| Kernel Size | Energy Retained | Edge Max Tap | Periodic Aliasing (L2) |
|---:|---:|---:|---:|
| **`SIDE = 7`** | **`99.98%`** | `0.0183` | `0.0135` |
| `SIDE = 9` | `99.99%` | `0.0018` | `0.0112` |
| `SIDE = 11` | `100.00%` | `0.0036` | `0.0072` |
| `SIDE = 15` | `100.00%` | `0.0015` | `0.0042` |

**Verdict:** Do **not** expand `SIDE = 7`. It already captures `99.98%` of the dye-cloud energy, while `SIDE = 11` costs ~2.5× more multiplies per pixel for a `0.02%` gain.

##### Summary of Eliminated Low-ROI Refactors
- **Skip expanding `SIDE = 7` → `11`** (99.98% energy already retained).
- **Skip immediate SHASH swap** (`Mix::shape` is strictly monotonic at `skew <= 0.095`, min derivative `0.6995`; only needed if pushing stronger skew/tails later).

##### Final High-ROI Implementation Order
1. Fix `grain_index()` `(3.0, 5.0)` → `(3.0, 7.0)`/`(3.0, 8.0)` clamp bug in `src-tauri/src/main.rs`.
2. Wire `Chart::gamma_ratio(tone)` into `src-tauri/src/simulation/layers.rs` + class-level logistic H&D fallback (and dedicated E-6 / B&W reversal curve).
3. Deserialize `resolving_power_lines_mm` in `data.rs` and add optional Optical Coupling (emulsion MTF pre-blur + shared post-composite scanner PSF) in `simulation.rs`.
4. Replace the hardcoded `0.64` RGB correlation for C-41/E-6 using `tools/build_dye_response.py` + incoming Gemini Deep Research results.

---

#### 10. Codebase Audit — Batch 5 (`src/view.js`, `src/chart.js`) & Batch 6 (`build_dye_response.py`, `GRAIN_RESEARCH_REVIEW.md`)

##### Batch 5 (Frontend Viewport & Test Chart)
| File | Current Strength | Actionable Improvements |
| :--- | :--- | :--- |
| `src/view.js` | Retina `devicePixelRatio` scaling, `imageRendering = 'pixelated'` at 200% zoom (no browser blur), revision-coalescing `paintLatest()` loop for smooth panning. | Very clean; no blockers. |
| `src/chart.js` | Well-designed 11-zone step wedge, 18% grey (`#767676`), skin-tone ramp, fine architectural skyline detail, and three highlight discs for halation inspection. | Solid as-is; could optionally add a saturated R/G/B color-patch strip later to inspect per-channel C-41/E-6 dye-cloud cross-talk directly. |

##### Batch 6 (Dye Pipeline & Research Guardrails)
| File | Current Strength | Actionable Improvements |
| :--- | :--- | :--- |
| `tools/build_dye_response.py` | Clean 100-line zero-dependency Newton-Raphson Status M solver (`sensitivities()`) computing exact dye-amount Jacobians `J` for `Vision3`. | Reuse `sensitivities()` directly with published C-41 / E-6 spectral dye-density curves + H&D densities to generate unit-normalized 3×3 dye-overlap matrices, replacing the hardcoded `0.64` RGB correlation. |
| `docs/GRAIN_RESEARCH_REVIEW.md` | Rigorous scientific guardrails; confirms why `BwXX`/`HP5` scan-profile rescaling and bare-base halation bounds were rejected. | Confirms only `Agfa Scala 200x` (needs reversal model) and `Fomapan 100/400` (needs aperture confirmation) remain on hold from the candidate list. |
