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
| BwXX, intermediate push 0 < push < 2 | Linear blend of the EI 250 single-pass and EI 1000 three-pass measured profiles (amplitude, kernels, moments), labelled `bwxx-interpolated`; the EI 250 endpoint is single-pass and the EI 1000 endpoint still confounds push with three-pass scan softness |
| VISION3 50D, 250D, 500T | Digitized ECN-2 H-1 RGB granularity curves, H-1 RGB sensitometric curves (density indexing, local inverse slope and bounded highlight residual), calculated dye overlap, estimated spatial shape |
| CineStill 800T | Digitized official Cs41 characteristic curve: density indexing, local inverse slopes and layer fill in RMS/dye mode (the separate gamma-ratio slope multiplier is applied only in Relative mode); grain strength, H-1 granularity/dye table and spatial shape remain the VISION3 500T ECN-2 proxy; bounded highlight residual |
| Kodak Portra 800, positive push | E-4040 Push 1/2 characteristic curves for layer fill and local H&D slope; half stops linearly interpolate adjacent curves; normal at push ≤0; PGI sets relative strength |
| Kodak Ektachrome E100, Layered density above D 1.4 | Approximate 5294 RGB granularity ratio relative to D=1.4, applied as a labelled sibling proxy above 1.4; identity at/below 1.4; E-4000 scalar RMS 8 at gross D=1.0 remains the strength anchor |
| 26 reversal and B&W stocks (12 reversal, 14 B&W), Layered | Digitized primary-source characteristic curves (vector or raster; process/developer printed on the chart) for local H&D slope only; normalized at the stock RMS reference tone; bypassed by measured scan profiles, C-41/H1 curves and Classic |
| CineStill 50D, 400D | VISION3 50D and 250D proxies respectively; no official Cs41 curves found, C-41 results can differ |
| Six B&W stocks with an explicit developer selection, development 0 | Independent 48 µm equivalent RMS fits for six developers; estimated texture and tone response |
| Ilford Delta 100 / Delta 400 / Pan F Plus 50, Film Simulation RMS default | Their estimated catalogue granularity is replaced by the D-76 study fits (8.7 / 9.9 / 8.8 at D=1 assumed gross). Explicit developer choices at development 0 still override; push/pull and tone response remain modelled |
| 34 stocks with 48 µm diffuse RMS and a specified density | Circular aperture calibration by default; estimated spatial shape and tone response |
| BwXX outside 0–2 stops, and HP5 Plus outside +2 | Parent/relative granularity, estimated development, and a tone-dependent normalized-kernel shape prior from the stock's single-pass scan profile; the prior 48 µm RMS envelope is preserved |
| Other combinations | Family-relative granularity (or scalar RMS/PGI), estimated size, clustering, contrast, and push/pull response |

The **active** label describes the selected stock and development. Catalogue data underneath can describe other conditions. A measured reference replaces the generic push gain. It does not certify adjustments to size, age, optical softness, or exposure. No interpolation between different developers is claimed. Intermediate BwXX pushes (0 < push < 2) linearly blend the two measured BwXX scan profiles as an explicitly labelled engineering interpolation; this is not a separate measurement and does not make the EI 1000 endpoint independent of its three-pass scan softness.

**Measured development series.** When a stock carries `development_series` (currently only Kodak Aerocolor IV 2460, from Kodak AS-2652), positive development replaces the generic push gain with the measured 48 µm diffuse RMS ratio: 8.5 at normal C-41 (3:15), 13.0 at +0.322 stops (+60 s, ISO A 100), 15.5 at +0.644 stops (+120 s, ISO A 125). The ratio is interpolated linearly between points; beyond the last point it continues at 0.35× the last segment's slope. The modelled cell size is held fixed because no push size measurement exists. Pulls, Grain Overlay and stocks without a series keep the generic estimate. For BwXX and HP5 Plus, settings without a scan profile say so in the active-model provenance rather than implying a measurement.

**Scan/pass uncertainty validation.** Grainifier's pinned per-roll statistics and newer mixed 1-/3-pass profiles quantify the uncertainty that the single-pass calibration excludes. The single-pass HP5 Plus EI 1600 profile has three VueScan 9.8.46 rolls whose σ_D at D≈1.0 spans 0.1119–0.1236 (median 0.1198; aperture-invariant σ√A 0.1841–0.2186). The single-pass Double-X EI 250 profile has four such rolls spanning 0.0872–0.1351 (median 0.1016; σ√A 0.1410–0.2145; roll 1023 is a development outlier). The newer mixed profiles add ten 3-pass HP5 rolls (494 frames total) and two 3-pass BwXX rolls (197 frames total): their per-pixel σ at D≈1.0 falls to 0.0902 and 0.0805 (0.765× and 0.744× the clean profile), while the median aperture-invariant σ√A changes only to 1.008× and 0.979×. This is consistent with registration blur, not weaker emulsion grain, and is why the clean single-pass profiles remain the calibration while the mixed profiles are not bundled. Grainifier's separable-Gaussian fit across the HP5 3-pass/1-pass change gives registration blur σ_x ≈ 2.7 µm / σ_y ≈ 3.2 µm (0.42/0.50 px at 6.35 µm/px); the extra scan softness control spans 0–8 µm and covers it. The same caveat applies to the BwXX EI 1000 reference: its single 37-frame roll is 3-pass and push cannot be separated from scanner softness, so it is used only at that exact +2 setting. `tools/scan_pass_uncertainty.py` (network maintainer step) regenerates the offline `tools/scan_pass_uncertainty.json`; `validate_data.py` cross-checks the values embedded in `measured_profiles.json`, and the film-info panel reports the roll spread and blur note for HP5 Plus and BwXX.

