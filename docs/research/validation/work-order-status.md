# Simulation validation work-order status

Snapshot 25 December 2026 (HEAD `ed6fd33` + uncommitted 2026-12-25 follow-up + this validation
pass). Source plan: [simulation-validation-plan.md](../simulation-validation-plan.md). **Read
[honest-assessment.md](honest-assessment.md) alongside this table** for what was actually implemented,
what is only a prototype and what remains weak.

Production changes were the sourced `fixed.json` contrast/clustering mirror sync, the normalized-kernel
shape prior for non-profile HP5/BwXX Layered fallback renders, VISION3 H-1 + CineStill 800T Cs41
sensitometric density indexing, local inverse slopes and bounded highlight residual for four stocks in
Layered RMS, a Classic provenance-label fix, read-only `Provenance.evidence` diagnostics, and the kept
UI control/comparison changes. No grain kernel, developer-transfer rule, colour-covariance model,
non-H1/Cs41 tone-map rule or halation kernel was adopted. The film-info
popover was restored to film-only content; no bottom evidence panel exists.

| # | Work-order step | Status this pass | Outputs | What remains / next |
|---:|---|---|---|---|
| 1 | Audit existing data | **Done (first pass)** — 4,042-row long-form audit across 57 stocks × conditions × properties; six detailed traces; active-reference summary; discrepancies resolved where sourced | `existing-data-audit.csv/.json/.md`, `provenance-report.tsv` | Independent edition/raster checks; extend audit if new sources arrive |
| 2 | Capture baseline | **Done** — profile audit, test run, diagnostic matrix (171 rows + 3 contact sheets), development sweep (648 rows), 114 Classic fingerprints | `baseline/` (logs + `analysis.md`), `first-session-baseline.md` | Re-run on another host/toolchain before comparing fingerprints; no Layered fingerprints yet |
| 3 | Verify 26 extra curves | **Partial** — static checks (labels, channels, descent, anchors), wedge obs/pred SD ratios, E100 5294 continuity | `extra-curves/extra-curves-verification.md`, `wedge-report.tsv` | Independent physical validation and matched visual crops (Velvia 50 vs Provia 100F, E100 5294); Neopan 1600 density indexing |
| 4 | Resolve evidence per property | **Partial** — read-only structured `Provenance.evidence` rows (`resolve_evidence`) for every render; Classic provenance claim fixed; runtime contrast/clustering mirror synchronized with sourced catalogue (`fixed.json` ↔ `grain_data.json`) and enforced by `validate_data.py` | `provenance-report.tsv`, `existing-data-audit.md` §discrepancies, Rust evidence tests | UI explanation intentionally not added (film-info popover stays film-only); no default beyond the sourced contrast sync |
| 5 | Analyze 36 developer fits | **Done, no transfer adopted** — pilot reproduced (MAE 2.5147 → 1.9001, −24.44%); leave-one-cell-out two-way model MAE 1.387 vs film-only 2.213; failure modes + leave-one-film-out influence | `developer-fits-cross-validation.md` | Keep measured cells as optional references + 3 D-76 defaults only; no general transfer rule |
| 6 | Analyze HP5 and BwXX | **Done** — normalized density trends, scanner share, pass uncertainty, shape-transfer holdout both directions + blur/wide sensitivities | `hp5-bwxx-spatial-transfer.md` | Follow-up spatial-shape experiment is now in Task 8; never extrapolate EI 1000 3-pass profile as development |
| 7 | Compare all 57 stocks | **Partial (first pass)** — 513 flat renders (3 tones × 3 seeds), 5 feature groups, 1,596-pair table, 57×57 matrices, repeat variation, flags | `catalogue/catalogue-comparison.md`, `comparison-metrics.csv`, `pair-distances.csv`, `matrix-*.csv` | Add 21-step wedge/ramp/colour/skin/sky/fine-detail targets, second pitch and a development-response view; 3 seeds is provisional |
| 8 | Improve spatial texture | **Improved — normalized-kernel shape prior adopted for fallback** — multi-aperture baseline all 57; clustering excess negative; anisotropic-Gaussian/single-scale priors falsified and old 3-population density-trend error found; normalized-kernel shape prior implemented for non-profile HP5/BwXX Layered fallback, matching measured directional lags/moments across tones, G20/G48 1.939→2.071 (HP5) vs target 2.103, 48 µm envelope preserved within ±0.9% | `multi-aperture.md` + `.csv`, `clustering-excess.md` + `.csv`, `spatial-prior-experiment.md`, `shape-prior-experiment.md` + `.log`/benchmark, updated `hp5-bwxx-spatial-transfer.md`, `SIMULATION_MODEL.md` | Prior uses two scanner-conditioned profiles from one scanner; needs normal-development HP5/BwXX scans to validate/retire; measured-profile/Classic/other-stock paths byte-identical in tests |
| 9 | Improve colour | **Partial; VISION3 H-1 + CineStill 800T Cs41 curves now used** — initial 800T dye/fill/gamma branches quantified; VISION3 H-1 channel/density-shape transfer holdout; dye/Status M perturbation + rendered RGB/luma/chroma check; **VISION3 50D/250D/500T H-1 curves and CineStill 800T's own Cs41 curve adopted for Layered RMS density indexing/local inverse slopes plus a bounded highlight residual** (H-1 readback error through tone 192 mean 14–19%→0.6–0.9%, max 37%→≤3.5%; 204 boundary-limited; unbounded blue clipping up to 30% reduced to 0% with ≤0.55 code seed-averaged residual mean) | `cinestill-800t-branch.md` (initial branch), `vision3-channel-transfer.md`, `color-dye-covariance.md`, `vision3-sensitometric.md` + logs, `vision3_response.json`, `unused-data-review.md` | CineStill 50D/400D proxies stay generic; CineStill 800T granularity/dye table stays the 500T proxy; independent C-41/Cs41 covariance/granularity missing; stronger visible grain merits native visual review (clipping fixed) |
| 10 | Improve development | **Partial, no default change** — BwXX/HP5 transition causes explained; generic push rule underpredicts Aerocolor measured RMS by 30–37% (measured series needed); PGI larger-print columns behave as one score + common offsets; Portra 800 push curves checked, no defect; T-Max 100 6/10 min curves tested and rejected for lack of time→stops mapping | `first-session-baseline.md` §3, `development-holdout-and-pgi.md`, `portra800-push-curves.md`, `unused-data-review.md`, `baseline/sweep_transition_summary.csv` | Matched push/pull granularity series missing; T-Max 100 curves are visual reads without EI/time mapping; Portra push curves are mean-density evidence only |
| 11 | Simplify controls | **Implemented per plan rules, native UI unverified** — automatic strength selection reproduced for 57 stocks × conditions; single **Strength** slider in Film Simulation reproduces every legacy `contrast × sqrt(grain_density/1000)` gain exactly (`strengthParamsFromGain`, JS tests cover legacy grid); Grain Overlay keeps distinct particle density/opacity; reference/colour/scanner/developer/aging controls inside collapsed diagnostic/research/creative disclosures; film-info popover unchanged (film-only) | `control-review.md`, `tests/utils.test.js` | Native Windows Tauri walkthrough; no saved settings exist; no selector retired outright |
| 12 | Improve exploration | **Prototype only** — Compare development (left normal 0 stops vs current push) and optional Match strength (18% gray sRGB 118, luminance/chroma SD, target = weaker side, one factor per side, disabled above 0.1% clipping or σ<0.02); backend tests; mocked Chrome DOM check only | `index.html`, `main.js`, `studio.rs` `StrengthMatch`, `simulation.rs` `measure_neutral_strength`, `control-review.md` | Real-photo usefulness, reset/export behaviour, native UI, clipping edge cases; no evidence/dataset panels added |
| 13 | Research remaining gaps | **Partial, targeted update only** — checked grainifier/Zenodo, newer Kodak/Ilford/Fuji sheets and CineStill halation leads; no newer usable measurements imported | `research-update-2026-12-25.md`; research asks below | Specific missing measurements remain; do not repeat broad searches without a new lead |
| 14 | Explore advanced models | **Diagnostics + H-1/Cs41 latent-exposure indexing and highlight bound adopted; other models deferred** — dense neutral-ramp clipping/mean-shift across 6 stocks plus all-channel/3-seed VISION3/Cs41 check; VISION3 H-1/CineStill Cs41 density indexing/local inverse slopes and bounded residual (see Task 9); exact nonlinear generic-map check; halation radial metrics; 5294 transfer and larger-kernel evaluations | `tone-clipping-and-halation.md`, `dense-ramp.csv`, `vision3-sensitometric.md` + logs, `unused-data-review.md` | 5294 only E100; 9×9/11×11 kernels deferred (architecture/raw taps); no chart-indexed general rewrite for other C-41/reversal stocks, no scanner/paper shoulder model or particle model; VISION3/Cs41 stronger grain merits visual review (clipping fixed) |

