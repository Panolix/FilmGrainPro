# FilmGrainPro product vision, simulation roadmap and validation guide

Working-tree assessment, 25 December 2026. This is a plan for future work. The [simulation model](../../film-grain-generator/tools/SIMULATION_MODEL.md) describes shipped and working-tree behaviour. Check the [current handoff](../../HANDOFF.md#current-checkpoint) and local changes before relying on this snapshot.

**The question a photographer should be able to answer is “What would I actually notice if I switched films?”** Someone comparing Tri-X 400 and T-Max 400 should be able to see the overall difference, isolate texture from strength, and understand where the evidence is solid. A grey patch, step wedge, gradient or test chart should be enough to start. Let people bring their own photograph when they want to see how those differences affect skin, skies, shadows and fine detail.

**Start with an [audit of existing data](#existing-data-audit) and a [baseline run](#first-session) in parallel.** Trace which measurements actually reach each of the 57 simulations. Then measure where stocks differ after matching grain strength. The renderer already has a credible way to match published granularity at a particular density. That single value leaves many possible textures. Finding which films share the same texture, and whether the evidence supports that similarity, will tell us where better data or modelling would make the greatest difference.

| If you are here to… | Start here |
|---|---|
| Understand the product and proposed interface | [Product direction](#product-direction) and [comparison experience](#comparison-experience) |
| Pick up the next engineering task | [Work order](#work-order), [existing data audit](#existing-data-audit) and [first session](#first-session) |
| Decide whether a dataset can help | [Choosing evidence for each property](#choosing-evidence-for-each-property) and [current code paths](#what-the-renderer-currently-knows) |
| Check the recently integrated curves | [Curve coverage and verification](#curve-coverage-and-verification) |
| Improve or evaluate the renderer | [Catalogue comparison](#catalogue-comparison), [existing-data experiments](#experiments-with-existing-data) and [renderer experiments](#renderer-experiments) |
| Choose further research and report results | [Stock priorities](#stock-priorities) and [decision record](#decision-record) |
| Reproduce a calculation or design a diagnostic | [Worked calculations and procedures](#worked-calculations-and-procedures) |

## Product direction

The project goal is interactive discovery and comparison of 35 mm film grain. Keep it local and offline, usable without personal scans, measurements or a photograph. Preserve deterministic inspection at 100%, the 36 × 24 mm gate, 16-bit photo export and the distinct Grain Overlay workflow. The renderer adds grain to an existing positive. Recreating an entire camera, colour grade or processing lab is outside this goal.

**Use the best available evidence for each property of each film.** A stock measured in Rodinal and another measured in D-76 both belong in the catalogue. Retain the process and the uncertainty in the comparison. A simulation can represent a useful, plausible example of a stock even when no source describes the entire process. The default should be easy to reproduce and explain. It can evolve when stronger evidence arrives.

The biggest current opportunity is texture and its behaviour across tones, colours and development. Preserve the physical sampling, virtual 48 µm aperture, measured profiles, low-rank CPU and GPU paths, independent exposure and development, and existing provenance. Prefer small, testable changes to the current renderer. Do not force each film to look unique. Similar emulsions and rebrands may genuinely be difficult to distinguish.

### Recommended controls

These are design recommendations. The existing selectors remain useful during validation. Changes to the interface belong after the automatic choices have been checked across the catalogue.

| Film Simulation setting | Recommendation and reason |
|---|---|
| Stock, development and strength | Put these first. Start at normal development and 100% strength. Development changes the modelled process. Strength is a creative adjustment. |
| Size, exposure, halation and seed | Keep accessible. Start at 100% size, 0 EV and stock-specific halation where applicable. Link seeds for comparisons and permit an explicit new seed. Exposure remains independent of development. |
| Developer | Choose the best available reference automatically. Show the actual process in film info. Keep developer measurements and internal selection for reproduction and research. A developer name alone cannot determine grain, acutance or push behaviour without dilution, time, temperature, agitation, freshness, EI and target contrast. |
| Scanner DPI and extra softness | Handle internally in ordinary use. Retain physical pixel integration and antialiasing. Preserve acquisition metadata, known optical corrections and alternate paths for testing. Keep 4000 DPI (6.35 µm) as a computational reference where applicable. Accept other resolutions and microscopy within their reliable frequency ranges. |
| Strength reference and colour texture | Resolve the appropriate measured profile, diffuse RMS, PGI, dye response, spatial model or fallback automatically. Keep alternatives for diagnostics. Explain the current choice using the same data that drives rendering. |
| Grain density and contrast | Test whether one strength control can reproduce existing outputs. In `render_proof`, `contrast / 100 × sqrt(grain_density / 1000)` contributes to gain. Check other callers, limits, rounding and saved values before merging anything. Grain Overlay may need distinct particle controls. |
| Age and storage temperature | Keep aging optional and visibly creative. Consider grouping storage assumptions with it. A processing history cannot be inferred from an uploaded image. Defer additional chemistry until evidence improves. |

Why simplify these controls? With one soft scan, a finer emulsion, weaker clustering, extra optical blur and denoising can give similar observed textures. Changing all four simultaneously makes it hard to identify why a comparison changed. The observed pass effects [below](#transfer-spatial-shape-between-hp5-and-bwxx) illustrate the scale of this problem. Removing a selector by itself adds no accuracy. It makes the default easier to inspect once the automatic model is reliable.

Treat 57 stocks × nine half-stop settings as **513 baseline conditions** before varying tones, seeds or resolution. For perspective, crossing those with six developers, three scanner resolutions, eleven softness values and two choices each of strength and texture would yield 406,296 hypothetical combinations. The app supports only a subset. Test valid exceptions separately. Compare the current and proposed defaults, retain access to older reference paths and preserve any saved settings and exports where possible. Explain intentional output differences. Revisit a physical selector if independent measurements support a meaningful choice that photographers actually want to compare.

## Comparison experience

1. **Representative appearance.** Compare stock A and B using each film's own reference. Link input, crop, magnification, tone, development, EV, seed, output size and creative multipliers by default. A shared seed helps repeatability. Different kernels and profiles can still generate different patterns. Show when a reference switches from a fitted curve to a scan.
2. **Matched strength.** Offer an optional view that equalizes visible grain at a named neutral tone or selected region. For an initial diagnostic, measure luminance residual SD against a clean baseline on the same uniform midtone at the same pitch. Scale both residuals to the weaker nonzero target, then verify the result after clipping. Disable matching when the patch is clipped or has insufficient variance. Show the chosen tone, factor and target. Apply one factor across the image so changes through shadows and highlights survive. Keep the calibrated defaults intact when leaving the view. Report chromatic energy separately. The match applies only at the chosen reference.
3. **Development comparison.** Link the stock and other controls, then vary only development. Try HP5 normal versus +2, Portra 800 normal versus +1, BwXX normal versus +2 and Tri-X normal versus −1. Explain which comparisons include a change of measurement method or a process estimate. Keep user EV constant.
4. **Learn from the comparison.** Show concise side-by-side information on emulsion family, granularity with units, developer, spatial distribution, density curve, channel behaviour, development evidence and uncertainty. For Tri-X a useful summary would explain that HC-110 B supplies the manufacturer's strength reference, separate developer studies are available, and texture remains modelled. Avoid calling a mixed-source simulation an exact reproduction of a particular lab process. Never rank raw PGI against RMS numerically.

Use a small practical check when evaluating these proposals. Ask a photographer to compare two stocks on a grey field and a photograph, identify which looks stronger, see whether a difference persists after matching strength, then explain what changed from the information panel. Check that swapping sides or resetting restores the expected settings and that inspection and export agree at the same scale.

## Work order

The first three tasks establish the baseline. Later steps can overlap when they use the same frozen inputs. A documented negative result is a useful outcome.

| Order | Task | Output that lets the next person continue |
|---|---|---|
| 1 | Audit existing data | A per-stock, per-property inventory with source lineage, active use and gaps. |
| 2 | Capture baseline | Current diagnostics, references, settings, crops and a ranked list of unexplained transitions. |
| 3 | Verify 26 extra curves | A stock-by-stock account of active paths, anchor readback and tonal changes, including bypassed paths. |
| 4 | Resolve evidence per property | First reproduce existing selections and labels. Review discrepancies before changing any default. |
| 5 | Analyze the 36 developer fits | Reproduce the pilot below, inspect failures and test a film-only baseline and sensitivity to individual training films. |
| 6 | Analyze HP5 and BwXX | Compare normalized density trends in both directions, separating scanner and development effects. |
| 7 | Compare all 57 stocks | Inspect both absolute and normalized similarity, starting with surprising pairs that exceed repeat variation. |
| 8 | Improve spatial texture | Test populations, clustering and multiple apertures on the highest-priority pairs. |
| 9 | Improve colour | Investigate the 800T branch, channel behaviour across tones and cross-channel spectra. |
| 10 | Improve development | Explain transitions and validate estimators against independently observed conditions. |
| 11 | Simplify controls | Check automatic choices, saved configurations and the separate Overlay workflow before retiring selectors. |
| 12 | Improve exploration | **Prototype now exists:** test linked stock/development/model comparisons, matched-strength behaviour and film explanations in the current UI before polishing or expanding it. |
| 13 | Research remaining gaps | Ask for a specific missing measurement that would distinguish competing models. |
| 14 | Explore advanced models | Pursue nonlinear tone, optics, microscopic simulation or more complex chemistry where the baseline indicates a benefit. |

Defer broad new stock additions, another open-ended search campaign, expanded developer menus, multiple scanner emulators and a renderer rewrite. Preserve the research ideas and existing functionality. First establish which missing observations would materially change the experience across the current catalogue.

## Existing data audit

Begin with Tri-X 400, HP5 Plus, BwXX, Portra 800, CineStill 800T and E100. Together they exercise manufacturer calibration, study overrides, exact and interpolated scans, PGI, process curves, dye proxies and reversal behaviour. Trace normal development and at least one condition where the active source changes. Then expand the same inventory to all 57 stocks. Paths below are relative to `film-grain-generator/`.

| Source | What to trace or recover |
|---|---|
| `tools/grain_data.json`, `grain_model.json`, `fixed.json` and `tools/build_grain_data.py` | Compare source observations, derived fields and runtime values. Identify discarded metadata, qualitative assumptions, defaults and overrides. A copied value is one observation regardless of the number of files. |
| `c41_response.json`, `tools/extracted/manual_curves.json`, `reversal_bw_curves.json` in the same extracted folder, and the individual Fuji, C200, CineStill, Portra 800 and 5294 extracts | Distinguish charts used for fill, slope, exposure alignment, sibling ratios or cross-checks. Record which T-Max trace actually wins, and keep the CineStill Cs2 comparison separate from Cs41 processing. |
| `developer_rms.json` | Trace the six-by-six independent study to explicit selections and the three Ilford defaults. Preserve all 36 values even if a menu changes. |
| `measured_profiles.json` and `scan_kernels.json` | Separate common amplitude, moments, 89 density bins, roll uncertainty and scanner effects across 114 HP5, 124 normal Double-X and 37 pushed Double-X frames. Inspect the measured endpoint, interpolation and estimated fallback independently. |
| `tools/extracted/dye_spectra.json` and `dye_response.json` | Trace spectral inputs through the three VISION3 tables and their CineStill mappings. Identify assumptions about dye independence and scan response. |
| `more.json`, `variation.json`, `color.json`, `imagecolors.json` and older `fixed.json` fields | Check fractal dimension, correlation, cluster probability, grain-size and opacity spreads, tint, crossover, contrast and aging. Identify Overlay-only fields. Verify original evidence before importing values into Film Simulation. |
| [Historical audits](codebase-audits-and-realism-roadmap.md), [optics report](35mm-film-grain-and-optics.md), [grain review](grain-research-review.md) and [stock-data review](stock-data/evidence-review.md) | Revisit partially usable and rejected leads. Preserve why a claim was rejected. A source may still support a narrower question, such as ordering under matched conditions. |

Suggested first artifact is a long-form CSV or JSON table with one row per **stock × condition × property × candidate source**. Include stock edition, process, developer, EI, exposure or density range, aperture, units, pitch, scan passes, uncertainty, source page, raw value, transformation, source identifier, generated field, runtime function, activation condition, overriding source, active label, evidence type, proposed use and next verification. Record unknowns explicitly. Cover strength, spatial size and variation, clustering, tone, channel relationships, development, morphology, halation and aging. Save enough detail to reproduce each derived value.

Classify use as active, conditional, indirectly used, overridden, reference only, legacy, duplicate or rejected with reason. Separately classify quality. Reproduce documented calculations, test plausible older estimates, retain qualitative evidence as an ordering when precision is unsupported, preserve arbitrary tuning for compatibility and exclude contradicted values from physical calibration. For every unused source, ask which property it might constrain on this film or another. Rank opportunities by coverage, visible discrepancy, strength of evidence and risk of double counting.

**First handoff checkpoint.** Return the six example traces, source discrepancies, baseline outputs or exact blockers and one proposed controlled experiment. Record what would disprove the proposed change. This makes the investigation resumable before a large refactor.

## Choosing evidence for each property

Treat this as a proposed selection policy. Prefer a direct relevant stock measurement, then an applicable manufacturer or independent study, a same-stock observation under other conditions, a documented physical derivation, a close sibling, an empirically tested family relationship, a class model and finally a conservative estimate. Use judgement about process match, uncertainty, completeness and reuse terms. A well-controlled study can be more informative than a manufacturer value with an unspecified aperture. A source can be strong for amplitude and weak for texture.

| Property to resolve | Candidate evidence and fallback |
|---|---|
| Strength | Preserve the actual RMS density and aperture, a matched scan amplitude or PGI's own relative scale. Keep the calibration method and basis with the number. |
| Spatial distribution | Choose fine, medium and coarse scales, density-dependent weights, clustering and shape from usable profiles, normalized comparisons or morphology priors. |
| Tone | Track exposure alignment, characteristic curves, local slope, measured variance and population fill separately. |
| Colour | Separate channel amplitudes, spectral overlap and intrinsic covariance. Restrict spectral transfer to plausible channel and process conditions. |
| Development | Track reference developer, measured endpoints, interpolations, estimates, push/pull sensitivity and exceptions. |
| Optics | Keep scanner blur, pixel integration and film halation distinguishable. Preserve uncertainty when they cannot be separated. |
| Provenance | Return references, transformations, domains, uncertainty and the reason a candidate was superseded alongside the active parameters. |

For example, a B&W stock might use D-76 for a strength anchor, a Rodinal micrograph for candidate spatial ordering, an XTOL scan for a normalized density trend and an ID-11 curve for tonal guidance. Retain the four conditions. Test transfer before combining them. Rodinal edge effects could invalidate that texture estimate. Avoid indiscriminate averaging across extreme development conditions. A credible Rodinal-only dataset is useful even when a D-76 counterpart never appears.

Initial reference examples include Tri-X in HC-110 B, T-Max 100/400 in D-76, Delta 100/400 and Pan F Plus with study D-76 anchors, HP5 at EI 1600 with the single-pass profile, and BwXX at normal development with the Double-X profile. Portra 400 can use PGI and C-41 curves, 800T can combine Cs41 tone information with labelled 500T proxies, and E100 can use its own RMS and a limited 5294 ratio. Neopan 1600 can use its own tone curve while absolute strength remains estimated. Better evidence can replace one property without discarding the others.

**Implementation sequence.** Trace the current selection in `render_proof` and `provenance`. Produce a read-only explanation of the resolved properties first, including the effects a reference already incorporates. Compare it with current output and film info. Use that shared result for rendering and labels when the explanations agree. A scan profile can already include development gain, scanner blur, density variation and spatial correlation. Suppress duplicate effects. Preserve explicit research paths for tests. Change one default at a time with before/after evidence.

### Relative evidence across stocks

Record matched comparisons even when the laboratory's absolute aperture differs. If A measures 20% higher than B in the same study, first verify process, density basis and aperture dependence. With an independent applicable anchor for B, `1.2 × B` becomes a candidate for A. If the ratio changes with aperture or developer, keep the relation local or retain only the ranking. The same reasoning applies to distribution width, cluster energy, blue-channel excess and high-density slide behaviour.

For multiple studies, link each observation to the original experiment. Compare log ratios for compatible groups, weight by documented uncertainty where available, and check inconsistent loops. Withhold an independent anchor and predict it from the remaining links. Never validate A against B when B was inferred from A. Preserve disconnected groups as relative evidence until anchored. Document whether variation between sources exceeds the proposed improvement.

## First session

**Deliverable** — a reproducible baseline and a short ranked list of discrepancies. A useful first session can end with the renderer unchanged. Preserve uncommitted work, including untracked data files. Record the revision, working-tree differences, toolchain, backend, settings and input file versions with the results. A commit ID alone cannot reproduce this snapshot.

From `film-grain-generator/`, run the bundled profile audit.

```powershell
python tools/audit_measured_profiles.py
```

From `film-grain-generator/src-tauri/`, run the following separately. The offline commands assume dependencies are cached. Check that each named test actually ran. Keep the console output for the sweep and fingerprints.

```powershell
cargo test --locked --offline
cargo test --locked --offline --release diagnostic_matrix_all_stocks -- --ignored --nocapture
cargo test --locked --offline --release development_sweep -- --ignored --nocapture
cargo test --locked --offline --release reference_fingerprints -- --ignored --nocapture
```

| Existing test in [simulation.rs](../../film-grain-generator/src-tauri/src/simulation.rs) | What to collect | Interpretation |
|---|---|---|
| `diagnostic_matrix_all_stocks` | `matrix.csv` and `tone-0.png` through `tone-2.png` in the printed temporary `filmgrain-diagnostic` directory. Preserve prior results before rerunning because the names are reused. | Expect 171 rows plus header for 57 stocks. Each 6000 × 720 field uses neutral sRGB 31, 115 or 204, seed 1776, normal development, Layered, RMS reference and dye clouds. The sheets show 512 × 128 centre crops in sorted stock order. `sd8_green` is 16-bit SD divided by 257. |
| `development_sweep` | Header and 648 data lines beginning `sweep,`. Group by stock, tone, width, seed and active reference. | BwXX, HP5 Plus, Tri-X 400 and VISION3 500T, widths 5669 and 3000, tones 64/119/192, seeds 35/1776/9001, nine half stops from −2 to +2. Here `sd8` uses rounded pixels. Also compare native `sd16`, mean, x/y correlation and `virtual_rms48`. |
| `reference_fingerprints` | Same-toolchain ramp hashes at 0 and +2 before and after edits. | Detect unintended output changes. The current `recipe()` defaults to `layered: false`, so these hashes cover Classic. Add a separate explicitly Layered run for production comparisons. Hash equality says nothing about photographic accuracy. |

The manual Rust runs above are instructions for the next investigation. The profile audit, developer transfer calculation and catalogue key counts were checked separately. The [archived sweep](grain-research-review.md#development-sweep) predates the intermediate BwXX blend. Never copy its results into a current baseline.

**Read the sweep first.** Plot paired changes between adjacent stops for each seed. Inspect BwXX −0.5 → 0 → +0.5 and +1.5 → +2, and HP5 +1.5 → +2. Compare Tri-X and VISION3 as controls. Trace outliers to the selected reference, spatial kernel, pitch and gain. A reproducible discontinuity deserves an explanation even when both endpoints are credible. A monotonic curve alone would prove very little. The same finished positive is used at every stop, so this experiment cannot reproduce a matched exposure and processing series.

## What the renderer currently knows

The [coverage table](../../film-grain-generator/tools/DATA_REQUIREMENTS.md) counts 42 datasheet, six derived, three curve-estimated and six estimated catalogue granularity entries. It lists 15 C-41 characteristic-curve stocks and 28 with development range or EI guidance. The additional curves below expand the count across processes. The 57 stocks include 15 B&W, 30 colour negatives and 12 slides. All catalogue size distributions are estimated and clustering is unverified. Active scan profiles, developer choices and calculated responses can supersede catalogue defaults.

| Code or data | Follow these decisions | Why they matter |
|---|---|---|
| [simulation.rs](../../film-grain-generator/src-tauri/src/simulation.rs) | `render_proof`, `profile_id`, `interpolated_bwxx_profile`, `rms_reference`, `reference_gain`, `aperture_gain`, `provenance` | Identify the actual condition before interpreting output. Measured scan bins bypass synthetic layers. Calibration precedes user adjustments. A scan deviation, a diffuse RMS and a Print Grain Index (PGI) have different measurement bases. |
| [layers.rs](../../film-grain-generator/src-tauri/src/simulation/layers.rs) | `chart_for`, `Chart::position`, `gamma_ratio_at`, `morphology_profile`, `Model::new`, `Mix::new` | Follow characteristic-curve selection, layer fill, coarse/medium/fine weights and higher moments. Check the existing aperture compensation whenever changing a kernel. |
| [main.rs](../../film-grain-generator/src-tauri/src/main.rs) and [stochastic_grain.rs](../../film-grain-generator/src-tauri/src/stochastic_grain.rs) | `push_response`, `h1_stock` | Generic development and parent-film mapping. Trace callers from Film Simulation to avoid accidentally changing the separate particle overlay. |
| [Profile audit](../../film-grain-generator/tools/audit_measured_profiles.py), [scan kernels](../../film-grain-generator/scan_kernels.json), [measured profiles](../../film-grain-generator/measured_profiles.json) | Compare density bins, pass count, common component, moments and kernel correlations. | The bundled kernels approximate scanner-conditioned observations. Preserve scanner limits and roll variation. |
| [Dye response builder](../../film-grain-generator/tools/build_dye_response.py), [C-41 curves](../../film-grain-generator/c41_response.json), [extracted references](../../film-grain-generator/tools/extracted/README.md) | Distinguish measured mean density, measured RGB granularity, calculated dye overlap and assumed noise relationships. | Mean density curves alone cannot determine grain covariance or diameter. Inspect the original edition, process and density basis. |
| [Model data builder](../../film-grain-generator/tools/build_grain_data.py), [sources](../../film-grain-generator/tools/SOURCES.md), [estimation notes](../../film-grain-generator/tools/ESTIMATION.md) | Trace values to their inputs and generators. | Make accepted data changes at the source, regenerate affected outputs and inspect the diff. Preserve licensing in [attribution](../../film-grain-generator/THIRD_PARTY_ATTRIBUTION.md). |

Keep the 36 × 24 mm gate, physically scaled sampling, deterministic seeds, aperture calibration and independent exposure/development controls as controls in experiments. The input is a finished sRGB positive. Its original crop, negative density, scene exposure, scanner and edit history are unknown. Judge the effect of plausible assumptions on the grain added to that image.

## Curve coverage and verification

The working tree contains **44 of 57 stocks with stock-specific characteristic curves** by catalogue name. This measures availability. It says little about noise covariance or the fraction of conditions that use a curve. Recount after changes using the distinct catalogue keys in [the 26 extra charts](../../film-grain-generator/tools/extracted/reversal_bw_curves.json) under `films`, `c41_response.json` and the three VISION3 entries in `manual_curves.json`. Confirm that VISION3 keys match the three computed dye tables. Count additional exposures, process panels and sibling sources only once per stock.

| Class | Coverage | Stock-specific curve sets |
|---|---|---|
| B&W | 14/15 | Tri-X 400, T-Max 100/400/P3200, APX 400, Acros 100, Neopan 400/1600, Delta 100/400/3200, HP5 Plus, FP4 Plus, Pan F Plus 50. BwXX has separate measured profiles. |
| Reversal | 12/12 | E100, E100VS, E200, Provia 100F/400F/400X, Velvia 50/100, Astia 100F, Sensia 400, CT Precisa 100 and CTprecisa 200. |
| Colour negative | 18/30 | Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400, Pro 160S/400H/800Z, Superia 400/1600/X-TRA 800, Natura 1600, C200, CineStill 800T and VISION3 50D/250D/500T. |

The other colour negatives are Aviphot Color X100 PE1, Agfa Vista 200/400, Agfacolor Vista 100/200/400/800, CineStill 400D/50D, Superia 200, NPC 160 Professional and Aerocolor IV 2460. Check exact catalogue keys before inferring lineage. The two CineStill proxies and Aerocolor's granularity series answer different questions from a stock-specific mean-density curve.

**Already wired in this working tree.** [The extractor](../../film-grain-generator/tools/extract_reversal_bw_curves.py) produced the B&W and reversal file. `layers::extra_chart` loads it and `render_proof` uses the local slope for eligible Layered settings. Verify the implementation before broadening its use. The generated coverage and extracted-data indexes may lag the working tree. When updating coverage, keep the 15 C-41 count separate and update generator inputs and tests alongside generated documentation.

**Verification done (2026-12-25, first pass).** Extraction is reproducible (26/26 films, file hash stable); `validate_data.py` checks the schema, anchors, channel/descent/step invariants and source registry; `layers.rs`/`simulation.rs` tests cover labels, anchor normalization, a neutral-wedge paired bypass (HP5 +2, BwXX measured/interpolated, Portra 400, Vision3 500T and Classic are byte-identical; eligible stocks change with column-mean shifts ≤7.6/65535) and the B&W/reversal blend rules. Full-spectrum kernel validation and MC/Sobol results are in `tools/spectral_validation.json`. Exact numbers, anchor assumptions and limits are in [Curve calibration and uncertainty](stock-data/curve-calibration-and-uncertainty.md) §§13–14. Independent visual/physical review of raster readings and whether these tone rules improve real-scan comparisons remains open; coverage is availability, not accuracy certification.

1. Check chart labels, edition, process, log-exposure alignment and channel order against the cited figures. Inspect both vector and raster readings. Test B&W channel identity and the descending reversal response. Existing tests in `layers.rs` check labels, finite samples, slope variation, anchor identity and reversal slope magnitude.
2. Render paired neutral wedges with identical settings using the active chart and a test-only bypass. Report overlap with measured bins, calibration tone, local slope, amplitude, RGB residuals, spatial bands, clipping and mean shift. Verify HP5 +2 and other measured paths retain their profiles. Confirm no change to unrelated stocks, Grain Overlay or Classic.
3. Let `q` denote the local slope magnitude divided by its anchor value. The B&W and applicable C-41 paths multiply amplitude by `sqrt((1 + q²) / 2)`. Reversal applies `q` directly after its finite-dye model and any E100 sibling factor. Compare both rules to the bypass, especially in the toe and shoulder. Check continuity around D 1.4 on E100 and distinguish changes due to each factor. Keep the published aperture reference at its own density. A mean-density chart cannot settle which noise rule is best on its own.
4. Compare Velvia 50 with Provia 100F on bright sky, deep shadows, skin, foliage and gradients. For Neopan 1600 distinguish improvements in tonal behaviour from unresolved absolute strength. Try stock-specific density indexing and population balance separately after documenting the slope-only result.

## Catalogue comparison

### Extend the existing diagnostic in small steps

1. Keep the current CSV for comparison. Add a separate experimental output from `render_proof` that includes the actual reference and condition labels. Begin with the three existing tones and three sweep seeds. For this snapshot that gives 513 stock/tone/seed rows at one pitch. Include dimensions, physical pitch, development, exposure, developer, DPI, softness, halo, texture flags and backend. Keep 16-bit data until final display.
2. Measure the residual against a clean render with the same exposure and optical settings. For coloured targets, isolate halation in its own paired run. Record per-channel mean shift, SD, clipping rate, skewness, excess kurtosis, x/y autocorrelation and RGB covariance. Treat zero-variance correlations as undefined. Keep display-code, linear-light and model-density statistics separately labelled.
3. Add a 21-step neutral wedge, continuous ramp, primary and secondary colours, skin tones, smooth skies and fine detail. Add isolated lights, sharp edges and a hidden transparent highlight for scatter tests. Use flat interiors for noise statistics. Use matched, blinded crops at 1:1 and common print sizes to check whether numerical changes are visible.
4. Compute spatial spectra on equal physical areas. Subtract the patch mean, window the residual, compensate window energy and average power across patches. Verify integrated power recovers variance. Report radial energy in cycles/mm, horizontal and vertical slices, and frequencies containing 50% and 90% of energy. Compare only frequencies below the lower Nyquist limit. Keep the direction plots to spot scanner or sampling artefacts.
5. Build two 57 × 57 distance matrices. One includes strength. For the other, divide each nonconstant residual by its SD, normalize spectral area and omit amplitude features. Compare tone behaviour separately. Standardize features within film class, document weights and avoid counting several correlated measurements as independent evidence. Start with equal weight for spatial shape, colour and higher moments where available. Compare B&W using the common spatial and moment features.
6. Compare between-stock distances to repeat variation within the same stock across seeds and pitches. Inspect nearest pairs and extreme outliers with their active references. A shared fallback can explain a surprising match. A rebrand or common parent can justify it. Preserve evidence-supported similarities. Report uncertainty across independent seeds, patches or rolls rather than treating overlapping aperture samples as independent observations.

Use `stats`, `channel_corr`, `band_energies` and `read_granularity` in the Rust tests as starting points. An offline analysis script under `tools/validation/` could aggregate the results if useful. Keep rendering in the production path so a second implementation cannot silently diverge. Suggested outputs are a run manifest, long-form metrics, both matrices, labelled crops and a short list of anomalies with reproduction settings.

Break the two overall comparisons down into seven useful views. Report absolute amplitude, strength-normalized texture, the shape of the density response, spatial spectra, colour covariance, development response and combined perceptual similarity. For the combined view explain the weights and compare with blinded visual judgements. Flag both unexpected similarity between differently measured films and unexpected differences between siblings. In the latter case compare at a shared aperture and pitch before attributing differences to emulsion. Include the explanation, competing hypothesis and most useful next observation for each flagged pair.

### Multi-aperture measurement

Try circular diameters of 10, 20, 48 and 100 µm. For each diameter A, predicted variance is the integral of the noise power spectrum multiplied by the squared aperture transfer magnitude. For an isotropic field, integrate `P(f) × |H_A(f)|² × 2πf` over radial frequency. A single point fixes a weighted integral. Several matched measurements constrain how quickly variance falls as the aperture widens.

`read_granularity` currently assumes `36000 / width`, a 24 µm radius and a fixed ±8 pixel support. For arbitrary aspect ratios use the renderer's `pixel_pitch` rule. Derive the loop bounds and edge exclusion from radius and pitch. Check convergence with finer sampling, especially for 10 µm at 6.35 µm/pixel. Flag unresolved apertures. First reproduce the existing 48 µm result at the correct gross/net density with unmodified settings. Avoid dividing by a near-zero tone derivative. Virtual readings of scan profiles remain model-domain diagnostics.

## Experiments with existing data

### Transfer spatial shape between HP5 and BwXX

The local profile audit reproduced the following values on 25 December. The two single-pass profiles contain 29 and 30 populated bins. The third measured setting is BwXX EI 1000, three-pass, bringing the total to 89 bins. The audit figures below cover the two single-pass profiles.

| Profile | Frames | Median effective width in cells, D 0.25–2.25 | Maximum interior lag-one error, D 0.75–1.95 | Scanner SD above half of total SD |
|---|---:|---:|---:|---|
| HP5 Plus EI 1600 | 114 | 0.5477 | 0.0031 | 5/29 bins from D 2.45 |
| Double-X EI 250 | 124 | 0.5515 | 0.0030 | 6/30 bins from D 2.45 |

The last column is an SD ratio, not a fraction of variance. HP5 reaches 97.2% at D 2.85. Mixing pass counts changed per-pixel SD near D 1 to 0.765 and 0.744 times the clean values, while the audit's aperture-invariant median ratios were 1.0083 and 0.9791. Reported three-pass registration blur is 2.7 µm horizontally and 3.2 µm vertically. This makes the BwXX endpoints a poor basis for attributing every difference to development.

Fit normalized spectral shape versus density on one single-pass profile. Predict the other in the common interior density range, then reverse the split. Compare with the current constant width from `measured_spatial_width` and `spatial_prior_width`. Track correlation at several lags, band energy, anisotropy, skewness and tails. Separate kernel approximation error from disagreement with source statistics. Treat dense bins as a sensitivity analysis. Keep the current fallback if gains disappear under reversed holdout or plausible scanner blur. Even a successful transfer supports a provisional B&W prior with only two stocks.

### Cross-validate the six-by-six developer study

Read [developer_rms.json](../../film-grain-generator/developer_rms.json). The 36 values are equivalent 48 µm microscope fits at D 1.0. The density basis is unspecified. The renderer assumes gross density. Check dilution, temperature, time and sample conditions before generalizing. Explicit developer choices apply at normal development. Delta 100, Delta 400 and Pan F Plus already use D-76 study defaults in RMS mode.

1. Hold out each cell once. Fit `log G = overall + film + developer` on the other 35 values with identifiable offsets. Compare against a film-only estimate. Report absolute RMS error, median percentage error, worst case and signed residuals by film and developer. An unrestricted interaction per cell cannot predict a missing cell with one observation per combination.
2. For a new film with a known D-76 value, withhold its other five values. Learn each developer's log ratio to D-76 from the other films, apply it to that anchor and compare against simply keeping D-76. Repeat for all six films. Keep this distinct from predicting an entirely unseen film, which requires an independent baseline or film descriptors.
3. Check whether transfer survives removing one influential training stock. If predictions vary more than the observed developer effect, retain the measured combinations only. Any adopted transfer remains estimated and applies only to comparable conditions. Preserve measured entries exactly.

### Developer transfer pilot

The second test above was reproduced from the current file. For each film `i` and each of the five other developers `d`, predict `G(i,D-76) × geometric_mean(G(j,d) / G(j,D-76))` over the other five films `j`. The baseline predicts `G(i,D-76)` for every developer. Average absolute error across the five withheld values per row. Lower is better. D-76 here supplies a common comparison within this study. It places no condition on accepting future sources.

| Withheld film | D-76 alone | Transferred ratios | Interpretation |
|---|---:|---:|---|
| Kodak T-Max 100 | 0.78 | 1.44 | Worse |
| Kodak T-Max 400 | 2.50 | 1.42 | Better |
| Kodak Tri-X 400 | 3.77 | 1.42 | Better |
| Ilford Delta 100 | 1.87 | 1.58 | Better |
| Ilford Delta 400 | 5.36 | 4.41 | Better, with substantial residual error |
| Ilford Pan F Plus 50 | 0.82 | 1.15 | Worse |
| **All 30 predictions** | **2.51** | **1.90** | **19 improved, 24.4% lower mean absolute error using unrounded values** |

T-Max 400 illustrates why the data matter. Its study values are 10.5 in XTOL, 12.9 in D-76 and 16.8 in Rodinal, a 60% difference between XTOL and Rodinal. The biggest transfer error was about 6.60 RMS units for Delta 400 in Rodinal. Inspect its FX-39 II and SPUR SD2525 misses too. Compare robust ratios, leave-one-training-film-out sensitivity, base strength, speed and morphology, with attention to dilution and target contrast. There are only six independent film rows, and the folds share training data. Avoid fitting a separate formula to each tiny subgroup. The pilot supports further investigation of developer sensitivity. It does not establish a universal correction or a 24% improvement in rendered photographs.

### Development, contrast and exposure

`push_response` adds 6% size and 22% amplitude per effective positive stop, counting stops beyond latitude at 35%. Pulls reduce size by 5% and amplitude by 12% per stop to −2. These are parameter multipliers. The final pixel SD also depends on filtering, tone and reference selection. Measured profiles override both gains. `measured_development_gain` uses Aerocolor IV's series with fixed spatial size.

Temporarily bypass that series in an isolated test and predict its measured values at matching density. Compare the existing rule, fixed size with gain only, and a contrast-index or average-gradient model where independent process curves exist. Keep the held-out RMS numbers out of fitting. Document the mapping from time and contrast to stops. If no independent mapping exists, report the gap. One aerial film cannot establish a general rule for pictorial stocks.

For Portra 800 compare normal, +0.5, +1, +1.5 and +2. Check the E-4040 chart endpoints, exposure alignment, interpolation and anchor-relative slope. The charts constrain mean response. Pushed RMS, grain size, fog, effective speed, shoulder compression and colour imbalance each need separate evidence. Preserve the user's exposure setting throughout.

### Test whether Kodak PGI adds spatial information

| Film | Catalogue PGI | 8×10 | 16×20 |
|---|---:|---:|---:|
| Ektar 100 | <25 | 38 | 66 |
| Portra 160 | 28 | 50 | 79 |
| Portra 400 | 37 | 59 | 89 |
| Portra 800 | 48 | 70 | 99 |

Verify format, edition, viewing distance and Kodak's enlargement conversion first. The last two columns differ by 28–30 points across all four films. A common conversion could account for most of that pattern. Treat `<25` as a bound. If the entries are derived from one score, use them only to check perceptual ordering. If independent, integrate candidate spectra with print and visual sensitivity weighting at each enlargement, then test a withheld size. Keep PGI separate from diffuse RMS.

## Renderer experiments

### Spatial populations and clustering

Start with the current independent fine, medium and coarse fields. Represent candidate power as `P(f,D) = Σ w_i(D) P_i(f)` with unit-area component spectra and nonnegative power fractions summing to one. For independent unit-variance fields the corresponding amplitude weights are square roots. Trace existing `Mix` normalization, nonlinear shaping and gains before adjusting them. Recheck the final aperture measurement after mixing. Fit correlation lengths in µm, spectral falloff and density-dependent weights only as far as the data constrain them.

Compare distributions of local variance, thresholded cluster areas, wavelet coefficients and cross-scale correlations. For a zero-mean Gaussian field, the correlation of squared samples at lag r equals `ρ(r)²`. Compare any excess to the current non-Gaussian Layered output as well. Real higher-order measurements require suitable image patches. Reconstructed kernels alone cannot recover those measurements.

If excess clustering persists, test weak positive local amplitude modulation `n = a × g` and recalibrate. Reject visible low-frequency blotches or new mean drift. A later offline clustered point-process experiment could simulate grain centres, sizes, development probabilities, silver or dye footprints and scanner integration. Use it to test assumptions and derive candidate statistics for the fast renderer. Keep the production CPU/GPU paths until an alternative shows measurable benefit.

### Colour covariance and CineStill 800T

`COMMON = 0.8` and `INDEPENDENT = 0.6` imply nominal equal-tone correlation 0.64 for the shared-field fallback. VISION3's RMS path instead uses log-exposure-aligned RGB granularity and a calculated dye matrix. CineStill 50D, 400D and 800T borrow 50D, 250D and 500T responses respectively. ECN-2 and C-41 processing differences remain uncertain.

**First code question.** In `render_proof`, a present `dye_table` selects `dye_mix` and bypasses the separate `gamma_ratio_at` amplitude multiplier. The Cs41 chart still reaches `Model::new` for 800T layer fill. The [model notes](../../film-grain-generator/tools/SIMULATION_MODEL.md) describe Cs41 slope guidance. Determine the actual effect before changing either documentation or arithmetic.

1. Compare 800T to 500T on a neutral wedge and saturated patches, holding seed, pitch, exposure and softness fixed. Disable halo for this comparison. Run RMS and relative modes separately.
2. In a test-only comparison, isolate chart fill, the current dye response and an additional anchor-normalized slope adjustment. Record layer weights, per-channel amplitude, RGB covariance, spectral energy and virtual aperture values. Compare at the anchor and away from it.
3. Check whether the added slope counts density dependence twice. Preserve measured VISION3 targets. If no independent Cs41 noise evidence distinguishes the candidates, document the active branches precisely and leave the default unchanged.

For broader colour research, estimate a separate matrix `A_i` per scale with covariance `A_i A_iᵀ`. Sum independent components and verify the final per-channel RMS after aperture filtering. Measure luminance/chroma energy and pairwise spectra versus tone and frequency. Test several hypotheses about which scales share colour noise. Avoid fitting the ordering by taste.

Look for C-41 spectral dye densities, base and mask transmission, Status M sensitivities and interimage measurements. Extend the dye builder experimentally by perturbing cyan, magenta and yellow densities, passing transmission through the mask and scanner response, then differencing clean and perturbed inversions. Optical overlap alone leaves intrinsic dye covariance unresolved.

As an initial transfer test, normalize each VISION3 channel at a common exposure and compare channel ratios versus density, relative exposure and local slope. Fit two stocks and predict the third, rotating the holdout. Inspect whether cross-channel coupling and luminance/chroma trends persist across 50D, 250D and 500T. Their dye matrices share modelling assumptions. Agreement can narrow candidate ranges for C-41 experiments, while direct claims about C-41 covariance still need independent evidence.

### Tone mapping and clipping

The current generic mapping is `D = 0.03 + 2.57 × t^(1/1.45)` with reversed tone for slides. `Chart::position` uses linear light relative to 18% grey. `render_proof` maps perturbations through a local derivative and tapers them over the outer 1/12 at each end. These choices interact with chart fill and slope modulation.

Compare the baseline against a latent exposure inferred relative to grey and evaluated through each available stock chart. Change only density indexing first. Then separately test the nonlinear difference `F(D + δD) − F(D)` with a precomputed expected mean correction. A third comparison can try bounded asymmetric tails near clipping. Record mean displacement, clipping rate, SD, skew and channel shifts across a dense ramp, especially on pushed stocks. At exact black or white, bounded nonzero noise necessarily moves the mean. Make that tradeoff explicit. With other effects disabled, zero grain must preserve the input.

### Reversal and halation

For slides, vary first-development removal, remaining dye supply and population weights independently. Examine highlight-to-shadow scale, reversed skew and maximum-density behaviour. Keep E100's 5294 sibling proxy unchanged at and below D 1.4 and check continuity immediately above it. Compare the existing finite-supply response against historical reversal measurements before transferring any curve to other films.

For CineStill, compare the existing two-scale scatter with a radial mixture of near-edge, intermediate and long-range light. Test exponential, Gaussian or Moffat-like profiles at matched total energy. Use edge profiles and isolated lights of multiple colours and intensities. Measure red excess versus radius in µm, near/far energy, colour decay and dependence on highlight intensity. Check uniform fields, hidden light, resizing and edge handling. In a separate trial, let scattered light alter latent layer exposure and measure grain inside the halo.

Suitable existing scans of signs, windows and streetlights can constrain plausible shapes. Record scale, processing, lens flare, clipping and sharpening. Hold out scenes from fitting. Unknown optics and inversion prevent treating such estimates as calibrated film point-spread functions.

## Stock priorities

| Group | Next useful evidence or test |
|---|---|
| HP5 Plus and BwXX | Separate pass blur and scanner noise from development. Verify transitions before extrapolating a normal HP5 profile. |
| Tri-X, T-Max, Delta 100/400 and Pan F Plus | Test developer transfer and compare conventional versus tabular texture at matched amplitude. |
| Delta 3200, Neopan 400/1600 and Fomapan | Seek better granularity anchors for the first three and confirm aperture and gross/net basis for Fomapan. |
| Portra, Ektar, Gold and UltraMax | Check PGI independence, colour spectra and scan-informed texture. Use the archived Gold 200 analysis to identify confounds. |
| Pro 400H, Superia and C200 | Test whether new Fuji curves improve density behaviour while retaining their individual scalar anchors. |
| CineStill and VISION3 | Separate parent-film response, processing, channel mixing and halation. Start with the 800T branch comparison. |
| E100, Provia, Velvia, Astia and older Ektachromes | Prioritize granularity versus density and reversal-specific channel measurements. All 12 slides already have scalar datasheet entries. |
| Agfa and other rebrands | Verify edition and emulsion lineage before splitting or combining references. |

For the first spatial transfer trials prioritize conventional B&W candidates such as Tri-X, APX 400, FP4 Plus, Neopan and HP5 at other settings. Evaluate Pan F Plus separately given the developer pilot. Check T-Max and Delta families independently before transferring texture. For slides, use 5294 to test the shape of a proposed dye-supply relationship. Preserve each slide's own curve and strength. Applying the 5294 RGB values indiscriminately to Fuji reversal films would erase the very differences this project seeks to understand.

### Research leads and limits

Read the [evidence review](stock-data/evidence-review.md), [calibration and uncertainty audit](stock-data/curve-calibration-and-uncertainty.md) and [57-stock brief](stock-data/coverage-gaps-brief.md) before repeating searches. The brief is a historical snapshot. Check the live catalogue for closed gaps.

Search photographic science journals, SPSE, SMPTE, Kodak and Fuji research publications, Japanese photographic journals, RIT theses and comparative patent examples for photographic Wiener spectra, cross-Wiener spectra, multi-aperture granularity, density-dependent dye-cloud covariance, developed silver aggregates, contrast index versus granularity, reversal first development, scanner transfer functions, visual graininess and support light spread. Historical emulsions can support class-level hypotheses. Image MTF alone cannot establish grain spectra.

Record edition, page, film, process, developer, exposure index, density and basis, aperture, channel weighting, scan pitch, scanner settings, repeated samples, uncertainty and reuse terms. Preserve raw observations separately from fitted parameters. Avoid counting republished scans as independent rolls. Defer finer aging parameters, extra controls, catalogue expansion and production microscopic synthesis until evidence identifies an improvement.

## Decision record

For every trial, keep the current model as a control and vary one mechanism at a time. Define the success metric and tolerances from existing tests, repeat variation and measurement uncertainty before fitting. Reserve independent scenes, stocks or conditions for evaluation. A closer fit to a synthetic target verifies implementation. Physical accuracy requires independent evidence.

| Check | Evidence to retain |
|---|---|
| Calibration and colour | `simulated_aperture_reads_back_manufacturer_granularity`, `developer_strength_reads_back_at_optical_density_one`, `vision3_readback_at_common_log_exposure`, measured profile errors and RGB residuals. |
| Sampling and determinism | Native-pitch continuity, area averaging, stationarity, tile origins, seed repeatability, alpha handling, low-rank and GPU comparisons where available. Record skipped hardware paths. |
| Model behaviour | Before/after sweeps, active provenance, normalized similarity pairs, clipping and mean shifts, matched visual crops and affected stocks. |
| Cost and scope | Use the existing ignored `benchmark_35mm` for production changes. Compare the same backend, warm-up state, machine and image dimensions. Preserve offline use. |

### What counts as an improvement

| Claim | Appropriate evidence |
|---|---|
| Measured accuracy | Agreement with the original measurement under its documented conditions, such as a corrected aperture readback. |
| Derived accuracy | Reproducible mathematics, units and independent checks, such as verifying spectral integration. |
| Improved estimate | Better held-out predictions, plausible behaviour and explicit transfer limits. Keep the estimated label. |
| Comparative accuracy | Reproduce an independent study's ordering or ratios in its applicable range. Investigate process and scanner confounds. |
| Perceptual realism | Blinded, matched crops and repeatable statistics that explain the perceived change. State the viewing scale. |
| Technical correctness | Reproducible tests for continuity, resolution, determinism, compatibility and performance. |
| Usability | People can compare and reset stocks, explain the reference and reproduce the same result without specialized setup. |

Close each experiment with the question, baseline revision and local changes, command, conditions, source quality, prediction, held-out result, uncertainty, regressions and decision. Adopt a change when it improves the intended evidence-backed metric beyond repeat variation while preserving relevant anchors and existing guarantees. Otherwise retain the baseline and name the missing discriminating measurement. Update the handoff with the next unresolved question and link to the results.

## Worked calculations and procedures

Use this appendix alongside the [current model equations](../../film-grain-generator/tools/SIMULATION_MODEL.md) and [baseline commands](#first-session). The aperture and chart examples follow the Rust code. The developer example uses study data. The other methods are proposed diagnostics with illustrative numbers. Keep those numbers out of stock definitions.

| Question | Procedure |
|---|---|
| Did changing texture disturb the published grain strength? | [Read back a calibrated patch](#read-back-a-calibrated-patch) |
| Why did a curve change the shadows so much? | [Isolate the slope multiplier](#isolate-the-slope-multiplier) |
| Would these films still look different at equal strength? | [Match two renders](#match-two-renders) and [measure spatial energy](#measure-spatial-energy) |
| Can we adjust texture or colour while retaining an anchor? | [Mix populations and channels](#mix-populations-and-channels) |
| Are the film differences larger than repeat variation? | [Rank stock pairs](#rank-stock-pairs) |
| Does another film or developer help predict a missing value? | [Reproduce a held-out prediction](#reproduce-a-held-out-prediction) |
| Is a change due to processing, scanning or the selected source? | [Diagnose a reference transition](#diagnose-a-reference-transition) |

### Read back a calibrated patch

**Why the patch matters.** A datasheet can specify granularity at net density 1.0. An ordinary middle grey in a finished photograph maps to a different density. A test at that grey could flag an error even when the specified calibration is correct.

1. Start with Tri-X 400, normal development, its manufacturer reference, default physical multipliers, no age or extra softness and Layered explicitly enabled. Confirm `rms_reference` chose the expected source. In this snapshot the target is 17 at net D = 1.0 through a 48 µm diameter aperture. For a gross reference use the stated density directly. For this net reference add the model base 0.03, giving D = 1.03.
2. Invert the model mapping with `t = ((D − 0.03) / 2.57)^1.45`. Use `t` for negatives and `1 − t` for slides. Here `t ≈ 0.254447`, so the neutral 16-bit input is `round(65535 × t) = 16675`. This is already the renderer's encoded positive tone. Applying another sRGB conversion moves the patch off target.
3. Follow `check_manufacturer_references` in [simulation.rs](../../film-grain-generator/src-tauri/src/simulation.rs) for the stock-specific native width. For other image shapes calculate `pitch_um = min(36000 / long_side_px, 24000 / short_side_px)` on the full render. Retain that pitch when inspecting a crop. At 6000 × 720 the pitch is 6 µm and the aperture radius is four pixels.
4. For each interior aperture centre, estimate the fraction of each pixel covered by the disc and normalize the weights to sum to one. The independent test uses 21 × 21 subpixel samples. Compute a weighted average of `Y16 − mid` using `Y16 = 0.2126 R16 + 0.7152 G16 + 0.0722 B16`. This reproduces the test's visual proxy in encoded values. Keep the original bit depth.
5. Convert the SD of those aperture averages back to granularity using `s = (1.45 / 2.57) × t^(0.45 / 1.45)` and `G = 1000 × SD / (65535 × s)`. Here `s ≈ 0.368948`. For G = 17 the predicted aperture SD is about 411 encoded 16-bit levels. This is a calculated expectation. The unfiltered per-pixel SD can be much larger.
6. The current manufacturer test checks `abs(G / target − 1) < 0.04` for its selected references. For 17 that means strictly between 16.32 and 17.68. This is a regression tolerance for that test. Developer fits have a separate test, and scan profiles and PGI require different comparisons. When measuring near clipping, record the headroom taper and reject an unstable slope inversion.

After a change to spatial structure, repeat at 10, 20, 48 and 100 µm where resolved. Compare `G(diameter) / G(48)` between versions. If 48 µm stays fixed while smaller apertures read higher, inspect the high-frequency spectrum. If all apertures move together, check gain and the active source first.

### Isolate the slope multiplier

Use `Chart::position`, `gamma_at` and `gamma_ratio_at` in [layers.rs](../../film-grain-generator/src-tauri/src/simulation/layers.rs). The derivative describes mean density response. Its use as a guide to noise amplitude is an assumption worth testing.

1. Evaluate the chart at `log10(max(linear(tone) / 0.18, 0.000001))` relative to the chart origin. At an interior knot use `(D[j+1] − D[j−1]) / 0.2` for the 0.1 log-exposure spacing. At the ends use one-sided differences over 0.1. Interpolate signed slopes between knots before taking the magnitude and flooring it at 0.05. This order matters near a change of sign.
2. Repeat at the actual anchor selected in `render_proof`. Reversal uses the positive slide tone. Separate PGI and density-anchored paths. Compute `q = clamp(slope / anchor_slope, 0.15, 1.5)` per channel. At the anchor every channel should return one.
3. For illustrative local and anchor slopes 0.30 and 0.60, `q = 0.5`. The direct reversal factor gives 50% of prior amplitude and 25% of prior variance. The blended factor `sqrt((1 + q²) / 2)` gives 79.06% of amplitude and 62.5% of variance. The blend averages two variance estimates, which explains why it retains more grain in the toe.
4. With a fixed seed, compare bypass, direct and blended variants at the same tones. Change only this multiplier. Hold population weights, the E100 sibling factor, calibration, optics and clipping treatment fixed. Record the ratio of output SDs and compare with the predicted factors. If they differ, check the active path, table quantization, channel mixing and clipping before interpreting the picture. Compare the effect of changing layer fill in a separate run.

### Match two renders

1. For each stock obtain a clean and grainy version with identical processing up to the grain operation. Use a test-only zero-residual branch if the controls cannot provide that pair. Subtract in the chosen analysis domain. For a display comparison use encoded RGB in `[0,1]`, then form `y = 0.2126 r + 0.7152 g + 0.0722 b` from the residual channels. For linear luminance, linearize both images before subtraction. Label the domain.
2. On the same unclipped neutral region calculate `μ = sum(y) / N` and `σ = sqrt(sum((y − μ)²) / N)`. Report μ separately to expose brightness shifts. Check that both SDs exceed the numerical or quantization floor. Keep physical pitch, view scale, seed and tone identical.
3. Set `target = min(σ_A, σ_B)` and `gain_i = target / σ_i`. If A reads 6 and B reads 4 in equivalent 8-bit units, A receives 2/3 and B receives 1. Apply that single gain to every channel and tone of each residual, then recombine with its own clean image. A separate gain per tone would erase the tonal differences being studied.
4. Recheck the achieved SD, channel ratios, clipping fraction and mean shift after quantization. Inspect the same pair at native scale and a common print size. Preserve the unmatched pair and reset factors on exit. When strengths agree but one film still appears coarser, continue with the spectrum below.

### Measure spatial energy

The following convention uses a full, two-sided 2D discrete Fourier transform with an unscaled forward transform. This makes every normalization factor explicit. Power is measured per unit of spatial frequency area.

1. Choose a uniform residual patch of W × H pixels. Set `p = pitch_um / 1000` in mm, `N = W × H`, `Δfx = 1 / (W p)` and `Δfy = 1 / (H p)`. At 6 µm pitch, Nyquist is 83.33 cycles/mm. For a 512 × 512 patch the spacing is about 0.3255 cycles/mm. A 12 µm comparison image limits both spectra to 41.67 cycles/mm.
2. Use a separable Hann window `w` to reduce leakage from patch edges. Subtract the weighted mean `μw = sum(w r) / sum(w)` and form `z = w × (r − μw)`. Record `U = sum(w²) / N`. For unwindowed synthetic checks use `w = 1`.
3. Compute `F = DFT2(z)` and `P = p² × abs(F)² / (N U)`. Check `sum(P) × Δfx × Δfy = sum(z²) / (N U)` before cropping frequencies. This identity is exact up to numerical error. The right side estimates the unwindowed variance for a stationary field. A one-sided implementation needs the appropriate conjugate-bin weights. Never double DC or self-conjugate bins.
4. Average power over repeats. At each signed frequency index, compute `f = sqrt(fx² + fy²)`. Sum `P × Δfx × Δfy` in common radial bands inside the shared Nyquist circle. This sum already accounts for the number of bins. Multiplying again by `2πf` would count the annulus twice. Keep directional slices to detect scanner blur or grid artefacts.
5. Divide the cumulative band energy by retained energy. The first crossings of 0.50 and 0.90 are `f50` and `f90`. Higher values indicate a shift toward finer texture at that pitch. Record the cutoff and discarded energy. For a diagnostic check, an unwindowed, bin-centred sinusoid of amplitude A away from DC and Nyquist should integrate to `A² / 2` and peak at its input frequency.

### Mix populations and channels

**Spatial calibration.** For independent, unit-variance fine, medium and coarse fields with desired power fractions 0.50, 0.30 and 0.20, use amplitude coefficients approximately 0.7071, 0.5477 and 0.4472. Squaring and summing returns one. Using the fractions directly as amplitudes would leave variance 0.38.

1. For each unit white-noise kernel `k_i` normalized to unit energy, let `a` be the normalized aperture mask. Its aperture SD gain is `g_i = sqrt(sum((a convolved with k_i)²))`. For independent fields and power fractions `w_i`, use `g = sqrt(sum(w_i g_i²))`. A scalar density target G then needs pre-aperture amplitude `(G / 1000) / g` in this linear model. Treat this as an independent check against existing compensation. Applying it again in the renderer would double-calibrate strength.
2. For correlated populations, measure the covariance matrix C after filtering and use `variance = bᵀ C b` for amplitude coefficients b. Recheck the final rendered patch after nonlinear shaping or resampling. Feedback from the output can catch a failed independence assumption.
3. To measure RGB coupling, stack centred RGB residuals as rows of X. Calculate `C = Xᵀ X / N` and `ρij = Cij / sqrt(Cii Cjj)` where both diagonal values are positive. In the simple fallback `R = 0.8 S + 0.6 R₀` and `G = 0.8 S + 0.6 G₀` with independent unit fields, each variance is one and covariance is 0.64. This is a useful equal-tone test case.
4. For independent scales with mixing matrices `A_i`, their covariance contributions add as `Σ A_i A_iᵀ` when all gains are already included. With visual weights v, predicted visual variance is `vᵀ C v`. Check positive semidefiniteness and each available marginal RMS. A single visual measurement leaves channel correlations underdetermined. For scale-specific coupling, repeat the measurement on identically band-filtered RGB residuals. Compare neutral and saturated patches separately.

### Rank stock pairs

This is one reproducible starting method for the [catalogue comparison](#catalogue-comparison). Test whether rankings survive reasonable changes of feature weights and seed selection before prioritizing a pair.

1. Compare the same stock class, tone, pitch and development. Use separate feature groups for amplitude, normalized spatial energy, channel relationships and higher moments. Average each feature over seeds while retaining the individual runs. Exclude undefined values. Keep a common feature set within each ranking and report missing coverage.
2. Across stocks, center each feature on its median. Divide by `1.4826 × median(abs(x − median(x)))` to limit the influence of outliers. Where this scale is zero or below repeat noise, flag the feature and examine it separately. Freeze these scales when comparing candidates to the baseline.
3. For each group take the mean squared difference of standardized feature values. Take the square root of the weighted mean of the group results. Equal group weights stop a long list of adjacent spectral bins from dominating. For the texture view remove amplitude and use normalized spectra and dimensionless moments. Keep cross-tone strength ratios as a separate comparison.
4. Repeat the calculation for the same stock across seeds. Compare the closest and most distant pairs with this within-stock variation. With only three seeds, report all paired results and treat close rankings as provisional. For a surprising pair add independent seeds, inspect linked crops and repeat at a second pitch. If the ranking disappears after a common aperture or scale is imposed, investigate acquisition and calibration before changing the emulsion model.
5. Save the two stock names, active sources, settings, raw feature differences, normalized distance, repeat range, suspected cause and a specific falsifying observation. For a complete catalogue there are `57 × 56 / 2 = 1596` distinct unordered pairs before class restrictions. Check symmetry and zero diagonal as basic implementation tests.

### Reproduce a held-out prediction

Use the [developer pilot](#developer-transfer-pilot) to check the calculation before experimenting with more predictors. Ratios let films with different baseline strengths contribute a relative effect. Taking the mean in log space treats doubling and halving symmetrically.

1. Withhold T-Max 400's five non-D-76 entries. Keep its D-76 value 12.9. For Rodinal, the other films' Rodinal/D-76 ratios, rounded for display, are 1.1139, 1.5769, 1.5747, 2.0202 and 1.2614. Use the unrounded inputs from the file.
2. Compute `ratio = exp(sum(log(ratio_j)) / 5) ≈ 1.477816`. Predict `12.9 × ratio ≈ 19.064`. Only now compare to 16.8. Absolute error falls from `abs(12.9 − 16.8) = 3.90` to about 2.264. The model still overshoots. Keep signed residuals too.
3. Repeat for all six held-out films and five target developers. Calculate `MAE = sum(abs(predicted − observed)) / 30`. Using full precision, `100 × (1 − 1.900126747 / 2.514666667) ≈ 24.44%`. Rounding the two MAEs first changes this percentage. Inspect failures by film, then omit one training film at a time to see how much the prediction depends on that sample.
4. For a different acquisition method, first establish whether its ratios persist across comparable conditions. A matched 1.2 ratio and an independent anchor of 10 suggest 12 under that assumption. If the relation reverses at another aperture, keep both observations tied to their apertures. A ratio calculated from the same source as the anchor cannot serve as independent validation.

### Diagnose a reference transition

1. Group `development_sweep` rows by stock, width, tone and seed. For positive SDs compute `Δ(s) = log(SD(s + 0.5) / SD(s))`. Convert to percent with `100 × (exp(Δ) − 1)`. Use unrounded output where possible. Track changes in the active reference, virtual 48 µm reading and x/y correlations in the same row.
2. Compare the suspect interval to its neighbours for each seed. A repeatable change in pixel SD with stable aperture readings suggests a change of spatial distribution or scanning. If both change, inspect gain, selected density basis and calibration. Compare native 16-bit and rounded 8-bit results before assigning a subtle change to the model.
3. For BwXX compare the negative-side fallback, normal single-pass profile, intermediate interpolation and +2 three-pass endpoint. For HP5 inspect the switch at +2. In a diagnostic variant hold one factor fixed at a time, beginning with gain, then kernel shape and sampling pitch. Keep EV fixed. Retain the measured endpoint unless independent evidence justifies replacing it.
4. When interpreting scanner statistics, the audit's scanner SD fraction `r = σscanner / σtotal` would correspond to a variance fraction `r²` under independent additive noise. For HP5 at D 2.55, `0.747² ≈ 0.558`. Use this as an uncertainty warning. Reusing a common component and subtracting scanner variance again would bias the result. Registration blur and correlated noise need separate treatment.

For each procedure, keep one clean control, one changed condition and the observed difference with units. Link the output in the [decision record](#decision-record) so the next person can reproduce the conclusion.
