# FilmGrainPro v1.2.0

Released 2026-12-24

FilmGrainPro v1.2.0 is the largest update since the native simulator: a complete 35 mm film-grain workspace with two focused workflows, 50 researched film stocks, layered colour-emulsion modelling, measured scan profiles and a rebuilt preview pipeline. It remains fully offline, local and 35 mm (24 × 36 mm gate).

## Highlights

- **Film Simulation (default)** and **Grain Overlay** are the two workflows. Film Simulation renders grain from the finished positive; Grain Overlay creates a transparent 8-bit grain plate for editors.
- **50 film stocks** (up from 38), including 12 new verified entries and 35 stocks with manufacturer-published granularity or PGI data.
- **Layered colour-emulsion simulation:** coarse, medium and fine grain populations with tone- and channel-dependent weights, dye-specific RGB mixtures, C-41 characteristic curves, ECN-2 dye response and CineStill highlight reflection.
- **Three measured 4000 dpi scan profiles** for HP5 Plus EI 1600 (+2), CineStill BwXX EI 250 (0) and BwXX EI 1000 (+2), with density-dependent spectra and kurtosis.
- **Stationary oversampled rendering:** every render path now uses compact band-limited pixel-grid kernels when the output is finer than the modelled cell, removing the native-pitch correlation and aperture jumps.
- **Fit-view chart circles and loading overlay fixed**, with geometry and layout regression checks.
- **16-bit working pipeline and exports:** 8/16-bit PNG and 16-bit TIFF from Film Simulation; 8-bit transparent PNG or composite from Grain Overlay.

## New workflows and interface

### Film Simulation
- The default workflow. Grain strength and spatial texture respond to the tones and colour channels of each pixel.
- Uses 48 µm aperture calibration for direct RMS references, digitized VISION3 RGB granularity curves with calculated dye overlap, C-41 density curves for balanced layered texture, and measured scan profiles at matching settings.
- **Before / after** and **Compare stocks** modes with a draggable divider; the right side is the saved result. Shared pan and zoom at Fit, 100% and 200%.
- Photographic test chart (zones, 11-step wedge, 18% gray, skin tones, sky/detail, highlight targets), 18% Gray, Black/Alpha inspection, luminance/skin ramps and upload of your own image.
- Advanced adjustments: separate **Exposure (EV)** and **Development · push/pull** (−2 to +2 in half stops), grain size, grain density, contrast, film age/storage, scanner softness, 2000/4000 dpi sampling, halation, grain strength reference and colour-negative texture.
- **Grain strength reference:** `rms` (default; 27 manufacturer 48 µm diffuse targets plus optional developer fits) and `relative` (earlier relative scale) modes.
- **B&W developer reference:** optional Schmidt microscope RMS fits for six B&W films in D-76, XTOL and Rodinal at development 0.
- **Color-negative texture:** two-scale dye clouds/clusters or single scale.

### Grain Overlay
- Independent transparent particle/Boolean grain plate; Black shows the grain and Alpha shows its opacity.
- Saves 8-bit transparent PNG or 8-bit composite. Normal/Overlay blending affects the composite only.

## Film catalogue — 38 → 50 stocks

All additions use verified manufacturer references and carry source, confidence and condition metadata in the film panel and data files.

| Added stock | Type / ISO | 48 µm diffuse RMS | Source |
|---|---|---:|---|
| Kodak T-Max P3200 | B&W negative, 800 | 18 | Kodak F-4001 Rev. 3-18 (D-76 20 °C; EI range 800–6400; resolving power 40/125) |
| Kodak Aerocolor IV 2460 | Colour negative, 80 | 8.5 | Kodak AS-2652 (aerial C-41, ISO A 80) |
| Agfapan APX 400 | B&W negative, 400 | 14.0 | Agfa F-PF-E3 (2003, original Leverkusen) |
| Agfacolor Vista 100 | Colour negative, 100 | 4.0 | Agfa F-AF-E5 (10/2002) |
| Agfacolor Vista 200 | Colour negative, 200 | 4.3 | Agfa F-AF-E5 (10/2002) |
| Agfacolor Vista 400 | Colour negative, 400 | 4.5 | Agfa F-AF-E5 (10/2002) |
| Agfacolor Vista 800 | Colour negative, 800 | 5.0 | Agfa F-AF-E5 (10/2002) |
| Agfachrome CTprecisa 200 | Colour reversal, 200 | 12.0 | Agfa F-AF-E5 (10/2002) |
| Agfa Aviphot Color X100 PE1 | Colour negative, 100 | 6.0 | Agfa Aviphot technical data (2004-06-15) |
| Fujicolor NPC 160 Professional | Colour negative, 160 | 4 | Fujifilm AF3-141E (Oct 2002) |
| Fujicolor Superia X-TRA 800 | Colour negative, 800 | 5 | Fujifilm AF3-141E (Oct 2002) |
| Fujichrome Provia 400F | Colour reversal, 400 | 13 | Fujifilm AF3-207U |