## Decisions made

1. **Renderer-default changes this pass:** (a) normalized measured-kernel shape prior for non-profile
   HP5/BwXX Layered fallback, preserving the 48 µm amplitude envelope within ±0.9%; (b) VISION3 H-1
   curves and CineStill 800T's own Cs41 curve for density indexing, per-channel local inverse slopes
   and a bounded highlight residual in four-stock Layered RMS (H-1 readback error through tone 192
   mean 14–19%→0.6–0.9%, max 37%→≤3.5%; unbounded blue clipping 16–30% at tone 254 → 0%; CineStill
   50D/400D proxies unchanged). Provenance wording was corrected (Classic must not claim the Layered-only
   measured spatial-width prior), 800T Cs41 use extended/documented, and the runtime contrast/clustering
   mirror synchronized with the sourced catalogue (`fixed.json` equals `grain_data.json` for contrast
   and clustering on all 57 stocks; `validate_data.py` enforces it). Visible fallback amplitude
   changes: CineStill BwXX non-profile 1.06→1.00; Fuji Pro 800Z 0.97→1.00 (+3.1%). No calibrated RMS
   target, grain kernel or measured profile changed.
2. **BwXX interpolation and developer study defaults kept.** BwXX 0–+2 joins are smooth within ±3.5%;
   the 6×6 developer grid stays optional references only plus the 3 D-76 defaults.
