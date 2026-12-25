# Honest assessment of the validation pass

Snapshot: 25 December 2026, working tree at `2a22c77` plus the uncommitted 2026-12-25 pass and the
follow-up validation pass. This note exists because the first report glossed over gaps and described
some prototypes as if they answered more of the plan than they do. Read this before relying on
`README.md` or the optimistic status table.

## The short version

- **Good:** The available data were traced, a reproducible baseline and most of the plan's analyses
  exist, two real data/provenance mistakes were fixed, and several experiments produced useful
  positive or negative evidence. No speculative kernel, density prior or colour model was adopted.
- **Not done:** Most "improve" steps still did not yield validated default changes. **Exception:**
  the follow-up normalized-kernel shape prior for non-profile HP5/BwXX Layered fallback was validated
  and adopted (see below). Task 9/10/14 still lack independent measurements (normal-development scans,
  colour noise covariance, pushed granularity, halation PSF), and several analyses remain first-pass.
- **Overbuilt then reverted:** Earlier in this pass I added an "Active evidence" bottom panel and
  evidence/dataset sections to the film-info popover. That was not what the user asked for and went
  beyond the plan's film-info explanation. I removed the bottom panel and restored the film-info
  popover to film-only information. The backend `Provenance.evidence` rows remain read-only
  diagnostics, not UI.
- **UI testing is thin:** The updated controls and comparison modes were checked only in a mocked
  Chrome page with canned Tauri IPC responses. The native Windows Tauri app was not walked through.
  The black screenshots from that mock were caused by the mock returning zero-filled preview tiles,
  not by an app rendering bug. That was explained, but it is not the same as a real native test.
- **No commit or push happened.**

## Recommendation-by-recommendation status

Legend: **Done** = evidence/output exists and is reproducible; **Partial** = useful work but not the
full recommendation; **Tested, rejected/negative** = experiment ran and did not justify a change;
**Not done** = not attempted or blocked.

| Plan item | State | What was actually done | What is missing or inflated |
|---|---|---|---|
| Task 1: audit existing data | **Done (first pass)** | 4,042-row stock × condition × property × source audit; six detailed traces; provenance/coverage report | Inventory/lineage is automated from the bundled data, not an independent edition/library check; some "unused" sources remain deliberately unused |
| Task 2: capture baseline | **Done** | Profile audit, Rust test run, 171-row diagnostic matrix + 3 contact sheets, 648-row development sweep, 114 Classic fingerprints, baseline analysis | Single host/toolchain only; Classic fingerprints are not Layered fingerprints; no prior snapshot existed to compare against |
| Task 3: verify 26 extra curves | **Partial** | Static checks, neutral-wedge active-vs-bypass ratios, E100 5294 continuity; all passed/explained | Independent physical validation and real-scan visual review were not done; curves are checked against their own extracted numbers, not against independent measurements |
| Task 4: resolve evidence per property | **Partial** | Read-only `Provenance.evidence` rows for every render; Classic provenance false claim fixed; `fixed.json` contrast/clustering synced to the sourced catalogue; `validate_data.py` enforces it | Evidence explanation is not in the UI (by user request). The plan's "use the same resolved properties for rendering and labels" is only partly realised; many properties are still estimated/modelled labels |
| Task 5: analyze 36 developer fits | **Done, no transfer adopted** | Pilot reproduced exactly (MAE 2.5147→1.9001, −24.44%); leave-one-cell-out two-way model MAE 1.387 vs film-only 2.213; failure modes and leave-one-film-out sensitivity documented | No general developer-transfer rule adopted because individual cells fail badly (Delta 400 Rodinal ≈ −33%). Only measured entries and 3 existing D-76 defaults remain |
| Task 6: analyze HP5 and BwXX | **Done** | Normalized density trends, scanner share, pass uncertainty, shape transfer both directions, blur/wide-range sensitivity | Transfer is between two scanner-conditioned single-pass profiles, not independent emulsions; HP5 normal has no absolute 48 µm target because the datasheet value lacks aperture/density basis |
| Task 7: compare all 57 stocks | **Partial (first pass)** | 513 flat renders (57 × 3 tones × 3 seeds), five feature groups, 1,596-pair table, 57×57 matrices, repeat-noise flags | Only flat neutral fields at 3 tones/3 seeds. The plan's 21-step wedge, continuous ramp, colours/skin/sky, fine detail, second pitch and development-response matrix were not added. Spectral features are noisy at 3 seeds |
| Task 8: improve spatial texture | **Simple priors rejected; normalized-kernel shape prior adopted** | Multi-aperture baseline all 57 stocks; clustering-excess diagnostic (near-zero excess, Gaussian-like); anisotropic-Gaussian and single-scale priors falsified; exposed the old 3-population density-trend error; normalized-kernel shape prior implemented for non-profile HP5/BwXX Layered fallback, matching measured directional lags and moments across tones while preserving the 48 µm envelope within ±0.9% | The prior uses two scanner-conditioned single-pass profiles from one scanner model; HP5 box speed still lacks its own normal-development scan; GPU field path is not used for this fallback (CPU performance at parity); it cannot separate scanner vs emulsion anisotropy |
| Task 9: improve colour | **Partial / tested, no change** | 800T Cs41 branch quantified; VISION3 50D/250D/500T H-1 channel-ratio transfer holdout; dye/Status M perturbation + rendered RGB/luma/chroma check | VISION3 transfer is a consistency check among same-method Kodak charts, not independent validation. No independent C-41/Cs41 noise covariance or cross-channel spectra exist. Uniform dye/base scaling is an invariance; spectral-shape/Status M perturbations move predicted correlations by up to ≈0.11 |
| Task 10: improve development | **Partial / no default change** | BwXX and HP5 transitions explained; Aerocolor IV generic-push vs measured-series check (generic underpredicts by 30–37%); PGI larger-print independence check; Portra 800 push-curve alignment/interpolation/normalization check | No independent contrast-index model for Aerocolor (no curves); no measured pushed RMS for Portra 800/HP5/BwXX at matched processes; Portra push validation is geometric/consistency only |
| Task 11: simplify controls | **Implemented, native UI unverified** | Film Simulation now has one Strength control that reproduces legacy gain exactly; Overlay keeps distinct controls; diagnostic/research/creative groups collapsed; defaults unchanged | Native UI walkthrough not run; no saved settings exist (so migration was not tested); some controls remain visible under disclosures rather than being fully internal |
| Task 12: improve exploration | **Prototype only, weakly validated** | Compare development mode and optional Match strength (18% grey, luma/chroma SD, one factor per side, clipping/low-variance disable); backend tests; mocked UI check | No real-photo validation, no native Tauri check, no reset/export walkthrough, no perceptual study. The UI explicitly does not show evidence panels or evidence in the film-info popover |
| Task 13: research remaining gaps | **Partial, targeted only** | Targeted check for newer grainifier/Kodak/Ilford/Fuji/CineStill data; specific asks updated in `work-order-status.md` | Not an exhaustive literature/patent/journal search; no new measurements acquired; most gaps remain open |
| Task 14: explore advanced models | **Only diagnostics, no candidate adopted** | Dense neutral-ramp clipping/mean-shift report; generic exact-vs-linear mapping check; halation radial kernel properties | No chart-indexed latent-exposure rewrite, no bounded asymmetric tails, no particle/point-process model; gain not established |

