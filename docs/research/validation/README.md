# Simulation validation archive — 25 December 2026

Outputs of working through [the product-vision and validation plan](../simulation-validation-plan.md)
on the working tree at `2a22c77` + uncommitted 2026-12-25 pass + this validation follow-up.

**Start with [honest-assessment.md](honest-assessment.md)** for the blunt account of what was actually
implemented, what is only analysed/prototyped and what remains unvalidated. Then read
[work-order-status.md](work-order-status.md) for statuses, decisions, proposed experiments and research
asks, [existing-data-audit.md](existing-data-audit.md) for Task 1 traces, and
[first-session-baseline.md](first-session-baseline.md) for Task 2.

## Artifacts

| Artifact | What it is |
|---|---|
| [honest-assessment.md](honest-assessment.md) | What was actually done, what was overbuilt/reverted, weak spots, and honest per-recommendation status |
| [work-order-status.md](work-order-status.md) | Status per work-order step (1–14), decisions, falsifiable experiments, research asks |
| [existing-data-audit.md](existing-data-audit.md) · [existing-data-audit.csv](existing-data-audit.csv) | Task 1: six detailed stock traces, active-reference summary, discrepancies; 4,042-row long-form audit (57 stocks × conditions × properties × candidate sources) |
| [provenance-report.tsv](provenance-report.tsv) | Labels actually returned by `render_proof` (`provenance` + `coverage`) for 57 stocks × Layered RMS / +2 / Relative / Classic, 6×6 developer cells and special transitions |
| [first-session-baseline.md](first-session-baseline.md) | Task 2: snapshot, commands/results, ranked transition list, anomaly table |
| `baseline/` | Raw baseline: `profile-audit.txt`, `cargo-test.txt`, `matrix.csv`, `tone-0..2.png`, `development_sweep.csv`, `sweep_transitions.csv`, `sweep_transition_summary.csv`, `reference_fingerprints.txt`, `analysis.md` |
| [extra-curves/extra-curves-verification.md](extra-curves/extra-curves-verification.md) · `wedge-report.tsv` | Task 3: stock-by-stock static checks + neutral-wedge active-vs-bypass comparison for the 26 reversal/B&W curves; E100 5294 continuity |
| [developer-fits-cross-validation.md](developer-fits-cross-validation.md) | Task 5: pilot reproduction, leave-one-cell-out two-way model vs film-only, whole-film transfer misses, leave-one-training-film-out influence |
| [hp5-bwxx-spatial-transfer.md](hp5-bwxx-spatial-transfer.md) | Task 6: density trends, scanner share, pass uncertainty, normalized shape transfer holdout (both directions, blur, wide range), decision |
| [catalogue/catalogue-comparison.md](catalogue/catalogue-comparison.md) · `comparison-metrics.csv` · `pair-distances.csv` · `matrix-*.csv` | Task 7 first pass: 513 flat-field renders (57 stocks × 3 tones × 3 seeds), 5 feature groups, repeat variation, nearest/most-distant pairs, 57×57 distance matrices |
| [multi-aperture.md](multi-aperture.md) · `multi-aperture-report.csv` · `multi-aperture-report.log` | Task 8 baseline: 10/20/48/100 µm readbacks for all 57 stocks, resolution flags, 48 µm anchor check |
| [hp5-bwxx-spatial-transfer.md](hp5-bwxx-spatial-transfer.md) · [clustering-excess.md](clustering-excess.md) · `clustering-excess.csv` | Task 8: HP5/BwXX normalized-shape transfer; squared-sample clustering diagnostic (no excess) |
| [spatial-prior-experiment.md](spatial-prior-experiment.md) · `spatial-prior-experiment.log` | Task 8: anisotropic-Gaussian / single-scale prior experiment, measured-kernel targets, falsification |
| [shape-prior-experiment.md](shape-prior-experiment.md) · `shape-prior-experiment.log` · `shape-prior-benchmark.log` · `shape-prior-edge.log` | Task 8 follow-up: normalized-kernel shape prior experiment, adoption metrics, softness/DPI/size stress check, 48 µm envelope preservation, performance and limits |
| [cinestill-800t-branch.md](cinestill-800t-branch.md) · `cinestill-800t-branch.csv` | Task 9: Cs41 fill vs gamma-ratio branches, 800T vs 500T renders in RMS and Relative modes |
| [vision3-channel-transfer.md](vision3-channel-transfer.md) | Task 9: VISION3 50D/250D/500T H-1 channel-ratio & density-shape transfer hold-out |
| [color-dye-covariance.md](color-dye-covariance.md) | Task 9: VISION3 predicted RGB covariance, spectral-shape/Status M perturbation, rendered RGB/luma/chroma check |
| [development-holdout-and-pgi.md](development-holdout-and-pgi.md) | Task 10: Aerocolor IV generic-vs-series hold-out; PGI larger-print independence check |
| [portra800-push-curves.md](portra800-push-curves.md) | Task 10: Portra 800 push-curve alignment, half-stop interpolation, anchor-normalized slopes and fill |
| [tone-clipping-and-halation.md](tone-clipping-and-halation.md) · `dense-ramp.csv` · `dense-ramp.log` | Task 14 diagnostics: dense neutral ramp, near-endpoint clipping/mean shift, generic linearization check, current halation PSF metrics |
| [control-review.md](control-review.md) | Task 11/12: control-by-control verdicts, single-strength proof, matched strength / development comparison |
| [research-update-2026-12-25.md](research-update-2026-12-25.md) | Task 13: targeted check for newer public data (no newer usable measurements found) |

