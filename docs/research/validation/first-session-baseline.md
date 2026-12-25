# First-session baseline (Task 2)

Captured 25 December 2026 on Windows, release test profile. Artifacts are in `baseline/`; all commands are re-runnable from
`film-grain-generator/`.

## Snapshot

- Git `HEAD` = `2a22c77592c235ab26bec67eeacf64b6265b7c14` (`main`, `Update README coverage and screenshots`) **plus the uncommitted
  2026-12-25 working tree** (data expansion, 26 extra curves, spectral validation, Apple-Silicon pass; 50 modified/untracked entries
  before this validation pass). This validation pass adds tooling, diagnostics, docs and one provenance-label fix (no render change).
- Toolchain: cargo/rustc 1.100.1; Python 3.11.9; Node v26.15.1; npm 12.2.3.
- Inputs: `tools/grain_data.json`, `grain_model.json`, `scan_kernels.json`, `measured_profiles.json`, `c41_response.json`,
  `developer_rms.json`, `tools/extracted/reversal_bw_curves.json` (all unchanged by this pass).
- Commands and outputs:

| Command | Result | Artifact |
|---|---|---|
| `python tools/audit_measured_profiles.py` | passed; numbers below | `baseline/profile-audit.txt` |
| `cargo test --locked --offline` (debug) | **93 passed, 0 failed, 5 ignored** (before adding this pass's 5 manual diagnostics; after: 93 passed, 10 ignored, 0 failed) | `baseline/cargo-test.txt` |
| `cargo test --locked --offline --release diagnostic_matrix_all_stocks -- --ignored --nocapture` | 1 passed in 26.3 s; 57 stocks × 3 tones = 171 rows | `baseline/matrix.csv`, `baseline/tone-0.png` … `tone-2.png`, `diagnostic_matrix.log` |
| `cargo test --locked --offline --release development_sweep -- --ignored --nocapture` | 1 passed in 45.4 s; 648 data rows (+ header) | `baseline/development_sweep.csv`, `development_sweep.log` |
| `cargo test --locked --offline --release reference_fingerprints -- --ignored --nocapture` | 1 passed in 0.72 s; 114 hashes (57 stocks × 0/+2, Classic) | `baseline/reference_fingerprints.txt` |
| `python tools/validate_data.py` | passed (57 films, 70 sources, 4 manual curve sets) | `baseline/validate-data.txt` |
| `npm test` | 20/20 | — |
| `python tools/validation/analyze_baseline.py` | transitions + matrix summary | `baseline/analysis.md`, `sweep_transitions.csv` (576 rows), `sweep_transition_summary.csv` (192 rows) |

Note: the capture machine had no `$TMPDIR/opencode` prior baseline, so fingerprint comparison is *capture-for-reference* only;
compare future hashes against `baseline/reference_fingerprints.txt`. The diagnostic matrix directory in `%TEMP%` also contained
older files (`review-*.png`) from an earlier session; they were not copied into `baseline/`.

## 1. Bundled profile audit (reproduced)

- `hp5-plus-ei1600-1pass`: 114 frames, 29/29 bins; sigma max error vs stored full spectra 4.97e-06; kernel norm² max error
  1.25e-07; kernel-vs-full lag-1 error max x 0.0245 / y 0.0070, interior D 0.75–1.95 max 0.0031; effective width prior
  0.5477 cells (range 0.5283–0.5654, 21 bins); scanner share >50% in 5/29 bins from D=2.45 (54.7% → 97.2% at D=2.85);
  interpolated common sigma at D=1.0 = 0.11797.
- `bwxx-1pass`: 124 frames, 30/30 bins; interior lag-1 max 0.0030; effective width 0.5515 cells (0.5384–0.5573, 21 bins);
  scanner share >50% in 6/30 bins from D=2.45 (56.9% → 98.4% at D=2.95).
- Per-roll/pass: HP5 clean D≈1 σ 0.117971, mixed 0.090247 (per-pixel 0.765×), aperture-invariant median ratio 1.0083; clean roll
  range 0.1119–0.1236 (median 0.1198; clean profile −1.51%); BwXX clean 0.108284, mixed 0.080518 (0.744×), aperture ratio 0.9791;
  roll range 0.0872–0.1351 (median 0.1016; +6.59%); 3-pass registration blur 2.7 µm × 3.2 µm.

## 2. Diagnostic matrix (57 stocks × 3 tones, Layered RMS, normal, seed 1776, 6000×720)

- 171 rows written; no zero-SD or NaN rows.
- sd8_green ranges: tone 31 0.821–13.436; tone 115 1.725–14.664; tone 204 2.129–16.496.
- Midtone (tone 115) extremes: highest Ilford Delta 3200 14.66, CineStill BwXX 14.09, Fuji Neopan 1600 12.48, Ektachrome E200 12.34,
  Agfachrome CTprecisa 200 12.20, Ektachrome E100VS 11.82; lowest Fuji Pro 160S 1.725, Fuji Superia 400 1.917, Pro 400H 1.963,
  Pro 800Z 2.166, Agfacolor Vista 400 2.300, Fuji C200 2.330.
- Exact duplicate statistic tuples: **CineStill 50D = Kodak Vision3 50D** at all three tones (documented ECN-2 proxy) and
  **Fuji Sensia 400 = Fujichrome Provia 400F** at tones 31/115 (same RMS 13, same tabular morphology/class fallback, and clamped
  curve slopes make their extra-curve factors identical at those tones; they separate at tone 204). E100 no longer duplicates
  Velvia 100 (extra curve + 5294 proxy).
- CineStill BwXX at normal shows anisotropic neighbour correlation (ρx 0.611 vs ρy 0.368 at tone 115) because it uses the measured
  7×7 scan kernels; all modelled-layer stocks have ρx ≈ ρy.

## 3. Development sweep (4 stocks × 2 widths × 3 tones × 3 seeds × 9 half-stops = 648 rows)

Transition metric per the plan: `Δ(s) = log(SD16(s+0.5) / SD16(s))`. Complete traces and tables are in `baseline/analysis.md`.

### Ranked list of transitions / discrepancies

1. **CineStill BwXX −0.5 → 0 — largest jump in the sweep (18/18 replicates, all ratios > 1.69).**
   - SD16 ratio 1.702–1.915 at width 5669 and 2.132–2.299 at width 3000; virtual 48 µm reading 11.1–13.3 → 25.3–32.7;
     active reference switches `48 µm RMS 14 · net D=1.0` (derived Double-X parent, layered estimate) → `bwxx-1pass`
     (measured EI 250 scan profile).
   - Explanation (structural, not a bug): at push < 0 the model is calibrated so its virtual 48 µm reading matches the derived
     RMS 14 at D=1.03 (reading ≈ 12.1–13.3 at the sweep tones); the measured EI 250 scan profile's own 48 µm-equivalent reading
     at the same tones is 25–33. The measured profile carries the scan's actual process/development amplitude (developer unspecified,
     scanner common component included) and is ~2.2× the parent datasheet RMS in SD terms; the two references are not on the same
     scale. Since the interpolation covers only 0–2, this source switch remains exposed on the negative side.
   - Competing hypotheses: (a) development/process difference between the grainifier roll and the D-96 datasheet value, (b) scanner
     MTF/noise residual in the "common" component, (c) grainifier's amplitude calibration vs diffuse-RMS basis. Next useful
     observation: a matched D-96/controlled-process scan series, or a grainifier analysis separating scanner noise at D≈1. No default
     changed; provenance already says "No scan profile at this setting; estimated response."
