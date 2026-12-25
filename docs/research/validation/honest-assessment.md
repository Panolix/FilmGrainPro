# Honest assessment of the validation pass

Snapshot: 25 December 2026, working tree at `2a22c77` plus the uncommitted 2026-12-25 pass and the
follow-up validation pass. This note exists because the first report glossed over gaps and described
some prototypes as if they answered more of the plan than they do. Read this before relying on
`README.md` or the optimistic status table.

## The short version

- **Good:** The available data were traced, a reproducible baseline and most of the plan's analyses
  exist, two real data/provenance mistakes were fixed, and several experiments produced useful
  positive or negative evidence. No speculative kernel, density prior or colour model was adopted.
- **Not done / still limited:** No normal-development scans for HP5/BwXX validate the shape prior,
  and no independent measurements exist for colour covariance, pushed pictorial stocks or halation
  PSF. The VISION3 H-1 curves and CineStill 800T's own Cs41 curve were adopted for density
  indexing/local slopes plus a bounded highlight residual; per-channel blue clipping found on review
  is now eliminated, but the stronger interior/highlight grain still merits native visual review.
  T-Max 100 development curves lack a time→stops mapping, 5294 transfer to other Ektachromes is
  unsupported, and larger kernels are deferred. Catalogue/UI validation gaps below remain.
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
| Task 9: improve colour | **Partial / VISION3 H-1 + CineStill 800T Cs41 curves now used** | 800T Cs41 branch quantified; VISION3 H-1 channel/density-shape transfer holdout; dye/Status M perturbation + rendered RGB/luma/chroma check; **VISION3 50D/250D/500T H-1 curves and CineStill 800T's own Cs41 curve adopted for Layered RMS density indexing/local inverse slopes plus a bounded highlight residual** (`vision3-sensitometric.md`) | Channel-ratio transfer is a consistency check, not independent validation; CineStill 50D/400D proxies stay generic; CineStill 800T's granularity/dye table stays the 500T proxy; no independent C-41/Cs41 noise covariance. VISION3/800T grain is visibly larger at midtones/highlights, but the per-channel clipping defect (blue up to 30%) is fixed; visual review of the stronger look remains |
| Task 10: improve development | **Partial / no default change** | BwXX and HP5 transitions explained; Aerocolor IV generic-push vs measured-series check (generic underpredicts by 30–37%); PGI larger-print independence check; Portra 800 push-curve alignment/interpolation/normalization check; T-Max 100 6/10 min curves tested (`unused-data-review.md`) | T-Max 100 curves lack a time→push-stop/EI mapping and are visual reads; no independent contrast-index model for Aerocolor (no curves); no measured pushed RMS for Portra 800/HP5/BwXX; Portra push validation is geometric/consistency only |
| Task 11: simplify controls | **Implemented, native UI unverified** | Film Simulation now has one Strength control that reproduces legacy gain exactly; Overlay keeps distinct controls; diagnostic/research/creative groups collapsed; defaults unchanged | Native UI walkthrough not run; no saved settings exist (so migration was not tested); some controls remain visible under disclosures rather than being fully internal |
| Task 12: improve exploration | **Prototype only, weakly validated** | Compare development mode and optional Match strength (18% grey, luma/chroma SD, one factor per side, clipping/low-variance disable); backend tests; mocked UI check | No real-photo validation, no native Tauri check, no reset/export walkthrough, no perceptual study. The UI explicitly does not show evidence panels or evidence in the film-info popover |
| Task 13: research remaining gaps | **Partial, targeted only** | Targeted check for newer grainifier/Kodak/Ilford/Fuji/CineStill data; specific asks updated in `work-order-status.md` | Not an exhaustive literature/patent/journal search; no new measurements acquired; most gaps remain open |
| Task 14: explore advanced models | **Diagnostics + H-1/Cs41 indexing adopted; no other new model** | Dense neutral-ramp clipping/mean-shift (all channels, 3 seeds); generic exact-vs-linear mapping; halation radial metrics; VISION3 H-1/CineStill Cs41 latent-exposure density indexing, local slopes and bounded highlight residual; T-Max 100, 5294 transfer and larger-kernel evaluations (`vision3-sensitometric.md`, `unused-data-review.md`) | H-1/Cs41 curves are raster reads and need native visual review of the stronger grain (clipping fixed); no chart-indexed rewrite for the other C-41/reversal stocks, no scanner/paper shoulder model, no particle/point-process model; larger 9×9/11×11 kernels deferred |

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
4. **VISION3 H-1 + CineStill 800T Cs41 sensitometric indexing and highlight bound adopted (Task 9/14 follow-up):** the three raster-traced
   RGB mean-density curves in `manual_curves.json` are converted to `vision3_response.json`, and
   CineStill 800T's digitized Cs41 curve is reused from `c41_response.json`; they now
   index H-1 granularity/dye density and per-channel local inverse slopes for VISION3
   50D/250D/500T and CineStill 800T Layered RMS (800T's granularity/dye table remains the 500T proxy).
   H-1 readback error through tone 192 falls from 14–19% mean (max 37%) to 0.6–0.9% mean
   (max ≤3.5%); tone 204 is boundary-limited (up to −9.7% blue for 500T). Midtone grain rises
   (500T green SD at tone 128 ~3.5→7.1 code) because the old generic mapping over-damped it.
   Review found the original unbounded chart path clipped blue highlights by 16–30% at tone 254 with
   −1.3 to −5 code mean bias; the odd bounded residual now gives 0% clipping, exact 0/255 unchanged,
   and ≤0.55 code seed-averaged residual mean. CineStill 50D/400D and all other stocks keep generic
   indexing. See `vision3-sensitometric.md` and `unused-data-review.md`.
5. **UI recommendations kept (after reverting the overreach):** single Strength slider in Film
   Simulation with exact legacy-gain mapping; collapsed Advanced disclosures; Compare development;
   Match strength prototype; Exposure+Halation moved up. Film info popover is unchanged film-only
   content; no bottom evidence panel.
6. **Test-only diagnostic hooks:** `render_proof_with_spatial_axes` / `ModelOptions.spatial_axes` and
   `single_scale` exist only for the Task 8 Gaussian-prior experiments; production callers pass
   `None/false`, so they do not affect normal renders. `RenderOverride::shape_prior`, `vision3_chart`
   and `vision3_bound` default to true and test helpers can disable them for A/B comparisons
   (`render_proof_without_vision3_chart`, `render_proof_with_vision3_chart_unbounded`, etc.). Manual
   ignored diagnostics include `dense_ramp_report`,
   `spatial_prior_experiment_report`, `shape_prior_experiment_report`, `shape_prior_benchmark`,
   `shape_prior_edge_report`, `vision3_tone_indexing_report`, `vision3_dense_ramp_report`,
   `clustering_excess_report`.

Everything else in the validation pass is analysis, reports, scripts or tests. No new
developer-transfer rule, colour covariance, non-H1/Cs41 tone map, halation kernel, calibration or
stock parameter was adopted; the renderer-default changes are the normalized-kernel shape prior for
non-profile HP5/BwXX Layered fallback and the VISION3 H-1 + CineStill 800T Cs41 sensitometric
density indexing/local slopes with bounded highlight residual.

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
- **Unused-data follow-ups:** VISION3 H-1 sensitometric curves were adopted (above) and fix a real
  14–19% mean / up-to-37% H-1 granularity tone-response error; CineStill 800T's underused own Cs41
  curve was extended from layer fill to density indexing/local slopes with the same bounded
  highlight treatment (no newly found unused dataset besides H-1 was adoptable). T-Max 100 6/10 min
  curves, 5294 transfer to E100VS/E200 and larger kernels were evaluated and rejected/deferred for
  missing process/emulsion bridges or architecture cost (`unused-data-review.md`); legacy
  `imagecolors.json` and `app_baseline`/`clustering_data` remain excluded as unverified.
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
- **Dense ramp:** exact black/white stay clean; non-VISION3 near endpoints clip ~5% of pixels with
  small mean shifts (≤0.28 code). The VISION3/CineStill 800T path originally clipped up to 30% of
  blue pixels at tone 254 with −1.3 to −5 code mean bias; its bounded residual now clips 0% and
  keeps exact endpoints. Exact nonlinear generic mapping changes SD <0.4% and mean bias ≤0.4 code, so
  it does not demonstrate a reason to rewrite generic tone handling.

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
- The VISION3 H-1 and CineStill Cs41 curves are raster readings (±0.02–0.03 D; 50D red dotted), drive
  a first-order display mapping, and raise visible midtone/highlight grain (500T green SD at tone
  128 ~3.5→7.1 code). The adopted odd bound removes all hard clipping and exact endpoints stay
  clean, leaving a small residual non-clipping mean shift (≤0.55 code seed-averaged) from truncating
  the dense-development negative-skew tail. CineStill 800T's granularity table is still a VISION3
  500T proxy. This is a judged prediction from datasheet curves, not a real-scan perceptual
  validation; native visual review of the stronger look remains.
- The film-info popover does not explain resolved evidence; the backend has evidence rows, but the
  app's film info is still the original film-only content per user direction.
- UI comparisons were checked with mocked IPC only; rendering preview paths were not exercised in
  the native app during this pass.

## Most useful next work

1. Native visual review of VISION3 50D/250D/500T and CineStill 800T after H-1/Cs41 indexing — check
   the stronger midtone/highlight grain and period/tone transitions on chart, gray, wedge and photo.
   Clipping is already fixed numerically (0%); judge whether the stronger look itself is desirable
   and whether the residual ~0.5-code tail-compression mean shift is visible.
2. Obtain normal-development single-pass scans of HP5 Plus and Double-X/BwXX to validate or retire
   the shape prior against direct measurements.
3. Run a native Windows Tauri walkthrough of the kept UI controls and comparison modes.
4. Extend the catalogue comparison to the plan's wedge/ramp/colour/skin/detail targets and a
   development-response view before drawing broad perceptual conclusions.
5. Seek the specific missing measurements listed in `work-order-status.md`; do not add more
   open-ended stock UI or speculative model parameters without them.