## Matching published diffuse granularity

**Advanced → Grain strength reference** selects the aperture model or the earlier relative model. It affects simulation only. Published granularity describes a measuring instrument averaging an area of film. Using that number as a per-pixel deviation would change the result with the scan resolution.

1. At the stock's unmodified estimated pitch, sample a 48 µm diameter circular aperture with 16 × 16 subcells per lattice cell. Normalize the aperture weights to sum to one.
2. Convolve those weights with the unit-variance spatial kernel. The Euclidean norm of that convolution is the standard deviation after the aperture for unit white noise. This accounts for correlations between neighboring cells.
3. Scale the density response so the predicted aperture deviation at the published density equals `RMS / 1000`. For net density add the model's assumed base of 0.03; gross density already includes base. For colour a luma-weighted projection of the shared and independent fields approximates a visual reading on neutral grey. The approximation does not recover the spectral sensitivity of a microdensitometer. Aperture averaging operates on small density fluctuations, a first-order approximation to averaging transmittance.
4. Apply the user's size, development, strength, density, age and scanner adjustments after calibration. These settings intentionally change the result. Print Grain Index has different units. Scan profiles and PGI bypass aperture calibration, as do class estimates not covered by the D-76 study default below. The VISION3 path uses the same aperture gain with three channel targets instead of a scalar visual target.

The direct references are Kodak Tri-X 400 (HC-110 B), T-Max 100/400 (D-76) and T-Max P3200 (D-76, EI 800), Ektachrome E100, Ektachrome E100VS (E-163, gross D=1.0) and Ektachrome E200 (E-28, gross D=1.0), Aerocolor IV 2460 (aerial C-41, ISO A 80), Agfapan APX 400, Agfacolor Vista 100/200/400/800, Agfachrome CTprecisa 100/200 and Aviphot Color X100 PE1 (all original pre-2005 Agfa, basis assumed net), and Fujifilm Acros 100 (Microfine), Pro 160S, Pro 400H, Pro 800Z, NPC 160, Superia 200, Superia 400, Superia X-TRA 800, Superia 1600, C200, Natura 1600, Velvia 50/100, Provia 100F/400X, Provia 400F, Sensia 400 and Astia 100F. E100, E100VS, E200 and Velvia 100 use gross density; all others use net (Provia 400X reports +1.0, interpreted as net). The December 2026 catalogue additions use Kodak F-4001, E-163, E-28, AS-2652, Agfa F-AF-E5/F-PF-E3, the 2004 Agfa Aviphot X100 data sheet and Fujifilm AF3-141E/AF3-207U; see `SOURCES.md`. The Agfa sheets state diffuse D = 1.0 without spelling out base subtraction, so those entries mark the net basis as assumed. `Agfa CT Precisa 100` now uses the original Leverkusen 2002 F-AF-E5 value (RMS 10) as a datasheet entry, the original Agfacolor Vista 100/200/400/800 are separate stocks, and Agfa Vista 200/400 remain AgfaPhoto-era derived proxies. Fujifilm's Japanese NATURA 1600 bulletin 013AR313B, p. 3, §10 gives RMS 7 at net D=1.0; the earlier AF3-207U guide supplies the same RMS/resolving-power figures for the export-market Superia 1600 [CU] entry, kept separately with that provenance. Fujifilm cautions that colour-negative and reversal measurements use different conditions, so comparisons across those classes remain approximate. AF3-207U also independently confirms the granularity values already cited from individual Fujifilm sheets for Velvia 50/100, Provia 100F, Pro 160S/400H and Superia X-TRA 400/800; `grain_model.json` carries these as `corroborating_sources` and the film-info panel appends "confirmed by" after the primary graininess line. See [SOURCES.md](SOURCES.md).

**Selwyn/RMS constraint.** A 48 µm RMS value determines Selwyn granularity `G = σ_D√(2A) = RMS/1000 × 60.16 µm` (and `S = σ_D√A = RMS/1000 × 42.54 µm`), not a grain diameter. Across the 51 catalogue diffuse-RMS stocks, G spans 0.180–1.323 µm while the estimated mean grain size spans 0.41–1.62 µm; G/d spans 0.27–1.47 (median 0.80), Pearson r = 0.406, Spearman ρ = 0.202. The conversion from G to d needs an unknown stock-specific factor for coverage, single-grain contrast, shape and measurement definition. `tools/selwyn_constraint.py` reproduces the calculation; the weak correlation supports keeping grain size estimated rather than deriving it from RMS.