3. **CineStill 800T Cs41 use extended in RMS.** The initial branch diagnostic kept Cs41 to layer
   fill only and bypassed the relative gamma-ratio multiplier; the follow-up reuses the stock's Cs41
   curve for absolute density indexing/local inverse slopes in RMS (with the VISION3 500T H-1
   granularity/dye table proxy and bounded highlight residual), replacing generic indexing. The
   separate relative slope multiplier still applies only where the dye table is bypassed; layer fill
   and Relative mode are unchanged.
4. **Simple anisotropic/single-scale spatial priors rejected; normalized-kernel shape prior adopted.**
   Gaussian variants either leave 20 µm readback unchanged or match pixel lags at the cost of the
   20 µm/48 µm ratio, and they do not fix the 3-population density trend. The measured 7×7 normalized
   kernel shape prior then passed the acceptance checks (directional lags, density trend, moments,
   anchor within ±0.9%) and is now the fallback default; limits are two scanner-conditioned profiles
   and no normal-development scan.
5. **No colour-covariance or development-transfer change.** Perturbation tests confirm predicted
   colour correlations are sensitive to spectral shape/Status M registration but cannot settle
   intrinsic covariance; Portra 800 push curves are coherent but not a granularity measurement.
   T-Max 100 development curves (no time→stops map), 5294 transfer to E100VS/E200 (different
   emulsions, no target) and larger kernels (architecture/raw taps) were rejected/deferred; legacy
   `imagecolors.json`/`app_baseline` heuristics stay unused.
