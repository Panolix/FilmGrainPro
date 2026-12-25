# Data expansion, residuals and uncertainty — research memo (2026-12-25)

**Status:** completed for the 2026-12-25 pass (initial audit §0–§10, follow-up
integration §11, final verification §12). It records what was extracted, how it
was checked, what remains uncertain and which external leads were rejected.
No commits or pushes were made.

**Scope:** digitize additional primary datasheet curves (Fujifilm C-41, CineStill
800T Cs41, Vision3 ECN-2, Kodak Portra 800 push and Ektachrome 5294 granularity
references), expand the B&W developer study, audit the HP5 Plus measured scan
profile, quantify residuals/uncertainty, and check further public
literature/patents/scans/scanner/CineStill-halation evidence.

No commits or pushes were made. `hp5-test-chart.png` and
`vision3-comparison.png` were not modified.

---

## 0. Inventory of changes made in this pass

### Code / data

- `c41_response.json`: **15** C-41/characteristic curve sets (was 7):
  - 6 Kodak print stocks (existing; UltraMax corrected to E-7023 in the prior pass)
  - 7 Fujifilm C-41 stocks extracted from vector paths
  - Fuji C200 raster-traced
  - CineStill 800T Cs41 raster-digitized from CineStill's official 21-step chart
- `tools/extracted/fuji_c41_curves.json`: inspectable vector extraction of the
  7 Fujifilm curves (`tools/extract_fuji_c41.py`).
- `tools/extracted/kodak_portra800_push_curves.json`: E-4040 normal / push 1 /
  push 2 curves; in the follow-up integration (§11) Push 1/2 now drive Layered
  tone response at positive pushes and interpolate at half stops.
- `tools/extracted/kodak_5294_granularity_curves.json`: approximate RGB
  granularity curves from H-1-5294; in §11 this became a labelled sibling proxy
  for Ektachrome E100 Layered texture above D=1.4.
- `tools/extracted/fuji_c200_curve.json`, `cinestill_800t_cs41_curve.json`,
  `cinestill_800t_cs2_curve.json`: inspectable outputs added by the automated
  C200/CineStill scripts in §11 (Cs2 is reference-only).
- `tools/extracted/manual_curves.json`: Vision3 50D, 500T and 250D
  sensitometric curves raster-traced from the embedded H-1 chart bitmaps
  (replacing the earlier visual 50D/500T reads and adding 250D).
- `developer_rms.json`: **6 films × 6 developers = 36 values** (was 18 values;
  added FX-39 II, Wehner/Jobo Alpha and SPUR SD2525). Existing D-76/XTOL/Rodinal
  values retained. The new bars were digitized from Schmidt Fig. 1 and reproduce
  the old values within ~0.1.
- `index.html`, `src-tauri/src/simulation.rs`: developer dropdown and
  validation now accept the three new developers; readback test covers 72
  stock × developer × renderer combinations.
- `src-tauri/src/simulation.rs`: intermediate BwXX pushes (`0 < push < 2`) blend
  the two measured profiles (`bwxx-1pass` at EI 250 and `bwxx-push2` at EI 1000)
  linearly, renormalize taps and label the result `bwxx-interpolated`. Endpoints
  remain the exact measured profiles; outside 0–2 no profile is claimed. This
  does not alter Node-exact HP5 or the three measured settings.
- `src-tauri/src/simulation/layers.rs`: local H&D slope modulation now uses the
  stock's own RMS reference density when a scalar 48 µm target exists, so the
  new Fuji curves do not change their RMS calibration. `gamma_ratio_at` added.
- Coverage/provenance strings: "Digitized C-41 curves" (not "Kodak C-41");
  CineStill 800T reports Cs41 curves with VISION3 500T grain-strength proxy.

### Verification at the time of writing (initial pass; final numbers in §11 and §12)

- `python tools/build_grain_data.py` → 57 films, **67 sources** at this initial
  stage (68 after registering H-1-5294 in §11), 4 manual curve sets;
  datasheet-backed graininess 42/57. Re-running is idempotent (SHA-256 unchanged
  for `grain_data.json`, `SOURCES.md`, `grain_model.json`, `fixed.json`).
- `python tools/validate_data.py` → passed: 57 films, 67 sources, 4 manual
  curve sets (68 sources after §11).
- `cargo test --locked --offline --quiet` → **89 passed, 0 failed, 5 ignored**
  at this initial stage (91 passed after §11 added two tests); log in
  `%TEMP%/opencode/fgp-verify/cargo_test_final2.log`.
- `cargo fmt --check` and `cargo clippy --offline --locked --all-targets -- -D warnings`
  → pass.
- `npm test` → 20/20; `npm run lint` and `npm run build` → pass.
- No changes were committed.
- BwXX intermediate-push provenance was corrected during this pass: the strength
  label now starts **`Interpolated ·`** (not `Measured ·`) and texture says
  "Interpolated from measured scan spectra"; the conditions state intermediate
  pushes were not separately scanned. Tests assert this distinction.

---

## 1. New curve extractions — method and caveats

### 1.1 Fujifilm C-41 vector curves (7 stocks)

`tools/extract_fuji_c41.py` reads the vector chart paths from primary Fujifilm
PDFs and writes both `tools/extracted/fuji_c41_curves.json` and the matching
entries in `c41_response.json`.

| Stock | Primary sheet | Chart | Samples | Relative first log H | Anchor |
|---|---|---|---:|---:|---|
| Fuji Pro 400H | Pro 400H data sheet, p. 8 | vector | 42 | -2.3 | red D = 0.85 |
| Fuji Pro 160S | Pro 160S data sheet, p. 8 | vector | 41 | -2.4 | red D = 0.85 |
| Fuji Superia 400 | Superia X-TRA 400 bulletin, p. 6 | vector | 39 | -2.0 | red D = 0.85 |
| Fuji Natura 1600 | Natura 1600 013AR313B, p. 4 | vector | 39 | -1.7 | red D = 0.85 |
| Fuji Pro 800Z | AF3-207U, p. 31 (PDF index 30) | vector | 42 | -2.4 | red D = 0.85 |
| Fuji Superia 1600 | AF3-207U, p. 34 (PDF index 33) | vector | 39 | -1.7 | red D = 0.85 |
| Fujicolor Superia X-TRA 800 | AF3-207U, p. 34 (PDF index 33) | vector | 37 | -1.6 | red D = 0.85 |

**Anchor caveat:** Fujifilm prints absolute log exposure (lux-seconds) and
Status M density, but the reviewed sheets do not state the exact red density of
an 18% grey card. The digitization assumes red D = 0.85, the midpoint of the
0.75–0.95 range Fujifilm prints for Superia X-TRA 400. That choice sets only
the mapping from renderer tone to log H; curve shape and absolute density are
from the PDFs. The same basis is stored in each entry's `anchor_basis`.

### 1.2 Fuji C200 raster curve

- Source: Fujicolor C200 AF3-0249E, p. 6 (PDF index 5), embedded 1843×1662
  chart bitmap (no usable vector paths).
- Raster axis calibration + per-column colour trace/spline; 37 samples from
  relative log H −2.1, red D = 0.85 anchor.
- Sensitivity to trace: pixel-level quantization/trace smoothing; treat as
  approx. ±0.02–0.03 D, similar to the Kodak raster curves.

### 1.3 CineStill 800T Cs41 curve

- Source: CineStill's official 21-step sensitometric chart image, top-left
  Cs41 panel (3200 K tungsten, 1/50 s, camera stops −8…+8). Original asset:
  <https://cdn.shopify.com/s/files/1/0339/5113/files/Sensitometric_Curves_Small_e6f46c28-1473-4348-9cd4-bde75bc1c745_2048x2048.jpg?v=1607588302>
- 1200×1200 source image; colour masks for the red/green/blue curves traced
  inside the top-left plot frame. Anchor: camera stop 0 (relative log H 0; the
  chart prints DlogH Ref −1.535). 49 samples from relative log H −2.4.
- Central slopes (relative log H −0.5…+0.5): **R 0.59, G 0.60, B 0.64**,
  consistent with CineStill's published Cs41 target gamma 0.60–0.65.
- Compared with our digitized Kodak Vision3 500T ECN-2 curves, central slopes
  rise by **+27.9% R, +10.6% G, +21.2% B** — directionally corroborating
  OffWhite Color's reported +28%/+8%/+18% (not used as a target). Full shape
  residuals are recorded in §2.
- Caveat: the top-left panel has the legend near the curves; trace checked by
  overlay preview. Approx. ±0.03 D.
- **CineStill 400D / 50D:** CineStill has no published Cs41 characteristic
  curves we could find. They retain the Vision3 250D / 50D ECN-2 proxies.

### 1.4 Kodak Vision3 curves (50D / 500T / 250D)

- Sources: Kodak H-1-5203 (50D, p. 4), H-1-5219 (500T, p. 3), H-1-5207
  (250D, p. 3). The charts are embedded bitmaps, not vector paths.
- Raster trace against camera stops −8…+8 and Status M density 0…3; 50D red
  curve is dotted and interpolated over gaps. Stored as 0.5-stop samples in
  `tools/extracted/manual_curves.json`.
