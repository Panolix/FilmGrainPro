# FilmGrainPro handoff — 35 mm simulation upgrade

**Last updated:** 2026-12-24  
**Repository:** `/Users/pano/Documents/GitHub/FilmGrainPro`  
**Working branch:** `main` tracking `origin/main`, base `c54abc3c7575e3b709fb278129ae3c8ef2d66e24`  
**State:** committed and pushed to `main` with tag `v1.2.0` on 2026-12-24; GitHub Actions **Build Installers** (`createInstaller.yml`) builds the Windows/macOS/Linux packages for the draft release.  
**User constraints:** keep the app local/offline, keep the frame at 35 mm for now, and do not require the user to scan or manually measure film.

> Preserve the user’s pre-existing uncommitted work. Before the 2026-12-23 session the worktree already had changes to `film-grain-generator/` data/config/UI/Rust files and untracked `THIRD_PARTY_ATTRIBUTION.md`, `measured_profiles.json`, and `stochastic_grain.rs`. The changes below were layered on top rather than resetting those files. The 2026-12-24 sampling fix added `resample_kernel`/`Resampled` and tests inside `src-tauri/src/simulation.rs`, changed `src-tauri/src/simulation/layers.rs`, and updated docs; no UI, data or calibration file changed.

## Start here: where the project is headed

**User-confirmed primary goal: an interactive 35 mm grain simulator for exploring and comparing real film stocks.** A photo is optional. Someone should be able to spend a session studying the grain on grey, a step wedge, gradients and the test chart without opening or saving a file. Export is secondary. Keep it working, but prioritize the simulation and the experience of inspecting grain when deciding what to build.

Pick a stock, vary development and inspect the effect at 100% under the same tones and seed. Aim for the best-supported grain strength, spatial texture, variation across tones and colour-channel behaviour for the exact emulsion and process. Make it clear **which characteristics are measured, which are estimated and why the result changed**. Judge changes against independent measurements where available. A smoother slider, stronger effect or more obvious difference between films is insufficient evidence of accuracy. Grain Overlay remains a separate editing convenience.

| Status | What matters next |
|---|---|
| **Decided and working** | Two workflows, stock and development together, no presets. Preserve the simple interface, existing advanced adjustments, deterministic comparisons and 16-bit photo exports. |
| **Fixed locally (2026-12-24)** | Native-pitch sampling discontinuity for modelled Film Simulation and the three measured scan-profile settings (stationary pixel-grid synthesis); Fit-view chart circles (symmetric Triangle resampling in `studio.rs::tile`); loading bar overlapping the toolbar (moved inside the preview viewport); BwXX/HP5 reference switches explained in provenance; macOS app/ZIP rebuilt. |
| **Catalogue (2026-12-24)** | 50 stocks (was 38); twelve verified 48 µm references added from the researched report (nine initially, then original Agfacolor Vista 200/400 and Agfa Aviphot Color X100), Agfa CT Precisa 100 promoted to its datasheet value, and Aerocolor IV’s measured C-41 push series wired into Film Simulation. 35/50 stocks have datasheet granularity; 27 have 48 µm calibration targets (was 14). |
| **Open modelling limits** | BwXX still gets smoother from 0 to +0.5 (33–54% drop in all 18 cases) because the app switches from a measured scan profile to the parent Double-X estimate; HP5 Plus dips at +2. The panel now states when no scan profile exists and the Aerocolor measured series is used for its positive pushes; no public matched series fixes BwXX/HP5. Remaining evidence gaps: matched push/pull series, independent colour-negative covariance, CineStill halo PSF, Fomapan aperture confirmation, Scala 200x reversal model. |
| **Can proceed locally** | Optional: apply the pixel-grid sampler to internal non-profile Classic; verify further catalogue candidates (e.g. Fomapan 100/400 values need aperture confirmation; Scala 200x needs a reversal-grain model; Aviphot X100 unmasked aerial); Windows/Linux builds and notarization if requested. |
| **Needs independent evidence** | The [Gemini brief](docs/GEMINI_DEEP_RESEARCH.md) produced a report, reviewed below. It did not settle matched push/pull response, colour covariance, later AgfaPhoto strength, or CineStill halo shape. Avoid repeating the broad search. |
| **Out of scope unless requested** | New scanner behaviour, a larger developer menu, other film formats, personal scans, cloud processing, a full film colour grade, another workflow, or publishing a release. Keep the current project local. |

