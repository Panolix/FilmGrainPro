# FilmGrainPro v1.3.0

Released 2026-12-24

FilmGrainPro v1.3.0 expands the catalogue to **57 film stocks**, adds scan/pass uncertainty validation for HP5 Plus and BwXX, incorporates a major UI refresh and realism/performance work, and reorganises research documentation and screenshots. It remains fully offline, local and fixed to a 35 mm (24 × 36 mm) gate.

## Highlights

- **57 film stocks (was 50).** Seven new manufacturer-datasheet entries: Fuji Sensia 400, Fuji Astia 100F, Fuji Superia 1600, Fuji Superia 200, Fuji Pro 800Z, Kodak Ektachrome E100VS and Kodak Ektachrome E200. Catalogue coverage is now **42/57** with datasheet granularity, **35** stocks with a 48 µm diffuse-RMS reference and **58** primary sources.
- **Scan/pass uncertainty validation.** Single-pass HP5 Plus and BwXX calibration is checked against grainifier's per-roll spread, newer mixed 1-/3-pass profiles and fitted three-pass registration blur. The clean single-pass profiles remain the only bundled calibration; the uncertainty is shown in the film-info panel and documented in an offline artefact.
- **Fujifilm AF3-207U corroboration.** Seven existing Fujifilm granularity values are independently confirmed by the Professional Film Data Guide and labelled in the film panel as confirmed by AF3-207U.
- **Deeper realism modelling.** C-41 local H&D slope modulation, reversal spatial/tone behaviour, class-level H&D fallback, morphology-driven layer spread, measured spatial-width priors for HP5 Plus/BwXX, D-76 study defaults for estimated Ilford stocks, corrected relative-index bounds and the measured Aerocolor IV development series.
- **Faster rendering and optional GPU acceleration.** Exact low-rank separable CPU convolution plus `wgpu` compute acceleration for large Layered renders on Vulkan/Direct3D 12/Metal, with automatic CPU fallback.
- **Unified amber UI.** A refreshed dark interface with segmented tabs, custom selects, amber accents (`#ffb366` / `#ffc080`), red Reset All, antialiased text smoothing, unified icons and a Measured Developer Fits row in the evidence panel.
- **Documentation and research tidy-up.** Research reports, audits and evidence reviews now live under [`docs/research/`](../research/README.md), with refreshed README screenshots from the current build.

## Film catalogue — 50 → 57 stocks

All new entries carry manufacturer-published diffuse RMS granularity with explicit aperture, density and process conditions, plus provenance in the film panel and data files.

| Added stock | Type / ISO | 48 µm diffuse RMS | Source |
|---|---|---:|---|
| Fuji Sensia 400 | Colour reversal, 400 | 13 | Fujifilm Professional Data Guide AF3-207U (E-6/CR-56; resolving 55/135) |
| Fuji Astia 100F | Colour reversal, 100 | 7 | AF3-207U (E-6/CR-56; resolving 60/140; push up to +2 stops documented) |
| Fuji Superia 1600 | Colour negative, 1600 | 7 | AF3-207U (C-41/CN-16; resolving 50/125) |
| Fuji Superia 200 | Colour negative, 200 | 4 | AF3-207U (C-41/CN-16; resolving 50/125) |
| Fuji Pro 800Z | Colour negative, 800 | 5 | AF3-207U (C-41; resolving 50/115) |
| Kodak Ektachrome E100VS | Colour reversal, 100 | 11 (gross D=1.0) | Kodak E-163 (September 2005), 48 µm, 12× |
| Kodak Ektachrome E200 | Colour reversal, 200 | 12 (gross D=1.0) | Kodak E-28 (September 2005), 48 µm, 12×; push table to EI 800 |

- **Superia 1600 [CU]** is kept as a separate export-market entry with the same published RMS 7 / resolving-power 50/125 values as the Japan-market Fujicolor Natura 1600 bulletin.
- **Ektachrome E100VS and E200** are marked as gross diffuse visual D=1.0 with T-GRAIN emulsions; both document no reciprocity correction from 1/10,000 to 10 seconds. E200 records the datasheet's push table (EI 320/640/800, rated 200 → EI 800, up to 2 stops).
- **Independent corroboration:** AF3-207U technical data pp. 48–69 confirms existing values for Fuji Velvia 50 (9), Velvia 100 (8), Provia 100F (8), Pro 160S (3), Pro 400H (4), Superia 400 (4) and Fujicolor Superia X-TRA 800 (5). These remain on their original primary sources and now carry `corroborating_sources`; the film-info panel appends "confirmed by Fujifilm Professional Data Guide AF3-207U".
- **Coverage:** 57 stocks, 42/57 datasheet granularity, 58 primary sources, 35 stocks with a 48 µm diffuse-RMS reference and 22/57 with documented development/EI data.

## Scan/pass uncertainty validation — HP5 Plus and BwXX

