# Deep Research brief: fill the missing per-stock data for FilmGrainPro (57-stock library, v1.3.2)

Act as a photographic scientist and research librarian. Find public, verifiable per-stock measurements and data that can fill the missing gaps in an offline 35 mm film-grain simulator called FilmGrainPro. Everything you need about the simulator and its current coverage is in this brief. You have no access to the project, its files or earlier conversations. Do not ask for them, search for its source code, or assume anything about the implementation beyond this description. Search the public literature, manufacturer archives and open datasets. Write the report in English.

**Main objective:** For each of the 57 film stocks below, determine which missing data points can be filled from public sources or public measurements, and which cannot. Deliver a per-stock gap-closure matrix and copy-ready data. Spend most of your effort on priorities 1–3 (spatial statistics, colour noise covariance, push/pull response); do not spend time on general film reviews or sample photos. A single well-documented, comparable measurement is worth more than dozens of qualitative articles. Never invent values, citations, pages or datasets. When nothing usable exists, say so explicitly and identify what measurement would close the gap.

## How the simulator uses the data

- The app works on a finished sRGB positive with unknown camera, crop, exposure and editing history. Film Simulation uses a **Layered** model at a 36 × 24 mm gate; effective sampling pitch in µm is `min(36000 / long_side_pixels, 24000 / short_side_pixels)`; the 4000 dpi reference is 6.35 µm. A negative is assumed to follow `D = 0.03 + 2.57 · t^(1/1.45)` for normalized positive tone `t`, and density fluctuations are mapped back through the local slope. Reversal film reverses tone and residual polarity; B&W grain is neutral. Grain Overlay uses the older particle renderer and does not need separate research.
- For each render the model uses the strongest applicable evidence for the active stock, development setting and workflow, in this order:
  1. **Measured scan profile** — density-dependent spatial spectrum, amplitude, skew/tail and effective spatial-width prior from 4000 dpi scans. Currently available only for three settings: HP5 Plus +2 (EI 1600), CineStill BwXX 0 (EI 250) and BwXX +2 (EI 1000), from grainifier profiles.
  2. **VISION3 H-1 RGB granularity curves + calculated dye response** — digitized H-1 granularity curves and a calculated dye-overlap covariance matrix. Currently VISION3 50D, 250D and 500T; CineStill 50D, 400D and 800T use the matching ECN-2 curves as unverified C-41 proxies.
  3. **48 µm RMS aperture calibration** — a published diffuse RMS value (and its optical density) is converted to grain strength by modelling the 48 µm circular measuring aperture. Currently 35 of 57 stocks (34 manufacturer datasheets + CineStill BwXX derived from the Double-X reference). Kodak Print Grain Index (PGI) stocks use a relative print scale instead (6 stocks).
  4. **Estimated fallback** — morphology-family and ISO-based estimated lognormal grain size (`sigma ≈ 0.35`), family-relative strength, class-level H&D toe/shoulder slope (range 2.6 for B&W negative, 3.4 for colour negative) or a class reversal trend for slides, and generic colour mixing (0.8 shared + 0.6 independent fields) where no dye matrix exists.
- Additional layers currently used: measured Aerocolor IV 2460 positive-development RMS series (3 points; no pulls); Bernhard W. Schmidt D-76/XTOL/Rodinal 48 µm equivalent RMS fits (6 B&W films × 3 developers; D-76 is the default RMS baseline for the estimated Ilford Delta 100/400 and Pan F Plus 50, and explicit developer choices apply at development 0 for all six); digitized Kodak C-41 characteristic curves for six print stocks (Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400 — mean density only, used to modulate the channel slope of layered grain); modelled CineStill halation (50D/400D soft, 800T strong; 120 µm radius, red/orange `#ff3b1f`, all derived estimates, not measured).
- Push/pull (`Development`, −2 to +2 stops) currently uses published push/EI latitude where available (22 stocks) or class defaults otherwise. For push `p` with latitude `L`: `e = min(p,L) + 0.35·max(0,p−L)`, size multiplier `1 + 0.06e`, deviation multiplier `1 + 0.22e`. For pull `q`: `1 − 0.05q` size and `1 − 0.12q` strength for every stock. These are hypotheses, not measured per-stock curves. The measured Aerocolor IV series replaces the push gain for that one stock.
- Grain size, clustering/correlation length and spatial spectra are the main limits on uniform realism. Every stock has a complete catalogue record (class, ISO, graininess entry, morphology family, estimated size, clustering tag, halation flag, push/EI slots, notes), but the evidence behind those fields varies strongly. `Halation` is deliberately disabled for Kodak VISION3 stocks because their anti-halation layer is intact; CineStill stocks have it removed. The app needs no extra controls, formats, grading features or scanner simulation.