## What changed in production code or data

Only these should be described as actual behaviour changes from this validation work:

1. **Bundled data mirror sync** (`tools/build_grain_data.py` + regenerated files): `fixed.json` now
   matches sourced `grain_data.json` contrast/clustering for all 57 stocks. Visible fallback effects:
   CineStill BwXX non-profile relative amplitude ×1.06→×1.00; Fuji Pro 800Z ×0.97→×1.00 (+3.1%).
   BwXX clustering stays `moderate` (now explicitly recorded in `grain_data.json`). Calibrated RMS
   targets, measured profiles, curves and kernels are unchanged. `validate_data.py` enforces it.
2. **Provenance fixes:** Classic no longer claims the Layered-only measured spatial-width prior;
   read-only `Provenance.evidence` rows added for diagnostics; documentation clarified for 800T Cs41.
   Shape-prior provenance now says "Normalized shape prior from measured 7×7 scan kernels" at fallback
   settings.
3. **Normalized-kernel shape prior adopted (Task 8 follow-up):** non-profile Layered HP5 Plus and BwXX
   fallback renders now use normalized measured 7×7 kernels + skew/kurtosis by density instead of the
   synthetic three-population shape. The old synthetic amplitude envelope is kept, so 48 µm RMS vs
   tone changes ≤0.9% in diagnostics (≤0.9% across the softness/DPI/size stress grid). Measured-profile settings (HP5 +2; BwXX 0/+2/blend), Classic,
   Overlay and all other stocks are byte-identical in tests. See `shape-prior-experiment.md` for
   metrics, performance and limits (two scanner-conditioned profiles; no normal-development scan;
   HP5 relative scale preserved, not newly anchored to an absolute value).
4. **UI recommendations kept (after reverting the overreach):** single Strength slider in Film
   Simulation with exact legacy-gain mapping; collapsed Advanced disclosures; Compare development;
   Match strength prototype; Exposure+Halation moved up. Film info popover is unchanged film-only
   content; no bottom evidence panel.
5. **Test-only diagnostic hooks:** `render_proof_with_spatial_axes` / `ModelOptions.spatial_axes` and
   `single_scale` exist only for the Task 8 Gaussian-prior experiments; production callers pass
   `None/false`, so they do not affect normal renders. The production switch `RenderOverride::shape_prior`
   defaults to true and the test helper can disable it for A/B comparisons. `dense_ramp_report`,
   `spatial_prior_experiment_report`, `shape_prior_experiment_report`, `shape_prior_benchmark`,
   `clustering_excess_report` and other ignored diagnostics are manual tools.