2. **Ilford HP5 Plus +1.5 → +2 — source switch with a small remaining tone-dependent step (18/18 replicates; SD16 ratios 0.925–1.017).**
   - Reference switches `Relative stock scale` → `hp5-plus-ei1600-1pass`; virtual reading e.g. width 5669 tone 119 36.10 → 32.83
     (−9.1%), width 3000 tone 64 35.41 → 27.81 (−21.5%); pixel SD16 ratio drops 7.5% (3000/64), 6.7% (5669/192), 2.8% (3000/119),
     1.4% (5669/119), flat at 3000/192 and slightly up at 5669/64. The measured EI 1600 profile is slightly weaker than the
     extrapolated generic push estimate (+1.5) for some tones; profile covers only +2. Same fix class as BwXX but much smaller; no
     evidence to interpolate HP5 (no pair of measured endpoints exists).
3. **CineStill BwXX 0 → +0.5, +0.5 → +1, +1 → +1.5, +1.5 → +2 — now smooth within ±3.5% (SD16 ratios 0.965–1.016).**
   - The previous pass replaced the 0.5–1.5 fallback with linear interpolation; the endpoint joins (measured → interpolated →
     measured) are continuous within the same few-percent envelope as the intermediate steps. This closes the discontinuity
     reported in the 2026-12-24 notes.