## Current coverage snapshot (what is already known — search beyond these starting points)

- **57 stocks**: 15 B&W negative, 30 colour negative, 12 colour slide.
- **Graininess anchor**: 42 manufacturer datasheets (36 diffuse RMS + 6 Kodak PGI), 6 derived (CineStill 50D/400D/800T/BwXX from VISION3/Double-X curves; Agfa Vista 200/400 from Fuji class values), 3 digitized from VISION3 H-1 green-channel curves (closest thing to a scalar), 6 estimated (Fuji Neopan 400/1600, Ilford Delta 100/400/3200, Pan F Plus 50).
- **48 µm RMS with published density**: 35/57. Missing for 22: Kodak Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400, Vision3 50D/250D/500T, CineStill 50D/400D/800T, Fuji Neopan 400/1600, Ilford Delta 100/400/3200, HP5 Plus, FP4 Plus, Pan F Plus 50, Agfa Vista 200/400. HP5 Plus (RMS 16) and FP4 Plus (RMS 10) have datasheet values but no published aperture/density basis.
- **Measured spatial spectra**: only the three settings above (HP5 Plus +2, BwXX 0/+2). No other stock and no other push/pull setting has a measured density-dependent spectrum. Only HP5 Plus and BwXX reuse a measured spatial-width prior (0.548 / 0.552 cells) outside those exact settings.
- **Grain-size distribution**: 0/57 measured; all are class/ISO estimates. **Clustering / correlation length**: 0/57 measured; all are unverified app baselines.
- **Colour noise covariance / digitized colour noise curves**: 6/42 colour stocks (3 VISION3 + 3 CineStill proxies). The 6 Kodak C-41 stocks have mean-density characteristic curves only, not noise covariance. 18 colour negatives have neither noise curves nor characteristic curves; all 12 slide stocks have no digitized noise curves (class reversal trend only).
- **Push/EI latitude**: documented for 22/57 (13 push tables, 17 EI ranges, 8 overlap); no push or EI data for 35 stocks. Measured development series for 1 stock (Aerocolor IV 2460, push only). Pulls are wholly generic.
- **Developer study fits**: 6/15 B&W films (Tri-X 400, T-Max 100/400, Delta 100/400, Pan F Plus 50) × D-76/XTOL/Rodinal. Missing for 9 B&W stocks.
- **Halation**: 3 CineStill stocks, derived parameters only. No measured PSF/halo radius/intensity exists for any stock.
- **Per-roll / batch uncertainty**: only HP5 Plus and BwXX have recorded per-roll spread. Missing for 55 stocks.
- **Info-only fields**: resolving power present 19/57; reciprocity present 17/57. Neither drives the grain renderer; low priority.
- **Existing profiles use 89 populated density bins** from the three grainifier profiles; raw per-roll statistics and combined 1-/3-pass validation profiles are documented in `tools/scan_pass_uncertainty.json` in the project (not accessible to you; just context).

## Per-stock status table

Legend: **Graininess** = current catalogue value and confidence (`datasheet RMS/PGI`, `derived`, `curve` = digitized VISION3 H-1 green RMS, `estimated`). **48 µm RMS** = has diffuse RMS with published density/aperture. **Push/EI** = documented push or exposure-index latitude (`series` = Aerocolor measured series only). **Curves** = `H1+dye` (digitized VISION3 H-1 curves + dye matrix, or CineStill proxy) or `C41 mean` (digitized C-41 characteristic curves only). **Scan profile** = measured spatial profile exists. **Study fit** = has D-76/XTOL/Rodinal microscope fits. **Halation** = modelled, derived parameters only.

