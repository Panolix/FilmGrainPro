# 35 mm photo simulation

`src-tauri/src/simulation.rs` synthesizes grain for a finished sRGB positive. `studio.rs` keeps the oriented source, primary result and optional comparison in memory. Zoom requests a bounded crop or a fitted thumbnail; export writes the same primary buffer. The display is 8-bit. Computation uses floating point and the source and output buffers use 16-bit RGBA. Large images, especially comparisons, can require several times the size of an uncompressed 16-bit frame in RAM.

## Physical scale and tone

The gate is fixed at 36 × 24 mm. Use the largest centered crop of that aspect in the gate: pitch in µm = `min(36000 / long_pixels, 24000 / short_pixels)`. At 4000 dpi a scan cell is 6.35 µm. A square represents 24 × 24 mm. The app cannot infer an earlier crop or enlargement from an edited file.

Exposure multiplies linear light by `2^EV`. CineStill colour films can add two-scale red scatter from clean highlights before grain. The radius is converted from µm at the gate; the knee, radius, tints and gain are modelled. Transparent pixels emit no light. An approximate inverse scan curve inspired by the grainifier VueScan preset places a positive tone `t` at `D = 0.03 + 2.57 t^(1/1.45)`. For reversal film the model reverses tone and residual polarity. This is an assumed positive transfer, not a recovered scene exposure or a full film sensitometry model.

The simulator multiplies a density fluctuation by the local derivative of the forward curve. This first-order approximation avoids shifting the original mean away from clipping. The final 1/12 of the tonal range near either endpoint has reduced headroom. B&W grain uses one neutral residual. Colour grain uses each channel's own tone for the local fluctuation. The positive keeps its original grade.

## Profile selection