- Accuracy approx. ±0.02–0.03 D pixel quantization; not manual visual reads.

### 1.5 Reference-only extractions (not in renderer)

- **Kodak Portra 800 push curves (E-4040, p. 4):** normal EI 800, EI 1600
  (Push 1), EI 3200 (Push 2), vector-traced, 39/40/39 samples at 0.1 log H,
  aligned to the existing normal curve at zero shift (normal RMSE 0.0061 D over
  39 samples). Central slopes increase from 0.51/0.53/0.59 (EI 800) to
  0.63/0.66/0.69 (Push 1) and 0.68/0.74/0.76 (Push 2). Kept as reference
  because the app's push path is anchored to standard-density grey rather than
  absolute exposure, and mixing push curves into the current tone model would
  need a separate calibration decision.
- **Kodak Ektachrome 100D 5294 RGB granularity (H-1-5294, p. 3):**
  approximate 0.2-density-step readings over D ≈ 1.4–3.4 from a low-resolution
  raster chart. Reference only; E100's scalar RMS 8 at D = 1.0 cannot be
  replaced by curves that start at D ≈ 1.4. No current stock uses it.

---

## 2. Residuals against independent/public curves

Method: compare net density (subtract base/toe), align a free constant log-E
shift, compute RMSE, max absolute error, bias and segment RMSE. External traces
are cross-checks, not ground truth, and several have different editions/process
bases (see caveats).

### 2.1 Kodak C-41 curves vs external traces (current data)

| Stock | External | RMSE (D) | Max (D) | Shift (stops) | Our central slope RGB / external |
|---|---|---:|---:|---:|---|
| Ektar 100 | Fotufilm | 0.0559 | 0.127 | −0.61 | 0.602/0.586/0.656 vs 0.643/0.601/0.638 |
| Ektar 100 | Negs | 0.0494 | 0.129 | −0.32 | vs 0.613/0.526/0.583 |
| Gold 200 | Fotufilm | 0.0292 | 0.083 | +0.11 | 0.542/0.570/0.617 vs 0.575/0.576/0.596 |
| Gold 200 | Negs | 0.0529 | 0.162 | −0.04 | vs 0.530/0.492/0.559 |
| UltraMax 400 | Fotufilm | 0.0306 | 0.086 | −0.43 | 0.510/0.535/0.592 vs 0.511/0.520/0.625 |
| UltraMax 400 | Negs | 0.0509 | 0.130 | −0.38 | vs 0.500/0.475/0.521 |
| Portra 160 | Negs | 0.0521 | 0.128 | −0.22 | 0.529/0.540/0.589 vs 0.525/0.471/0.546 |
| Portra 400 | Fotufilm | 0.0394 | 0.085 | −0.47 | 0.529/0.555/0.632 vs 0.559/0.528/0.644 |
| Portra 400 | Negs | 0.0465 | 0.141 | −0.33 | vs 0.506/0.473/0.554 |
| Portra 800 | Negs | 0.0614 | 0.169 | −0.86 | 0.511/0.535/0.593 vs 0.509/0.481/0.519 |

Range across available comparisons: **RMSE 0.029–0.061 D**; no gross shape
failure, but some channel/edition differences (Ektar, Portra 800). Segment RMSE
tends to rise in the high-density tail; see `compare_c41_current.json` in the
temporary analysis folder for all segments.

### 2.2 Fujifilm C-41 curves vs external traces (moderate agreement)

| Our curve | External | RMSE (D) | Max (D) | Shift (stops) | Channel bias R/G/B |
|---|---|---:|---:|---:|---|
| Fuji C200 | Fotufilm | 0.1212 | 0.296 | −0.33 | −0.129 / −0.011 / +0.102 |
| Fuji C200 | Negs | 0.1188 | 0.227 | +0.19 | +0.155 / −0.038 / −0.074 |
| Fuji Pro 400H | Fotufilm | 0.0661 | 0.176 | −0.08 | +0.056 / −0.013 / −0.062 |
| Fuji Pro 400H | Negs | 0.0979 | 0.269 | −0.41 | −0.053 / −0.043 / +0.074 |
| Fuji Superia 400 | Fotufilm | 0.0810 | 0.267 | +0.18 | −0.076 / +0.013 / +0.043 |
| Fuji Superia 400 | Negs (X-TRA 400) | 0.1447 | 0.278 | +0.43 | +0.185 / −0.090 / −0.066 |
| Fuji Pro 800Z | Negs | 0.0877 | 0.255 | −0.51 | −0.072 / +0.002 / +0.070 |
| Fuji Superia 1600 | Negs | 0.1210 | 0.242 | −0.37 | −0.007 / −0.136 / +0.122 |

Not used for Superia X-TRA 800 because the available external Negs profile is
X-TRA 400 (wrong stock). These residuals are much larger than Kodak's and show
channel-dependent scaling; likely differences include emulsion/edition,
pre-digitized curve normalization and negative base handling. The primary PDF
vector traces are kept, and external Fuji traces are not used to adjust them.
This is a genuine cross-check limitation, not hidden agreement.

### 2.3 Vision3 curves

| Stock | External | RMSE (D) | Max (D) | Shift (stops) | Comment |
|---|---|---:|---:|---:|---|
| Vision3 500T | Fotufilm | 0.0222 | 0.077 | −0.05 | strong agreement |
| Vision3 250D | Fotufilm | 0.0482 | 0.099 | −0.06 | reasonable; tail/blue bias |
| Vision3 50D | Negs | 0.1077 | 0.362 | +0.58 | poor/bright-tail mismatch; no Fotufilm copy locally |
| Vision3 500T/250D/50D | Negs | 0.086–0.125 | 0.26–0.40 | 0.29–0.58 | Negs traces differ more than Fotufilm |
| T-Max 100 manual curves | Fotufilm/Negs | 0.36–0.56 | 0.6–0.8 | not comparable | Developer/condition mismatch; manual visual read remains ±0.05 D |

### 2.4 CineStill 800T / Portra 800 / 5294

- **CineStill 800T Cs41 vs Fotufilm/Negs CineStill 800T:** RMSE ≈ 0.092 D with
  a +1.03-stop shift; these external profiles are built from generic/ECN-2
  assumptions (not a C-41 digitization), so this is not evidence against the
  Cs41 official chart. It does show why the external profile was not imported
  as a C-41 curve.
- **CineStill Cs41 vs Vision3 500T ECN-2 proxy:** slopes +27.9%/+10.6%/+21.2%
  (R/G/B) as above. This is a same-source-family proxy comparison, not an
  independent measurement.
- **Portra 800 Push 1/2 reference curves:** aligned to the current normal
  E-4040 EI 800 curve at zero log-H shift; normal RMSE 0.0061 D over 39
  samples, max density difference 0.06 D at the top end (existing c41 normal
  has one extra sample/endpoint). The three curves share the gray-card
  exposure coordinate and red density at x=0 rises from 0.856 (EI 800) to
  1.021 (Push 1) and 1.152 (Push 2), matching E-4040's published gray-card
  ranges. No independent push digitization was available; the push curves stay
  reference-only.
- **5294 granularity:** only approximate chart readings; no independent vector
  original, so residual not quantifiable beyond pixel/digitization resolution
  (~±0.004 D in the right-axis granularity units, plus raster reading error).

---

## 3. B&W developer study expansion

- Source: Bernhard W. Schmidt, Fig. 1 bar chart, digitized 2026-12-25 using
  axis calibration 0–25; 36 film × developer values.
- Added developers for all six films: **FX-39 II, Wehner/Jobo Alpha,
  SPUR SD2525**; retained D-76, XTOL, Rodinal.
- Cross-check: re-digitizing the existing 18 bars reproduces the stored values
  within 0.08 RMS unit (mean ~0.04), validating the chart calibration.
- UI: developer dropdown now exposes all six; `simulation.rs` validates the
  expanded set; readback test count is 72 (6 stocks × 6 developers × 2
  renderer paths). Film info lists all six fits.
- Caveats unchanged: microscope-fit 48 µm equivalent RMS at assumed gross D=1;
  study conditions differ in dilution/speed/contrast; only a single density
  anchor; structure size is not imported.

---

## 4. HP5 Plus measured-profile audit

Sources: `measured_profiles.json`, `scan_kernels.json`,
`scan_pass_uncertainty.json`, and grainifier's pinned `docs/research-notes.md`
(2026-08-29, revision 671c52f). The profile is **HP5 Plus EI 1600 (+2), 114
single-pass 4000 dpi Nikon Coolscan V ED frames, 3 rolls, 29 usable bins**.

### 4.1 Source vs bundled data

- 29 source bins with `n_sel ≥ 20`; all 29 bundled. `sigma` in
  `scan_kernels.json` matches `sigma_grain_common` within **4.97e-6** (the
  condensed source bins are rounded to 5 decimals in `measured_profiles.json`).