| Film | Class | Graininess | 48 µm RMS | Push/EI | Curves | Scan profile | Study fit | Halation |
|---|---|---|---|---|---|---|---|---|
| Agfa Aviphot Color X100 PE1 | C-neg | datasheet RMS 6 | yes | — | — | — | — | — |
| Agfa CT Precisa 100 | Slide | datasheet RMS 10 | yes | — | — | — | — | — |
| Agfa Vista 200 | C-neg | derived 4.5 | — | — | — | — | — | — |
| Agfa Vista 400 | C-neg | derived 4.5 | — | — | — | — | — | — |
| Agfachrome CTprecisa 200 | Slide | datasheet RMS 12 | yes | — | — | — | — | — |
| Agfacolor Vista 100 | C-neg | datasheet RMS 4 | yes | — | — | — | — | — |
| Agfacolor Vista 200 | C-neg | datasheet RMS 4.3 | yes | — | — | — | — | — |
| Agfacolor Vista 400 | C-neg | datasheet RMS 4.5 | yes | — | — | — | — | — |
| Agfacolor Vista 800 | C-neg | datasheet RMS 5 | yes | — | — | — | — | — |
| Agfapan APX 400 | B&W | datasheet RMS 14 | yes | — | — | — | — | — |
| CineStill 400D | C-neg | derived 5.97 | — | yes | H1+dye | — | — | derived |
| CineStill 50D | C-neg | derived 4.36 | — | — | H1+dye | — | — | derived |
| CineStill 800T | C-neg | derived 7.03 | — | — | H1+dye | — | — | derived |
| CineStill BwXX | B&W | derived 14 | yes | yes | — | yes | — | — |
| Fuji Acros 100 | B&W | datasheet RMS 7 | yes | — | — | — | — | — |
| Fuji Astia 100F | Slide | datasheet RMS 7 | yes | yes | — | — | — | — |
| Fuji C200 | C-neg | datasheet RMS 4 | yes | — | — | — | — | — |
| Fuji Natura 1600 | C-neg | datasheet RMS 7 | yes | — | — | — | — | — |
| Fuji Neopan 1600 | B&W | estimated 18 | — | yes | — | — | — | — |
| Fuji Neopan 400 | B&W | estimated 12 | — | yes | — | — | — | — |
| Fuji Pro 160S | C-neg | datasheet RMS 3 | yes | — | — | — | — | — |
| Fuji Pro 400H | C-neg | datasheet RMS 4 | yes | — | — | — | — | — |
| Fuji Pro 800Z | C-neg | datasheet RMS 5 | yes | — | — | — | — | — |
| Fuji Provia 100F | Slide | datasheet RMS 8 | yes | yes | — | — | — | — |
| Fuji Provia 400X | Slide | datasheet RMS 11 | yes | yes | — | — | — | — |
| Fuji Sensia 400 | Slide | datasheet RMS 13 | yes | — | — | — | — | — |
| Fuji Superia 1600 | C-neg | datasheet RMS 7 | yes | — | — | — | — | — |
| Fuji Superia 200 | C-neg | datasheet RMS 4 | yes | — | — | — | — | — |
| Fuji Superia 400 | C-neg | datasheet RMS 4 | yes | — | — | — | — | — |
| Fuji Velvia 100 | Slide | datasheet RMS 8 | yes | yes | — | — | — | — |
| Fuji Velvia 50 | Slide | datasheet RMS 9 | yes | yes | — | — | — | — |
| Fujichrome Provia 400F | Slide | datasheet RMS 13 | yes | — | — | — | — | — |
| Fujicolor NPC 160 Professional | C-neg | datasheet RMS 4 | yes | — | — | — | — | — |
| Fujicolor Superia X-TRA 800 | C-neg | datasheet RMS 5 | yes | — | — | — | — | — |
| Ilford Delta 100 | B&W | estimated 7 | — | yes | — | — | yes | — |
| Ilford Delta 3200 | B&W | estimated 22 | — | yes | — | — | — | — |
| Ilford Delta 400 | B&W | estimated 11 | — | yes | — | — | yes | — |
| Ilford FP4 Plus | B&W | datasheet RMS 10 | — | yes | — | — | — | — |
| Ilford HP5 Plus | B&W | datasheet RMS 16 | — | yes | — | yes | — | — |
| Ilford Pan F Plus 50 | B&W | estimated 7 | — | yes | — | — | yes | — |
| Kodak Aerocolor IV 2460 | C-neg | datasheet RMS 8.5 | yes | series | — | — | — | — |
| Kodak Ektachrome E100 | Slide | datasheet RMS 8 | yes | yes | — | — | — | — |
| Kodak Ektachrome E100VS | Slide | datasheet RMS 11 | yes | — | — | — | — | — |
| Kodak Ektachrome E200 | Slide | datasheet RMS 12 | yes | yes | — | — | — | — |
| Kodak Ektar 100 | C-neg | datasheet PGI 24 | — | — | C41 mean | — | — | — |
| Kodak Gold 200 | C-neg | datasheet PGI 44 | — | — | C41 mean | — | — | — |
| Kodak Portra 160 | C-neg | datasheet PGI 28 | — | — | C41 mean | — | — | — |
| Kodak Portra 400 | C-neg | datasheet PGI 37 | — | — | C41 mean | — | — | — |
| Kodak Portra 800 | C-neg | datasheet PGI 48 | — | yes | C41 mean | — | — | — |
| Kodak T-Max 100 | B&W | datasheet RMS 8 | yes | yes | — | — | yes | — |
| Kodak T-Max 400 | B&W | datasheet RMS 10 | yes | yes | — | — | yes | — |
| Kodak T-Max P3200 | B&W | datasheet RMS 18 | yes | yes | — | — | — | — |
| Kodak Tri-X 400 | B&W | datasheet RMS 17 | yes | yes | — | — | yes | — |
| Kodak UltraMax 400 | C-neg | datasheet PGI 46 | — | — | C41 mean | — | — | — |
| Kodak Vision3 250D | C-neg | curve 5.97 | — | — | H1+dye | — | — | — |
| Kodak Vision3 500T | C-neg | curve 7.03 | — | — | H1+dye | — | — | — |
| Kodak Vision3 50D | C-neg | curve 4.36 | — | — | H1+dye | — | — | — |

