# Sourcing the five hard-to-find grain fields

Those five characteristics are **not equal** in how obtainable they are. Summary:

| Field | Already in repo? | Manufacturer datasheet? | External lookup? | Best verified route |
|---|---|---|---|---|
| Grain size (µm) | Yes — per-film estimates in `grain_data.json` / `grain_model.json` (all `estimated`) | No (only morphology, e.g. T-GRAIN) | Class-level literature ranges only | **Measure from scans** (autocorrelation / PSD) |
| Clustering | Yes — estimated in `grain_data.json` / `grain_model.json` from the unverified baseline | No | Research literature describes the statistics, no per-film numbers | **Measure from scans** (spatial statistics) |
| Per-film grain colour | Yes — `color.json` `base_grain_color` + `color_variation` (unverified) | Partly: spectral-sensitivity + characteristic curves | No per-film grain RGB published | **Derive from datasheet spectral curves / measure per-channel variance** |
| Halation radius | Text only — `fixed.json` `technical_specs.halation` (no radius) | No (CineStill does not publish one) | Physics only: bloom = light scattered in base + emulsion, order tens of µm | **Measure from scans** (highlight edge profile) |
| Push response | Partly — datasheet push/EI data extracted for 15/37 films into `grain_model.json` | **Yes** — push times/EI and grain/contrast data are in datasheets | Documented per film | **Digitise remaining datasheet push curves / measure** |

So: four of the five are not published anywhere per film and must be **measured**;
one (push response) is genuinely available from datasheets and only needs extracting.

## What we can extract from datasheets

The downloaded Kodak/Ilford/Fuji PDFs contain more usable data; push/EI tables
and single-point granularity values are already extracted for the stocks listed
in `grain_data.json`, while the following curves remain available to digitise:

- **Push processing** — Kodak F-4016/F-4017/F-4043 and the Ilford sheets list push
  development times and expose-index (EI) tables; Kodak states grain/contrast increase
  with push. This is real, per-film data.
- **Characteristic curves** — contrast/tone response per film; needed for exposure.
- **Spectral sensitivity curves** — usable to derive per-channel grain colour weights.
- **MTF curves** — sharpness; not grain but useful for edge behaviour.
- **Granularity curves** — Vision3 and Ilford publish RMS-vs-density curves (we only
  read single values where Kodak/Fuji printed a number). These can be digitised to get
  the full `granularity_curve` and the density-dependence of graininess.

Extraction of curve values needs a digitising step (ghostscript rasterise + axis
calibration + pixel tracing); the numeric tables are already extracted into
`grain_data.json`.

## How to measure the non-published fields (ground truth)

The reliable path is to measure real film. Minimal, repeatable method:

1. **Targets**: on each stock, photograph a uniform grey card / step wedge covering
   Zones I–VIII (several densities), plus a small bright point source on black for
   halation.
2. **Scan**: same scanner, fixed settings, high resolution (e.g. 4000 ppi for 35 mm),
   no sharpening/noise reduction. Record scanner MTF or use a reference target.
3. **Compute per patch** (Fourier / statistics):
   - RMS density fluctuation per channel → grain amplitude, and density-dependence
     (`granularity_curve`).
   - Autocorrelation length / power-spectral-density → **grain size** (correlation
     length in µm given the scan scale).
   - Spatial clustering statistics (pair-correlation, cluster probability) →
     **clustering**.
   - Per-channel variance ratio in a neutral patch → **grain colour**.
4. **Halation**: profile a bright highlight edge; fit the red-channel falloff to a
   Gaussian and report the sigma in µm at the film plane → **halation radius**.
5. **Push**: repeat at EI +1/+2/+3 stops; record amplitude/contrast change → **push
   response** curve.

This yields a measured value per film that can replace every `estimated` entry, and it
also validates the datasheet-derived amplitude.

## Existing baseline values

Legacy values from `fixed.json` / `color.json` / `variation.json` / `more.json`
are preserved in `grain_data.json` under `app_baseline` (confidence
`unverified`) so they can be compared and replaced, not trusted. The renderer
uses `grain_model.json` for grain size, morphology and count; historical
discrepancies that have already been resolved are archived in
[`docs/HISTORY.md`](../../docs/HISTORY.md).