Everything else in the validation pass is analysis, reports, scripts or tests. No new
developer-transfer rule, colour covariance, tone map, halation kernel, calibration or stock
parameter was adopted; the only renderer default changed is the normalized-kernel shape prior for
non-profile HP5/BwXX Layered fallback.

## Experiments that produced useful negative or limiting evidence

- **Clustering:** squared-sample correlation is within ±0.0018 of ρ² at lags 1–2 for eight tested
  stocks. The rendered Layered output is effectively Gaussian at this detector; adding local
  amplitude-modulation clustering is not justified by current output. This also means the current
  model does not reproduce any real non-Gaussian clustering that isn't already in the scan profile.
- **Anisotropic prior → normalized-kernel shape prior:** 20 µm circular-aperture readback is nearly
  blind to anisotropy (HP5 1.939→1.930, target 2.103). Simple Gaussian anisotropy cannot simultaneously
  match directional lag correlations and the measured 20 µm aperture ratio; single-scale variants
  shift unanchored HP5 relative amplitude by ~10%. The 3-population fallback's density trend was far
  too steep (HP5 1-px lag fell to 0.173 at tone 204 vs measured ≈0.567/0.276). The follow-up
  **normalized-kernel shape prior** fixed that error: HP5 box-speed lags at tones 31/115/204 became
  0.524/0.296, 0.558/0.296, 0.555/0.268 (targets 0.535/0.304, 0.568/0.304, 0.567/0.276), midtone G20/G48
  moved 1.939→2.071 vs target 2.103, shape skew/kurt matched measured moments, and the 48 µm RMS
  envelope stayed within ±0.9%. It is now the default for those fallback settings, with the limits
  below.
- **VISION3 colour transfer:** channel ratios/density shapes transfer only partially; R/G is the
  weakest. Same-manufacturer/same-method charts are not independent validation.
- **Dye perturbations:** uniform dye/base changes are exact invariances of the solving model;
  spectral tilt/shift and ±10 nm Status M registration change predicted RGB correlations by up to
  ≈0.11. No independent colour covariance exists, so defaults stay unchanged.
- **Aerocolor development:** generic push rule underpredicts measured RMS by 30–37%; the measured
  series is necessary, but no contrast-index model can be tested without curves.
- **PGI:** 4×6, 8×10 and 16×20 columns behave like one score plus common print-size offsets; PGI
  remains a relative ordering only, never ranked numerically against RMS.
- **Portra 800 push:** E-4040 curves align and interpolate robustly; anchor-normalized slopes are
  coherent, and the grey-anchor fill rises with push. No pushed RMS measurement exists, and generic
  push amplitude/size gains are still applied alongside the push curves, so their combination is
  unvalidated.
- **Dense ramp:** exact black/white stay clean; near endpoints clipping reaches ~5% of pixels with
  small mean shifts (≤0.28 code). Exact nonlinear generic mapping changes SD <0.4% and mean bias
  ≤0.4 code, so it does not demonstrate a reason to rewrite tone handling.

## Things that are weaker than they might look

- The "57-stock comparison" is 3 flat neutral tones × 3 seeds, not a rich photographic catalogue.
- A low error to a digitized curve checks implementation of that curve, not that the curve is
  physically right for grain covariance.
- `dye_response.json` is calculated from approximate plot readings and assumes independent dye
  fluctuations; its matrix is not measured colour covariance.
- The measured profile kernels are 7×7 approximations of 32×32 spectra (≈99.6% kernel variance) and
  carry scanner blur/anisotropy and pass-count confounds.
- The adopted shape prior applies HP5's EI 1600 single-pass shape (and Double-X EI 250 for BwXX
  negative pulls) at other development settings on the same scanner family. It is a measured-shape
  prior under inferred transfer, not an independent normal-development measurement; it uses the CPU
  per-tone kernel path instead of GPU fields; HP5's relative level is preserved, not newly anchored.
- The film-info popover does not explain resolved evidence; the backend has evidence rows, but the
  app's film info is still the original film-only content per user direction.
- UI comparisons were checked with mocked IPC only; rendering preview paths were not exercised in
  the native app during this pass.

## Most useful next work

1. Obtain normal-development single-pass scans of HP5 Plus and Double-X/BwXX to validate or retire
   the shape prior against direct measurements.
2. Run a native Windows Tauri walkthrough of the kept UI controls and comparison modes.
3. Extend the catalogue comparison to the plan's wedge/ramp/colour/skin/detail targets and a
   development-response view before drawing broad perceptual conclusions.
4. Seek the specific missing measurements listed in `work-order-status.md`; do not add more
   open-ended stock UI or speculative model parameters without them.