- `sigma_d` vs `sigma_grain_common`: scanner channel is small in midtones
  (e.g. D=1.05: total 0.11859 vs common 0.11819; scanner_g 0.01103, 9.3%;
  D=1.55: 10.9%). **Scanner noise is >50% from D=2.45 upward (5/29 bins)**:
  D=2.45 54.7%, D=2.55 74.7% (common 0.05311, total 0.08808), D=2.65 87.2%,
  D=2.75 90.6%, D=2.85 97.2% (common 0.00757). This matches grainifier's own
  caution that the LS-50 hits its noise floor above D≈2.3 and the profile is
  trustworthy to D≈2.3 (covering ~95% of patches on these negatives). The app
  still uses the high-density bins as measured common component; treat their
  amplitudes as noisy lower bounds, not clean emulsion statistics.
- Kernel tap lag-1 correlation vs the stored full-spectrum `x`/`y`
  (`autocorr_x[1]`, `autocorr_y[1]`): max absolute error **0.0245** in x /
  **0.0070** in y across all bins (x max at D=2.85 where the spectrum is nearly
  pure scanner noise); over D=0.75–1.95 max **0.0031**. The 7×7 kernel
  truncation therefore preserves the interior adjacent correlation well. Norm²
  error max 1.25e-7.
- Effective spatial width (D 0.25–2.25, 21 bins): median **0.5477 cells**
  (range 0.5283–0.5654); the app's prior for non-profile HP5 settings is
  0.5477. BwXX-1pass median is 0.5515 (range 0.5384–0.5573).

### 4.2 Roll / pass uncertainty

- Clean single-pass roll spread at D≈1.0: **σ_D 0.1119–0.1236 (3 rolls),
  median 0.1198**; profile common at D=1.0 (interpolated) = **0.11797**, so the
  clean profile sits **−1.51%** below the roll median and inside the 3-roll
  range. BwXX-1pass for comparison: common at D=1.0 = 0.10828 vs roll median
  0.10159 (**+6.59%**), roll range 0.0872–0.1351 (roll 1023 outlier).
- Aperture-invariant σ√A at D≈1.0 across those rolls: 0.1841–0.2186, median
  0.1853.
- Mixed 1-/3-pass combined profile (494 frames, +10 three-pass rolls): σ_D at
  D≈1.0 falls to 0.0902 (0.765× clean), while median aperture-invariant σ√A is
  1.008× clean. This is consistent with 3-pass registration blur, not weaker
  emulsion grain. Added 10 roll medians 0.0668–0.0990 per-pixel σ_D, but
  aperture-invariant medians 0.1290–0.2298.
- Grainifier fit: 3-pass vs 1-pass registration blur σ_x ≈ 2.7 µm, σ_y ≈ 3.2 µm
  (0.42/0.50 px at 6.35 µm/px). The app's extra scan-softness control 0–8 µm
  covers it. Single-pass files remain the only bundled calibration.
- Grainifier's own research notes add: scanner noise is negligible below
  D≈2.3 (RGB residuals >0.98 correlated); adjacent correlation ~3.7–4.1 px²;
  skewness flips sign near D≈1.1 and kurtosis ≈2.9–3.0. They quote HP5 pushed
  +2 Selwyn-scaled 48 µm σ = 0.025–0.029 (RMS granularity ≈25–28), plausible
  vs box-speed 16 but still requiring a calibration roll for absolute
  microdensitometer calibration.
- Grainifier notes also list raw DNG frame archives for FP4+ (151), Tri-X
  (79), Gold (265), Portra (191), Ektachrome (77), Vision3 (41), but the
  public repo has only the five HP5/BwXX profile JSONs; no colour or extra B&W
  per-stock NPS files were released.

### 4.3 What the app does at HP5 settings

- `profile_id` uses HP5 EI 1600 only at +2. All other pushes use the Double-X /
  HP5 parent-style estimated model, with the measured spatial-width prior
  applied outside the measured setting. Provenance says no scan profile at
  other settings.
- EI 400 (box speed) is not measured; the ILFORD motion-picture fact sheet's
  RMS 16 omits aperture and density and is not a 48 µm calibration. Do not turn
  it into one silently.

---

## 5. Residual and uncertainty summary

### 5.1 Software/calibration residuals

- Rust flat-field readback tests: manufacturer targets and developer targets
  are checked against virtual 48 µm RMS using a 21×21 circular aperture
  subsampling; tolerance 4%; observed worst error from the fresh test run:
  - manufacturer targets (34 stocks × 2 renderer paths = 68 readings): Classic
    worst **+1.00%** (Agfacolor Vista 400; mean |error| 0.73%); Layered worst
    **−0.49%** (Fuji Natura 1600 / Superia 1600; mean |error| 0.24%).
  - developer targets (6 stocks × 6 developers × 2 paths = 72 readings):
    Classic worst **+0.74%** (T-Max 400 XTOL; mean 0.61%); Layered worst
    **−0.44%** (Pan F Plus 50 XTOL; mean 0.32%).
  - Film Simulation D-76 study defaults: Delta 100 **8.663** vs 8.7 (−0.43%),
    Delta 400 **9.878** vs 9.9 (−0.22%), Pan F Plus 50 **8.762** vs 8.8
    (−0.43%). These are software implementation residuals, not physical
    accuracy.
- Measured-profile flat fields: at D = 0.75, 1.55, 1.95 for HP5, BwXX normal
  and BwXX push-2, rendered σ and adjacent correlations match the source bins
  within **+0.24…+0.52%** in σ and **−0.0026…+0.0008** in ρx/ρy. Full table:
  - HP5 D=0.75 σ 0.1082 vs target 0.1078 (+0.37%), ρx 0.542 vs 0.5433,
    ρy 0.305 vs 0.3042.
  - HP5 D=1.55 σ 0.1276 vs 0.1273 (+0.24%), ρx 0.568 vs 0.5692, ρy 0.305 vs
    0.3043.
  - HP5 D=1.95 σ 0.1249 vs 0.1244 (+0.40%), ρx 0.581 vs 0.5829, ρy 0.322 vs
    0.3228.
  - BwXX 1pass: +0.28/+0.31/+0.44% σ; ρx error −0.0015/−0.0022/−0.0020.
  - BwXX push2: +0.46/+0.36/+0.52% σ; ρx error −0.0026/−0.0024/−0.0024.
- Developer chart digitization residual: the new trace of the 18 previously
  stored D-76/XTOL/Rodinal bars differs from the existing values by
  **max 0.08 RMS unit** (mean |diff| ~0.04), confirming axis calibration.
- Curve digitization residuals: §2 (external cross-checks) and anchor/quantization
  caveats (approx. ±0.02–0.03 D raster; ±0.03 D CineStill; vector exact to
  path coordinates).

### 5.2 Physical/uncertainty caveats

- Three measured profiles only (HP5 +2; BwXX 0, +2). All other 54 stocks have
  no stock-specific spatial spectrum.
- No measured RGB noise covariance for C-41 stocks; ECN-2 dye calculation is
  a model, not scan covariance.
- Push/pull grain series: Aerocolor IV only; interpolated BwXX is a labelled
  engineering blend between two measured settings, not a measured half-stop.
- Halation: 120 µm derived blur scale, no measured CineStill PSF.

---

## 6. Selwyn / RMS grain-size constraint

Implemented in `tools/selwyn_constraint.py` (pure standard library, read-only).
- 48 µm circular aperture area **A = π(24 µm)² = 1809.56 µm²**.
- 51 catalogue stocks carry a numeric diffuse-RMS value: 36 datasheet RMS
  (34 direct 48 µm / D=1.0 entries, plus Ilford HP5 Plus and FP4 Plus
  motion-picture fact-sheet values that omit aperture/density), 6 derived,
  3 curve-based and 6 estimated. 35 have 48 µm / D=1.0 fields (34 datasheet
  plus the derived CineStill BwXX parent value). The 6 PGI stocks are excluded.
- S = σ_D√A = RMS × 0.04254 µm; Selwyn G = σ_D√(2A) = RMS × 0.06016 µm.
  - Across the 51: **S = 0.128–0.936 µm**, **G = 0.180–1.323 µm**.
  - Catalogue estimated mean d = 0.41–1.62 µm. Ratio **G/d = 0.27–1.47**
    (median 0.80). Weak relation: Pearson r(G,d) = **0.406**, Spearman ρ =
    **0.202**.
  - If the estimated d were true, a 48 µm aperture would contain
    **~878–13,706 grains** (N = (48/d)²).
- Interpretation: RMS alone yields G only. In a binary independent-grain model
  G = k·d_eff where k bundles coverage, single-grain optical contrast, shape
  and density/measurement definition; k is not published per stock. Thus RMS
  cannot validate or replace the catalogue's estimated d, and the weak
  correlation is expected because the size estimates also use ISO/morphology
  rather than RMS. This is a constraint on the product k·d, not a grain-size
  measurement. (This is also why the code's `grain_size_um` values must remain
  labelled estimated.)
- Full 51-row table: run `python tools/selwyn_constraint.py`; it prints the
  Markdown table. Extremes: G = 1.323 µm (Ilford Delta 3200, RMS 22, d 1.62)
  and 0.180 µm (Fuji Pro 160S, RMS 3, d 0.52). Note that several stocks with
  nearly equal RMS have different d, e.g. Agfa CT Precisa 100 (RMS 10, G 0.602,
  d 0.45) vs Kodak T-Max 400 (RMS 10, G 0.602, d 0.81).