## Research questions in priority order

### 1. Per-stock spatial statistics (highest impact)

Find public data that can replace the estimated grain size, unverified clustering tag and analytic spatial kernels for each stock:

- **Grain-size distribution** — mean equivalent diameter and spread (σ or distribution shape, per-channel if available) for all 57 stocks. Manufacturer datasheets do not publish it; look for measured scan statistics, microscopy/autocorrelation studies, theses and open datasets. State whether the measurement is developed silver, dye clouds, or scanned apparent grain, and give optical density/conditions.
- **Clustering / spatial correlation** — cluster probability, correlation length (µm or pixels with pitch), fractal dimension or spatial variance function for all 57 stocks, or at least for representative stocks per emulsion family. Identify the measurement method.
- **Density-dependent spatial spectra** — per-channel or green-channel noise power spectra (NPS), Wiener spectra, autocorrelation or fitted kernel parameters at several optical densities (shadow / midtone / highlight), ideally over a range of push/pull settings, for every stock that has any public data. Priority: stocks with no measured spectrum at all (55 stocks), then additional settings for HP5 Plus and BwXX, then additional densities for the three measured settings. Useful raw datasets (uniform patches / flat-field scans, 35 mm, 4000 dpi preferred, with scanner metadata) are as valuable as published spectra. Grainifier-style open repositories, Zenodo/OSF, university theses, J-STAGE/IS&T/SPIE/SMPTE papers, and published flat-field scans all count.
- For any dataset include: stock/edition, process/developer, EI and development, scanner and pixel pitch, optical density and basis (net/gross), channel/encoding, linearization, noise-reduction/sharpening/resampling status, sample size/rolls, uncertainty, licence. Distinguish real film noise from scanner/sensor noise and image detail. If only plotted curves exist, give the page/figure, axes/units and a reproducible extraction method.

### 2. Colour-channel noise covariance and colour curves (for the 36 colour stocks without H-1/dye data)

For colour negatives and slides, marginal RMS values do not determine cross-channel correlations. Seek, for the 36 uncovered colour stocks (18 colour negatives with no curves, 6 Kodak C-41 stocks with mean curves only, 12 slides):

- per-channel R/G/B variance or RMS vs density, and covariance/correlation matrices (σ²RG, σ²RB, σ²GB or correlations) or cross-power spectra at multiple densities;
- digitized characteristic curves for the 18 colour negatives that lack them and the 12 slide stocks; digitized granularity-vs-density curves (RGB) wherever available;
- spectral-sensitivity curves or dye-absorption data that could justify per-channel weights/mixing;
- direct evidence on whether CineStill 50D/400D/800T C-41 behaviour differs from the VISION3 50D/250D/500T ECN-2 proxies, and any measured RGB covariance for the six Kodak C-41 print stocks.

Separate mean-density/sensitometric curves from noise statistics — do not present one as the other. State channel convention (dye-layer density, Status M, scanned sRGB, etc.) and whether data came from negative or positive/scanned images.

### 3. Push/pull and development response (all stocks)

Find matched grain-vs-development measurements or published push/EI data for the 35 stocks lacking push/EI latitude and for pulls everywhere:

- Grain size, grain strength/RMS or spatial statistics vs development (normal, ±1, ±2 stops), ideally with comparable exposure, density, aperture and process; matched sets on one film/developer/scanner are the priority.
- Digitize remaining manufacturer push/EI tables for the following stocks that currently lack both fields: Kodak Ektar 100, Gold 200, UltraMax 400, Portra 160/400, Vision3 50D/250D/500T; Fuji Acros 100, Pro 160S, Pro 400H, Superia 400, C200, Natura 1600; Agfa CT Precisa 100, Vista 200/400, Agfacolor Vista 100/200/400/800, Agfachrome CTprecisa 200, Agfapan APX 400, Agfa Aviphot Color X100 PE1; CineStill 50D/800T; Aerocolor IV 2460; Fujicolor NPC 160, Superia X-TRA 800, Pro 800Z, Superia 1600/200; Provia 400F, Sensia 400; Ektachrome E100VS.
- For the 22 stocks with documented latitude, check whether published values are genuinely based on grain measurements or only push times/EI; find any measured grain-vs-push curve (including pulls) that can replace the generic formula.
- Extend Aerocolor IV 2460's measured C-41 series (currently push 0 to +0.644 stops at 3 points) with more development points or pulls, and find comparable series for other colour stocks.

### 4. Granularity anchors, developer fits and missing curves

- **Non-datasheet graininess (15 stocks):** find manufacturer or traceable independent diffuse RMS/PGI values with aperture, density and basis for:
  - estimated (6): Fuji Neopan 400, Neopan 1600, Ilford Delta 100, Delta 400, Delta 3200, Pan F Plus 50;
  - derived (6): CineStill 50D, 400D, 800T, BwXX; Agfa Vista 200, 400 (identify exact edition/producer/era; distinguish Agfa, AgfaPhoto and rebrands);
  - curve-only (3): Kodak Vision3 50D, 250D, 500T (look for any direct scalar RMS/PGI, or confirm only curve values exist).
- **48 µm RMS/density context for 22 stocks** (list above), including missing aperture/density basis for HP5 Plus (RMS 16) and FP4 Plus (RMS 10), and direct measurements for PGI stocks if they exist.
- **Developer study fits for 9 B&W stocks** without D-76/XTOL/Rodinal equivalents: Fuji Acros 100, Neopan 400, Neopan 1600, Ilford Delta 3200, HP5 Plus, FP4 Plus, CineStill BwXX, Kodak T-Max P3200, Agfapan APX 400. Any comparable independent B&W developer RMS/grain-size measurements (with developer, dilution, temperature, EI, density/aperture) are welcome.
- **Per-roll repeatability data** (spread across rolls/scans) for any stock beyond HP5 Plus/BwXX.

### 5. Halation measurements (CineStill and others)

Find calibrated highlight-spread measurements for CineStill 50D, 400D and 800T: halo radius/half-width, radial falloff, gain/intensity, wavelength or channel dependence, dependence on highlight brightness, and stock-generation/backing details. The simulator currently derives a 120 µm radius with soft (50D/400D) or strong (800T) red-orange scatter. Look for optical controls separating halation from lens flare, sensor blooming, diffusion filters and scanner effects. Check whether any non-CineStill stock has measurable halation; if evidence says none, say so. Any measurement on real CineStill C-41 scans with known pitch/magnification is useful.

### 6. Low-priority catalogue completeness

Only if easily found: resolving power for the 38 stocks without it and reciprocity data for the 40 stocks without it. Neither feeds the grain renderer, so do not let these displace questions 1–5.

## Evidence and reporting rules