- Grainifier's pinned profiles (revision `671c52f5c674bd7bfe19473f1dfe1f1f37292e91`, CC BY 4.0, DOI `10.5281/zenodo.22170495`) provide per-roll summaries and newer mixed 1-/3-pass profiles in addition to the clean single-pass profiles already bundled.
- **Ilford HP5 Plus EI 1600:** clean single-pass 3-roll σ_D at D≈1.0 spans **0.1119–0.1236** (median 0.1198; σ√A 0.1841–0.2186). The mixed profile (494 frames, adding 10 three-pass rolls) falls to per-pixel **0.0902** (0.765×) while median aperture-invariant σ√A ratio stays **1.008×**.
- **CineStill BwXX EI 250:** clean single-pass 4-roll σ_D at D≈1.0 spans **0.0872–0.1351** (median 0.1016; roll 1023 is a development outlier; σ√A 0.1410–0.2145). The mixed profile (197 frames, adding two three-pass rolls) falls to **0.0805** (0.744×) while median σ√A ratio stays **0.979×**.
- **Three-pass registration blur:** grainifier's separable-Gaussian fit gives σ_x ≈ **2.7 µm** / σ_y ≈ **3.2 µm**. The existing extra scan softness control (0–8 µm) covers it. The BwXX EI 1000 reference is a single 37-frame three-pass roll; push and scanner softness are confounded, so it remains restricted to that exact +2 setting.
- **Calibration unchanged:** clean single-pass profiles and `scan_kernels.json` remain the only bundled scan calibration; combined profiles are validation documentation only and are not silently substituted.
- **Offline record and UI:** `tools/scan_pass_uncertainty.py` regenerates `tools/scan_pass_uncertainty.json`; `validate_data.py` cross-checks the embedded `measured_profiles.json` fields; the film-info panel appends single-pass roll spread, σ√A, blur and caveats to the existing Measured Profile row.

## Simulation and model improvements

- **C-41 local H&D slope modulation:** the six digitized Kodak C-41 characteristic curves (Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400) now modulate Layered RGB grain response using a normalized local slope ratio and conservative 50:50 variance blend. Mean density curves are not treated as measured noise response.
- **Reversal behaviour:** colour-slide stocks use a dedicated reversal spatial trend: finer grain in highlights, coarser grain in shadows, adjusted skew and a finite-dye-supply turnover. This is a class-estimated model, not a per-stock measurement.
- **Class H&D fallback:** negatives without digitized curves use a normalized class-level logistic toe/shoulder slope (`2.6` B&W / `3.4` colour-negative range) blended 50:50 in variance around the stock reference density; it preserves RMS readbacks at the reference and suppresses extreme toe/shoulder grain. These curves calibrate class shape only.
- **Morphology-driven layer spread:** cubic, core-shell, tabular and sigma families scale the estimated coarse/fine layer width spread and mild skew damping. Class-level estimates only; variance normalization and 48 µm RMS calibration remain exact.
- **Measured spatial-width prior:** outside the exact measured settings, HP5 Plus and BwXX reuse the clean measured profile's effective spatial width (median 0.548 / 0.552 cells) while amplitude/development stay estimated. The EI 1000 BwXX profile is not interpolated into other settings.
- **D-76 study defaults:** estimated-catalogue Ilford Delta 100, Delta 400 and Pan F Plus 50 now use the existing Schmidt D-76 48 µm fits (8.7 / 9.9 / 8.8 at D=1 assumed gross) as their default Film Simulation RMS baseline. Explicit D-76/XTOL/Rodinal choices at development 0 still override; push/pull and tone response remain modelled.
- **Relative-index bounds:** corrected normalisation ranges restore ordering among verified high values (Fuji/Agfa colour negative through 7, Kodak motion-picture negative through 8.5, reversal through 13); published physical calibration values are unchanged.
- **Aerocolor IV measured development series:** positive development follows Kodak AS-2652's measured 48 µm RMS series (8.5 at normal C-41, 13.0 at +0.322 stops, 15.5 at +0.644 stops) with linear interpolation and damped extrapolation; the film panel displays the series explicitly.
- **Scan uncertainty visibility:** the Measured Profile field now includes per-roll spread and pass-blur provenance for HP5 Plus and BwXX.

## Performance and cross-platform acceleration

- **Low-rank separable CPU convolution** replaces the dense per-pixel resampling gather with an algebraically equivalent separable convolution. Gaussian emulsion layers are rank 1; dye-cloud layers are about rank 3; CPU render times drop substantially on every platform.
- **Optional `wgpu` compute GPU path** reproduces the CPU noise hash and separable kernels on Vulkan, Direct3D 12 and Metal. It activates only for oversampled non-profile Layered renders (4–40 MP); any adapter/limit/init failure or `FGP_GPU=0` falls back to CPU. The GPU context is warmed in the background at startup.
- **Measured release timings (Windows RTX 4090, 24 MP mid-grey; vary with load):**
  - Portra 400 Classic: **0.274 s** (was 0.610 s); Layered: **0.363 s** (was 1.657 s).
  - CineStill 800T Classic: **0.333 s**; Layered: **0.432 s** (was 1.617 s).
  - Tri-X 400 Layered: **0.120 s**.
  - CPU fallback: Portra 400 Layered ~0.694 s, CineStill 800T Layered ~0.766 s.