## Reproduce

From `film-grain-generator/` (prepare output directories first if missing):

```powershell
python tools/audit_measured_profiles.py
python tools/validate_data.py
python tools/validation/audit_existing_data.py
python tools/validation/analyze_baseline.py
python tools/validation/verify_extra_curves.py
python tools/validation/analyze_developer_fits.py
python tools/validation/analyze_hp5_bwxx.py
python tools/validation/analyze_catalogue.py
python tools/validation/analyze_branches.py
python tools/validation/analyze_remaining_experiments.py
python tools/validation/analyze_color_experiment.py
python tools/validation/analyze_spatial_prior.py
python tools/validation/analyze_shape_prior.py
python tools/validation/analyze_renderer_experiments.py
```

From `film-grain-generator/src-tauri/` (release for the ignored manual diagnostics):

```powershell
cargo test --locked --offline
cargo test --locked --offline --release diagnostic_matrix_all_stocks -- --ignored --nocapture
cargo test --locked --offline --release development_sweep -- --ignored --nocapture
cargo test --locked --offline --release reference_fingerprints -- --ignored --nocapture
cargo test --locked --offline --release property_provenance_report -- --ignored --nocapture
cargo test --locked --offline --release extra_curve_wedge_report -- --ignored --nocapture
cargo test --locked --offline --release catalogue_comparison -- --ignored --nocapture
cargo test --locked --offline --release multi_aperture_readback_report -- --ignored --nocapture
cargo test --locked --offline --release cinestill_800t_branch_report -- --ignored --nocapture
cargo test --locked --offline --release spatial_prior_experiment_report -- --ignored --nocapture
cargo test --locked --offline --release shape_prior_experiment_report -- --ignored --nocapture
cargo test --locked --offline --release shape_prior_benchmark -- --ignored --nocapture
cargo test --locked --offline --release shape_prior_edge_report -- --ignored --nocapture
cargo test --locked --offline --release clustering_excess_report -- --ignored --nocapture
cargo test --locked --offline --release dense_ramp_report -- --ignored --nocapture
```

Raw logs are kept where the Python analyzers consume them: `spatial-prior-experiment.log`,
`shape-prior-experiment.log`, `shape-prior-benchmark.log`, `shape-prior-edge.log` and `dense-ramp.log`
(plus derived CSVs); `dense-ramp.csv` is extracted from `dense-ramp.log`.
`multi-aperture-report.csv`, `clustering-excess.csv` and `spatial-prior-experiment.log` are also
retained. `analyze_spatial_prior.py` reads the log; `analyze_renderer_experiments.py` reads the CSV.

## Key findings

- **Data/provenance corrections:** `fixed.json` contrast/clustering now matches the sourced
  `grain_data.json` for all 57 stocks (`validate_data.py` enforces it). Only fallback amplitudes
  changed: CineStill BwXX non-profile ×1.06→×1.00, Fuji Pro 800Z ×0.97→×1.00 (+3.1%); BwXX clustering
  `moderate` recorded and kept. Classic no longer claims the Layered-only measured spatial-width prior.
  Read-only `Provenance.evidence` rows exist for diagnostics; the film-info popover was left as
  film-only info and no bottom evidence panel exists.
- **Strength selection is consistent with documented rules** for all 57 stocks and the four checked
  conditions; no default needed changing. `manual_curves.json`, `imagecolors.json` and
  `more.json.clustering_data` are not read at runtime.
- **Baseline sweep:** the largest remaining transition is CineStill BwXX −0.5→0 (SD16 ×1.70–2.30), a
  handover from the derived Double-X RMS 14 estimate to the measured EI 250 profile; HP5 +1.5→+2 is at
  most −7.5% (measured EI 1600 profile). BwXX 0–+2 interpolation joins stay within ±3.5%.
- **26 extra curves** pass static and numeric wedge checks (B&W blended-rule ratios ~1–9%; reversal
  interior 0–8%; discrepancies limited to clipped/tapered ends). E100 5294 proxy acts above D≈1.4
  (tone <0.60); a visual review is still open.
- **Developer study:** pilot reproduced exactly (MAE 2.5147→1.9001, −24.44%); two-way held-out MAE
  1.387 vs film-only 2.213, but individual cells fail badly (Delta 400 Rodinal −33%). Keep measured
  cells as optional references only.