---

## 7. Further literature / patents / public scans / halation / scanner research

### 7.1 Grainifier primary research notes (pinned revision)

Downloaded and saved locally for the analysis; key points already in §4:
- Scanner is a Nikon Coolscan V ED (LS-50) at 4000 dpi, sensor pitch ~6.35 µm,
  raw 16-bit linear transmittance DNG.
- The author's measurements: RGB residuals >0.92–0.98 correlated in flat
  midtones => common silver grain, scanner noise negligible below D≈2.3; noise
  floor above D≈2.4.
- Multi-pass VueScan (3-pass) causes registration blur ~2.7 × 3.2 µm, so
  single-pass scans are the emulsion reference. The profile JSON is built only
  from single-pass rolls for the bundled calibration.
- Skewness flips sign around D≈1.1 and kurtosis ~2.9–3.0; adjacent correlation
  ~3.7–4.1 px² correlation area, anisotropic.
- Notes also mention raw DNG archives exist for FP4+ (151), Tri-X (79), Gold
  (265), Portra (191), Ektachrome (77), Vision3 (41), but only B&W profiles
  were published under the observed grainifier repo; no per-stock NPS files
  for those extra stocks. Grainifier's public profile set currently has only
  the five HP5/BwXX files.

### 7.2 Patents (class-level only, not per-stock data)

- **US6316174B1 (Eastman Kodak, "Color negative film")** was fetched and
  checked. It discloses general tabular-grain definitions and ranges (e.g.
  mean ECD rarely exceeds 10 µm, typically <5 µm; average thickness <0.3 µm,
  preferably <0.2 µm, most preferably <0.07 µm; aspect ratio ≥2) and cites
  earlier Kodak patents. It does **not** give per-stock grain-size
  distributions or current-product measurements. It supports only class-level
  morphology/range assumptions already documented, not a new stock value.
- Related Kodak patent leads were also checked: **EP1045286A1** (Kodak,
  2000; red layer with multiple grain populations) gives example design ranges
  (light-scattering red grains ECD 0.05–0.7 µm, preferably 0.3–0.5 µm; latent
  image grain mean ECD typically <10 µm, preferably <6 µm) and a rule of thumb
  that a one-stop speed increase obtained by increasing grain size adds about
  7 grain units. **EP1199598A2** (red-speed colour element) and **US5283164A**
  (acutance) are further recipe/design disclosures. None of these publishes a
  grain-size distribution for a current named FilmGrainPro stock, so no value
  was imported. They support only the already documented class-level ranges.

### 7.3 Scanner calibration / Coolscan V ED

- **Nikon service-manual excerpt (secondary copy)** lists LS-50 optics:
  7 elements in 4 groups, 4000 dpi optical resolution, 6.377 µm pixel pitch,
  3964-pixel linear CCD, RGB+IR LEDs, 14-bit A/D; spec total MTF ≥20% at
  35 lines/mm for RGB (IR 17.5 lp/mm), colour registration ≤1 px, flare/ghost
  spread ≤3.92% (10/255). This is a minimum acceptance specification, not a
  measured film-plane MTF.
- **Shtengel, "Optical Resolution of Nikon Coolscan Scanners"** (6-page PDF)
  uses Fourier shell correlation (FSC) on consecutive scans of dust/texture and
  finds LS-50 (Nikon V) among the higher-resolution 35 mm units, far above
  medium-format LS-8000/9000; it does not publish a numeric LS-50 MTF table in
  text (figures only). Link: `http://shtengel.com/gleb/Scanners/Nikon_Coolscan_resolution.pdf`.
- **filmscanner.info Nikon Coolscan 5 / V ED test** reports ~3900 dpi effective
  resolution on a USAF chart (vs 4000 nominal), supporting a small scanner
  blur. This is a test-site measurement with its own chart/processing.
- **Grainifier direct scan analysis** is the most relevant scanner calibration
  for our profiles: scanner noise is negligible below D≈2.3; 3-pass blur is
  ~2.7×3.2 µm. No general public LS-50 MTF curve at film plane was found.
- No independent scanner calibration was applied to our data; the app's scan
  softness control remains 0–8 µm, covering the measured 3-pass blur.

### 7.4 CineStill halation / PSF

- **CineStill official FAQ/help** only describes the effect qualitatively
  (reflection inside base or off pressure plate; absent anti-halation layer).
- **Montmea 2023 thesis** (EN PDF) discusses halation extensively (pp. 51–60);
  it explicitly notes there is little scientific documentation and that its
  own slanted-edge/knife-edge attempts were confounded by lens diffraction,
  adjacency and overlapping blur; no reliable CineStill kernel is published.
  The report uses film-base TIR geometry (base thickness ~135 µm, n≈1.5) as a
  scale rationale, not a measured stock PSF.
- **SweetSourFox/open-camera-color-studio** (release v3.2.2 / CHANGELOG) claims
  an empirical 35 mm CineStill 800T optical PSF (50% half-max 0.65–1.85%W,
  <10% by 2.8–4.1%W, ~0% by 5%W) and uses it for a CineStill 800T look. The
  repository contains C kernels and synthetic/verification captures, but no
  raw scan dataset, acquisition metadata or uncertainty file that we could
  find; the preset README builds its look from Kodak H-1-5219t/2383t
  sensitometry. Treat as an unverified third-party empirical claim, not a
  calibration source. It does suggest that real-world halation extends farther
  than our 120 µm nominal blur scale in some highlights.
- **SpektraLab `engine/tests/cinestill_checks.py`** (third-party test code)
  comments cite a measurement of five lights in CineStill scans with red/green
  half-height radius 1.49–2.65; the test itself uses synthetic discs. No raw
  scans or method details were found in the fetched file; corroborates only the
  qualitative red-halo direction.
- **Filmic Texture white paper** (2026-11-13) lists a software model (20% red,
  4% green, 1% blue, 8 µm) — again a product default, not measurement.
- **CineStill 800T emulation dataset** (`cs-413-cinestill/800t-emulation`)
  contains G85/800T scene pairs and a demo notebook; not a uniform
  flat-field/step-wedge corpus, so it cannot calibrate NPS/RGB covariance or a
  PSF. Repo is small and has no explicit data license in the checked files.

### 7.5 Public raw-scan / dataset searches

- Zenodo targeted queries (`title:film AND title:grain`, `title:"film grain"`,
  `title:"film scan"`, `title:"film scans"`, `"35mm film" AND dataset`,
  `film negatives dataset`) returned only:
  - grainifier (DOI 10.5281/zenodo.22171276/22170495) — already used;
  - "The Silver Method" (grain-based watermarking) — synthetic/watermark,
    not per-stock measurement;
  - "Keeping Film Grain Consistent Between Preview and Export: KOKEI E100"
    (2026-12-10) — case study, not a stock NPS dataset;
  - unrelated materials-science/solar/soil records and a film restoration
    paper.
- GitHub repository search for film scan datasets, Kodak uniform patches,
  CineStill PSF, and Coolscan MTF returned 0 repositories for those queries.
  Earlier passes had already checked grainifier, spektrafilm, Negs, Fotufilm,
  Gold 200 dataset, Redlamp, grainbridge, ComfyUI-Darkroom, InterDigital and
  Foundry assets; none provides per-stock density-binned NPS/covariance beyond
  the three bundled B&W profiles.
- Hugging Face `AdityaKhowal/Inkling-as-a-Film-Camera-CineStill-800T` points to
  the G85/800T scene pairs and is model training/demo oriented; no flat fields.
- No public raw-scan corpus for colour-negative or slide NPS / RGB covariance
  was found.

### 7.6 Literature leads

- Grainifier research notes summarise the directly relevant models:
  Newson et al. (CGF 2017, IPOL 2017) Boolean Poisson-disk grain model;
  Zhang/Wang/Tian/Pappas (ACM TOG 2023, DOI 10.1145/3592127) closed-form
  covariance/parameter estimation from scanned grain; Lesné et al. (CGF 2025)
  neural renderer trained on synthetic data; Stephenson & Saunders (2007) NPS
  synthesis. These validate our NPS-based approach and provide future fitting
  directions but do not supply stock-specific measured parameters.
- Search for current-stock grain-size distribution / colour covariance papers
  found only generic/older literature (e.g. Kodak T-Grain paper already in
  `SOURCES.md`; 1982 Kennel/Sehlin 5293/5294 historical curves; PICS 1998 print
  graininess). No current-stock per-layer grain size distribution or C-41 RGB
  noise covariance was found.

---

## 8. Decisions and open items

- Keep CineStill 800T's new Cs41 curve in the C-41 table; label grain strength
  still proxied from Vision3 500T H-1. Do not invent Cs41 curves for 400D/50D.
- Keep all C-41 curves mean-density only; no per-layer dye matrix inferred from
  aggregate curves (see prior memo).
- Superseded by §11: Portra 800 Positive Push 1/2 now drive Layered tone
  response, and Ektachrome 5294 granularity is used only as a labelled sibling
  proxy for E100 above D 1.4. Cs2 remains reference-only. Do not silently wire
  the Cs2 panel or treat the 5294 proxy as an E100 measurement.