- **Cross-platform verification:** Vulkan and Direct3D 12 tested on Windows; WGSL validates and translates to Metal Shading Language offline via Naga. Apple Silicon Metal runtime measurement remains pending.

## Interface refresh

- Unified amber dark UI refresh across the workspace: `#ffb366` accents, solid `#ffc080` hover for primary actions, custom dark selects, segmented tab styling and a red Reset All button.
- Antialiased font smoothing for consistent typography across Windows/macOS/Linux, unified icon treatment and updated three-column workspace layout (film panel / live preview / precision controls).
- Added **Measured Developer Fits** row to the film evidence panel, showing D-76, XTOL and Rodinal fits and whether D-76 is the default or an optional reference.
- Refreshed README screenshots from the current build: overview, stock comparison, provenance view, test chart and archived earlier interface samples.

## Documentation and repository tidy-up

- Research inputs and audits are consolidated under [`docs/research/`](../research/README.md) with an index: the user-supplied 35 mm optics report (Markdown + PDF), realism roadmap/audit, grain research review, Gemini deep-research brief and the 2026-12-18 audit report.
- `README.md` refreshed with current screenshots, 57-stock catalogue details, provenance/scan-uncertainty notes, research archive link and documentation links.
- Model documentation (`SIMULATION_MODEL.md`, `DATA_REQUIREMENTS.md`, `ESTIMATION.md`, `SOURCES.md`), `THIRD_PARTY_ATTRIBUTION.md`, `HANDOFF.md`, package metadata and `scripts/native_smoke.py` updated for the 57-stock catalogue and new validation data.
- `docs/research/35mm-film-grain-and-optics.md/.pdf`, `realism-roadmap-and-audit.md` and other research notes are archival inputs, not current implementation specifications.

## Exports and files

- Film Simulation: 8-bit PNG, 16-bit PNG or 16-bit TIFF of the primary result (right side in comparisons).
- Grain Overlay: 8-bit transparent PNG or 8-bit composite.
- Canvas targets: 16–2048 px; photo input limits: 192 MiB, 100 MP, 16384 px edge; PNG/TIFF/JPEG/WebP/GIF/BMP supported; sRGB workflow without RAW development or ICC conversion.
- Fully self-contained offline app: Tauri/Rust backend, bundled film data, fonts and public-domain reference photo.

## Tests and documentation checks

- Rust: **94 tests** (89 standard passing, 5 manual diagnostics/benchmarks ignored by default); all 94 pass with `--include-ignored`. Includes 34 manufacturer aperture readbacks, 36 developer targets, new scan-uncertainty/film-info tests and full-catalogue diagnostic matrix (57 stocks × 3 tones = 171 rows).
- `cargo clippy --offline --workspace --locked --all-targets -- -D warnings` and `cargo fmt --check` pass.
- Frontend: 20 Vitest tests, ESLint and Vite build pass.
- Data: `validate_data.py` passes **57 films, 58 sources and 3 manual curve sets**; Ruff passes; regeneration of generated data/docs is idempotent.
- Release build succeeds; GPU fields match CPU at 10⁻⁶ max error; offline WGSL→Metal validation passes.
- Current UI screenshots were captured from the real debug build at 1704 × 1041; `scripts/native_smoke.py` updated to expect 57 stocks.
- Installer builds are produced by the GitHub Actions **Build Installers** workflow after the tag is pushed: Windows x64 Inno Setup (offline WebView2), macOS Apple Silicon DMG (icon fix) and Linux amd64 DEB. The release is published only after all three installer assets are present and verified.

## Installers and release assets

- `FilmGrainPro-1.3.0-windows-x64-setup.exe` — Windows x64 per-user Inno Setup installer, includes WebView2 offline runtime
- `FilmGrainPro-1.3.0-macos-arm64.dmg` — macOS Apple Silicon (ad-hoc signed, not notarized)
- `FilmGrainPro-1.3.0-linux-amd64.deb` — Debian/Ubuntu package

## Upgrade notes

- Version bumped from 1.2.0 to 1.3.0 across package, Rust, Tauri and lock files.
- Existing catalogue stocks retain their primary values and sources. New stocks add seven datasheet-backed entries; seven existing Fujifilm entries gain an independent AF3-207U corroboration note.
- Estimated Ilford Delta 100, Delta 400 and Pan F Plus 50 now default to the D-76 study baseline in Film Simulation RMS mode, while explicit developer choices still override at development 0.
- HP5 Plus and BwXX measured scan-profile selection and amplitudes are unchanged; only uncertainty provenance was added to the film-info display.
- Nothing requires user scans, network access or manually measured film.