- **Task 8 spatial texture:** multi-aperture baseline all 57 (10 µm under-resolved at native pitch;
  measured-kernel targets G20/G48 ≈2.10 HP5, ≈2.16 BwXX; 100 ≈0.50). Squared-sample clustering
  excess ≤±0.0018 → no excess clustering to correct. Anisotropic-Gaussian/single-scale experiments
  were falsified: circular 20 µm aperture is almost blind to anisotropy, simple Gaussians cannot
  match both directional lags and 20 µm ratio, and the old 3-population fallback's density trend was
  much steeper than measured kernels (HP5 lag 0.173 at tone 204 vs target ≈0.567/0.276).
  **Follow-up adopted:** normalized-kernel shape prior for non-profile HP5/BwXX Layered fallback
  (`shape-prior-experiment.md`) — HP5 box-speed lags across tones 0.524/0.296 → 0.558/0.296 →
  0.555/0.268 vs targets 0.535/0.304 → 0.568/0.304 → 0.567/0.276; shape skew/kurt match measured
  moments; 48 µm RMS envelope preserved within ±0.9% across tones and edge softness/DPI/size stress settings; measured-profile settings,
  Classic, Overlay and all other stocks untouched. Limits: two scanner-conditioned profiles, no
  normal-development HP5/BwXX scan; CPU path at parity performance.
- **Task 9 colour:** 800T Cs41 is layer fill only in RMS mode (ratio 0.984–0.992 vs 500T), both fill and
  gamma ratio in Relative (0.933–1.105); kept. VISION3 H-1 channel ratios transfer only partially
  (B/G and green shape better than R/G). Predicted RGB covariance is tied to dye-overlap geometry;
  uniform dye/base scaling is an exact invariance, while dye tilt/shift and ±10 nm Status M shifts move
  correlations by up to ≈0.11. No independent C-41 noise covariance → no change.
- **Task 10 development:** generic push rule underpredicts measured Aerocolor IV RMS by 30–37%, so the
  measured series stays necessary; no contrast-index test possible without process curves. PGI 4×6 /
  8×10 / 16×20 columns behave like one score plus common print-size offsets; PGI stays relative only.
  Portra 800 E-4040 push curves align/interpolate/normalize cleanly; generic push multipliers remain
  estimated (no pushed RMS measurement).
- **Catalogue comparison first pass:** nearest within-class pairs include CineStill 50D = Vision3 50D
  (exact proxy), Fuji Superia 200 ↔ NPC 160, Natura 1600 ↔ Superia 1600, Vista family, Delta 100 ↔
  Pan F 50, CineStill 400D ↔ Vision3 250D; E100 is the tone/colour outlier. Within-stock seed
  variation is small for amplitude/tone shape and larger for spectral bands (partly repeat-noise
  limited at 3 seeds). Only 3 tones × 3 seeds, flat fields.
- **Task 14 tone/clipping:** exact 0/255 stay clean; near endpoints clipping reaches ~5% of pixels at
  tone 244–254 for B&W/Portra 400 and ~3.9% at E100 tone 24, with worst interior mean shift ≤0.28 code.
  Exact nonlinear generic mapping changes SD <0.4% and mean bias ≤0.4 code vs first-order mapping, so
  no rewrite is justified by this check. Current halation is a two-Gaussian mixture (core σ 50.4 µm,
  spread σ 192 µm; red r90 ≈382 µm) from a Wikipedia lead, not measured PSF; no shape change justified.

## What this pass accomplished — and what it did not

- **Implemented/kept:** normalized-kernel shape prior for non-profile HP5/BwXX Layered fallback;
  sourced contrast/clustering sync; Classic provenance correction; read-only evidence rows; single
  Film Simulation Strength slider with exact legacy-gain mapping; collapsed Advanced
  diagnostic/research/creative disclosures; Compare development; Match strength prototype; film-info
  popover kept as film-only info; no bottom evidence panel.
- **Tested negative/limiting experiments:** developer transfer (not adopted), simple anisotropic /
  single-scale spatial priors (superseded by the shape prior), 800T branch, VISION3 transfer,
  Aerocolor generic push, PGI independence, Portra 800 push curves, dye perturbations, clustering
  excess, dense-ramp clipping/linearization.
- **Not done:** no normal-development HP5/BwXX scan to independently validate/retire the shape
  prior; no independent colour covariance; no measured pushed RMS for Portra 800/HP5/BwXX; no measured
  halation PSF; catalogue lacks wedge/ramp/colour/skin/detail/development targets; UI was tested only
  with mocked browser IPC (native Tauri walkthrough and real-photo validation open); targeted research
  only, not an exhaustive search.

**Production status:** the only renderer-default change is the normalized-kernel shape prior for
non-profile HP5/BwXX Layered fallback, plus the sourced contrast/clustering mirror sync and Classic
provenance label fix. No grain kernel, calibration, developer-transfer rule, colour-covariance model,
tone map or halation kernel was changed. The single Strength control and comparison prototype exist
in the working tree; treat them as prototypes until native/real-photo validation. See
[honest-assessment.md](honest-assessment.md) before editing from these results.