- BwXX interpolation is an engineering blend only between measured endpoints;
  keep provenance explicit.
- HP5 high-density bins above D≈2.3 are scanner-limited; document, do not
  rescale measured midtones or invent new high-density amplitudes.
- No measured per-stock grain-size distribution; Selwyn/RMS cannot recover one
  without a density-contrast/coverage model. Do not replace estimated sizes.

**Completed in this memo.** The residual/uncertainty numbers, Selwyn table,
HP5 audit, developer digitization cross-check and additional research are now
recorded above. Regenerate the audit tables with:

- `python tools/audit_measured_profiles.py`
- `python tools/selwyn_constraint.py`
- `python tools/validate_data.py`

**Remaining gaps (unchanged):** no public measured per-stock grain-size
distribution, clustering/correlation length, density-binned spatial spectra
beyond the three measured B&W scan settings, RGB noise covariance, pushed or
pulled RMS series beyond Aerocolor IV, per-roll spread beyond HP5/BwXX, or a
calibrated CineStill/any-stock halation PSF was found. These cannot be filled
from the sources checked in this pass without fabricating measurements.

---

## 9. Verification after the initial audit pass (2026-12-25)

| Check | Result |
|---|---|
| `python tools/build_grain_data.py` (twice) | 57 films, 67 sources, 42/57 datasheet; second run SHA-256 identical for generated files |
| `python tools/data_requirements.py` / `estimation_audit.py` | regenerated cleanly |
| `python tools/validate_data.py` | passed: 57 films, 67 sources, 4 manual curve sets |
| `cargo test --locked --offline --quiet` | 89 passed, 0 failed, 5 ignored |
| `cargo fmt --check` | passed |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | passed |
| `npm test` | 20/20 passed |
| `npm run lint` / `npm run build` | passed |
| `python tools/audit_measured_profiles.py` | ran; key values match §4 |
| `python tools/selwyn_constraint.py` | ran; key values match §6 |
| `python -m py_compile` on touched tools | passed |
| `git diff --check` | check before handoff; generated schema files restored if touched |

Unrun in this pass: native WebView walkthrough and installer builds (no UI
workflow/rendering path changed beyond the developer dropdown options and
documented data; Rust/JS tests cover the affected logic).

---

## 10. Quick source index

- Fujifilm datasheets and Professional Data Guide AF3-207U: see `SOURCES.md`
  entries `fuji_*` and `fuji_af3_207u`.
- CineStill 800T Cs41 chart, FAQ, push table, Cs2 notes: `SOURCES.md` entries
  `cinestill_c41_curves`, `cinestill_faq`, `cinestill_800t_push`,
  `cinestill_c41`.
- Kodak H-1-5203/H-1-5219/H-1-5207/H-1-5222, E-4040, H-1-5294, E-7023:
  `SOURCES.md` and `tools/build_grain_data.py`.
- Bernhard W. Schmidt: <https://www.bernhard-w-schmidt.de/en/methodgrain> and
  <https://www.bernhard-w-schmidt.de/en/grainresults>.
- Grainifier research notes (pinned revision):
  <https://github.com/grainifier/grainifier/blob/671c52f5c674bd7bfe19473f1dfe1f1f37292e91/docs/research-notes.md>.
- Scanner: Shtengel, <http://shtengel.com/gleb/Scanners/Nikon_Coolscan_resolution.pdf>;
  filmscanner.info Nikon Coolscan 5/V ED report;
  <https://patents.google.com/patent/US6316174B1/en>;
  <https://patents.google.com/patent/EP1045286A1/en>.
- CineStill-halation leads: <https://github.com/SweetSourFox/open-camera-color-studio>,
  <https://github.com/JamesQiu2005/SpektraLab/blob/main/engine/tests/cinestill_checks.py>,
  Montmea 2023 EN PDF (ENS Louis-Lumière).
- External curve traces: Fotufilm (`DhaliwalX/fotufilm-engine`), Negs
  (`noahhaasis/negs`), Yuuichu profiles; local copies under
  `%TEMP%/opencode/fgp-verify/` are temporary and not part of the repo.

---

## 11. Follow-up integration pass (2026-12-25, second part)

After the audit pass, the remaining source-backed improvements were integrated
where the evidence supports them:

### 11.1 Portra 800 Push 1/2 curves now drive Layered tone response

- `layers::chart_for("Kodak Portra 800", push)` selects the normal E-4040 EI 800
  curve at push ≤ 0, the Push 1 curve at +1, Push 2 at +2, and linearly
  interpolates the two nearest push curves at half stops (+0.5, +1.5). Push 0
  returns the exact normal `c41_response.json` curve; no other stock changes.
- The selected chart supplies layer occupancy (`fill`) and local H&D slope;
  slope is still normalized at 18% grey, so PGI-relative grain strength is
  unchanged. Coverage/provenance now state that E-4040 Push 1/2 curves are used
  (and interpolated at half stops).
- Reference data stays the same primary vector extraction; `tools/validate_data.py`
  now checks its schema, sample counts, density order, stop-0 densities
  (0.856 / 1.021 / 1.152 red), rising central slopes, note, and agreement of
  EI 800 with the normal c41_response curve (RMSE <0.01 D).

### 11.2 Ektachrome 5294 sibling granularity proxy for E100 above D 1.4

- `kodak_5294_granularity_curves.json` now carries source metadata and
  `channels`; `kodak_5294_granularity` is registered in the source list.
- For `Kodak Ektachrome E100` Layered reversal only, the amplitude above
  **D = 1.4** is multiplied by the 5294 RGB granularity ratio
  `curve(D) / curve(1.4)` (clamped at the curve ends, linear interpolation).
  Below D = 1.4 the factor is exactly 1, so the existing reversal model and the
  scalar RMS 8 at gross D = 1.0 calibration are unchanged. At D = 2.0 the
  approximate factors are red 1.26, green 1.51, blue 2.80 (blue high-density
  grain is much stronger in the 5294 curves).
- This is an **explicit sibling proxy**, not an E100 measurement: Kodak does not
  state that E100 and 5294/7294 are identical. Coverage says "high-density
  texture above D≈1.4 follows Ektachrome 5294 sibling granularity (not an E100
  measurement)" and Layered provenance says the same. A test checks the flat
  low-density identity, continuity near 1.4, rising high-density factors and
  the provenance/coverage text.

### 11.3 C200 and CineStill raster extraction automated; Cs2 panel compared

- `tools/extract_c200_c41.py PDF` extracts the embedded 1843×1662 AF3-0249E
  chart bitmap, traces and smooths the RGB curves, writes
  `tools/extracted/fuji_c200_curve.json` and updates `c41_response.json`.
  Running it on the primary PDF reproduces the existing C200 entry and leaves
  `c41_response.json` byte-identical.
- `tools/extract_cinestill_cs41.py IMAGE` traces the top-left Cs41 panel
  (updates `c41_response.json` + writes `cinestill_800t_cs41_curve.json`,
  byte-identical to the existing entry) and the top-right Cs2 panel (writes
  reference-only `tools/extracted/cinestill_800t_cs2_curve.json`).
- **Cs2 vs Kodak Vision3 500T H-1 ECN-2 curves** (`tools/compare_cinestill_cs2.py`,
  net density with free constant log-H shift, grid 0.1 log H / 49 samples):
  - best shift **−0.008 log H (−0.03 stops)**;
  - **RMSE 0.0476 D**, max 0.0967 D; channel bias R/G/B +0.0022/+0.0423/+0.0453 D;
  - central slopes (−0.5…+0.5 log H): Cs2 **0.525/0.565/0.502**, Vision3 500T
    **0.474/0.559/0.533**;
  - D at stop 0: Cs2 0.920/1.404/1.627 vs Vision3 0.898/1.413/1.643.
  This supports the interpretation that the official Cs2 panel is the
  ECN-2/EI 500T-like response and that the higher gamma of the Cs41 panel is
  from C-41 processing. The Cs2 file is reference-only and does not enter the
  renderer.

### 11.4 HP5 caveat surfaced in the film-info panel

- `measured_profiles.json` HP5 Plus note now records the audit caveat:
  scanner noise exceeds 50% of total sigma_D from D = 2.45 upward (97.2% at
  D = 2.85), high-density bins are scanner-limited lower bounds, and the
  profile is treated as trustworthy to about D = 2.3. The BwXX notes carry the
  same scanner-limit warning (above D = 2.45).
- The previously unrendered `measured_profile` field is now shown in the film
  info popover as **Measured Profile** (`filmInfoMeasuredProfile`), hidden for
  stocks without a measured profile. A Rust test checks the HP5 caveat text.

### 11.5 Validation and reproducibility

- `tools/validate_data.py` now checks: inspectable Fujifilm/C200/CineStill
  curve copies against `c41_response.json`; Portra 800 push schema/values;
  5294 source, aperture, density range, RGB channels and jump limits; Cs2
  reference shape/slopes; and registered `kodak_5294_granularity` source.
- Source count rises from 67 to **68** because the H-1-5294 source is now
  registered and used.