- Search manufacturer archives and technical PDFs (Kodak, Fujifilm, Ilford/HARMAN, Agfa, Foma, CineStill), J-STAGE, IS&T, SPIE, SMPTE, university theses and repositories (e.g. ENS Louis-Lumière), Zenodo/OSF, open-data repositories, technical conference supplements, patents and cited bibliographies. Search in English, Japanese, German and French where useful. Follow references to primary sources. Try terms such as diffuse RMS granularity, granularity curve, noise power spectrum, Wiener spectrum, cross-spectral density, autocorrelation, grain size distribution, Selwyn granularity, `rms granularity`, `granularité diffuse`, `spectre de puissance du grain`, `Körnigkeit`, `Feinkörnigkeit`, `食粒`, `粒状性`, `粒状度`, forced development/push processing granularity, halation/irradiation/light scattering around highlights.
- For every value give: source (organization/author, exact title, edition/date, stable URL/DOI), page and table/figure/panel, a short supporting quotation or exact table label, and whether you inspected the original, a plot, a secondary citation or only an abstract. Never fabricate values or citations. Different mirrors of the same source count once. Mark blocked or inaccessible leads separately.
- Preserve original units and scale. Distinguish optical density from linear transmission, net from gross density, σ_D from 1000·σ_D, RMS from variance, diameter from radius, spatial frequency from physical distance, excess kurtosis from ordinary kurtosis. Do not convert PGI, ISO, resolving power, film MTF or undeveloped crystal diameter into visible grain RMS or grain size. Distinguish developed silver, dye clouds and apparent scan texture. Avoid mixing formats, print stocks, camera negatives, reversal stocks or processing standards without stating the limitation.
- If a source is a plot/image, give digitized readouts separately from printed numbers, state the digitizing uncertainty/axis interpretation; if the image is insufficient, leave the value unknown and report the lead. State licensing/attribution for numerical data, downloadable files and images separately; leave unclear reuse rights as unknown.
- Do not assign the user any scanning or laboratory work. Where public data does not exist, state the gap, what measurement would close it, and the minimal variables to record (stock/edition, format, EI, exposure, developer/process/temperature/agitation, scanner/pitch, density basis, aperture, channel/encoding, replication).

## Deliverables

1. **Decision summary:** the highest-value findings ranked by likely visible realism benefit and evidence quality, with labels **use now**, **validate first**, **qualitative only** or **no usable evidence**. Include which stocks/settings each finding unlocks and the main caveats.
2. **Per-stock gap-closure matrix:** all 57 stocks as rows and data groups as columns (grain size distribution, clustering/correlation length, density-binned spatial spectra, RGB noise covariance/curves, graininess anchor, 48 µm RMS/density, push/EI latitude, measured development series, characteristic curves, developer study fits, halation, per-roll uncertainty, resolving power, reciprocity). For each cell: `found` / `partial` / `not found` / `rejected` + value or short note + source ID. This matrix is mandatory even if many cells are `not found`.
3. **Evidence table:** one row per measurement condition with source ID, locator, stock/edition, format, EI, exposure, development/push-pull, process/developer/conditions, density and basis, aperture or pitch, channel/encoding, statistic, value, units, uncertainty, sample size (rolls/frames), confounders, evidence type and reuse/licence status. Use `unknown` where missing.
4. **Copy-ready data:** valid JSON in fenced code blocks for the strongest results (null for missing values, no comments or ellipses). Use separate record types with these fields where applicable:
   - graininess: `stock, edition, metric (rms_diffuse|pgi|...), value, units, aperture_um, at_density, density_basis, conditions, confidence, source_id, url, locator, notes, license`
   - grain_size: `stock, min_um, mean_um, max_um, sigma, distribution, method, process, ei, source_id, locator, notes, license`
   - clustering / spatial: `stock, process, ei, development_stops, density, density_basis, correlation_length_um, cluster_probability, pitch_um, scanner, metric, value, units, uncertainty, n, source_id, locator, license`
   - spatial_spectrum: `stock, process, ei, development_stops, pitch_um, scanner, encodings, samples: [{density, density_basis, frequency_um_inv|rms_sigma_d, ...}]`, plus kernel/fit parameters if reported
   - colour_covariance: `stock, process, ei, density, density_basis, channel_convention, variances_rgb, covariances_rg_rb_gb or correlations, units, pitch_um, scanner, source_id, locator`
   - push_response: `stock, process, developer, temperature_c, ei, development_stops, time_min, density, density_basis, aperture_um, rms_or_sigma, size_um, source_id, locator`
   - characteristic_curve: `stock, process, channel, points: [{log_exposure_or_step, density, basis}]`, digitizing uncertainty
   - developer_fit: `stock, developer, dilution, temperature_c, ei, density, density_basis, aperture_um, rms, method, source_id, locator`
   - halation: `stock, edition, process, radius_um, falloff_model, gain_by_channel, threshold, pitch_or_magnification, source_id, locator`
   - other fields (resolving power, reciprocity) with value, conditions, source.
   If a dataset is too large to reproduce, give a small verified sample plus the exact download URL and extraction steps.
5. **Gap-closure and validation notes:** for each data group and stock set, say what remains unavailable, which current assumption should be kept if no data exists, and what independent data would validate any replacement. Do not propose speculative values or changes to the model that are not backed by a source.
6. **Search log:** list databases/sites and query strings used (including non-English terms), strong negative results, rejected proxies and why, and targeted next searches.

Do not guess. A rigorous "no public data found for these N stocks; here is exactly what was searched and what measurement would settle it" is a valuable result.