- **Agfa CT Precisa 100** now uses its own original 2002 F-AF-E5 datasheet value (RMS 10, 48 µm, net assumed) instead of a derived RSX II class value, and joins the 48 µm calibration path.
- **Original Agfa editions are separated from later AgfaPhoto-era entries.** The existing Agfa Vista 200 and Vista 400 remain AgfaPhoto-era proxies under their original names; the new Agfacolor Vista 100/200/400/800 and CTprecisa 200 are the pre-2005 Leverkusen emulsions.
- **Measured development series for Kodak Aerocolor IV 2460:** Kodak AS-2652 reports 8.5 RMS at normal C-41 (3:15), 13.0 at +0.322 stops (+60 s, ISO A 100) and 15.5 at +0.644 stops (+120 s, ISO A 125). Positive development in Film Simulation follows this measured series with linear interpolation and damped extrapolation beyond the measured range. The film panel shows the series explicitly.
- **Coverage:** 50 stocks, 56 primary sources, **35/50** with datasheet granularity (was 22/38), **27** calibrated 48 µm targets (was 14), **20** with documented development/EI data.
- Catalogue sources and estimates are regenerated reproducibly by `tools/build_grain_data.py`, `data_requirements.py`, `estimation_audit.py` and `validate_data.py`.

## Simulation accuracy and realism

- **Native 35 mm density-domain renderer** (`src-tauri/src/simulation.rs`) with a fixed 24 × 36 mm gate, 16-bit RGBA buffers, scale-aware spatial sampling and exact export/preview parity.
- **Measured scan profiles:** grainifier 4000 dpi profiles with 29 (HP5 Plus EI 1600), 30 (BwXX EI 250) and 30 (BwXX EI 1000) density bins; each bin stores common deviation, skew/kurtosis, adjacent correlations and a normalized 7 × 7 spatial kernel from the green-channel NPS. Profile amplitudes retain their measured values; they are not rescaled to the parent-film 48 µm model.
- **Layered emulsion model:** three independent coarse/medium/fine populations (1.5×, 1×, 0.68× width) with density-dependent variance shares, tone- and channel-bias weights, dye-specific mixing, per-layer aperture calibration and mild variance-normalized skew/tail shape.
- **VISION3 colour response:** digitized ECN-2 RGB granularity curves and dye-density spectral plots; Status M response solved for non-negative dye variances with independent cyan/magenta/yellow noise fields. CineStill 50D/400D/800T use corresponding VISION3 ECN-2 proxies and are labelled as such.
- **C-41 print stocks:** digitized Kodak characteristic curves for Portra 160/400/800, Ektar 100, Gold 200 and UltraMax 400 guide layered channel balance; grain strength remains on the PGI relative scale.
- **CineStill highlight scatter:** estimated colour-dependent reflection around highlights in Film Simulation only; calibrated halo measurements remain unavailable and the model is labelled estimated.
- **Aperture calibration:** virtual 48 µm circular aperture convolution (16 × 16 subcell quadrature) scales density response to published RMS values; 27 manufacturer targets and 18 developer fits are checked against rendered flat fields.
- **Sampling corrected across all render paths:** when output pixels are finer than the modelled cell, fields are synthesized from unit white noise on the pixel grid using compact kernels built from `g[n] = Σ taps[k] · sinc(step·n − k)`, truncated and variance-normalized. This is stationary in fractional phase and joins direct lattice sampling continuously at the native pitch.
  - Modelled Film Simulation layers use per-layer kernels.
  - The three measured scan profiles use a per-render table of 1025 per-tone kernels.
  - Non-profile Classic uses one fixed kernel.
  - Native-pitch continuity tests verify neighbour correlation (±0.025), virtual 48 µm RMS (±3.5%), pixel deviation (±2%) and four frequency bands (±8%) across widths around each native pitch and multiple seeds.
  - A 4096-entry inverse-normal lookup replaces box–Muller transcendentals for oversampled noise, reducing 24 MP test-build render times (Portra 400 Layered ≈ 3.2 s, CineStill 800T Layered ≈ 2.7 s; release builds are faster).
- **Deterministic seeds and parallelism:** seeds are locked by default; row tiles are independent, cancellation-safe and verified against block-boundary seams. Seed reproducibility is covered across targets, layers and comparison modes.

## Provenance and honesty