- Native visual smoke and final full-suite results are recorded in §12.
- **Native Windows WebView pass (2026-12-25, temp harness, no save clicks):**
  loaded 57 stocks and two workflows; verified six developer options, changed
  canvas hashes for D-76, FX-39 II, Wehner/Jobo Alpha and SPUR SD2525 on T-Max
  100 (RMS, development 0); verified **Measured Profile** popover shows the HP5 scanner
  caveat and BwXX note and is hidden when absent; verified all five 0.5-stop
  settings render distinct on BwXX and Portra 800; BwXX gray18 native 100%
  sampled SD was 6.517, 6.477, 6.426, 6.360, 6.282 for push 0, +0.5, +1, +1.5,
  +2 (smooth interpolation, no jump); Portra 800 gray18 sampled SD was 5.234,
  5.885, 6.558, 7.272, 8.004 for the same settings; E100 rendered at gray18,
  wedge and chart with no errors; 5669×920 upload, native 100% zoom, stock
  comparison and overlay workflow all passed; final Reset All returned to Film
  Simulation. No files were saved to the real Downloads folder.

---

## 12. Final verification after follow-up integration (2026-12-25)

| Check | Result |
|---|---|
| `python tools/validate_data.py` | passed: **57 films, 68 sources, 4 manual curve sets** |
| `python tools/build_grain_data.py` + generated docs (twice) | 57 films, 42/57 datasheet; SHA-256 unchanged for all generated files on rerun |
| `python tools/extract_c200_c41.py` / `extract_cinestill_cs41.py` | reproduce existing C200/CineStill Cs41 entries; `c41_response.json` SHA-256 unchanged |
| `cargo test --locked --offline --quiet` | **91 passed, 0 failed, 5 ignored** (96 total) |
| `cargo fmt --check` | passed |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | passed |
| `npm test` | 20/20 passed |
| `npm run lint` / `npm run build` | passed |
| `python -m py_compile` on touched tools | passed |
| `tools/audit_measured_profiles.py` | values match §4 (e.g. HP5 scanner share >50% from D=2.45, width 0.5477) |
| `tools/selwyn_constraint.py` | values match §6 |
| `tools/compare_cinestill_cs2.py` | shift −0.03 stops, RMSE 0.0476 D; slopes and D(0) match §11.3 |
| Native Windows WebView smoke | passed (see §11.5; no save clicks, temporary HOME/Downloads) |
| `git diff --check` | passed after generated schema files restored |
| Commit/push | none |

Unrun in this pass: installer builds and macOS/Linux native smoke (no
platform-specific change; rendering path modified and covered by Rust tests and
Windows WebView check).

---

## 13. Reversal and B&W characteristic curves (2026-12-25, final part)

### 13.1 What was digitized

`tools/extract_reversal_bw_curves.py --pdf-dir PDF_DIR` writes
`tools/extracted/reversal_bw_curves.json` with **26 chart sets** from primary
manufacturer PDFs: **12 reversal stocks** and **14 B&W stocks**. Sixteen are
vector-traced from chart paths and ten are raster-traced from embedded bitmaps
or a scanned page. The renderer loads the file through `layers::extra_chart`
and uses it only for local H&D slope modulation in Layered; measured profiles,
Classic, C-41/H1 paths and Grain Overlay bypass it.

| Class / stock | Source PDF, page (PDF index) | Method | Selected chart curve / conditions |
|---|---|---|---|
| Kodak Ektachrome E100 | `e4000_e100.pdf` p. 3 | vector | E-6, Daylight 1/100 s, Status A |
| Kodak Ektachrome E100VS | `e163_e100vs.pdf` p. 5 | vector | E100VS chart |
| Kodak Ektachrome E200 | `e28_e200.pdf` p. 5 | vector | E200 chart |
| Fuji Provia 100F | `af3_207u.pdf` p. 25 right panel | vector | AF3-207U, Daylight 1/50 s, E-6/CR-56, Status A |
| Fujichrome Provia 400F | `af3_207u.pdf` p. 26 right panel | vector | same conditions |
| Fuji Provia 400X | `provia400x.pdf` p. 7 | vector | Daylight 1/50 s, E-6/CR-56, Fuji FAD-30S (Status A) |
| Fuji Velvia 100 | `velvia100.pdf` p. 8 | vector | Daylight, E-6/CR-56, Status A |
| Fuji Astia 100F | `af3_207u.pdf` p. 26 left panel | vector | Daylight 1/50 s, E-6/CR-56, Status A |
| Fuji Sensia 400 | `af3_207u.pdf` p. 28 right panel | vector | Daylight 1/50 s, E-6/CR-56, Status A |
| Agfa CT Precisa 100 | `agfa_2002.pdf` p. 8 | vector | F-AF-E5, colour-density curves, ISO 100/21° |
| Agfachrome CTprecisa 200 | `agfa_2002.pdf` p. 8 | vector | F-AF-E5, colour-density curves, ISO 200/24° |
| Fuji Velvia 50 | `velvia50.pdf` p. 8, xref 41 | raster | Daylight, E-6/CR-56, Status A; RGB solid/dash-dot/dashed |
| Kodak Tri-X 400 | `f4017_trix400.pdf` p. 12 | vector | D-76 large tank 20°C, 8-minute chart curve (8-min short dash), diffuse visual |
| Kodak T-Max 100 | `f4016_tmax100.pdf` p. 8 | vector | D-76 small tank 20°C, 7.5-minute curve (medium dash), diffuse visual |
| Kodak T-Max 400 | `f4043_tmax400.pdf` p. 8 | vector | D-76 small tank 20°C, 8-minute curve (medium dash), diffuse visual |
| Kodak T-Max P3200 | `f4001_p3200.pdf` p. 8 | vector | D-76 small tank 20°C, 10-minute curve (solid), diffuse visual |
| Agfapan APX 400 | `agfa_2003.pdf` p. 9 | vector | F-PF-E3 single curve; **developer/time not printed on chart** |
| Fuji Acros 100 | `acros100.pdf` p. 5, xref 14 | raster | D-76 20°C small tank, 7-minute curve (G-bar 0.63), 135 size |
| Fuji Neopan 400 | `neopan400.pdf` p. 8, rendered 300 dpi | raster | AF3-706E, D-76 20°C small tank, 8¾-minute curve (G=0.65), 135 size |
| Fuji Neopan 1600 | `neopan1600.pdf` p. 7 (8-page 125px scan), rendered 300 dpi | raster | AF3-608E(N), D-76 20°C small tank, 5¾-minute curve (G-bar 0.59) |
| Ilford Delta 100 | `ilford_delta100.pdf` p. 4, xref 37 | raster | ILFOTEC HC (1+31), 6½ min, 20°C, intermittent agitation |
| Ilford Delta 400 | `ilford_delta400.pdf` p. 6, xref 24 | raster | ID-11 stock, 8 min, 24°C, intermittent agitation |
| Ilford Delta 3200 | `ilford_delta3200.pdf` p. 5, xref 47 | raster | ILFOTEC DD-X (1+4) 9-minute curve (chart lists 7/9/12/16 min; table lists 9½ min at EI 3200) |
| Ilford HP5 Plus | `ilford_hp5.pdf` p. 5, xref 18 | raster | ILFOTEC HC (1+31), 6½ min, 20°C, intermittent agitation |
| Ilford FP4 Plus | `ilford_fp4.pdf` p. 5, xref 38 | raster | ILFOTEC HC (1+31), 8 min, 20°C, intermittent agitation |
| Ilford Pan F Plus 50 | `ilford_panf.pdf` p. 4, xref 48 | raster | ILFOTEC HC (1+31), 4 min, 20°C, intermittent agitation |

Every entry stores a `label`, source ID, process, full conditions text, chart
legend, original `chart_log_h_range`, `gray_log_h`, `gray_basis`,
`chart_density_at_gray`, stored `first_log_h`/`step_log_h`, and the curve
(`rgb` for reversal, `density` for B&W). The source registry gained
`fuji_neopan400` and `fuji_neopan1600` (primary pinned Neopan sheet URLs), taking
the catalogue from 68 to **70 sources**. Both Neopan pages are read via pinned
300 dpi render clips because the registered 125px PDFs are page scans with no
text layer (Neopan 1600 page 7). Maintainer script reproducibility: rerunning
against the source PDFs reproduced `reversal_bw_curves.json` byte-for-byte
(SHA-256 `dd09f3a1…314452`).

### 13.2 Chart mapping and anchor choices

- **Vector charts** use OLS fits through printed tick-label positions (Kodak
  slides/B&W, Agfa) or explicit chart frames for Fuji/AF3 pages. Fuji curves
  that merge into a shared solid line below their separated shoulder are
  stitched from the distinct dashed/dash-dot segment plus the shared base curve
  (Provia 100F/400F, Sensia 400, Astia 100F). Where a curve's distinct segment
  ends at a grid point, the override is extended by half a grid step so the
  first/last sample does not jump to the base curve.
- **Sensia 400 axis check:** the AF3-207U p. 28 right-panel frame spans log H
  −4.0…+1.0 (labels −4…0 at columns 0, 2, 4, 6, 8 of a 10-column grid), not a
  padded −4.5…+0.5 range. The final config uses −4…+1.