In **Film Simulation**, **Basic → Film Stock** and **Development · push/pull** select the reference automatically. Development runs from −2 to +2 in half stops. **Advanced → Exposure (EV)** adjusts brightness independently. Outside the three measured scan settings, simulation and overlay share the [development response](#development--pushpull) below.

| Selection | Evidence used |
|---|---|
| HP5 Plus, +2 | EI 1600, 114 single-pass scans |
| BwXX, normal | Double-X 5222 EI 250, 124 single-pass scans |
| BwXX, +2 | Double-X EI 1000, 37 three-pass scans. Scanner softness and push effect are confounded. |
| VISION3 50D, 250D, 500T | Digitized ECN-2 RMS at common log exposure, calculated dye overlap, estimated spatial shape |
| CineStill 50D, 400D, 800T | VISION3 50D, 250D, 500T proxies respectively; C-41 results can differ |
| Six B&W stocks with an explicit developer selection, development 0 | Independent 48 µm equivalent RMS fits; estimated texture and tone response |
| 27 stocks with 48 µm diffuse RMS and a specified density | Circular aperture calibration by default; estimated spatial shape and tone response |
| BwXX outside the two scan settings | Parent Double-X D-96 reference, derived development response |
| Other combinations, including HP5 at box speed | Family-relative granularity, estimated size, clustering, contrast, and push/pull response |

The **active** label describes the selected stock and development. Catalogue data underneath can describe other conditions. A measured reference replaces the generic push gain. It does not certify adjustments to size, age, optical softness, or exposure. No interpolation between different developers or scan passes is claimed.

**Measured development series.** When a stock carries `development_series` (currently only Kodak Aerocolor IV 2460, from Kodak AS-2652), positive development replaces the generic push gain with the measured 48 µm diffuse RMS ratio: 8.5 at normal C-41 (3:15), 13.0 at +0.322 stops (+60 s, ISO A 100), 15.5 at +0.644 stops (+120 s, ISO A 125). The ratio is interpolated linearly between points; beyond the last point it continues at 0.35× the last segment's slope. The modelled cell size is held fixed because no push size measurement exists. Pulls, Grain Overlay and stocks without a series keep the generic estimate. For BwXX and HP5 Plus, settings without a scan profile say so in the active-model provenance rather than implying a measurement.

## Matching published diffuse granularity

**Advanced → Grain strength reference** selects the aperture model or the earlier relative model. It affects simulation only. Published granularity describes a measuring instrument averaging an area of film. Using that number as a per-pixel deviation would change the result with the scan resolution.

1. At the stock's unmodified estimated pitch, sample a 48 µm diameter circular aperture with 16 × 16 subcells per lattice cell. Normalize the aperture weights to sum to one.
2. Convolve those weights with the unit-variance spatial kernel. The Euclidean norm of that convolution is the standard deviation after the aperture for unit white noise. This accounts for correlations between neighboring cells.
3. Scale the density response so the predicted aperture deviation at the published density equals `RMS / 1000`. For net density add the model's assumed base of 0.03; gross density already includes base. For colour a luma-weighted projection of the shared and independent fields approximates a visual reading on neutral grey. The approximation does not recover the spectral sensitivity of a microdensitometer. Aperture averaging operates on small density fluctuations, a first-order approximation to averaging transmittance.
4. Apply the user's size, development, strength, density, age and scanner adjustments after calibration. These settings intentionally change the result. Print Grain Index has different units. Scan profiles, PGI and class estimates bypass aperture calibration. The VISION3 path uses the same aperture gain with three channel targets instead of a scalar visual target.

The direct references are Kodak Tri-X 400 (HC-110 B), T-Max 100/400 (D-76) and T-Max P3200 (D-76, EI 800), Ektachrome E100, Aerocolor IV 2460 (aerial C-41, ISO A 80), Agfapan APX 400, Agfacolor Vista 100/200/400/800, Agfachrome CTprecisa 100/200 and Aviphot Color X100 PE1 (all original pre-2005 Agfa, basis assumed net), and Fujifilm Acros 100 (Microfine), Pro 160S, Pro 400H, NPC 160, Superia 400, Superia X-TRA 800, C200, Natura 1600, Velvia 50/100, Provia 100F/400X and Provia 400F. E100 and Velvia 100 use gross density; all others use net (Provia 400X reports +1.0, interpreted as net). The December 2026 catalogue additions use Kodak F-4001, Kodak AS-2652, Agfa F-AF-E5/F-PF-E3, the 2004 Agfa Aviphot X100 data sheet and Fujifilm AF3-141E/AF3-207U; see `SOURCES.md`. The Agfa sheets state diffuse D = 1.0 without spelling out base subtraction, so those entries mark the net basis as assumed. `Agfa CT Precisa 100` now uses the original Leverkusen 2002 F-AF-E5 value (RMS 10) as a datasheet entry, the original Agfacolor Vista 100/200/400/800 are separate stocks, and Agfa Vista 200/400 remain AgfaPhoto-era derived proxies. Fujifilm's Japanese NATURA 1600 bulletin 013AR313B, p. 3, §10 gives RMS 7 at net D=1.0. Fujifilm cautions that colour-negative and reversal measurements use different conditions, so comparisons across those classes remain approximate. See [SOURCES.md](SOURCES.md).

The [March 2026 Kodak H-1-5222 sheet](https://www.kodak.com/content/products-brochures/motion-picture/EASTMAN-DOUBLE-X-technical-information.pdf), p. 2, reports a diffuse visual RMS of 14 for Double-X at net D=1.0, exposed to tungsten and processed in D-96 at 21 °C. This is a [parent emulsion reference for BwXX](https://cinestillfilm.com/blogs/news/new-black-and-white-film-from-cinestill-limited-release-of-double-x). The EI 250 and 1000 scan fits retain their own measured amplitudes. The developer of those scans is unspecified.

### Independent developer references

`developer_rms.json` contains 18 numerical results from [Bernhard W. Schmidt, §3](https://www.bernhard-w-schmidt.de/en/methodgrain). Schmidt measured variance at multiple cell sizes on microscope images and fitted a 48 µm equivalent RMS for uniform optical density D=1. The calculation assumes gross D=1 because the table does not specify base subtraction. The fitted apparent structure sizes include the optics and are excluded from the renderer.

Select **Advanced → B&W developer reference** to use the study in RMS mode at development 0. The choice applies separately to each supported stock in a comparison. Stock default, relative mode, push/pull, unsupported stocks and overlays bypass the study. The study covers Tri-X 400, T-Max 100/400, Delta 100/400 and Pan F Plus 50 in D-76, XTOL and Rodinal. The [individual sample conditions](https://www.bernhard-w-schmidt.de/en/linkstofilms) vary in dilution, temperature, effective speed and contrast. Some speeds differ between the summary and sample pages. The selector changes only the RMS anchor; it leaves the image exposure, spatial model and characteristic curve alone.

### VISION3 colour response

`python3 tools/build_dye_response.py` regenerates `dye_response.json` offline. The inputs are the RGB granularity plots in `measured_profiles.json` and approximate 10 nm samples of Kodak's ECN-2 dye and minimum-density plots in `tools/extracted/dye_spectra.json`. See [chart sources and Status M attribution](../THIRD_PARTY_ATTRIBUTION.md). The plots have limited precision, some obscured segments were interpolated, and Kodak notes modified granularity measuring techniques.

1. Interpolate all three channels at a common log exposure. The green net density indexes the table. For a neutral patch where green reaches D-min + 1.0, RGB RMS targets are 4.56/4.36/8.24 (50D), 5.80/5.97/13.42 (250D) and 6.19/7.03/19.07 (500T). Looking up D-min + 1.0 independently in each channel would select three different exposures.
2. Solve for dye amounts using Status M weights and the transmission through the film base and dyes. Compute the local derivative matrix `J` of RGB density with respect to the three dye amounts. Find independent dye variances `v` satisfying `diag(J diag(v) Jᵀ) = σ²_RGB`. Store `J diag(√v)` in RMS units.
3. Interpolate a matrix row for each input channel's neutral-equivalent tone. Mix the independent cyan, magenta and yellow noise fields and scale by `0.001 / aperture_gain`. The shared field has zero weight here. The predicted RGB covariance follows from this mixing. Published marginal deviations alone cannot establish it.

**Relative stock scale** bypasses the dye matrix and aperture gain. It scales individual curve ratios by the family index. In that mode, and for colour stocks without dye tables, each channel mixes 0.8 shared noise with 0.6 independent noise (nominal correlation 0.64). CineStill colour simulations use the corresponding Kodak ECN-2 inputs in both modes; no C-41 covariance measurements are bundled.

## Texture synthesis

**Film Simulation** uses the Layered renderer. Classic remains an internal reference for testing and uses one spatial kernel for each modelled stock. Layered combines independent coarse, medium and fine fields at 1.5×, 1× and 0.68× the base width. The variance shares change with tone and channel. Each field receives its own aperture correction where applicable and a small variance-normalized skew and tail adjustment. The widths, weights and shape corrections are estimates. Both renderers retain the measured scan kernels at the three matching settings.

For Portra 160/400/800, Ektar 100, Gold 200 and UltraMax 400, `tools/extract_c41.py` samples Kodak’s RGB characteristic curves into `c41_response.json`. Layered aligns 18% grey to the midpoint of Kodak’s red density range. The curves guide layer balance; grain strength still uses the relative PGI scale. On CineStill 50D, 400D and 800T, Layered estimates colour-dependent reflection around highlights with a wider red halo. The [CineStill FAQ](https://cinestillfilm.com/pages/frequently-asked-questions) describes the effect. The radii and gains are estimates.

**Color negative texture** (`colorTexture`) works independently of strength. **Dye clouds and clusters** averages two power spectra using nominal 6.5 and 15 µm diameters from [Stephenson & Saunders (2007)](https://doi.org/10.2312/LocalChapterEvents/TPCG/TPCG07/069-072). The clustering tag scales the larger diameter. The calculation includes a square cell aperture and takes a spectral square root to obtain a 7 × 7 kernel. **Single scale** uses one Gaussian kernel. Both scale with stock pitch and size, and calibrated paths recompute the aperture gain for the chosen texture. The switch has no effect on B&W, slide or overlay output.

`scan_kernels.json` contains 89 populated density bins from three published [grainifier profiles](../THIRD_PARTY_ATTRIBUTION.md). `python3 tools/build_scan_kernels.py` downloads the pinned sources and regenerates the spatial data for maintainers. Running the app requires neither network access nor Python. For each 32 × 32 green-channel power spectrum the tool takes the square root, performs a real inverse Fourier transform, crops the central 7 × 7 taps and normalizes for unit variance. The compact kernels approximate the source spectrum, including the original scanner's directionality. The amplitude uses the common grain component. Skew and kurtosis enter a bounded low-order correction. The app does not add a second copy of the measured scanner noise.

The renderer draws coordinate-seeded normal samples in parallel row tiles. It interpolates the kernels and density deviations across tones. Extra optical softness smooths the random field. For smaller images, the renderer computes the covariance of box-averaged cells from the kernel autocorrelation, then takes a finite Fourier square root to synthesize the reduced spectrum.

For finer output than the modelled cell (pixel pitch below the cell, `step < 1`), modelled **Film Simulation** layers are synthesized directly on the pixel grid from unit white noise and a compact kernel. That kernel is the cell kernel sampled by ideal band-limited interpolation, `g[n] = Σ_k taps[k] · sinc(step·n − k)`, truncated to a finite radius and normalized to unit variance. It is stationary: variance and neighbour covariance are independent of the fractional phase between pixels, and as `step → 1⁻` it reduces to the 7 × 7 lattice taps, joining the lattice path continuously. The earlier path bilinearly blended unfiltered lattice noise, which smoothed each fractional phase differently and made neighbour correlation jump as soon as `step` fell below one. The three measured scan-profile settings (HP5 Plus +2, BwXX 0, BwXX +2) have density-dependent spectra, so when `step < 1` they use a per-render table of 1025 tone kernels built the same way from the same interpolated response table. Non-profile Classic (internal reference) uses one fixed kernel from the same construction. The earlier bilinear branch of `Tile::sample` is no longer reached by `render_proof`; direct lattice sampling at `step == 1` remains, and the bilinear branch is kept only for its unit tests. Oversampled pixel-grid noise uses a fast inverse-normal-CDF lookup (`fast_white`); the direct lattice `white()` used by Classic fingerprints is unchanged. Across different resolutions a seed preserves statistics, not individual grain locations. Size changes the pitch; density scales variance and strength scales deviation. The 2000 dpi setting approximates a coarser scan. The original Boolean disc integrator remains a test reference.

## Validation

`cargo test --locked -- reads_back --nocapture` covers 27 manufacturer and 18 developer targets at nominal lattice pitch. A separate 21 × 21 subsampling implementation averages the output with a circular mask and removes the local scan slope. The check allows 4% deviation for sampling variation. `vision3_readback_at_common_log_exposure` checks RGB RMS and all three pairwise correlations against the calculated model.

**External comparison.** Clément Montmea's [Study of film texture (2023)](https://www.ens-louis-lumiere.fr/la-recherche/memoires-et-travaux-de-fin-detudes/etude-de-la-texture-du-film-grain-halation-et-rendu-de-details-recherche-de-pipelines-de-traitement-dimages-redonnant-de-la-materialite-aux-images-numeriques/), English §4.3.4, figures 39–42, reports coarser blue grain on scanned 500T and a tendency toward smaller grain with increasing exposure. Classic uses one spatial spectrum across channels and exposures for VISION3. Layered uses these qualitative trends to guide its channel and tone weights. The study omits numerical layer correlation coefficients. Its scanner and Cineon/LogC4 treatment also differ from this density model. Matching RGB RMS leaves those spatial differences and actual scan covariance unresolved.

From `src-tauri`, run `cargo test --locked simulation::tests -- --nocapture`. The synthetic flat-field checks compare density deviation and horizontal/vertical correlations at D = 0.75, 1.55 and 1.95 for each measured reference. The reduction test compares four spatial frequency bands and RMS at 2× and 4× reduction against an explicitly averaged high-resolution field. Other checks cover oversampling, tile seams, every stock, colour covariance, exposure, ageing, alpha, halation and seed repeatability. `cargo test --locked benchmark_35mm -- --ignored --nocapture` times a 24 MP mid-grey render. These are implementation checks against the source statistics; no independent physical negatives were captured.

The pixel-grid sampler has its own checks. `resampled_layers_match_band_limited_covariance` verifies kernel variance and autocovariance against `Σ_k C(k) · sinc(step·d − k)` for representative cloud and Gaussian kernels across steps from 0.9998 to 0.5 (0.02 per-layer budget; the narrowest Gaussian is worst). `resampled_layers_are_stationary_across_phases` confirms identical variance and neighbour covariance in every fractional-phase bin. `layered_native_pitch_is_continuous` renders 500T and Tri-X at widths around their native pitch (`native − 1 … native + 24`, three seeds) and requires neighbour correlation within 0.025, virtual 48 µm RMS within 3.5%, pixel deviation within 2% and four frequency bands within 8% of the native-width render. `layered_fields_do_not_depend_on_block_origin` and `layered_oversampled_render_is_repeatable_and_seamless` check parallel tile margins and a 5700 px render. `measured_profile_native_pitch_is_continuous` repeats the width-continuity check for the three measured scan-profile settings (HP5 Plus +2, BwXX 0 and +2; same tolerances, seeds 35 and 1776), and `measured_profile_fields_do_not_depend_on_block_origin` checks the per-tone kernel margins. `fit_preview_keeps_circle_geometry` checks that Fit-mode resampling preserves highlight-circle centroid, radii and area. These tolerances are engineering bounds for the sampler join, not measured film specifications. Preview Fit resampling uses `imageops::resize(..., FilterType::Triangle)` because `imageops::thumbnail` shifted subpixel positions and deformed the chart circles by up to 0.8 px.

# Transparent overlay model

The following describes the separate particle plate in `main.rs`. Its output is independent of the underlying picture. Normal or Overlay blending is applied only to the 8-bit composite.

## Data flow

```
grain_model.json  ──►  GrainModel (cached with OnceLock)
                         │
                         ├─ graininess (RMS / PGI)  ─► grain_index()  ─► grain amplitude
                         ├─ grain_size_um (mean/σ)   ─► size sampling + grain count
                         └─ morphology.family        ─► shape key (tabular / sigma / irregular)
```

## Amplitude

- `grain_index()` normalises the published graininess to 0–1 **within its measurement
  family** (Kodak PGI 24–48, Fuji colour-negative RMS 3–5, Kodak motion-picture
   negative curve reads 4–8, reversal RMS 6–12, B&W RMS 6–22). Films with no
  published value fall back to an ISO-based expectation.
- A per-class weight is then applied — B&W `1.0`, colour negative `0.8`, slide `0.65` —
  so silver grain reads strongest and reversal slides the finest.
- Base grain opacity = `(0.15 + 0.40 · grain_index) · class_weight` (× small random
  jitter), then scaled by the film contrast level, the on-screen Opacity slider, and the
  exposure factor.
- The renderer maps opacity with a gamma (`alpha = opacity^0.8 · 255`), so the Opacity
  slider has effect without the previous `×2` saturation.

## Grain count

`density_per_mm2` is **not used** (no manufacturer value exists). Count is calibrated from
the sourced grain size:

```
size_scale  = clamp((0.9 / mean_size_um)^2, 0.3, 3.0)
grains      = 70000 · min(w·h/1024², 1.0) · density_multiplier · size_scale
```

Finer emulsions place more (smaller) grains; coarser films fewer. The canvas is
treated as a film frame rather than a fixed texture: grain count stays at the
1024 px baseline above 1024×1024 (clamped at 1.0) while grain pixel size scales
with `sqrt(w·h/1024²)`, so a larger canvas is a higher-resolution scan of the
same frame. The `0.9 um` reference and `70000` constant are calibration
choices, not measurements.

## Shape / clustering

- Shape key comes from `morphology.family` (tabular/core-shell → tabular, sigma → sigma,
  cubic → irregular), so T-GRAIN and core-shell films are no longer mishandled.
- Clustering is applied **once**, in `generate_grains_advanced`, using the per-film
  `cluster_size` string from `fixed.json` (e.g. `2-4_grains`). The previous second
  clustering pass (from `more.json`) has been removed.

## Colour / halation

- Every film has a deterministic base tint (`color.json` RGB + `more.json` crossover +
  `primary_cast` multiplier); per-grain colour variation is sampled from `color.json`
  ranges (plus per-channel ±8% emulsion-layer jitter for colour films) inside each
  render, never cached per worker thread.
- Halation is driven by `grain_model.json` (`enabled`, `intensity` soft/strong,
  `radius_um`). CineStill 50D/400D use soft halation and 800T uses strong halation;
  flagged `halation: true` grains are tinted red-orange to approximate red-layer scatter.

## Development · push/pull

The development slider uses each film's **published push data**
(`grain_model.json` → `push` / `ei_range`) where available:

- `push_latitude_stops()` reads the film's push table (`push.stops`) or EI range
  (max ÷ rated ISO). An explicit EI range that does not extend above the rated ISO
  (e.g. Pan F Plus 50: EI 25–50) means zero push latitude, not a class default;
  class defaults apply only when no push/EI data exists.
- `push_response()` returns (size, opacity) multipliers: pushing within the film's
  latitude raises grain strongly, flattens beyond it, and pulling lowers grain.
- At +2, Tri-X (latitude 3) receives the full push adjustment, Velvia 50 (latitude 1) receives a reduced adjustment for the second stop, and Pan F receives the reduced adjustment throughout. Each stop beyond the documented range counts as 0.35 stops in this model.
- Each stop of pull reduces the stock's base grain size by 5% and strength by 12%. These estimates are shared across stocks.

## Still modelled / to measure

| Item | Status |
|---|---|
| Grain count constant (70000, 0.9 um reference) | calibration, not measured |
| Grain size µm | literature/ISO-class estimate (no datasheet value) |
| Per-film grain colour weights | `color.json` baseline (unverified), applied deterministically per film + jittered per grain |
| Halation radius/intensity | derived from film class (soft/strong, 120 µm), not measured |
| Clustering probability | `fixed.json` baseline (unverified) |

Legacy baseline data that does not drive the renderer is kept only for provenance:
`imagecolors.json`, `more.json` `aging_effects` / `clustering_data`, and unused
fields in `fixed.json` (density/mm², prominence, digital-simulation hints). The active
inputs are `grain_model.json`, `color.json`, `variation.json`, and `more.json`
`color_crossover`; `tools/validate_data.py` enforces their invariants in CI and `fixed.json`
metadata is synchronised from `grain_model.json` by `build_grain_data.py`.

See `MEASUREMENT.md` for how to replace the modelled fields with measured values
and `DATA_REQUIREMENTS.md` for current data coverage.

## Extracting values from datasheet curves

`digitize_curve.py` pulls numeric data out of the graphical curves in the manufacturer
PDFs (spectral sensitivity, characteristic/sensitometric, granularity, MTF, reciprocity).
It uses ghostscript + ImageMagick, so it needs no Python imaging libraries.

```
python3 digitize_curve.py render datasheet.pdf <page> 600 page.png
python3 digitize_curve.py detect page.png                 # locate the plot frame
python3 digitize_curve.py digitize page.png \
    --box X0 Y0 X1 Y1 --xdata XMIN XMAX --ydata YMIN YMAX \
    --channel dark|r|g|b --out curve.csv
python3 digitize_curve.py overlay page.png --box ... --xdata ... --ydata ... --out check.png
```

`--box` is the plot rectangle in pixels; `--xdata`/`--ydata` are the axis value ranges
(printed on the chart). The data y-axis is assumed to increase upward by default
(top of box = YMAX); pass `--no-invert-y` if the chart's y values increase downward.
Use `--channel r|g|b` to separate overlaid coloured curves. Verified against a
synthetic chart of a known function (max error < 0.01). Charts that overlay two scales
(e.g. Kodak granularity-over-characteristic) need the box restricted to one curve set.