4. **Generic push step (Tri-X 400, Vision3 500T, HP5 ≤+1.5, BwXX negative side) — consistent 8–13% SD per half stop; width dependence explained.**
   - At 5669 px the generic push steps from −0.5 to +2 multiply SD16 by ≈1.064–1.110 per half stop (amplitude ×1.11 and size
     ×1.03 per half stop; late steps are slightly smaller as `step` changes); pull steps are ×1.064–1.103. At 3000 px the same
     steps are 1.082–1.135 because the `reduction` factor (`pitch / pixel_pitch`) changes with the push-size multiplier at the
     12 µm pitch. This is model geometry, not a reference change.
5. **No other source switches in the sweep.** Toned shapes (all three tones) are otherwise monotonic; no NaN/zero SD; seed spread
   ≤±15 codes on SD16 values (identical to ±1–3 across seeds).

### Sweep interpretation limits

The same finished positive is used at every stop (no matched exposure/processing series exists publicly), so the sweep measures
model behaviour, not film. Rounded 8-bit midtone numbers are in `baseline/analysis.md`; native 16-bit values are in the CSV.
Never copy archived sweep numbers into a current baseline.

## 4. Reference fingerprints

114 Classic hashes (57 stocks × development 0 and +2, 1536×35 ramp, alpha row). Saved as the local regression reference
(`baseline/reference_fingerprints.txt`). Hash equality is a regression check only and says nothing about photographic accuracy.
No later code change in this pass touched Classic rendering, so these remain valid; the Layered diagnostics are in the catalogue
comparison and wedge reports.

## 5. Baseline anomalies list (short)

| # | Transition / observation | Status | Next check |
|---|---|---|---|
| 1 | BwXX −0.5 → 0 SD jump ×1.70–2.30 | explained structurally (scale switch), left unchanged | matched-process scan / noise basis |
| 2 | HP5 +1.5 → +2 SD drop up to 7.5% | explained structurally (profile at +2 only), left unchanged | matched push series |
| 3 | BwXX 0–2 interpolation joins within ±3.5% | resolved by prior pass, reconfirmed | — |
| 4 | 3000 px push ratios exceed 5669 px by ~2% | explained (reduction with pitch) | — |
| 5 | Sensia 400 / Provia 400F identical matrix rows at tones 31/115 | extra-curve q clamped at 1.5 at dark/mid tones for both; separates at 204 | expected; note in coverage |
| 6 | BwXX anisotropy (ρx 0.611 vs ρy 0.368) | measured 7×7 kernel shape; prior is isotropic (see Task 6) | Task 8 experiment |

## What this baseline does not include

- No new physical measurement or stock-default change.
- No full-resolution visual crop review beyond the saved contact sheets.
- Apple-Silicon/Metal runtime was not re-run on this Windows host.