**How to resume:** read the current checkpoint, [§7](#7-roadmap-and-tradeoffs) and the [model notes](film-grain-generator/tools/SIMULATION_MODEL.md). Check `git status --short --branch` before editing. The dated earlier checkpoints below are history; their “next” items and UI names can be obsolete. The latest user decision takes precedence. Update this file after each meaningful change with what passed, what failed, what remains uncertain and the next safe step. Temporary files under `$TMPDIR` can disappear.

## Current checkpoint

**Committed, pushed and released as v1.2.0 on 2026-12-24.** Three passes landed in this session (version bumped to 1.2.0, extensive patch notes in `RELEASE_NOTES.md` and `docs/releases/v1.2.0.md`, local macOS app/ZIP rebuilt; GitHub Actions builds the release installers; see §5). (1) The native-pitch sampling discontinuity for modelled Film Simulation was fixed with stationary pixel-grid synthesis; Classic, the three measured scan-profile settings, Grain Overlay and calibration constants were untouched by that pass. (2) A catalogue/provenance/preview pass then added nine verified stocks (38 → 47), promoted Agfa CT Precisa 100 to its 48 µm datasheet reference, wired Aerocolor IV's measured C-41 push series, explained BwXX/HP5 reference switches in provenance, fixed Fit-view circle geometry, and moved the loading bar off the toolbar. The paragraphs below give the passes in order. A follow-up pass then extended the pixel-grid sampler to non-profile Classic, replaced Box–Muller with an inverse-normal lookup for oversampled noise (`fast_white`, faster renders), added the last three original Agfa stocks (Vista 200/400, Aviphot X100; catalogue 50), added `scripts/native_smoke.py` to the repository, and rebuilt the release package.

- **Cause.** `Tile::sample` switched from direct lattice sampling (`step = 1`) to bilinear interpolation of the unfiltered lattice noise as soon as `step < 1`. Bilinear smoothing depends on the fractional phase between pixels; its variance correction kept pixel deviation steady but raised adjacent correlation (e.g. 500T 5669 → 5670 px: 0.396 → 0.579, virtual 48 µm 8.10 → 9.13). A finite windowed-sinc interpolation of the filtered lattice field was tried first and rejected: a finite window is not shift-orthogonal, so variance dropped 1–5% and correlation still jumped ≈ 0.04 at `step = 0.9998`.
- **Fix.** `simulation.rs::resample_kernel` / `Resampled<C>` replace the bilinear path in `layers::Fields` when a layer model is active and `step < 1`. Each 7 × 7 layer kernel is sampled at pixel pitch with ideal band-limited interpolation `g[n] = Σ_k taps[k] · sinc(step·n − k)` (separable evaluation), truncated at radius `ceil(5/step) + 2`, entries below 1e-5 of the peak dropped and L2-normalized. Each layer is convolved from unit white noise on the absolute pixel grid, so variance is one and covariance is independent of fractional phase. As `step → 1⁻`, `sinc(step·n − k) → δ[nk]` and `g` reduces to the lattice taps, joining the direct sampler continuously. `Fields` keeps `Tile<C>` for Classic (`model == None`) and for `step == 1`; `Tile::sample` is untouched.

**Native-pitch diagnostic after the fix** (same patch as before: fixed seed 1776, development 0, 96 rows, uniform sRGB 119/255, Film Simulation):

| Stock (native width) | Width (px) | Horizontal ρ | Vertical ρ | Virtual 48 µm | Pixel deviation (0–255) |
|---|---:|---:|---:|---:|---:|
| VISION3 500T (5669) | 5669 | 0.3962 | 0.3956 | 8.104 | 3.477 |
| | 5670 | 0.3964 | 0.3958 | 8.103 | 3.477 |
| | 5671 | 0.3966 | 0.3960 | 8.104 | 3.477 |
| | 5693 | 0.4010 | 0.4004 | 8.108 | 3.477 |
| Tri-X 400 (5509) | 5509 | 0.4059 | 0.4050 | 17.607 | 6.987 |
| | 5510 | 0.4061 | 0.4052 | 17.607 | 6.988 |
| | 5511 | 0.4063 | 0.4054 | 17.610 | 6.988 |
| | 5533 | 0.4105 | 0.4098 | 17.619 | 6.987 |

Before the fix the same jumps were 500T 5669 → 5670: ρx 0.3962 → 0.5786, 48 µm 8.104 → 9.128; Tri-X 5509 → 5510: ρx 0.4059 → 0.5492, 48 µm 17.607 → 19.070.

- **Regression tests added** (`src-tauri/src/simulation.rs`): `layered_native_pitch_is_continuous` (500T and Tri-X, seeds 35/1776/9001, widths native − 1, +1, +2, +24 vs native; requires |Δρx|, |Δρy| < 0.025, virtual 48 µm within 3.5%, pixel deviation within 2% and four frequency bands within 8%), `resampled_layers_match_band_limited_covariance` (kernel variance and lags (1,0)…(3,0) against `Σ_k C(k)·sinc(step·d − k)` within 0.02 per layer from step 0.9998 to 0.5, and within 0.002 of the lattice taps at 0.9998), `resampled_layers_are_stationary_across_phases` (4 × 4 fractional-phase bins: variance within 8% and neighbour correlation within 0.035 of the bin mean), `layered_fields_do_not_depend_on_block_origin`, and `layered_oversampled_render_is_repeatable_and_seamless` (5700 px flat patch, block boundaries within 10% of the median row difference; ramp/wedge repeats with locked seed). The old ignored `inspect_layered_native_pitch` diagnostic is superseded by the first test. The tolerances are engineering bounds for the sampler join, not measured film specifications.
- **Validation run at the sampling pass (intermediate; superseded by the final counts below):** standard Rust suite 69 passed, 3 ignored (`development_sweep`, `reference_fingerprints`, `benchmark_35mm`), 6.2 s; full `--include-ignored` suite 72 passed, 0 failed (87.1 s). At that point 38 stocks, 49 sources and 76 Classic fingerprints matched `$TMPDIR/opencode/fg-r-baseline.txt` exactly; the subsequent catalogue pass changed the counts noted below.
- **Timing, 24 MP mid-grey test build** (`benchmark_35mm`, sampling pass before the profile sampler): HP5 +2 Classic 0.71 s; Portra 400 Classic/Layered 1.77 / 3.81 s; 800T Classic/Layered 1.71 / 3.56 s (earlier 0.72; 1.68 / 4.98; 1.73 / 4.94). Final timings including the measured-profile sampler are in "Checks after this pass"; HP5 +2 Classic rose to 1.08 s, other modelled paths stayed faster than the old bilinear path.
- **Development sweep after the fix** (648 rows): only rows whose modelled path had `step < 1` changed at 5669 px (500T 36/81, HP5 Plus 45/81, Tri-X 54/81, BwXX 9/81); all 3000 px rows and every measured-profile row were byte-identical. Across changed rows the 16-bit deviation moved at most 0.13%; the 8-bit midtone table below differs only at rounding level (HP5 +0.5 12.28 → 12.29; Tri-X +1 8.51 → 8.50). The earlier findings are unchanged: BwXX 0 → +0.5 cuts native deviation by 33–54% (mean 46.6%) and virtual 48 µm reading by 39–50% in all 18 tone/width/seed cases; HP5 +1.5 → +2 falls by 2–19% in all 18; BwXX 0 → +2 gives 16-bit ratios 0.872–1.061. The 500T midtone at 5669 px now moves ρx 0.396 → 0.426 at 0 → +0.5 (was 0.396 → 0.579) and 0.193 → 0.198 at 3000 px; the old spike was the sampling bug, not a physical difference. Re-run with `cargo test --locked --offline development_sweep -- --ignored --nocapture`; clean CSV at `$TMPDIR/opencode/fg-sampling/sweep-final.csv`.

| Stock, 5669 px, sRGB 119 (mean of 3 seeds) | −2 | −1.5 | −1 | −0.5 | 0 | +0.5 | +1 | +1.5 | +2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| BwXX | 4.60 | 5.01 | 5.43 | 5.85 | **14.50** | **7.01** | 7.76 | 8.51 | 12.65 |
| HP5 Plus | 8.30 | 9.00 | 9.71 | 10.40 | 11.07 | 12.29 | 13.50 | 14.72 | 14.47 |
| Tri-X 400 | 5.21 | 5.66 | 6.11 | 6.56 | 6.97 | 7.74 | 8.50 | 9.27 | 10.04 |
| VISION3 500T (green) | 2.59 | 2.81 | 3.04 | 3.27 | 3.49 | 3.87 | 4.26 | 4.64 | 5.02 |

- **At the sampling pass (now superseded by the pass below):** the release `.app` and ZIP then predated the change and Windows/Linux builds had not run. At that point measured-profile settings still used the older bilinear `Tile::sample` when `step < 1`, and the BwXX/HP5 reference question and highlight-circle issue were still open. All four were addressed in the following pass; nothing has been committed or pushed.

### Catalogue, provenance and preview pass · 2026-12-24

**Catalogue 38 → 50 stocks from the verified report records.** No speculative values were invented; every new stock has a source in `tools/SOURCES.md` and `tools/build_grain_data.py` (`SOURCES`, `FILMS`, `RESOLVING`, `EI_RANGE`, `DEVELOPMENT_SERIES`). Twelve stocks were added in two batches: nine in the first batch and the three remaining original Agfa entries (Agfacolor Vista 200, Agfacolor Vista 400, Agfa Aviphot Color X100 PE1) in the follow-up.

| New stock | Type / ISO | 48 µm reference added | Source |
|---|---|---|---|
| Kodak T-Max P3200 | B&W neg, 800 | RMS 18, net D=1.0, D-76 20 °C; EI range 800–6400; resolving power 40/125 lines/mm | Kodak F-4001 Rev. 3-18 |
| Kodak Aerocolor IV 2460 | colour neg, 80 | RMS 8.5, net green D=1.0, C-41 3:15 | Kodak AS-2652 (10-09) |
| Agfacolor Vista 100 | colour neg, 100 | RMS 4.0 at visual diffuse D=1.0 | Agfa F-AF-E5 (10/2002) |
| Agfacolor Vista 200 | colour neg, 200 | RMS 4.3 at visual diffuse D=1.0 | Agfa F-AF-E5 (10/2002) |
| Agfacolor Vista 400 | colour neg, 400 | RMS 4.5 at visual diffuse D=1.0 | Agfa F-AF-E5 (10/2002) |
| Agfacolor Vista 800 | colour neg, 800 | RMS 5.0 | Agfa F-AF-E5 (10/2002) |
| Agfa Aviphot Color X100 PE1 | colour neg, 100 | RMS 6.0, unmasked polyester aerial base | Agfa Aviphot X100 technical data (2004-06-15) |
| Agfachrome CTprecisa 200 | colour rev, 200 | RMS 12.0 | Agfa F-AF-E5 (10/2002) |
| Agfapan APX 400 | B&W neg, 400 | RMS 14.0 | Agfa F-PF-E3 (2003) |
| Fujicolor NPC 160 Professional | colour neg, 160 | RMS 4 at D-min + 1.0 | Fujifilm AF3-141E (Oct 2002) |
| Fujicolor Superia X-TRA 800 | colour neg, 800 | RMS 5 at D-min + 1.0 | Fujifilm AF3-141E (Oct 2002) |
| Fujichrome Provia 400F | colour rev, 400 | RMS 13 at D-min + 1.0 | Fujifilm AF3-207U |

- **Agfa CT Precisa 100** (existing stock) was promoted from the derived RSX II class value to its original 2002 F-AF-E5 CTprecisa 100 datasheet value (RMS 10, 48 µm, net assumed). This is the only change to an existing stock's rendering: it now joins the 48 µm aperture calibration path instead of the relative-class fallback. 74 of the 76 earlier Classic fingerprints are byte-identical; the two changed outputs are this stock at development 0 and +2. Its virtual readback is 10.070 vs target 10.0. The original pre-2005 Agfacolor Vista 100/200/400/800 and Agfachrome CTprecisa 200 are separate stocks (RMS 4.0 / 4.3 / 4.5 / 5.0 / 12.0, 48 µm); existing Agfa Vista 200 (4.5 derived) and Vista 400 (4.5 derived) remain AgfaPhoto-era proxies under their original names, and Agfa CT Precisa 100 now carries the original datasheet value. All six original Agfa colour records from the report are represented without conflating eras.
- **Agfa density basis:** F-AF-E5/F-PF-E3 and the Aviphot sheet state diffuse visual D = 1.0 without saying “above D-min”. The entries use net basis and say so in every `conditions`/`note` string. The count of datasheet-backed stocks is now 35/50 (was 22/38); 48 µm calibration targets are 27 (was 14); sources are 56 (was 49). Generated docs (`tools/DATA_REQUIREMENTS.md`, `tools/ESTIMATION.md`, `tools/SOURCES.md`) were rebuilt. New scales `agfa_colneg_rms_48um`, `agfa_reverse_rms_48um` and `agfa_bw_rms_48um` are registered in `validate_data.py`, `grain_index()` and the film-panel origin labels, so Agfa values are not mislabelled as Fujifilm/Kodak families.
- **Aerocolor IV measured development series (only measured push series in the catalogue).** AS-2652 reports the same emulsion/aperture/density at 8.5 (normal, 3:15), 13.0 (+0.322 stops, +60 s, ISO A 100) and 15.5 (+0.644 stops, +120 s, ISO A 125). `grain_model.json` and `grain_data.json` now carry `development_series`. `simulation.rs::measured_development_gain` replaces the generic push amplitude gain for positive development with the measured RMS ratio: linear interpolation between points, extrapolation beyond +0.644 stops at 0.35× the last segment's slope. Cell size stays fixed on positive pushes because no push size measurement exists; pulls, other stocks and Grain Overlay keep the generic response. The film panel gains a **Measured Development Series** row (`fmt_development_series`); provenance adds “Push scales from the measured extended-development series.” Test `aerocolor_extended_development_follows_the_measured_series`: virtual 48 µm ratios 1.692× at +0.5 stops (expected 1.692) and 2.257× at +2 (expected 2.257), readback 8.5 target at normal. `aerocolor_development_series_is_described_for_the_film_panel` covers the panel text.
- **BwXX / HP5 reference switches explained, not rescaled.** The re-run sweep reconfirms the discontinuity (BwXX 0 → +0.5 drops native 16-bit deviation 33–54% in all 18 cases; HP5 +1.5 → +2 drops 2–19%; BwXX 0 → +2 ratio 0.872–1.061). The research review found no public matched series that justified mixing scan and parent scales. `simulation.rs::provenance` now appends “No scan profile at this setting; estimated response.” at every non-profile setting for these two stocks, alongside the existing measured labels (“Measured · Double-X EI 250 / EI 1000 (+2)”, “Measured · HP5 Plus EI 1600 (+2)”) and “Derived from Double-X in D-96”. Test `scan_profile_reference_switches_are_explained` covers 0/+2 measured and +0.5/+1.5 (BwXX) and 0/+1.5 (HP5) estimated labels. No measured output, stock constant or calibration changed.
- **Sampler coverage complete for every UI path.** Non-profile Classic (internal reference) now also uses the stationary `Resampled` kernel when `step < 1` (constant taps, no tone table); the old bilinear `Tile::sample` path survives only for `step == 1` direct lattice sampling and tests. `classic_sampler_matches_native_pitch_statistics` checks 500T and Tri-X at native/+1/+2/+24 widths against the same tolerances. Oversampled noise uses a 4096-entry inverse-normal-CDF lookup (`fast_white`) instead of Box–Muller transcendental calls; the direct lattice `white()` used by Classic fingerprints is untouched. 24 MP test-build timings improved to HP5 +2 Classic 0.92 s, Portra 400 Classic/Layered 1.99 / 3.20 s, 800T Classic/Layered 1.66 / 2.66 s (from 1.08, 2.04 / 4.34, 1.74 / 3.52 before the lookup, and 4.98 / 4.94 at the start of the session for Layered).
- **Measured-profile oversampling now uses the stationary pixel-grid sampler.** `render_proof` builds one `ProfileKernels` table per render (1025 tone kernels from the same density-interpolated response table) when `profile.is_some() && layers.is_none() && step < 1`; `ToneField<C>` is selected by `layers::Fields` for `model == None` with profiles. This covers all three measured scan settings (HP5 Plus +2, BwXX 0, BwXX +2), where the density-dependent spectra previously still went through bilinear `Tile::sample`; Classic non-profile output keeps `Tile::sample`. New regression `measured_profile_native_pitch_is_continuous` (three profiles, seeds 35 and 1776, widths 5668/5669/5670/5671/5693) passes the same 0.025 / 3.5% / 2% tolerances: e.g. 5670 vs 5669 changes ρ by ≤0.0004, virtual 48 µm by ≤0.02%, pixel deviation by ≤0.01%; at 5693 ρ rises by ≤0.0054, aperture by ≤0.07%, deviation by ≤0.03%. `measured_profile_fields_do_not_depend_on_block_origin` checks block margins. The native-pitch measurement uses the 6.35 µm scan cell (native width 5669). Benchmark HP5 +2 Classic at 24 MP rose from 0.71 to 1.08 s because the single profile field now applies ~289-tap kernels instead of 49-tap bilinear lookups; accuracy was preferred. The three measured calibration constants and their readback (24 manufacturer + 18 developer references) still pass.
- **Fit-view chart circles fixed.** Root cause reproduced in the app and in Rust: the clean source at 100% is geometrically perfect (circle centroid offset 0.000 px, moment radii 51.205/51.207 at radius 51.2), but `studio.rs::tile` used `imageops::thumbnail` for Fit, whose fast integer box filter shifts and deforms subpixel shapes: at 1500×1000 the largest circle moved (−0.61, −0.39) px with moment radii 49.91/50.14; the two smaller circles moved up to 0.79 px. `tile` now uses `imageops::resize(..., FilterType::Triangle)` for Fit; 100% crops and exports are unchanged. In-app probe after the fix (Retina, canvas 1500×1000, 98% Fit): centroid offsets ≤0.007 px, moment radii 50.010/50.017 for the 50 px circle, area ratio 1.0001. Test `fit_preview_keeps_circle_geometry` renders 1536×1024 discs at 1500×1000 and 900×600 and checks centroid <0.08 px, radii within 0.08 px, anisotropy <0.06 px, area within 1%; it fails on the old thumbnail path.
- **Loading bar moved off the toolbar.** The green `.loading-bar` was `position: fixed; top: 20px`, covering the hero proof-bar (comparison stock / zoom selects) in the user’s screenshot. It now lives inside `#previewViewport` (`position: relative`) as `position: absolute; top: 14px`, width `min(300px, calc(100% - 32px))`, with its label below the track. DOM probe with the bar shown: rect (550,56,300,6) inside viewport (324,42,752,757); zero overlap with the proof bar, controls, film panel or any interactive element; text also stays inside the viewport.
- **Files touched in this session:** `tools/build_grain_data.py`, `tools/validate_data.py`, generated `tools/grain_data.json`, `tools/SOURCES.md`, `tools/DATA_REQUIREMENTS.md`, `tools/ESTIMATION.md`, `grain_model.json`, `fixed.json`, `color.json`, `more.json`, `variation.json`, `imagecolors.json`; `src-tauri/src/data.rs`, `main.rs`, `main_tests.rs`, `simulation.rs`, `simulation/layers.rs`, `studio.rs`; `film-grain-generator/main.js`, `index.html`, `scripts/native_smoke.py`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`; `README.md`, `tools/SIMULATION_MODEL.md`, `docs/GRAIN_RESEARCH_REVIEW.md`, `docs/GEMINI_DEEP_RESEARCH.md`, this file.
- **Checks after this pass:** `cargo test --locked --offline --quiet` → 79 tests, 76 passed, 3 ignored (manual: `development_sweep`, `reference_fingerprints`, `benchmark_35mm`), 10.6 s; full `--include-ignored` run 79 passed, 0 failed; `cargo clippy --offline --workspace --locked --all-targets -- -D warnings` and `cargo fmt --check` passed; `cargo test --locked --offline reference_fingerprints -- --ignored --nocapture` → 100 outputs (50 stocks × 0/+2), all 74 unchanged old outputs byte-identical to the 2026-12-23 Classic baseline, the two changes are Agfa CT Precisa 100 explained above, and the 24 outputs of the twelve new stocks are new; `python3 tools/validate_data.py` → 50 films, 56 sources, 3 manual curve sets; `uvx ruff check tools`, `uvx pyright tools`, `uvx bandit -q -r tools` passed; JS `npm test` 20/20, `npm run lint`, `npm run build` passed; `git diff --check` passed. `tools/build_grain_data.py` was run twice; regeneration was idempotent. `python3 scripts/native_smoke.py` (new repository harness) passed against the rebuilt debug binary and temporary HOME: workflows, loading-bar geometry, Fit-circle geometry (centroid offsets ≤0.003 px, radii 50.010/50.017, area 1.0001), Aerocolor series panel/push provenance, T-Max P3200 metadata, BwXX/HP5 measured/estimated provenance, uploaded 5669 px ramp, native zoom, stock comparison, and three exports (16-bit RGBA composite plus 8-bit grain/composite). Benchmark_35mm test build after `fast_white`: HP5 +2 Classic 0.92 s, Portra 400 Classic/Layered 1.99 / 3.20 s, 800T Classic/Layered 1.66 / 2.66 s (fluctuates with machine load; release build is faster).

### Next tasks for the next agent

1. **Release follow-ups.** The macOS app/ZIP in §5 was rebuilt after all 2026-12-24 work and verified; Windows/Linux builds and notarization remain separate decisions. Every `render_proof` path now uses the stationary pixel-grid sampler when `step < 1` (layered, per-tone measured profiles and non-profile Classic); `Tile::sample`'s bilinear branch remains only for direct unit tests. Optional next UX step: a lower-resolution interactive preview during drags (not done here because exact-output parity needs care); renderer speed was improved instead with `fast_white`.
2. **More catalogue candidates deliberately not added:** Agfa Scala 200x (B&W reversal: no reversal polarity model) and Fomapan 100 Classic / 400 Action (13.5 / 17.5 in the report; the official sheet confirms RMS but does not confirm the aperture, and the digitaltruth PDF link returned HTML during this pass). Any future addition needs primary-sheet aperture/density confirmation, source id and UI metadata first. Do not copy report recommendations that rescale measured profiles (see the review’s rejection of Change 1) or change CineStill halation without an independent measured PSF.
3. **Open modelling evidence gaps:** matched push/pull granularity for pictorial stocks, independent RGB covariance for colour negatives, CineStill halo profile, box-speed HP5 Plus, and the BwXX/HP5 parent-vs-scan reconciliation. The 2026-12-23 review already searched for these; avoid repeating broad searches. Keep `development_series` scoped to Aerocolor unless a second measured series is verified.
4. **Docs/regeneration discipline:** run `python3 tools/build_grain_data.py` twice after editing `FILMS`/`SOURCES`, then `data_requirements.py`, `estimation_audit.py`, `validate_data.py`; run the Rust and JS suites plus the native walkthrough. Never commit/push or overwrite the user’s uncommitted work without approval.

## Sampling fix · 2026-12-24

- Resumed from the 2026-12-23 transfer. Reproduced the native-pitch jump, tried finite windowed-sinc interpolation of the filtered lattice field (rejected: phase-dependent variance and remaining correlation jump), then switched modelled Film Simulation layers to stationary pixel-grid synthesis. Details, numbers and tests are in the current checkpoint above and in the [model notes](film-grain-generator/tools/SIMULATION_MODEL.md#texture-synthesis) / [review](docs/GRAIN_RESEARCH_REVIEW.md#native-pitch-sampling-fix--2026-12-24).
- Files changed this pass: `film-grain-generator/src-tauri/src/simulation.rs` (new `resample_radius`, `resample_kernel`, `Resampled<C>` and five tests; no change to `Tile::sample`, calibration, stock data, UI or scanner controls), `film-grain-generator/src-tauri/src/simulation/layers.rs` (`Sampler` enum chooses `Tile` or `Resampled` per layer), `film-grain-generator/tools/SIMULATION_MODEL.md`, `docs/GRAIN_RESEARCH_REVIEW.md`, this file. `HANDOFF.md` and these docs are untracked working-tree files.
- Extended validation data in `$TMPDIR/opencode/fg-sampling/`: `sweep-before.csv`, `sweep-final.csv`, `fingerprints-after.txt`, `full-suite-after.txt`, the native walkthrough snapshots and the Python kernel studies. `$TMPDIR` is temporary; reproduce from the commands in §8.

## Research review and development sweep · 2026-12-23

- User supplied `~/Downloads/35mm Film Grain Measurements.md` and `.pdf` (same report, 114 PDF pages). The report used the earlier Classic example. See [review, primary links, scope and decisions](docs/GRAIN_RESEARCH_REVIEW.md) before applying recommendations. No bulk import. No production code, calibration, UI or build artifact change in this pass.
- Checked all 89 scan-bin deviations against grainifier's pinned `sigma_grain_common`; do not subtract estimated scanner noise again. A second dye normalisation would be redundant: all 237 stored mixing matrices survived column rescaling and refitting. Verified the original Agfa consumer sheet; current Vista entries describe later AgfaPhoto rolls. Keep the editions separate. No new physical basis for multiplying HP5 or BwXX scan strengths, changing generic development, or setting a fixed 240 µm CineStill glow.
- Added test-only `simulation::tests::development_sweep` in `src-tauri/src/simulation.rs`. Ran it successfully in 73 s: 648 data rows covering 4 stocks × 2 widths × 3 tones × 3 seeds × 9 half stops. Temporary CSV: `$TMPDIR/opencode/fg-development-sweep.csv`. Reproduce using §8. Standard suite: 64 passed, 3 manual tests ignored (sweep run separately); rustfmt and Clippy passed. Existing §5 package still represents the production code.

## Product checkpoint · two workflows · 2026-12-23

- **User decision, implemented:** show only **Film Simulation** (default, previously Layered, HTML value `layered`) and **Grain Overlay** (transparent PNG, `plate`). Classic remains internal for testing. The Classic vs layered comparison is gone from the UI. Before / after and Compare stocks remain. This supersedes the earlier three-workflow decision and Classic default below. Renderer calibration, direct push/pull controls and automatic measured profile selection are unchanged.
- `index.html`, `main.js`, `src/utils.js` and `tests/studio.test.js` updated. The UI uses `scan.layered: true` for Film Simulation and omits `compare_models` (Rust defaults it to false). Classic remains available to Rust tests. README, model notes and the standalone Gemini prompt reflect the new workflow names. The prompt now uses the Layered BwXX diagnostic values. Checked source and built menus, JS 20/20, lint, Rust 64/64 standard tests (two manual tests skipped this run), rustfmt, data validation and git whitespace check.
- **Native walkthrough passed** with temporary `$TMPDIR/opencode/fg-two-workflows.py` on loopback port 1420, from `film-grain-generator` after `npm run build` and a debug `cargo build --locked --offline`. Uses a temporary HOME/Downloads directory. Verified exactly two workflows, layered rendering on launch and Reset All, before/after and stock comparison orientation, 18% Gray, Black/Alpha auto-switch and return, measured profiles, adjusted push/pull, photo upload, zoom, colour and developer references. Verified PNG headers after saving the 16-bit Portra 400 result during stock comparison, a separate 8-bit RGBA BwXX overlay and an 8-bit composite. The previous harness expected the Classic 0.64 label in relative mode; the current one checks Layered’s estimated RGB mixing. Older smoke scripts target obsolete menus.

<details>
<summary>Earlier checkpoints and diagnostic readings · 2026-12-23 (superseded UI and test instructions)</summary>

## Direct film and development controls · 2026-12-23 · prior checkpoint

- **User decision:** remove the entire Starting point / Quick presets selector. This supersedes the earlier rename. Keep Film Stock and the existing Development · push/pull slider together in Basic. Keep Exposure (EV) separate in Advanced. No change to rendering, seed behaviour, scanner settings or developer choices. Keep this handoff current. Do not commit or push.
- The five shortcuts selected a stock and development and reset unrelated controls. Every result remains reachable directly. `simulation.rs::profile_id` selects measured HP5 Plus +2 (EI 1600), BwXX 0 (EI 250) and BwXX +2 (EI 1000) automatically in the photo renderer. `main.rs::push_response` uses stock push/EI latitude or film-class fallback for positive stops and a common estimated reduction for negative stops. Slider range −2 to +2 in half stops. No stock-specific pull measurements are implied.
- All 66 Rust tests passed including both manual tests, with 76/76 Classic renders matching the original baseline. 24 MP mid-grey test build: HP5 +2 Classic 0.72 s, Portra 400 Classic/Layered 1.68/4.98 s, 800T 1.73/4.94 s. Rustfmt and Clippy passed after formatting the benchmark print. Removed the selector, JavaScript reset logic and old references; updated README and SIMULATION_MODEL.md. All 20 JS tests, lint, build, catalogue validation and diff whitespace check passed. Rebuilt and verified macOS (§5). Use `$TMPDIR/opencode/fg-direct-smoke.py` for direct controls; older temporary scripts depend on `preset`.
- Final direct-control native walkthrough passed using `$TMPDIR/opencode/fg-direct-smoke.py` after disabling harness page caching. Checked no presets, separate development and exposure, preserved edits, HP5 +2 and BwXX 0/+2, pull −1.5, double-click reset, Classic/Layered split and measured parity, colour halation, upload, reference, zoom, developer, plate and Reset All. An earlier run unexpectedly reported an overlay on the final BwXX step; the instrumented rerun and independent flat-field sweep passed. Production renderer unchanged.
- Created [self-contained Gemini Deep Research prompt](docs/GEMINI_DEEP_RESEARCH.md) for the user to paste; no external request sent. Priorities: matched development series including pulls, independent colour noise spectra and covariance, missing stock data, and halation. No new controls, user scans or scanner changes. The user asked about the purpose of each workflow. Both Classic and Layered respond to the photo; Layered changes the grain mixture internally. Transparent grain overlay exports an independent 8-bit plate. Alpha previews opacity. Kept all three and added a README comparison.
- For isolated grain inspection in Classic or Layered, use **18% Gray** at **100%** or the exposure wedge to see different tones. Black and Alpha automatically switch to overlay inspection (`main.js::sync`). At default settings pure black has zero simulated grain amplitude in the photo workflows. User asked about Black + Classic; no behaviour change requested.
- **Next realism issue: BwXX jumps between data sources.** Native 100% preview, 5669 × 320 uniform sRGB 119/255, default settings/seed, red channel standard deviation in 8-bit codes at −0.5 / 0 / +0.5 / +1.5 / +2: BwXX Classic 5.08 / 14.46 / 5.99 / 7.12 / 12.61, Layered 5.83 / 14.46 / 7.00 / 8.48 / 12.61. Tri-X Classic 5.51 / 5.86 / 6.51 / 7.79 / 8.43. HP5 Classic 10.38 / 11.04 / 12.25 / 14.68 / 14.44. These are software diagnostics only. Compare the Double-X D-96 parent model and both scan references at matched aperture, density and bandwidth before deciding whether to change Layered. Do not infer a physical push factor from differing scan passes or silently alter Classic or the three measured settings. A separate offline check of all 89 cropped scan kernels found maximum absolute adjacent-correlation error 0.0272 vs the bundled reference (0.0089 over D 0.75–1.95).

## Realism pass · 2026-12-23 · historical notes, stages 1–3 verified above

- User requested incremental improvements across the roadmap, then excluded scanner changes and deprioritized further developer comparisons. Leave both alone. Keep 35 mm, offline, no user scans, original settings available and no commit/push. Update this section as stages pass.
- Pre-change working tree snapshot including untracked source files: `$TMPDIR/opencode/fg-before-realism-20261223-223216.zip` (temporary, 94 files, ZIP checked). Baseline: 58 standard Rust tests + 1 ignored benchmark, 19 JS tests, catalogue validation passed.
- Research: checked 35 mm PGI tables from Kodak E-4046/E-4051/E-4050/E-4040. Ektar 4×6 is a bound (<25); 24 is solely the existing normalization input. Preserve that input. The other two grainifier profiles mix scan passes for already represented stocks; avoid treating them as independent. Montmea PDF links now return 404; rely only on previously recorded qualitative findings. Next: preserve reference output, report coverage, implement and test optional density-dependent spatial layers, channel differences, non-Gaussian shape and spectral halation.
- **Stage 1 verified:** saved 76 original render fingerprints (`$TMPDIR/opencode/fg-r-baseline.txt`, 38 stocks at 0/+2), improved PGI reporting, added expandable stock evidence and `tools/extract_c41.py`. The six 35 mm Kodak print stocks now have 238 RGB characteristic samples in `c41_response.json`. Checked all 714 intersections against rendered PDF ink. These describe density, not noise. Validation, 60 standard Rust tests, 19 JS tests, frontend build/lint passed. Current user clarification: research process/scan conditions where useful but avoid adding controls or multiplying stock/developer permutations. Use the existing workflow selector to compare original vs layered emulsion rendering.
- **Stage 2 implemented:** `src-tauri/src/simulation/layers.rs` uses independent coarse, medium and fine grain fields, tone-dependent variance shares, RGB/dye-specific mixtures, mild variance-normalized non-Gaussian shape and per-layer aperture calibration. HP5/BwXX measured settings keep their own response. Classic remains the default. `Classic vs layered` compares a single stock with the same seed; the right side exports. Targeted tests passed for all 38 stocks, calibrated flat fields, 500T blue-vs-red spatial correlations and reversal behavior. 20 JS tests, lint and build passed. Next: verify classic fingerprint comparison, implement CineStill highlight scatter, run final reference checks, native smoke and packaging.
- **Stage 3:** 76/76 classic fingerprints matched after stage 2. `src-tauri/src/simulation/halation.rs` models broad-band, color-dependent reflection for the three CineStill colour stocks in Layered only. The [CineStill FAQ](https://cinestillfilm.com/pages/frequently-asked-questions) confirms red-sensitive highlight reflection; all widths and gains are estimates. Test passed for warm/cool sources, red reach, transparent emitters and flat fields. Classic halation and stock eligibility unchanged. Next: native comparison checks, larger-frame timings and final packaging.

## Earlier evidence checkpoint · 2026-12-23 · before Layered

- User asked to investigate evidence for more stocks and keep this file updated. Still offline at runtime, 35 mm, no user scanning, no commit/push.
- Found [Clément Montmea, ENS Louis-Lumière, 2023](https://www.ens-louis-lumiere.fr/la-recherche/memoires-et-travaux-de-fin-detudes/etude-de-la-texture-du-film-grain-halation-et-rendu-de-details-recherche-de-pipelines-de-traitement-dimages-redonnant-de-la-materialite-aux-images-numeriques/), English §4.3.4, figs. 39–42: 500T blue grain coarser than R/G and size tends to decrease with exposure. Numerical layer correlation coefficients omitted. Scanner and colour space matter; this is a qualitative cross-check only. The current model uses a common spatial kernel. Verified Kodak 5219t and 5207 describe 48 µm granularity and caution about modified measuring techniques.
- `simulation.rs` / `studio.rs` now return per-proof strength, texture, colour and conditions. `main.js` / `index.html` present both sides with independent labels. Catalogue RGB figures now use the same exposure as the model (green net D=1) for VISION3 and CineStill proxies. `developer_rms.json` is shared by Rust and JS. Stock default is unchanged except for the manufacturer updates below.
- Generated schema diff removes old shell plugin definitions; no such dependency in current Cargo manifest/lock. Left the pre-existing generated files in place.
- Verified and added sources in `tools/build_grain_data.py`: Fujicolor NATURA 1600 013AR313B p. 3 §§9–11 gives RMS 7, 48 µm net D=1 (14th direct reference), 50/125 lines/mm. Fujifilm AF3-207U pp. 72–73 gives Neopan 400 EI 200–3200, 1600 EI 400–3200. C200 resolving power 50/125 (§17). `developer_rms.json` transcribes 18 fitted values for six films from [Schmidt §3](https://www.bernhard-w-schmidt.de/en/methodgrain), checked against his [bar chart](https://www.bernhard-w-schmidt.de/en/grainresults). Optional D-76/XTOL/Rodinal strength at development 0, RMS mode only. D=1 optical; base subtraction unspecified, use gross as explicit assumption. No digitized pictures or claimed size/ISO changes. Some effective speeds in the summary table and individual process pages differ; avoid attributing speeds or recipes.
- Updated README, model documentation, generated reports and attribution. Native smoke and local checks passed (section 4). Apple Silicon build, packaged resources, ZIP integrity and extracted signature verified (section 5). Next research leads in section 7.

</details>

## 1. Current outcome

The app offers **Film Simulation** (35 mm, Layered renderer, default) and **Grain Overlay** (standalone transparent 8-bit PNG or 8-bit composite). Use **18% Gray** at **100%** to inspect grain in Film Simulation. Black and Alpha automatically switch to Grain Overlay.

Implemented:

- Native Rust 35 mm positive simulation (`src-tauri/src/simulation.rs`) with a fixed 24 × 36 mm gate, density-domain grain, scale-aware spatial sampling, 16-bit working buffers, and export/preview parity.
- New `studio.rs` cache and IPC: source, proof, comparison, fitted thumbnail, 1:1 crop, and 16-bit PNG/TIFF export are all backed by the same rendered buffer.
- Photographic test target as the default preview, plus an 11-step wedge, 18% gray, luminance/skin ramps, a public-domain reference photograph, and user image upload.
- Draggable before/after and cross-stock comparison; 100% and 200% views; shared pan position; deterministic seed locking.
- Grain strength reference switch:
  - `rms` (default): models the published 48 µm circular-aperture measurement where a directly usable RMS reference exists; VISION3/CineStill also use the dye-response model.
  - `relative`: older relative-stock-scale model, retained for comparison; VISION3/CineStill use relative RGB curve ratios rather than the dye-response table.
- Color-negative texture switch:
  - `clouds` (default): two-scale dye-cloud/cluster spectrum (6.5 µm / 15 µm, derived from Stephenson & Saunders), where applicable.
  - `single`: one spatial scale per layer.
  - The control is hidden for B&W and slide stocks.
- Output in simulation mode: 8-bit PNG, 16-bit PNG, or 16-bit TIFF. Transparent overlay mode remains 8-bit PNG; overlay compositing remains 8-bit.
- Original particle/Boolean overlay renderer is retained for the transparent-overlay workflow and tests; it is not the default simulation path.

## 2. Files added or materially changed

### New implementation files

- `film-grain-generator/src-tauri/src/simulation.rs` — 35 mm positive renderer, aperture calibration, dye-cloud kernel, dye response interpolation, halation, tests.
- `film-grain-generator/src-tauri/src/simulation/layers.rs` — density-dependent mixture of three spatial scales and channel weights.
- `film-grain-generator/src-tauri/src/simulation/halation.rs` — modelled colour-dependent CineStill highlight scatter.
- `film-grain-generator/tools/extract_c41.py` and `film-grain-generator/c41_response.json` — six Kodak C-41 characteristic curves used for the grain mixture.
- `docs/GEMINI_DEEP_RESEARCH.md` — self-contained external research prompt; keep its assumptions in sync with the renderer.
- `film-grain-generator/src-tauri/src/studio.rs` — in-memory source/proof cache, preview tiles, comparison, save commands, tests.
- `film-grain-generator/src/chart.js` — default photographic test chart and wedge.
- `film-grain-generator/src/view.js` — proof view, zoom/crop requests, split comparison, pan.
- `film-grain-generator/tests/studio.test.js` — view/chart/import tests.
- `film-grain-generator/tools/build_scan_kernels.py` — pinned grainifier spectrum → 7 × 7 kernel builder (maintainer/network only).
- `film-grain-generator/tools/build_dye_response.py` — ECN-2 dye-density + Status M response builder.
- `film-grain-generator/tools/extracted/dye_spectra.json` — approximate 10 nm readings of VISION3 ECN-2 dye-density plots.
- `film-grain-generator/dye_response.json` — generated per-stock RGB response tables.
- `film-grain-generator/developer_rms.json` — manually transcribed microscope fits at optical D=1. This is an input file; the catalogue builder does not generate it.
- `film-grain-generator/scan_kernels.json` — generated measured spatial kernels (89 density bins across 3 scan profiles).
- `film-grain-generator/public/rocket.jpg` — public-domain reference photograph; attribution is in `THIRD_PARTY_ATTRIBUTION.md`.
- `Images Readme/hp5-test-chart.png` — generated HP5 Plus test-chart preview.
- `Images Readme/vision3-comparison.png` — generated VISION3 500T/50D comparison crop.

### Existing files updated

- `film-grain-generator/main.js`, `index.html`, `src/utils.js` — new workspace, controls, chart, comparisons, upload/output flow.
- `film-grain-generator/src-tauri/src/data.rs` — model/provenance fields used by the simulation.
- `film-grain-generator/src-tauri/src/main.rs`, `export.rs` — simulation/studio commands; old particle pipeline retained where needed.
- `film-grain-generator/src-tauri/src/main_tests.rs` — tests for deterministic seeds, provenance, etc.
- `film-grain-generator/src-tauri/Cargo.toml`, `Cargo.lock` — TIFF support and base64 moved to dev-dependencies.
- `film-grain-generator/src-tauri/tauri.conf.json` — description/resources updated.
- `film-grain-generator/tools/build_grain_data.py`, `grain_data.json`, `validate_data.py` — 38-film catalogue handling, source metadata, validation.
- Generated/updated catalogue files: `fixed.json`, `grain_model.json`, `tools/DATA_REQUIREMENTS.md`, `tools/ESTIMATION.md`, `tools/SOURCES.md`, plus `README.md`, `THIRD_PARTY_LICENSES.md`, `film-grain-generator/THIRD_PARTY_ATTRIBUTION.md`.
- `film-grain-generator/.gitignore` — added `__pycache__/`.

## 3. Scientific/model details

### Measured scan profiles

Three bundled grainifier profiles are used:

| Profile | Stock | Exposure | Scans |
|---|---|---|---|
| `hp5-plus-ei1600-1pass` | Ilford HP5 Plus | EI 1600 (+2) | 114 single-pass frames |
| `bwxx-1pass` | CineStill BwXX / Kodak Double-X 5222 | EI 250 | 124 single-pass frames |
| `bwxx-push2` | CineStill BwXX / Double-X | EI 1000 (+2) | 37 three-pass frames |

`scan_kernels.json` contains 29 + 30 + 30 usable density bins. Each bin stores common grain deviation, skew/kurtosis, adjacent correlations, and a normalized 7 × 7 spatial kernel derived from the square root of the green-channel NPS. HP5’s profile is **EI 1600 only**; it is not a box-speed HP5 measurement. BwXX scan developer is unspecified, so push/scan effects are not fully separable.

### Manufacturer RMS aperture calibration

`Advanced → Grain strength reference` defaults to `rms`. For 27 manufacturer references (14 before 2026-12-24), the renderer convolves the spatial kernel with a virtual 48 µm circular aperture (16 × 16 subcell quadrature), and scales the density response so the predicted aperture RMS matches the published `RMS / 1000` at the stated density. The direct references include Kodak Tri-X 400, T-Max 100/400, T-Max P3200, Aerocolor IV 2460, Ektachrome E100, Agfapan APX 400, Agfacolor Vista 100/200/400/800, Agfachrome CTprecisa 100/200, Agfa Aviphot Color X100 PE1, and Fuji Acros 100, Pro 160S/400H, NPC 160, Superia 400, Superia X-TRA 800, C200, Natura 1600, Velvia 50/100, Provia 100F/400X, Provia 400F. E100 and Velvia 100 use gross density; all others use net (Agfa sheets state diffuse D=1.0 without base subtraction, marked as assumed net). PGI stocks stay on their own relative/PGI scale; no PGI-to-RMS conversion is done.

Recent correction: Kodak H-1-5222 (March 2026, p. 2) gives Double-X diffuse RMS **14** (net visual D=1.0, 48 µm aperture, tungsten, D-96 at 21 °C), replacing the earlier estimated value 12 in the generated catalogue. BwXX is recorded as `derived` from that parent reference. EI 250/EI 1000 scan profiles retain their measured amplitudes.

### Color-negative dye model (latest pass)

Files: `tools/extracted/dye_spectra.json`, `tools/build_dye_response.py`, `dye_response.json`, and `simulation.rs`.

- `dye_spectra.json` contains approximate 10 nm readings (410–750 nm) of peak-normalized cyan/magenta/yellow and minimum-density curves from printed Kodak ECN-2 charts:
  - VISION3 50D: H-1-5203, March 2026, pp. 3–4.
  - VISION3 250D: H-1-5207, March 2026, pp. 3–4.
  - VISION3 500T: H-1-5219t, July 2015, pp. 4–5.
  - Dashed/occluded portions were interpolated or visually estimated. These are chart readouts, not raw spectra.
- `build_dye_response.py` uses Status M R/G/B spectral product weights (from python-colormath; BSD-3-Clause attribution recorded in `THIRD_PARTY_ATTRIBUTION.md`) and solves a first-order dye-density transmission model, then uses the published per-channel RMS curves to produce 3 × 3 RGB response rows at each log-exposure point. Output is indexed by green net density.
- Generated table sizes: 92 samples / 63 / 82 for 50D / 250D / 500T.
- At render time, VISION3 and CineStill proxy stocks mix three independent dye fields through the appropriate per-channel response row; the shared fourth field carries zero weight in dye mode. The two-scale kernel follows Stephenson & Saunders’ `W(d=6.5 µm)` and `W(d=15 µm)` average for dye clouds/clusters; cluster level scales the second scale. The spatial model remains a compact 7 × 7 approximation and is not per-stock measured.
- CineStill 50D/400D/800T use the corresponding VISION3 ECN-2 curves as **proxies**, not C-41 measurements. The UI calls this “Derived” where applicable.
- `relative` strength reference disables the VISION3 dye-response table and uses the older relative RGB curve ratios; it is intentionally a comparison mode.

**Important honesty boundary:** RGB RMS targets and aperture readback are checks of implementation against published scalar/curve data. The inter-channel correlations produced by the dye model are calculated predictions, not independently validated measurements of real scans.

## 4. Earlier verification (see current checkpoint above for latest checks)

From `film-grain-generator/`:

- `npm test` → **19 tests passed**.
- `npm run lint` → passed.
- `npm run build` → passed.
- `python3 tools/validate_data.py` → **38 films, 49 sources, 3 manual curve sets** passed. 22 stocks have manufacturer granularity or PGI, 19 have development ranges.
- `python3 tools/data_requirements.py` and `tools/estimation_audit.py` completed and regenerated docs.
- `uvx ruff check tools`, `uvx pyright tools`, `uvx bandit -q -r tools`, `uvx vulture --exclude tests,test --min-confidence 60 tools` → passed.
- Isolated regeneration: all seven catalogue, dye and documentation outputs byte-identical. Fresh download from the pinned scan profile revision gave byte-identical `scan_kernels.json`. Run `build_grain_data.py` twice after changing EI settings because `app_baseline` reads `fixed.json` before the script synchronizes it.
- Native walkthrough passed with `$TMPDIR/opencode/fg-next-smoke.py` (temporary local harness on port 1420, after `npm run build` and `cargo build --offline --locked`). Covered developer selection, locked seeds, disabling on push/relative, mixed comparisons, Natura, CineStill proxy labels, BwXX +2, plate and reset. Reviewed 500T/800T cloud and single samples at 100% and 200% on the chart and SpaceX reference. No obvious banding seen. The 640 × 427 photo shows little difference between textures; the larger synthetic patches are more informative. The earlier session also exercised upload, black and alpha views.

From `film-grain-generator/src-tauri/`:

- `cargo test --locked --offline --quiet -- --include-ignored` → **59 tests passed**.
- `cargo clippy --offline --workspace --locked --all-targets -- -D warnings` → passed.
- `cargo fmt --check` → passed.
- 48 µm readback covered 14 direct and 18 optional developer references (4% tolerance). All were within 1% in this run. Natura RMS 7.028 vs 7.0. Developer-specific Delta 400: D-76 9.972 vs 9.9; XTOL 10.073 vs 10.0; Rodinal 20.146 vs 20.0.
- Latest VISION3 flat-field readback at common log exposure where green reaches D-min + 1.0:
  - 50D observed RGB RMS `[4.555, 4.333, 8.276]` vs targets `[4.56, 4.36, 8.24]`; modeled pixel correlations RG ~0.251, RB ~0.107.
  - 250D observed `[5.783, 5.913, 13.425]` vs `[5.80, 5.97, 13.42]`; RG ~0.232, RB ~0.029.
  - 500T observed `[6.150, 6.989, 19.108]` vs `[6.19, 7.03, 19.07]`; RG ~0.219, RB ~0.014.
- Reduction tests compare RMS and four spatial-frequency bands against explicit high-resolution area averaging at 2× and 4× reduction; outputs were close (RMS ~0.999/1.001 ratio).
- `benchmark_35mm` (ignored test, run with `--include-ignored`) is available for timing; 24 MP mid-gray renders were around 1–2 s in the test build, not a release benchmark.

## 5. Build artifacts

- **Local macOS app rebuilt 2026-12-24 at version 1.2.0** (after all work in this handoff): `film-grain-generator/src-tauri/target/release/bundle/macos/FilmGrainPro.app`
- - **Local ad-hoc ZIP (v1.2.0):** `film-grain-generator/src-tauri/target/release/bundle/macos/FilmGrainPro-1.2.0-macos-arm64.zip` (3,420,282 bytes, SHA-256 `b5ca8d6017893a036bc4bfba47bea4f193a3e02961922f0a28ec13872c7254ba`). Passed `unzip -tq` and `codesign --verify --deep --strict`; arm64 Mach-O; `CFBundleShortVersionString` 1.2.0. The earlier `FilmGrainPro-35mm-2026-12-24-macOS-arm64.zip` (SHA-256 `219ae503…`, version 1.1.0) and older archives (`-two-workflows`, `-layered`, `-developers`, `-35mm`) predate the version bump. The local ZIP is not notarized (ad-hoc signed).
- **GitHub release v1.2.0 assets are built by the `Build Installers` workflow** triggered by tag `v1.2.0` (`createInstaller.yml`): `FilmGrainPro-1.2.0-windows-x64-setup.exe`, `FilmGrainPro-1.2.0-macos-arm64.dmg`, `FilmGrainPro-1.2.0-linux-amd64.deb`. The workflow creates the draft release from `docs/releases/v1.2.0.md`, uploads only those three assets from matrix runners, then flips the draft to latest only after the asset set matches exactly. Check the Actions run and release page for the final build result; live job status is outside this file.
- Release notes: `RELEASE_NOTES.md` and `docs/releases/v1.2.0.md` (identical). Version 1.2.0 is synchronized across `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json` and the Inno Setup `.iss` default. Windows/Linux were not run locally.
- Older ZIPs alongside it: `FilmGrainPro-35mm-two-workflows-macOS-arm64.zip` (previous checkpoint, SHA-256 `c02449ae…`), `-layered`, `-developers`, and `FilmGrainPro-35mm-macOS-arm64.zip` predate the 2026-12-24 work; do not present them as current. Windows and Linux builds were not run.
- `dist/` and `node_modules/` are ignored build outputs; do not commit them.

## 6. Cleanup / review items before committing

1. Leave local generated schema changes separate from feature work unless intentionally refreshing all supported platforms. `windows-schema.json` was not regenerated on macOS.
2. Include required untracked data, Rust, JS, tests, attribution and images in any future commit. Rerun checks after further edits. Never discard the existing changes. Commit/push only with user approval.

## 7. Roadmap and tradeoffs

The two-workflow change is complete. The items below are proposed next steps. No calibration changes, feature additions or release actions have been approved by this roadmap. Paths in this section are relative to `film-grain-generator/`.

### 7.1 Explain the BwXX development jump (panel explanation implemented 2026-12-24; no rescaling)

**What a photographer sees:** on the same even grey, moving BwXX from normal development to a half-stop push can nearly halve the visible variation. A grain-strength change that large can look like a broken control. The following values are standard deviations of 8-bit preview pixels from the same synthetic patch. They describe the app’s behaviour; they have no direct conversion to manufacturer RMS.

| Development | −0.5 | 0 | +0.5 | +1.5 | +2 |
|---|---:|---:|---:|---:|---:|
| BwXX Film Simulation | 5.83 | 14.46 | 7.00 | 8.48 | 12.61 |
| Reference used | Parent estimate | EI 250 scan | Parent estimate | Parent estimate | EI 1000 scan |

**Why it is tricky:** `src-tauri/src/simulation.rs::profile_id` selects scan statistics only at 0 and +2. Intermediate settings use the Double-X parent’s 48 µm D-96 reference with a modelled texture and `main.rs::push_response`. A scanned pixel and a 48 µm aperture average different areas. The two measured profiles also used different scan passes. A smooth line through those numbers could turn scanner softness into a fictitious development effect. A stronger push need not increase every noise metric at every density.

**Status 2026-12-24:** the sweep was rerun after both sampling and catalogue changes with the same conclusion. The panel now appends “No scan profile at this setting; estimated response.” at non-profile BwXX/HP5 settings (`scan_profile_reference_switches_are_explained`), and no measured amplitudes were rescaled. This item is closed unless new matched measurements appear. **First deliverable complete:** [diagnostic table and limitations](docs/GRAIN_RESEARCH_REVIEW.md#development-sweep). The 16-bit BwXX drop from 0 to +0.5 is 33–54% across the tested patches. A virtual 48 µm aperture still shows the dip. The normal and +2 readings are much closer at that aperture on mid-grey. There is no support for normalizing everything to the parent value. Keep the following protocol for extensions:

1. Use `render_proof`, `recipe`, `stats`, `corr` and `read_granularity` in the Rust tests. Set `scan.layered = true` explicitly: the existing test recipe starts in Classic. Recreate the 5669 × 320 sRGB 119 patch with seed 35. Built-in 18% Gray uses 118, so record the exact input. Sweep all nine half-stop settings from −2 to +2 on BwXX, HP5 and Tri-X, then repeat across several seeds and tones. Tri-X is a useful control because it stays on the same type of reference.
2. The sweep records the active reference, mean, 16-bit residual deviation, horizontal/vertical neighbour correlations and virtual 48 µm readback. It includes 5669 and 3000 px widths, not an exact 2× reduction. The width-only check is now complete (see [current checkpoint](#current-checkpoint)). After a sampling fix, test exact 2× reduction and larger frames. Compare at equal bandwidth where possible. Real scan blur and diffuse density remain unresolved.
3. If the references remain incompatible, keep the existing outputs and explain the switch in the existing film panel, for example “EI 250 scan profile” at 0 and “Estimated from Double-X; no +0.5 scan profile” at +0.5. Check `provenance` first to avoid repeating information. If matched measurements support a correction, try it only for the affected estimated settings and label interpolation as estimated. Preserve the measured profiles. Review the example crops and the table before adopting it.

**Ready to move on when:** the diagnostic can be rerun from the repository, differences are traceable to a reference or a documented unknown, and a proposed correction has evidence beyond the calibration data. A documented finding that the sources cannot be combined is a valid outcome. Avoid a blanket change to `push_response`: it also affects other stocks and Grain Overlay.

### 7.2 Evidence that could improve realism

The [research prompt](docs/GEMINI_DEEP_RESEARCH.md) is self-contained. The [first report review](docs/GRAIN_RESEARCH_REVIEW.md) identifies what the sources support. For follow-ups, open the original page or figure, record the edition, film, process, aperture, density basis, pitch, units, uncertainty and reuse terms. Check for repeated scans published under multiple names. Keep raw observations separate from derived values. Record accepted and rejected evidence with reasons. The app must continue to work entirely offline.

| Priority | What improvement could look like | Evidence and risk |
|---|---|---|
| 1. Development | The same +1 or −1 adjustment could change texture differently on two films. Existing slider stays unchanged. | Seek matched exposure/development series, especially pulls. Distinguish changing camera EI from changing development. An EI range alone cannot determine grain gain. Today pulls share an estimated reduction across all stocks. |
| 2. Colour texture | A dark 500T sky could show a different mix of coarse blue and fine red/green texture than a bright neutral patch. | Seek independent RGB noise spectra and cross-channel covariance at several densities with known encoding, process and pitch. Start with 5219, then 5207/5203. Check `simulation/layers.rs` and `dye_response.json`. Individual RMS curves leave channel relationships unresolved. Avoid counting dye overlap twice. |
| 3. Stock coverage | Replace a class estimate with a documented strength reference and show the exact condition in the film panel. | Prioritize Neopan 400/1600, Delta 3200, normal HP5 and FP4 Plus. Check exact Agfa Vista/CT Precisa vintage and producer. Keep PGI, RMS and scan statistics separate. A new strength reference alone says little about grain size or clustering. |
| 4. Highlight scatter | A small warm light on 800T could produce a different halo width and colour from a cool light at similar brightness. | Seek calibrated CineStill C-41 point/edge profiles with scale and exposure. Separate lens flare and scanner bloom. In `simulation/halation.rs`, protect flat fields, alpha and highlight detail; clipped positives cannot recover original light intensity. |

If the research is inconclusive, keep the uncertainty visible and proceed with local testing. A developer or scanner can be useful study metadata without becoming another app setting. Update `tools/build_grain_data.py` and attribution at the source when changing generated catalogue values; validate regeneration in a separate copy first. See [data coverage](film-grain-generator/tools/DATA_REQUIREMENTS.md) and [source list](film-grain-generator/tools/SOURCES.md).

### 7.3 Other improvements worth considering

| Idea | What the person would experience | Conflict or failure to guard against |
|---|---|---|
| Faster editing | Drag a slider on a large photo, release, and get the final result sooner. First measure release-build render time, cancelled work and peak memory at 24 MP and 48 MP, single and comparison. Look for redundant work in `studio.rs` and `simulation.rs`. | Earlier 24 MP test builds took about 5 s for Layered colour versus 1.7 s for Classic. The source and two RGBA16 results alone use about 576 MB at 24 MP. A fast preview that differs from the export undermines trust. Keep seed, crop and export parity. Never save a cancelled or stale render. |
| Easier grain inspection | Remember the previous photo or test target when returning from Black/Alpha. Alternatively, show overlay-only targets inside Grain Overlay and keep 18% Gray easy to find in Film Simulation. | Today Black/Alpha silently change the workflow; returning selects a loaded photo or the chart. Hiding the shortcuts could confuse existing users. Decide the desired navigation before changing it. Preserve the photo, stock, development, seed, zoom and output choices. |
| Better comparison material | Add one licensed, high-resolution photo with sky, skin, fine fabric, shadow and a bright point light. Refresh README screenshots using the two current workflows. | The bundled 640 × 427 photo obscures fine differences. Check licence, credit, package size and existing image noise. Keep the chart, wedge and synthetic tests for reproducible comparisons. A pleasing sample alone cannot validate a model. |
| More reliable regression checks | Turn the temporary native walkthrough into a repeatable repository test using synthetic inputs and isolated output files. Keep a small set of reference crops or summary statistics. | Temporary scripts and hashes disappear. Platform and compiler differences can change byte hashes. Use exact comparisons on a fixed toolchain, statistical tolerances elsewhere. Never write test exports into the user’s actual Downloads folder. |

### 7.4 Checks before accepting changes

- **Protect the baseline.** Capture current outputs before changing algorithms. The existing 76 fingerprints cover Classic at 0 and +2 only. Add a separate Film Simulation baseline including intermediate stops. Never replace a failing baseline until the difference is explained. Keep unrelated user edits and untracked source files intact.
- **Check fidelity.** Run all 50 stocks, aperture readback, channel statistics, size reduction, tile seams, alpha and halation tests. Compare fixed-seed grey, wedge and photographic crops at 100%. Keep measured HP5 +2 and BwXX 0/+2 unchanged unless new evidence and explicit scope justify revising them. Distinguish agreeing with a calibration target from independent validation.
- **Check the two user journeys.** Launch and Reset All → Film Simulation. Change stock without losing adjustments; test Photo → Before / after → Compare stocks and verify the right side exports. Switch to Grain Overlay, inspect Black/Alpha, save the transparent PNG and a composite, then return to Film Simulation. Verify 16-bit PNG/TIFF photo exports and 8-bit overlay alpha after decoding.
- **Record the result.** Run the applicable [commands](#8-useful-commands), record failures as well as passes, update the current checkpoint and identify the last verified bundle. If a change fails, isolate or revert only that change. Keep Windows/Linux verification, signing/notarization and publication as explicit separate release decisions.

## 8. Useful commands

```bash
cd /Users/pano/Documents/GitHub/FilmGrainPro/film-grain-generator

# Frontend
npm test
npm run lint
npm run build

# Native tests (from src-tauri)
cd src-tauri
cargo test --locked --offline --quiet      # standard tests only
cargo test --locked --offline inspect_layered_native_pitch -- --ignored --nocapture
# Manual diagnostic: rows starting with sweep, are CSV, ~73 seconds locally.
cargo test --locked --offline development_sweep -- --ignored --nocapture
# Complete suite including benchmark, Classic fingerprints and both diagnostics:
cargo test --locked --offline --quiet -- --include-ignored
cargo clippy --offline --workspace --locked --all-targets -- -D warnings
cargo fmt --check

# Data regeneration (maintainer; network only for build_scan_kernels.py)
cd ..
python3 tools/build_scan_kernels.py       # requires network; writes scan_kernels.json
python3 tools/build_grain_data.py         # writes catalogue/docs
python3 tools/build_dye_response.py       # writes dye_response.json
python3 tools/data_requirements.py
python3 tools/estimation_audit.py
python3 tools/validate_data.py

# Release macOS app/ZIP (from film-grain-generator)
CARGO_NET_OFFLINE=true npm run tauri build -- --bundles app
cd src-tauri/target/release/bundle/macos
ditto -c -k --norsrc --noextattr --keepParent FilmGrainPro.app FilmGrainPro-35mm-two-workflows-macOS-arm64.zip
unzip -tq FilmGrainPro-35mm-two-workflows-macOS-arm64.zip
codesign --verify --deep --strict FilmGrainPro.app
```

Native walkthrough (needs the app to launch a window; macOS used here):

```bash
cd /Users/pano/Documents/GitHub/FilmGrainPro/film-grain-generator
npm run build
cargo build --locked --offline --manifest-path src-tauri/Cargo.toml
python3 scripts/native_smoke.py
# prints PASS plus saved PNG headers and check values; uses a temporary HOME/Downloads and port 1420.
```

## 9. Key caveats to carry forward

- No raw real scans were acquired in this session; the app works with bundled published profiles/curves and estimates.
- `measured_profiles.json` and the original user work should not be overwritten casually.
- The 35 mm frame model uses the largest centered crop fitting 24 × 36 mm; it cannot infer a different physical film format or a crop/enlargement history from an edited positive.
- CineStill 50D/400D/800T are VISION3 proxy curves, not measured C-41 stocks. CineStill BwXX is derived from Double-X data; BwXX scan profiles cover only EI 250 and EI 1000.
- HP5 Plus EI 1600 is a push measurement; box-speed HP5 remains modelled.
- Color-negative inter-channel correlation and two-scale dye-cloud shape are the newest, least independently verified part of the simulator.
- README now separates the current chart and 50D/500T crop from historical overlay screenshots.