6. **UI kept conservative.** The single Strength control + collapsed disclosures + Compare
   development + Match strength prototype remain, but the earlier evidence panel and film-info
   evidence sections were removed. Film info stays film info only.

## Proposed controlled experiments (with falsification)

1. **Validate/retire HP5/BwXX normalized-kernel shape prior with normal-development scans (Task 8 next).**
   The normalized-kernel prior is now active for non-profile Layered HP5/BwXX fallback (details:
   `shape-prior-experiment.md`). Next control: add normal-development single-pass scans of HP5 Plus and
   Double-X/BwXX from the same raw-DNG pipeline. Success: measured normal-development kernels agree
   with the prior shape or, if they differ, replacing the prior improves directional lag/spectral
   features and aperture readbacks while preserving the 48 µm anchor and keeping measured-profile/
   Classic/other-stock paths unchanged. Falsify the prior if normal-development profiles show a
   materially different anisotropy/density trend (e.g. scanner-only anisotropy) or if it does not
   improve over direct measured kernels. Continue to evaluate scanner blur/pass confounds and blurred
   sensitivity before claiming emulsion-level anisotropy.
2. **VISION3/CineStill 800T sensitivity/visual review (Task 9 follow-up).** Native visual review of
   VISION3 50D/250D/500T and CineStill 800T after H-1/Cs41 indexing: inspect the stronger midtone and
   highlight grain, channel ratios through tone, and the residual ~0.5-code tail-compression mean
   shift. Hard clipping is already eliminated by the bounded residual (0% at tone 254). Judge whether
   the stronger look itself reads as intended or needs a further display-shoulder treatment; do not
   revert to generic density indexing without new evidence. CineStill 50D/400D remain on
   generic/proxy indexing until their own C-41 curves or other evidence exist.
3. **Extend catalogue comparison (Task 7 follow-up).** Add 21-step neutral wedge, continuous ramp,
   primary/secondary colours, skin/sky patches, isolated lights/edges and a second pitch, plus a
   57-stock development-response view. Falsify pairs whose ranking flips under seed/pitch/feature
   weighting.
4. **E100 5294 midtone visual review.** Paired crops E100 vs E100 without proxy / 500T at tones
   31/115/204 and a real photograph: judge whether blue/green ratio ~1.8–1.9 at midtones reads as
   intended high-density granularity or unphysical shift. Falsify if unphysical relative to the
   sibling curve's own density range.
5. **Native UI + matched-strength validation.** Walk through native Windows Tauri; verify reset,
   seed links, comparison modes, clipping edge cases and export against the same scale; evaluate
   real photographs. Prototype is not finished product behaviour until then.

## Research asks (Task 13) — specific missing measurements

- **Normal-development single-pass scans of HP5 Plus (box speed) and Double-X/BwXX**, same scanner
  and raw-DNG pipeline as grainifier, to test/retire the adopted normalized-kernel shape prior and
  separate scanner anisotropy/context from emulsion shape.
- Matched push/pull granularity series for HP5 Plus, BwXX, Portra 800 (and one conventional B&W) at a
  declared developer/process, to replace source switches and generic push multipliers.
- Independent colour-negative noise covariance / scanned NPS (C-41 and ideally Cs41 800T) at declared
  density, aperture and channel weighting; Cs41 noise data.
- CineStill halation PSF from isolated highlights: near/far energy, colour decay, radius in µm.
- Per-stock spatial spectra / autocorrelation with reported aperture, pitch and process for Tri-X
  400, T-Max 400, Portra 400, Ektar 100 and one Fuji stock (now beyond just HP5/BwXX).
- Fomapan aperture/gross-vs-net basis confirmation; Scala 200x reversal strength.
- A second process-matched developer-grid study or independent repeats (Delta 400 Rodinal remains the
  biggest transfer miss at −33%).