The [March 2026 Kodak H-1-5222 sheet](https://www.kodak.com/content/products-brochures/motion-picture/EASTMAN-DOUBLE-X-technical-information.pdf), p. 2, reports a diffuse visual RMS of 14 for Double-X at net D=1.0, exposed to tungsten and processed in D-96 at 21 °C. This is a [parent emulsion reference for BwXX](https://cinestillfilm.com/blogs/news/new-black-and-white-film-from-cinestill-limited-release-of-double-x). The EI 250 and 1000 scan fits retain their own measured amplitudes. The developer of those scans is unspecified.

### Independent developer references

`developer_rms.json` contains **36** numerical results (six films × six developers) from [Bernhard W. Schmidt, §3](https://www.bernhard-w-schmidt.de/en/methodgrain): D-76, XTOL, Rodinal, FX-39 II, Wehner/Jobo Alpha and SPUR SD2525. The three added developers were digitized from Schmidt Fig. 1 on 2026-12-25 (pixel-calibrated 0–25 axis); the re-trace reproduces the previously stored 18 D-76/XTOL/Rodinal values to within 0.08 RMS unit. Schmidt measured variance at multiple cell sizes on microscope images and fitted a 48 µm equivalent RMS for uniform optical density D=1. The calculation assumes gross D=1 because the table does not specify base subtraction. The fitted apparent structure sizes include the optics and are excluded from the renderer.

The study covers Tri-X 400, T-Max 100/400, Delta 100/400 and Pan F Plus 50 in all six developers. The [individual sample conditions](https://www.bernhard-w-schmidt.de/en/linkstofilms) vary in dilution, temperature, effective speed and contrast. Some speeds differ between the summary and sample pages. A selection changes only the RMS anchor; it leaves the image exposure, spatial model and characteristic curve alone.

- **Film Simulation default:** Delta 100, Delta 400 and Pan F Plus 50 have estimated catalogue granularity, so their D-76 fits become the default 48 µm RMS anchors when Film Simulation uses the RMS reference. The default anchors are 8.7, 9.9 and 8.8. This applies at every development setting, but it only moves the normal-development anchor: push/pull changes the generic development factor and is not a measured push/pull series. Relative mode, Classic, Grain Overlay and unsupported stocks bypass this default.
- **Explicit developer choice:** at development 0, selecting any of the six developers (D-76, XTOL, Rodinal, FX-39 II, Wehner/Jobo Alpha, SPUR SD2525) replaces the default anchor for any of the six supported stocks in RMS mode. Tri-X 400 and T-Max 100/400 keep their manufacturer catalogue targets unless a developer is explicitly selected.
- **Provenance:** an estimated Ilford default is labelled a D-76 study baseline that replaces the estimated Film Simulation RMS anchor. An explicit selection is labelled separately. The film-info panel lists all six fits and states whether D-76 is the default or an optional reference; the catalogue graininess value keeps its estimated label.

### VISION3 colour response

`python3 tools/build_dye_response.py` regenerates `dye_response.json` offline. The inputs are the RGB granularity plots in `measured_profiles.json` and approximate 10 nm samples of Kodak's ECN-2 dye and minimum-density plots in `tools/extracted/dye_spectra.json`. See [chart sources and Status M attribution](../THIRD_PARTY_ATTRIBUTION.md). The plots have limited precision, some obscured segments were interpolated, and Kodak notes modified granularity measuring techniques.

1. Interpolate all three channels at a common log exposure. The green net density indexes the table. For a neutral patch where green reaches D-min + 1.0, RGB RMS targets are 4.56/4.36/8.24 (50D), 5.80/5.97/13.42 (250D) and 6.19/7.03/19.07 (500T). Looking up D-min + 1.0 independently in each channel would select three different exposures.
2. Solve for dye amounts using Status M weights and the transmission through the film base and dyes. Compute the local derivative matrix `J` of RGB density with respect to the three dye amounts. Find independent dye variances `v` satisfying `diag(J diag(v) Jᵀ) = σ²_RGB`. Store `J diag(√v)` in RMS units.
3. Interpolate a matrix row for each input channel's neutral-equivalent tone. Mix the independent cyan, magenta and yellow noise fields and scale by `0.001 / aperture_gain`. The shared field has zero weight here. The predicted RGB covariance follows from this mixing. Published marginal deviations alone cannot establish it.

**Sensitometric density indexing, local slope and highlight bound (exact VISION3 50D/250D/500T and CineStill 800T, Layered RMS).** `python3 tools/build_vision3_response.py` converts the raster-traced H-1 RGB sensitometric curves in `tools/extracted/manual_curves.json` (camera stops −8…+8; stop 0 = 18% grey) to relative log-H at 0.1 spacing in `vision3_response.json` (`first_log_h = -2.4`, 49 rows). CineStill 800T's official raster-traced Cs41 curve already in `c41_response.json` lies on the same 0.1 log-H grid and is read directly from there for the stock (one copy). For each table tone of all four stocks, relative log exposure is `log10(linear(tone)/0.18)`; the stock curve's interpolated green net density (`D_G − D_G,min`) selects the `dye_response.json` row (CineStill 800T keeps the labelled VISION3 500T ECN-2 H-1 table proxy), and per-channel local inverse slopes `dtone/dD_c = (dtone/dlogH)/(dD_c/dlogH)` convert density residuals to display-tone residuals (replacing the generic `1.45/2.57·t^(0.45/1.45)` slope). The curve is normalized at the chart's grey anchor, not a new scalar strength target; headroom taper and all user controls stay unchanged. A per-channel odd bound leaves residuals linear up to 90% of the distance to the nearest 0/1 display boundary, then compresses both signs smoothly with half an 8-bit code of margin, so hard clipping cannot occur, exact 0/255 stay clean and symmetric noise keeps its linear-core mean. Against the measured H-1 RGB granularity curves through tone 192, density readback error falls from mean 14–19% (max 37%) with the old generic mapping/slope to mean 0.6–0.9% (max ≤3.5%) for all four stocks; tone 204 is boundary-limited (−4.5% CineStill 800T, −5.4% 250D blue, −9.7% 500T blue). Midtone display SD rises (e.g. 500T green at tone 128 ~3.5→7.1 code) because the old mapping over-damped it. Unbounded, the new path would clip up to 16–30% of blue pixels at tone 254 with −1.3 to −5 code mean bias; the bound removes all clipping, leaving a ≤0.55 code seed-averaged residual shift from compressing the dense-development negative-skew tail. CineStill 50D/400D and all other stocks keep generic density indexing/slope. Details: [validation/vision3-sensitometric.md](../../docs/research/validation/vision3-sensitometric.md).

**Relative stock scale** bypasses the dye matrix and aperture gain. It scales individual curve ratios by the family index. In that mode, and for colour stocks without dye tables, each channel mixes 0.8 shared noise with 0.6 independent noise (nominal correlation 0.64). CineStill 50D and 400D use the corresponding Kodak ECN-2 inputs in both modes; CineStill 800T uses its digitized Cs41 curve for density indexing/local slopes and layer fill in RMS mode and for tone/slope in Relative mode, with the VISION3 500T ECN-2 dye overlap and H-1 granularity table as proxies for grain colour/strength, as its official sheet has no dye-density or noise-covariance data (in RMS mode the dye table bypasses the separate gamma-ratio multiplier). No C-41 noise covariance measurements are bundled.

## Texture synthesis

**Film Simulation** uses the Layered renderer. Classic remains an internal reference for testing and uses one spatial kernel for each modelled stock. Layered combines independent coarse, medium and fine fields whose base width spread comes from the estimated lognormal grain-size sigma (default 0.35), modulated conservatively by morphology family: cubic broadest (1.15×), core-shell baseline (1.0×), tabular intermediate (0.90×), sigma compact (0.80×), with the baseline coarse/medium/fine scales about 1.47×/1×/0.68×. This is a class-level morphology estimate, not a measured per-stock size spectrum; regular-emulsion skew is damped slightly (core-shell 0.98×, tabular 0.94×, sigma 0.88×, cubic 1.0×). The variance shares change with tone and channel. Each field receives its own aperture correction where applicable and a small variance-normalized skew and tail adjustment. Both renderers retain the measured scan kernels at the three matching settings.

For the six Kodak print stocks (Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400), `tools/extract_c41.py` samples Kodak’s RGB characteristic curves into `c41_response.json`; Kodak aligns 18% grey to the midpoint of the published red density range. `tools/extract_fuji_c41.py` vector-traces seven Fujifilm C-41 curves (Pro 400H, Pro 160S, Superia 400, Natura 1600, Pro 800Z, Superia 1600, Superia X-TRA 800) with an assumed 18% grey red density of 0.85; Fuji C200 is raster-traced and CineStill 800T's official Cs41 curve is raster-digitized at camera stop 0. These 15 curves guide layer balance and local H&D slope. Grain strength still uses PGI for the Kodak print stocks, 48 µm RMS for the Fujifilm stocks, and the VISION3 500T ECN-2 proxy for CineStill 800T. The Layered renderer applies each curve’s local H&D slope independently to its RGB grain response, normalized at the stock's own RMS reference density when a scalar 48 µm target exists (Fujifilm C-41) or at 18% grey otherwise (PGI Kodak, CineStill 800T, and class fallback). This preserves the existing strength calibration while modelling the measured toe and shoulder response where curves exist. Stocks without digitized H&D curves keep the class fallback. On CineStill 50D, 400D and 800T, Layered estimates colour-dependent reflection around highlights with a wider red halo. The [CineStill FAQ](https://cinestillfilm.com/pages/frequently-asked-questions) describes the effect. The radii and gains are estimates.

The 15 curves measure mean density only. Interpolate centred differences at 0.1 log H spacing (one-sided at endpoints), floor slopes at 0.05 and clamp each anchor-relative ratio `r` to 0.15–1.5. Multiply the entire channel residual by `sqrt((1+r²)/2)`. This equal variance blend is an estimate that limits suppression in the toe. It leaves the anchor unchanged and introduces no new covariance measurements. Seven Fujifilm curves are vector-traced from primary PDF paths; C200, CineStill 800T and the three Vision3 ECN-2 curves are raster-traced (approx. ±0.02–0.03 D quantization, ±0.03 D for CineStill), and the Kodak print curves remain vector-traced. External cross-checks and residuals are recorded in [Curve calibration and uncertainty](../../docs/research/stock-data/curve-calibration-and-uncertainty.md). Kodak E-4040 Portra 800 Push 1/2 curves live in `tools/extracted/kodak_portra800_push_curves.json` and now drive Layered tone response for Portra 800 at positive push: the selected chart supplies layer fill and local H&D slope, slope is normalized at 18% grey, and adjacent push curves are linearly interpolated at half stops. Approximate Ektachrome 5294 RGB granularity (`tools/extracted/kodak_5294_granularity_curves.json`, D≈1.4–3.4) is used only for E100 Layered texture above D=1.4 as a labelled sibling proxy; at D=2.0 the factors are roughly 1.26/1.51/2.80 R/G/B and the model is exactly unchanged below 1.4. Kodak does not declare E100 and 5294 identical, so coverage/provenance explicitly call this a sibling proxy, not an E100 measurement. CineStill's official Cs2 panel is stored as reference-only `tools/extracted/cinestill_800t_cs2_curve.json`; `tools/compare_cinestill_cs2.py` aligns it to Vision3 500T H-1 (RMSE 0.0476 D, −0.03-stop shift), supporting the ECN-2 interpretation. C200/Cs41/Cs2 extraction is reproducible with `tools/extract_c200_c41.py` and `tools/extract_cinestill_cs41.py`.

For negatives without a digitized curve, without the VISION3/H1 response, and outside reversal, Layered uses a conservative class H&D toe/shoulder fallback rather than the old flat visibility only. For `bw_neg` the class density range is 2.6, fitted across the published Kodak D-76 curves for T-Max 100/400 and Tri-X at their normal-ish plotted times; for `color_neg` it is 3.4, fitted against the six existing digitized Kodak C-41 curves at their typical D≈1 reference. The earlier rough ranges (2.3 B&W / 2.2 colour) over-suppressed the shoulder. These curves are used only to calibrate the class slope shape, not as exact process-matched H&D substitutions. The logistic slope proxy is `y (1-y)` with `y = D / range` clamped to 0.01–0.99. The ratio is normalized to 1 at the stock reference density (`target.density` when an RMS target exists, otherwise the model's manufacturer/parent density or 18% grey for an unanchored estimate), clamped 0.15–1.5 and applied as the same `sqrt((1+r²)/2)` variance blend. It therefore preserves every RMS readback at its reference density while suppressing extreme toe/shoulder grain relative to midtones. This is an explicitly estimated class response, not a measured curve; reversal retains the turnover model, and digitized/H1 curves take priority.

For Layered colour slides, net density `x = 2.57 (1−tone)^(1/1.45)` determines the coarse population via `fill = 1−x/2.57`. First development preferentially removes fast grains in highlights. Adjust skew for reversal and damp it by `0.5 + 0.5 x/2.57`. Replace generic visibility with `sqrt(V(x)/V(anchor))`, where `V(x) = x (1−0.7 (x/2.57)²)` models finite dye supply. The anchor is the stock's net reference (subtract 0.03 from gross), or gross D=1 in relative mode. The turnover and skew coefficients are class estimates motivated by §2 of the December optics report. No stock-specific slide noise curves are implied for other slides. For Ektachrome E100 only, the amplitude above D=1.4 is multiplied by the 5294 RGB granularity curve value at that density divided by its D=1.4 value (linear interpolation, clamped at curve ends; factor 1 at and below 1.4). This changes only high-density Layered texture and is labelled a sibling proxy, not a measurement of E100; the D=1.0 RMS anchor and all lower densities are unchanged.

**Reversal and B&W characteristic curves.** `tools/extract_reversal_bw_curves.py --pdf-dir DIR` digitizes 26 additional mean-density chart sets from primary datasheets into `tools/extracted/reversal_bw_curves.json`: 12 reversal stocks (E100, E100VS, E200, Provia 100F/400F/400X, Velvia 50/100, Astia 100F, Sensia 400, Agfa CT Precisa 100 and Agfachrome CTprecisa 200) and 14 B&W stocks (Tri-X 400, T-Max 100/400/P3200, Acros 100, Neopan 400/1600, Delta 100/400/3200, HP5 Plus, FP4 Plus, Pan F Plus 50, Agfapan APX 400). 16 charts are vector-traced (Kodak slides/B&W and most Fuji/Agfa slides) and 10 are raster-traced (Velvia 50; Fuji Acros/Neopan; six Ilford charts), with raster accuracy approximately ±0.03–0.05 D. Every entry records the process, printed developer/time (where the publisher prints one; Agfapan APX 400's chart does not), chart page, legend and anchor metadata. Reversal entries use an assumed 18% gray projection density D = −log10(0.18) ≈ 0.745 on the green curve to map tone to chart log H; B&W entries use the renderer's nominal mid-gray negative density 0.818. These are explicitly tone-mapping assumptions, not film-speed claims. For layered rendering, B&W curves replace the class H&D slope fallback and use the same `sqrt((1 + q²)/2)` variance blend as the C-41 curves, where `q` is the clamped local slope ratio normalized at the stock's RMS reference tone. Reversal curves multiply the finite-dye reversal amplitude (and E100's 5294 high-density factor where applicable) directly by `q`, leaving the anchor tone unchanged. Measured scan profiles (HP5 Plus +2, BwXX 0/+2/interpolated), Classic, the C-41/VISION3/H1 paths and Grain Overlay do not use these curves. A paired neutral-wedge test (`extra_curves_modulate_layered_tone_without_shifting_means_or_leaking`) confirms eligible stocks change while unrelated paths are byte-identical and mean column shifts stay ≤8/65535 levels.

**Color negative texture** (`colorTexture`) works independently of strength. **Dye clouds and clusters** averages two power spectra using nominal 6.5 and 15 µm diameters from [Stephenson & Saunders (2007)](https://doi.org/10.2312/LocalChapterEvents/TPCG/TPCG07/069-072). The clustering tag scales the larger diameter. The calculation includes a square cell aperture and takes a spectral square root to obtain a 7 × 7 kernel. **Single scale** uses one Gaussian kernel. Both scale with stock pitch and size, and calibrated paths recompute the aperture gain for the chosen texture. The switch has no effect on B&W, slide or overlay output.

`scan_kernels.json` contains 89 populated density bins from three published [grainifier profiles](../THIRD_PARTY_ATTRIBUTION.md). `python3 tools/build_scan_kernels.py` downloads the pinned sources and regenerates the spatial data for maintainers. Running the app requires neither network access nor Python. For each 32 × 32 green-channel power spectrum the tool takes the square root, performs a real inverse Fourier transform, crops the central 7 × 7 taps and normalizes for unit variance. The compact kernels approximate the source spectrum, including the original scanner's directionality. The amplitude uses the common grain component. Skew and kurtosis enter a bounded low-order correction. The app does not add a second copy of the measured scanner noise.

`python tools/audit_measured_profiles.py` audits the bundled profiles. The 7 × 7 kernel's lag-1 correlation differs from the source full-spectrum value by at most 0.0245 (x) over all bins and 0.0031 over D = 0.75–1.95; kernel norm² error is 1.3e-7. Scanner noise exceeds 50% of total `sigma_d` from D = 2.45 upward for HP5 Plus (5/29 bins; 74.7% at D = 2.55, 97.2% at D = 2.85). Those high-density bins are therefore scanner-limited; grainifier itself treats the profile as trustworthy to about D = 2.3. The high-density amplitudes are kept as the measured common component (a noisy lower bound), not rescaled. HP5 Plus profile common at D = 1.0 is 0.11797, 1.51% below the clean 3-roll median 0.11978 and inside their 0.1119–0.1236 range. A more detailed audit and residual table is in [Curve calibration and uncertainty](../../docs/research/stock-data/curve-calibration-and-uncertainty.md).

`tools/validate_spectral_kernels.py --profiles-dir DIR` checks the running kernels against the full measured 32 × 32 spectra and propagates profile uncertainty; its reference output is `tools/spectral_validation.json`. The bundled 7 × 7 crop retains 99.57% of kernel variance (interior D 0.25–2.25 median; minimum 98.39%) and reproduces normalized NPS shape with median relative L2 error 0.103 (HP5 0.095, BwXX EI 250 0.098, BwXX EI 1000 0.128), weighted log-PSD RMS 0.048–0.081, radial-band energy fractions within ~0.008, and median lag-1 correlation error 0.0031–0.0039 (max 0.0093 at push-2). Larger crops improve L2 error modestly (9 × 9: 0.092; 11 × 11: 0.086) at 1.65×/2.47× the taps, while parametric anisotropic Gaussian (0.143–0.177) and AR(1) (0.27–0.32) spectra fit much worse. Leave-one-density-out transfer with the 7 × 7 kernel raises median L2 error from 0.095–0.128 to 0.101–0.135 (nearest density bin); linear interpolation between adjacent density kernels is essentially same-bin (0.095–0.130). Per-roll checks show the 7 × 7 anchor-bin lag-1 correlation agrees with the full-spectrum value within 0.003 (x) and 0.006 (y), while individual rolls scatter more (RMSE 0.024/0.045 HP5, 0.013/0.031 BwXX EI 250). For a 48 µm aperture, 7 × 7 truncation biases the RMS gain +1.6% (HP5), +2.4% (BwXX EI 250) and +2.6% (BwXX EI 1000) relative to the full 32 × 32 kernel. A six-factor Sobol Monte Carlo (per-roll amplitude; per-roll x/y width; scanner-noise fraction 0.5–1.5×; anchor density 0.85–1.15; 7 × 7→32 × 32 tail blend) gives 48 µm-equivalent RMS granularity (×1000 D) of 29.2 ± 2.1 (5–95% 25.9–32.9) for HP5 Plus, 27.4 ± 5.4 (19.5–37.0) for BwXX EI 250 and 28.8 ± 5.7 (20.4–39.0) for BwXX EI 1000 (the single push-2 roll uses the EI 250 roll spread as a prior). Per-roll amplitude dominates BwXX (S1 0.97–0.98); HP5 is split between per-roll amplitude (0.49), y-width (0.24) and anchor density (0.23), with x-width 0.04, kernel tail 0.004 and scanner fraction ~0.001; interactions are ≤0.002. The 7 × 7 kernel remains the bundled format because the ~1.6–2.6% aperture-gain bias is smaller than per-roll spread and fixed by renormalization; full details and caveats are in [Curve calibration and uncertainty](../../docs/research/stock-data/curve-calibration-and-uncertainty.md).

Outside the three exact measured settings, HP5 Plus and BwXX use the stock's single-pass scan profile as a **tone-dependent normalized-kernel shape prior** for Layered fallback renders. The normalized 7 × 7 kernels and skew/kurtosis are interpolated across density (HP5 EI 1600 profile for non-+2 settings; Double-X EI 250 profile for BwXX negative pulls), rescaled from the 6.35 µm scan grid to the active sampling unit (including generic push/pull size and extra optical softness), and used for the spatial shape. The old synthetic three-population model is still evaluated once as an amplitude envelope, and each tone's amplitude is scaled by `old_48um_gain / new_kernel_48um_gain`, preserving 48 µm RMS versus tone within ±0.9% (default and softness/DPI/size stress grid) while replacing the anisotropic/density shape. The envelope still uses the prior effective width (median 0.548 HP5 / 0.552 BwXX cells) and estimated amplitude/development; no absolute target is claimed for HP5. For BwXX, intermediate pushes 0 < push < 2 do not use the shape prior: `interpolated_bwxx_profile` linearly blends the measured EI 250 and EI 1000 amplitude, 7 × 7 kernel, moments and density grid, renormalizes taps, and labels the result `bwxx-interpolated`. Endpoints stay exact; negative pulls use the normal EI 250 shape prior with the parent D-96 amplitude. The EI 1000 endpoint still confounds push with three-pass scan softness and is never treated as a clean emulsion push measurement. Measured-profile settings, Classic, Grain Overlay and every other stock bypass the shape prior. Performance is at parity with the prior synthetic path (24 MP HP5 0: 330 vs 348 ms; BwXX −1: 265 vs 256 ms in a warm release run); the fallback uses the CPU per-tone kernel path rather than GPU fields, as measured profiles already do. Details: [validation/shape-prior-experiment.md](../../docs/research/validation/shape-prior-experiment.md).

The renderer draws coordinate-seeded normal samples in parallel row tiles. It interpolates the kernels and density deviations across tones. Extra optical softness smooths the random field. For smaller images, the renderer computes the covariance of box-averaged cells from the kernel autocorrelation, then takes a finite Fourier square root to synthesize the reduced spectrum.

For finer output than the modelled cell (pixel pitch below the cell, `step < 1`), modelled **Film Simulation** layers are synthesized directly on the pixel grid from unit white noise and a compact kernel. That kernel is the cell kernel sampled by ideal band-limited interpolation, `g[n] = Σ_k taps[k] · sinc(step·n − k)`, truncated to a finite radius and normalized to unit variance. It is stationary: variance and neighbour covariance are independent of the fractional phase between pixels, and as `step → 1⁻` it reduces to the 7 × 7 lattice taps, joining the lattice path continuously. The earlier path bilinearly blended unfiltered lattice noise, which smoothed each fractional phase differently and made neighbour correlation jump as soon as `step` fell below one. The three measured scan-profile settings (HP5 Plus +2, BwXX 0, BwXX +2) have density-dependent spectra, so when `step < 1` they use a per-render table of 1025 tone kernels built the same way from the same interpolated response table. Non-profile Classic (internal reference) uses one fixed kernel from the same construction. The earlier bilinear branch of `Tile::sample` is no longer reached by `render_proof`; direct lattice sampling at `step == 1` remains, and the bilinear branch is kept only for its unit tests. Oversampled pixel-grid noise uses a fast inverse-normal-CDF lookup (`fast_white`); the direct lattice `white()` used by Classic fingerprints is unchanged. Across different resolutions a seed preserves statistics, not individual grain locations. Size changes the pitch; density scales variance and strength scales deviation. The 2000 dpi setting approximates a coarser scan. The original Boolean disc integrator remains a test reference.

## Performance and GPU acceleration

The band-limited pixel-grid kernels are deterministic and, for the model's
kernels, low-rank up to a negligible residual. `resample_dense` computes the
same normalised kernel as `resample_kernel`; `factor_kernel` decomposes it into
separable vertical/horizontal terms (Gaussian emulsion kernels are rank 1;
dye-cloud kernels are about rank 3 at a 5e-5 relative Frobenius residual). The
CPU renderer applies those terms as planar channel-wise horizontal and vertical
passes instead of gathering every 2D tap per pixel. This is an algebraic
rewrite of the same convolution, not a change to the model. The direct-kernel
comparison test allows 2e-4 maximum / 5e-5 RMS error; stationarity, covariance,
tile-origin and native-pitch tests are unchanged.

Large Layered Film Simulation renders can move those same convolutions to the
GPU. The `wgpu` 31 compute path targets Direct3D 12 and Vulkan on Windows/Linux
and Metal on Apple Silicon. Its WGSL noise generator reproduces the CPU
`cell_seed`/`SplitMix64` hash with 32-bit limbs and the same 4096-entry inverse
normal table; the convolution uses the same separable rank terms. It activates
only for oversampled (`step < 1`) Layered renders between 4 and 40 million
pixels without a measured scan profile. Any adapter failure, software-only
adapter, memory-limit rejection, measured-profile path, or `FGP_GPU=0` falls
back to the CPU path. The context is warmed on a background thread at app start;
a render started before warm-up completes waits for it. `WGPU_BACKEND` can force
a backend for testing. The 40 MP cap protects RAM/VRAM on large uploads.

On Apple Silicon the automatic path uses the CPU renderer because unified-memory
Metal did not beat the optimized CPU convolution at 24 MP; Metal remains
available explicitly with `FGP_GPU=1` (and is still exercised directly by the
GPU field test). On other platforms the automatic GPU path is unchanged.

24 MP mid-grey release benchmark (Windows, RTX 4090 via Vulkan; timings vary):

| Render | Before this performance pass | CPU low-rank fallback | GPU path, warmed |
|---|---:|---:|---:|
| Portra 400, Classic | 0.61 s | 0.27 s | — (Classic is reference path) |
| Portra 400, Layered | 1.66 s | 0.69 s | 0.36 s |
| CineStill 800T, Layered | 1.62 s | 0.77 s | 0.43 s |
| Tri-X 400, Layered | — | — | 0.12 s |

Apple Silicon pass (Apple M1 Pro, 10 cores, 16 GB, macOS arm64, release build,
24 MP mid-grey `benchmark_35mm`, default automatic path unless noted):

| Render | Before (v1.3.0 default; Metal for Layered) | After (default CPU) | Explicit Metal (`FGP_GPU=1`) |
|---|---:|---:|---:|
| Ilford HP5 Plus +2, Classic | 0.85 s | 0.39–0.40 s | — (CPU path) |
| Portra 400, Classic | 0.20 s | 0.16 s | — (CPU path) |
| Portra 400, Layered | 0.65 s (CPU 0.52 s) | 0.38–0.40 s | 0.65 s |
| CineStill 800T, Classic | 0.25 s | 0.20 s | — (CPU path) |
| CineStill 800T, Layered | 0.62 s (CPU 0.59 s) | 0.45–0.48 s | 0.64–0.65 s |
| Tri-X 400, Layered | 0.15 s (CPU 0.11 s) | 0.095 s | 0.15 s |

The AArch64 low-rank convolution vectors across output samples with NEON FMA
and accumulates each output row in registers, reusing per-worker noise,
horizontal and field scratch across blocks. The mono measured-profile sampler
uses eight independent accumulators over its dense 2D scan kernel; its output
is mathematically the same convolution, with only rounding-level summation
reordering. Field and readback statistics are otherwise unchanged.

The GPU field test compares every sample against CPU `Resampled` at 10⁻⁶
maximum error. Metal runtime was verified on this Apple M1 Pro (the test passes
with max/RMS printed as 0.000000); `wgsl_validates_and_translates_to_metal`
validates the WGSL through Naga and translates it to Metal Shading Language.
Both Vulkan and Direct3D 12 were tested on Windows. The manual
`benchmark_fit_preview` check times a 24 MP → 1500×1000 Fit preview at about
66 ms in release on Windows.

## Validation

`cargo test --locked -- reads_back --nocapture` covers the 34 manufacturer references in both renderer paths, **72** explicit developer targets (six stocks × six developers × both renderer paths) and three Film Simulation D-76 study defaults. A separate 21 × 21 subsampling implementation averages the output with a circular mask and removes the local scan slope. The check allows 4% deviation for sampling variation. `vision3_readback_at_common_log_exposure` checks RGB RMS and all three pairwise correlations against the calculated model at the H-1 exposure where green reaches net D=1; `vision3_sensitometric_curves_drive_tone_dependent_granularity` checks tones 31/115/204 against the H-1 targets using local H-1 slopes. `separable_fields_match_direct_resampled_kernel` compares the low-rank CPU fields with the direct 2D kernel, and `gpu_fields_match_cpu_low_rank` compares the optional GPU fields with CPU fields when a compute adapter exists (skips otherwise). `morphology_family_controls_estimated_layer_spread_without_weakening_variance`, `morphology_and_class_tone_provenance_are_visible`, `class_hd_slope_is_normalized_bounded_and_nonmonotonic_at_extremes`, `measured_spatial_prior_is_within_measured_profile_range`, and `normalized_kernel_shape_prior_preserves_anchor_and_measured_paths` cover the morphology, class-H&D and HP5/BwXX spatial-prior additions; the same mean-size T-Max 400 (tabular) vs Delta 400 (core-shell) diagnostic gave neighbour correlations 0.217 vs 0.289 while all calibrated readbacks remained within tolerance. The ignored `diagnostic_matrix_all_stocks` produces the full-catalogue × 3-tone CSV and contact sheets under the OS temporary directory (`filmgrain-diagnostic/`); it verifies the current morphology/class/spatial changes across the catalogue without assuming new physical measurements. `film_info_exposes_pass_uncertainty_and_fuji_corroboration` checks the per-roll spread/blur provenance, the HP5 scanner-limit caveat shown in the film-info panel, and the AF3-207U corroboration string. `portra_800_push_charts_are_selected_and_interpolated` checks exact endpoint selection and half-stop blending; `ek100d_sibling_5294_proxy_is_flat_below_1_4_and_visible` checks the E100 high-density proxy boundary, ratios, coverage and provenance. The UI film-info popover now renders `measured_profile` as **Measured Profile** (hidden when absent).

The Ilford default anchors read back at 8.663 / 8.7 (Delta 100), 9.878 / 9.9 (Delta 400) and 8.762 / 8.8 (Pan F Plus 50) in virtual 48 µm RMS. Their former relative fallbacks read 11.391, 21.903 and 13.844 on the same D=1 test patch, which is the discrepancy the study defaults replace. Manufacturer readbacks differ from targets by at most +1.00% Classic / −0.49% Layered (mean |error| 0.73% / 0.24%); the 72 developer readbacks differ by at most +0.74% / −0.44%. Those readings are software diagnostics, not new measurements.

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
  family** (Kodak PGI 24–48, Fuji/Agfa colour-negative RMS 3–7, Kodak negative
   RMS including Aerocolor 4–8.5, reversal RMS 6–13, B&W RMS 6–22). Films with no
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