- **Active model panel** always states Strength, Texture, Color and test conditions for the right side and, in stock comparison, the left side.
- **Film panel** separates manufacturer datasheet values, derived values, estimates and unverified baselines, and includes expandable coverage rows for Tone, Texture, RGB, Halation and Development.
- **Reference-switch wording:** for CineStill BwXX and Ilford HP5 Plus, settings without a measured scan profile now state “No scan profile at this setting; estimated response.” next to the measured scan-profile labels at EI 250 / EI 1000 (+2) and EI 1600 (+2).
- **Aerocolor measured development series** is displayed in the film panel and cited in provenance when push is applied.
- Evidence gaps remain documented in `HANDOFF.md` and `docs/GRAIN_RESEARCH_REVIEW.md`: matched pictorial push/pull series, independent colour-negative cross-channel covariance, calibrated CineStill halo profiles, box-speed HP5 Plus RMS and the BwXX/HP5 parent-vs-scan reconciliation are not silently filled with guesses.

## Preview, layout and UI fixes

- **Fit-view chart circles fixed:** preview downscaling now uses symmetric, antialiased `imageops::resize(..., Triangle)` instead of `imageops::thumbnail`, whose fast integer filter shifted subpixel circles by up to 0.79 px and deformed them. Native crops and exports are untouched; regression check keeps centroid within 0.08 px, radii within 0.08 px and area within 1%.
- **Loading bar moved off the comparison/zoom toolbar:** it now lives inside the preview viewport at its top edge, width-limited to the viewport; DOM checks confirm no overlap with proof bars, controls, film panel or interactive elements.
- **Film panel:** added a Measured Development Series row; updates to source labels and Agfa-family origin labels.
- **README, model notes, research review and handoff** updated with current counts, methods and caveats.

## Exports and files

- Film Simulation: 8-bit PNG, 16-bit PNG or 16-bit TIFF of the primary result (right side in comparisons).
- Grain Overlay: 8-bit transparent PNG or 8-bit composite.
- Canvas targets: 16–2048 px; photo input limits: 192 MiB, 100 MP, 16384 px edge; PNG/TIFF/JPEG/WebP/GIF/BMP supported; sRGB workflow without RAW development or ICC conversion.
- Fully self-contained offline app: Tauri/Rust backend, bundled film data, fonts and public-domain reference photo.

## Tests and documentation

- Rust: 79 tests (76 standard passing, 3 manual diagnostics/benchmarks ignored by default), all 79 passing with `--include-ignored`. Includes unified 50-stock coverage, 27 manufacturer + 18 developer aperture readbacks, layered and per-tone stationarity tests, native-pitch continuity tests, spectral reduction bands, halation, alpha, seed determinism and reference fingerprints.
- Reference fingerprints: 100 outputs (50 stocks × development 0/+2); all 74 unchanged legacy fingerprints match the previous baseline byte-for-byte, with two expected Agfa CT Precisa 100 outputs updated for its datasheet calibration.
- Frontend: 20 Vitest tests, ESLint and Vite build pass.
- Data: `validate_data.py` passes 50 films, 56 sources and 3 manual curve sets; Ruff, Pyright, Bandit and Vulture pass; catalogue regeneration is idempotent.
- Native walkthrough: `scripts/native_smoke.py` drives the real debug webview on a local HTTP port with a temporary HOME, covering workflows, loading bar, Fit circles, catalogue panels, provenance, photo upload, zoom, comparison and 16/8-bit saves. It passes and leaves no files in the repository.

## Installers and release assets

Built by the GitHub Actions **Build Installers** workflow (draft → published after all assets verify):

- Windows x64 (Inno Setup 6, per-user install, offline WebView2 runtime): `FilmGrainPro-1.2.0-windows-x64-setup.exe`
- macOS (Apple Silicon arm64 DMG with verified volume icon): `FilmGrainPro-1.2.0-macos-arm64.dmg`
- Linux x64 (Debian/Ubuntu): `FilmGrainPro-1.2.0-linux-amd64.deb`

The macOS app is ad-hoc signed and not notarized. Windows and Linux packages are built in CI; local macOS verification was performed on the release build.

## Upgrade notes

- Version bumped from 1.1.0 to 1.2.0 across package, Rust, Tauri and Inno Setup metadata.
- Existing `Classic` outputs are unchanged except Agfa CT Precisa 100 (now on the 48 µm calibration path using its original datasheet RMS).
- Oversampled Film Simulation renders (output pixels finer than the modelled cell) use a new stationary noise realization; seed statistics are preserved and the native-pitch boundary is now continuous.
- Nothing requires user scans, network access or manually measured film.