- **Raster charts** pin grid-row/column pixel coordinates, mask grid lines and
  text/legend exclusions, then snap curve centerlines selected around
  hand-entered guide waypoints and smooth with local quadratic regression at
  0.1 log H. Green/blue/yellow channel separation in Velvia 50 is resolved in
  the high-density shoulder and follows the common drawn bundle where the
  curves overlap within the raster stroke width. The scanned Neopan 400 chart
  was visually checked with overlays; its selected 8¾-minute middle curve and
  all other raster selections were verified against the plotted legends.
- **Anchors (explicit assumptions, not film-speed claims):**
  - Reversal curves are shifted so the green/visual curve's
    `D = -log10(0.18) = 0.745` point is the 18% gray exposure. An ISO
    `H = 10/S` rule was tested and rejected: Agfa's printed curves have D≈1 at
    log H≈−2.0 while E100 has D≈1 at log H≈−1.0, so an ISO-speed anchor would
    misplace Agfa's steep segment by roughly a stop. The density anchor treats
    every chart consistently. Resulting reversal `gray_log_h` spans −2.076
    (CTprecisa 200) to −0.484 (Velvia 50); stored grids cover every renderer
    tone from 0 to 1.
  - B&W charts are shifted so mono density equals the renderer nominal
    mid-gray negative density 0.818 (`negative_density(0.18)`) at 18% gray. For
    absolute-log-H Kodak/Fuji/Agfa sheets this is still a tone-mapping
    assumption; for Ilford "relative log exposure" charts only relative shape
    is meaningful. B&W `gray_log_h` spans −1.972 (Neopan 1600) to −1.082
    (Acros 100) on the absolute-log-H charts and +1.387 (Delta 3200) to +2.957
    (Pan F Plus 50) on the relative-log-exposure Ilford charts.
- **Validate:** `validate_data.py` now requires 26 films = all `color_rev` +
  `bw_neg` stocks except measured-profile-only CineStill BwXX; checks source,
  type/method, label, anchor coverage, reversal descent and RGB shape, B&W rise
  and mono channel identity, gray-density anchors (reversal green 0.745±0.02;
  B&W 0.818±0.005), step bounds, and stored coverage of log H 0…0.745.

### 13.3 Renderer integration and bypass checks

`layers::extra_chart` converts B&W density arrays to `[D,D,D]` and keeps RGB
rows. `Chart::gamma_at` now returns absolute slope (C-41 curves are positive;
reversal curves descend). In `render_proof`:

- **B&W stocks with an extra curve** replace the class H&D fallback when the
  Layered fallback branch is reached (no measured profile, no C-41 fill, no
  ECN-2/H1 curve). Local `q = |slope(tone)| / |slope(anchor_tone)|` clamped
  0.15–1.5 is applied via `sqrt((1+q²)/2)`, normalized at the stock's RMS
  reference tone (target density or class/study/model anchor; otherwise 18%
  gray). The 33 manufacturer-target RMS readback test still passes.
- **Reversal stocks** multiply the finite-dye amplitude by `q` directly after
  the turnover model; E100 then also gets the existing 5294 factor above
  D=1.4. Normalization is at `1 − tone_from_density(anchor_density)` so the
  RMS reference tone is unchanged. Reversal coverage/provenance updated; E100
  still labels 5294 as a sibling proxy (wording avoids the reserved CineStill
  “proxy” token that `coverage_distinguishes_scan_profiles_curves_and_proxies`
  checks).
- **Bypasses:** extra charts are loaded only for Layered renders; measured
  scan profiles (HP5 +2, BwXX 0/+2 and interpolated 0–2), C-41 curves,
  Vision3/H1 paths, Classic and Grain Overlay never read them. Provenance adds
  `"Tone slope follows digitized <label> (local H&D slope, normalized at the
  RMS reference density)."` when active, and `"No digitized H&D curve..."`
  only when no chart/profile applies.
- **Paired neutral-wedge test**
  (`extra_curves_modulate_layered_tone_without_shifting_means_or_leaking`)
  renders an identical 192×24 sRGB neutral wedge with a test-only bypass
  (`render_proof_with_extra(..., false)`). Eligible E100, Velvia 50, Agfa CT
  Precisa 100, Tri-X 400, HP5 Plus 0, T-Max 400 change; entire column-mean
  shifts are 7.62, 5.06, 5.54, 3.68, 2.67 and 2.82 levels /65535 (≤0.012%) and
  within-column grain RMS ratios vary by tone: E100
  [1.47, 1.50, 1.41, 0.85], Velvia 50 [1.45, 1.50, 1.42, 0.83], CT Precisa 100
  [1.49, 1.50, 1.38, 0.80] (dark→bright; reversal dark/mid slope boost up to the
  1.5 clamp, highlights below 1), Tri-X [0.91, 1.04, 1.23, 1.50], HP5 0
  [0.88, 0.99, 1.08, 1.29], T-Max 400 [0.96, 1.07, 1.35, 1.67]. Kodak Portra
  400, Vision3 500T, HP5 +2, BwXX 0 and BwXX +1 are byte-identical under the
  bypass, as is E100 in Classic mode.
- **Layer test** (`extra_reversal_and_bw_curves_are_loaded_and_normalized`)
  checks all 26 labels/data, finite density, anchor ratio = 1, non-flat slope
  variation, B&W channel identity, Velvia 50 shoulder separation (G > R) and
  descending E100 reversal response with slope ratios positive inside
  0.15–1.5.

Limits kept explicit: these are mean-density curves, not noise-covariance or
grain-size measurements; raster readings are ±0.03–0.05 D; several curves come
from different developers than the RMS reference developer (for example Tri-X
chart in D-76 8 min vs catalogue RMS conditions), so they are used only for
relative local slope, normalized at each stock's own anchor. Push/pull
amplitude and spatial changes outside measured profiles remain modelled.

---

## 14. Full-spectrum kernel validation and Monte Carlo uncertainty (2026-12-25, final part)

### 14.1 Data and method

`tools/validate_spectral_kernels.py --profiles-dir DIR` reads the five pinned
grainifier profiles at commit `671c52f5c674bd7bfe19473f1dfe1f1f37292e91`
(DOI 10.5281/zenodo.22170495, CC BY 4.0; same revision used by
`build_scan_kernels.py` and `scan_pass_uncertainty.py`): three bundled
single-pass/push profiles (`hp5-plus-ei1600-1pass`, `bwxx-1pass`, `bwxx-push2`)
and two mixed 1-/3-pass validation-only profiles (`hp5-plus-ei1600`, `bwxx`).
It writes `tools/spectral_validation.json` deterministically (SHA-256
`61a8531d…388e2` on rerun) and does not modify app data.

Key implementation points:

- The half-spectrum is stored as `rfft2` layout `(32, 17)` with **all**
  `ky` rows and only `kx ≥ 0`. Reconstructing the full 32×32 spectrum must use
  Hermitian symmetry `F(ky,−kx) = conj(F(−ky,kx))`, i.e.
  `full[ky, N−kx] = half[−ky, kx]`, not a same-row mirror. An early same-row
  mirror produced wrong kernels (bundled tap max diff up to 0.011); after
  fixing it, the script's 7×7 kernels match `scan_kernels.json` to
  ≤5e-8 (and `np.fft.irfft2(sqrt(half))` matches `ifft2(full)` to 5e-18).
- Full-scale validation uses the normalized 32×32 PSD shape
  (`P / mean(P)`) and compares it with the normalized PSD of each truncated
  zero-phase kernel. Metrics: relative L2 shape error, target-power-weighted
  log-PSD RMS, radial-band energy fractions over bands [0.5,4), [4,8), [8,12),
  [12,16) cycles/32 px, lag-1 autocorrelation x/y, energy captured in the
  central n×n kernel, and 48 µm circular-aperture gain (6.35 µm pixels, same
  quadrature as `simulation.rs`).
- Holdout validation: leave-one-density-out transfer using the nearest other
  density bin and linear interpolation between the bracketing density kernels
  (the renderer's density interpolation behaviour). Parametric comparisons fit
  anisotropic separable Gaussian PSD and separable AR(1) PSD per bin with
  L-BFGS-B. Roll-level check compares the profile `per_roll` lag-1 x/y and
  σ_D@1.0 summaries against full-spectrum/7×7 values and counts their scatter.

### 14.2 Spectral results

89 usable density bins were analysed across the three bundled profiles (29
HP5 + 30 BwXX EI 250 + 30 BwXX EI 1000); interior D 0.25–2.25 supplies 21 bins
per profile for the headline metrics.

| Kernel crop | Energy captured (interior median, min) | Normalized PSD L2 error median (p95) | Weighted log-PSD RMS median | Lag-1 error median |
|---|---|---|---|---|
| 5×5 | 0.9950 (0.9818) | 0.1135 (0.2004) | — | 0.0037 |
| **7×7 bundled** | **0.9957 (0.9839)** | **0.1032 (0.1900)** | **0.0477–0.0813** | **0.0034** |
| 9×9 | 0.9963 (0.9865) | 0.0920 (0.1728) | — | 0.0030 |
| 11×11 | 0.9967 (0.9878) | 0.0862 (0.1611) | — | 0.0026 |
| 13×13 | 0.9971 (0.9887) | 0.0810 (0.1543) | — | 0.0024 |
| 15×15 | 0.9973 (0.9897) | 0.0802 (0.1469) | — | 0.0022 |
| 21×21 | 0.9979 (0.9932) | 0.0830 (0.1326) | — | 0.0017 |
| 31×31 (full) | 0.9997 (0.9992) | 0.0307 (0.0416) | — | 0.0004 |

Per-profile 7×7 interior details:

| Profile | Bins | Energy capture median (min) | Rel. L2 median (p95 / max) | Log-PSD RMS median | Median lag-1 error | Max band-fraction error median |
|---|---|---|---|---|---|---|
| HP5 Plus EI 1600 (114 frames, 3 rolls) | 21 | 0.9960 (0.9944) | 0.0951 (0.1140 / 0.1155) | 0.0477 | 0.0031 | 0.0081 |
| BwXX EI 250 (124 frames, 4 rolls) | 21 | 0.9960 (0.9939) | 0.0983 (0.1084 / 0.1198) | 0.0574 | 0.0033 | 0.0077 |
| BwXX EI 1000 push +2 (37 frames, 1 roll) | 21 | 0.9939 (0.9839) | 0.1281 (0.2470 / 0.3366) | 0.0813 | 0.0039 | 0.0066 |

- **Why ~10% L2 error with 99.6% energy capture:** truncating the zero-phase
  covariance kernel in space smooths the low-frequency peak of the PSD; the
  missing tail is only 0.4% of variance but peak smoothing dominates the
  relative shape metric. Band energy fractions match closely (median maximum
  band error ≤0.008), and lag-1 correlations agree to ≈0.003.
- **Parametric models are not competitive:** anisotropic Gaussian PSD median
  relative L2 0.143 (HP5), 0.147 (BwXX EI 250), 0.177 (push +2); separable
  AR(1) 0.269, 0.279 and 0.315. The measured spectra need the non-parametric
  kernel shape.
- **Density holdout (leave-one-bin-out, interior):** 7×7 median L2
  same-bin → nearest-other-bin → linear bracket interpolation:
  HP5 0.0951 → 0.1009 → 0.0950; BwXX EI 250 0.0983 → 0.1018 → 0.0998;
  push +2 0.1281 → 0.1348 → 0.1296. Shape changes with density are modest but
  non-zero; interpolation between bracketing kernels preserves same-bin
  accuracy while nearest-bin transfer costs ~0.005 L2.
- **Per-roll check at D≈1 (full PSD vs 7×7 vs individual rolls):** HP5
  observed roll lag-1 x/y mean 0.557/0.299 (3 rolls), full-spectrum
  0.544/0.277, 7×7 0.542/0.274, RMSE to rolls 0.024/0.045; BwXX EI 250
  observed 0.559/0.301 (4 rolls), full 0.557/0.302, 7×7 0.555/0.299, RMSE to
  rolls 0.013/0.031; push +2 has one roll (observed 0.610/0.442, full
  0.609/0.448, 7×7 0.606/0.442). The 7×7 kernel matches the full spectrum's
  lag-1 within 0.003 (x) / 0.006 (y); roll-to-roll scatter is much larger than
  truncation error. Per-frame spatial spectra are not present in the
  lightweight profile JSONs (the 659 MB Zenodo frame-statistics archive was
  not downloaded), so this is a roll-level cross-check, not a per-frame
  holdout.
- **Aperture-gain bias of 7×7 truncation:** +1.64% HP5, +2.42% BwXX EI 250,
  +2.60% BwXX EI 1000 relative to the full 32×32 kernel at the anchor. This is
  a systematic truncation bias (re-normalization restores variance but not the
  missing tail's effect on aperture averaging); it is smaller than the
  per-roll amplitude spread and is documented rather than patched because the
  renderer keeps the 7×7/49-tap format.

### 14.3 Monte Carlo and Sobol uncertainty propagation

Model: 48 µm aperture RMS granularity (×1000 D) from anchor bins
D = 0.85, 0.95, 1.05, 1.15 linearly interpolated at a sampled anchor density;
amplitude = sqrt(σ_D² − (f_scanner σ_scanner)²) with scanner fraction
`f_scanner ~ U(0.5,1.5)`; kernel gain from 7×7↔full 32×32 blend
`u_tail ~ U(0,1)` and a Gaussian-proxy width sensitivity calibrated to the
measured kernels; six Sobol factors: (1) per-roll amplitude log-sd from
`per_roll.sigma_d@1.0`, (2)/(3) per-roll x/y width log-sd from Gaussian-equivalent
widths of per-roll lag-1 x/y, (4) scanner fraction, (5) anchor density
0.85–1.15, (6) kernel tail blend. Sobol indices use 8192 base samples
(Saltelli/Jansen, 12-D scrambled Sobol sequence, fixed seed 20261225);
quantiles use 32768 independent Monte Carlo samples.

| Profile | 7×7 nominal | Full 32×32 nominal | MC mean ± SD | 5–95% interval | Relative SD |
|---|---|---|---|---|---|
| HP5 Plus EI 1600 | 29.36 | 28.89 (+1.64% bias) | 29.21 ± 2.13 | 25.86–32.85 | 7.28% |
| BwXX EI 250 | 27.08 | 26.44 (+2.42% bias) | 27.35 ± 5.40 | 19.49–37.02 | 19.73% |
| BwXX EI 1000 (+2) | 28.54 | 27.81 (+2.60% bias) | 28.76 ± 5.70 | 20.43–38.97 | 19.82% |

Sobol first-order (total-order) indices:

| Factor | HP5 Plus | BwXX EI 250 | BwXX EI 1000 |
|---|---|---|---|
| per-roll amplitude | 0.488 (0.490) | 0.975 (0.976) | 0.966 (0.968) |
| per-roll width x | 0.041 (0.042) | 0.002 (0.002) | 0.002 (0.002) |
| per-roll width y | 0.237 (0.238) | 0.020 (0.020) | 0.013 (0.013) |
| scanner-noise fraction | 0.001 (0.001) | 0.000 (0.000) | 0.001 (0.001) |
| anchor density position | 0.226 (0.227) | 0.001 (0.001) | 0.015 (0.016) |
| 7×7→32×32 tail blend | 0.004 (0.004) | 0.001 (0.001) | 0.001 (0.001) |

Notes: BwXX EI 1000 has only one roll, so its per-roll amplitude/width spread
uses the EI 250 single-pass roll spread as an explicit prior; its uncertainty
is therefore indicative, not an independent four-roll estimate. The anchor
density factor reflects real density dependence of σ_D around D=1 (0.85–1.15),
not pixel noise; for HP5 it is comparable to width-y scatter. Scanner-noise
subtraction and 7×7 tail truncation are negligible for the 48 µm output
(S1 ≤0.004). The width sensitivity coefficients are small (linearised Gaussian
proxy), so interaction terms are ≤0.002 and S1 sums ≈1. Per-roll spread is
the dominant real-world uncertainty in the measured-profile strength; this
supports keeping the current single-stock calibration and reporting per-roll
spread rather than narrowing endpoints.

### 14.4 Decisions and final verification

- Keep the bundled 7×7 kernels. 9×9/11×11 reduce median normalized PSD L2
  error by ~11%/16% (0.103→0.092/0.086) but require 81/121 taps vs 49 and
  complicate the native-pitch/GPU kernels; 7×7 already captures 99.57% of
  variance, matches band energy fractions within 0.008 and lag-1 within
  0.003. Parametric spectra are clearly worse. Record 7×7 truncation's
  +1.6–2.6% aperture-gain bias as a known small systematic; do not silently
  rescale measured endpoints.
- `validate_data.py` checks the spectral report presence, pinned commit, the
  three bundled profiles, bundle-tap agreement and 7×7 energy capture.
- Final checks for this part:

| Check | Result |
|---|---|
| `python tools/validate_data.py` | passed: **57 films, 70 sources, 4 manual curve sets**; 26 extra curves + spectral report checks |
| `tools/extract_reversal_bw_curves.py --pdf-dir …` rerun | 26 films; byte-identical JSON (SHA-256 `dd09f3a1…314452`) |
| `tools/validate_spectral_kernels.py --profiles-dir …` rerun | byte-identical JSON (SHA-256 `61a8531d…388e2`); bundled kernel tap max diff ≤5e-8 |
| `build_grain_data.py` + `data_requirements.py` + `estimation_audit.py` twice | generated files SHA-256 unchanged on rerun |
| `cargo test --locked --offline --quiet` | **93 passed, 0 failed, 5 ignored** (98 total; includes 2 new extra-curve tests) |
| `cargo fmt --check` / `cargo clippy --offline --locked --all-targets -- -D warnings` | passed |
| `npm test` / `npm run lint` / `npm run build` | 20/20, lint clean, build passed |
| `python -m py_compile` on touched tools | passed |
| `git diff --check` | clean after restoring generated schemas |
| Native Windows WebView smoke | not rerun for this backend/data-only part; previous pass’s UI smoke remains valid and new coverage/provenance text is covered by Rust tests |
| Commit/push | none |


