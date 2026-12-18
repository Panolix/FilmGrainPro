# FilmGrainPro History & Superseded Notes

> **Historical archive — superseded.** This document consolidates old audits,
> snapshots, planning notes and migration history from earlier FilmGrainPro
> versions. Nothing here should be read as describing the current app unless a
> section explicitly says so. For current state see [README.md](../README.md)
> and the active model documents under
> [`film-grain-generator/tools/`](../film-grain-generator/tools/).

## Pre-model data audit (snapshot)

This audit compared the app's original hand-written data (`fixed.json` /
`color.json`) against collected manufacturer values before the sourced grain
model landed. At that time the app stored no graininess metric (RMS or PGI) and
instead used an invented `grains_per_mm2` figure and a `shape` string.

| Film | Old `shape` (`fixed.json`) | Sourced morphology | Old `density_per_mm2` | Source graininess |
|---|---|---|---|---|
| Kodak Tri-X 400 | irregular | cubic | 800000 | 17 rms_diffuse |
| Kodak T-Max 100 | tabular | tabular | 1000000 | 8 rms_diffuse |
| Kodak T-Max 400 | tabular | tabular | 900000 | 10 rms_diffuse |
| Kodak Ektar 100 | irregular | tabular | 600000 | 24 pgi |
| Kodak Gold 200 | irregular | tabular | 700000 | 44 pgi |
| Kodak UltraMax 400 | irregular | tabular | 800000 | 46 pgi |
| Kodak Portra 160 | irregular | tabular | 500000 | 28 pgi |
| Kodak Portra 400 | irregular | tabular | 600000 | 37 pgi |
| Kodak Portra 800 | irregular | tabular | 800000 | 48 pgi |
| Kodak Ektachrome E100 | T-grain | tabular | 500000 | 8 rms_diffuse |
| Kodak Vision3 500T | tabular | tabular | 900000 | 7 rms_diffuse |
| Kodak Vision3 50D | tabular | tabular | 700000 | 6 rms_diffuse |
| Kodak Vision3 250D | tabular | tabular | 800000 | 6.5 rms_diffuse |
| CineStill 400D | tabular | tabular | 800000 | 6.5 rms_diffuse |
| Fuji Acros 100 | Sigma grain | sigma | 950000 | 7 rms_diffuse |
| Fuji Neopan 400 | Sigma grain | cubic | 800000 | 12 rms_diffuse |
| Fuji Neopan 1600 | Sigma grain | cubic | 900000 | 18 rms_diffuse |
| Fuji Pro 160S | irregular | sigma | 550000 | 3 rms_diffuse |
| Fuji Pro 400H | irregular | sigma | 650000 | 4 rms_diffuse |
| Fuji Superia 400 | irregular | sigma | 750000 | 4 rms_diffuse |
| Fuji C200 | irregular | sigma | 650000 | 4 rms_diffuse |
| Fuji Natura 1600 | irregular | sigma | 900000 | 6 rms_diffuse |
| Fuji Velvia 50 | T-grain | tabular | 600000 | 9 rms_diffuse |
| Fuji Velvia 100 | T-grain | tabular | 600000 | 8 rms_diffuse |
| Fuji Provia 100F | T-grain | tabular | 600000 | 8 rms_diffuse |
| Fuji Provia 400X | T-grain | tabular | 600000 | 11 rms_diffuse |
| Ilford Delta 100 | core-shell | core-shell (tabular) | 950000 | 7 rms_diffuse |
| Ilford Delta 400 | core-shell | core-shell (tabular) | 800000 | 11 rms_diffuse |
| Ilford Delta 3200 | core-shell | core-shell (tabular) | 1100000 | 22 rms_diffuse |
| Ilford HP5 Plus | irregular | cubic | 750000 | 17 rms_diffuse |
| Ilford FP4 Plus | irregular | cubic | 900000 | 11 rms_diffuse |
| Ilford Pan F Plus 50 | irregular | cubic | 900000 | 7 rms_diffuse |
| Agfa CT Precisa 100 | irregular | tabular | 550000 | 10 rms_diffuse |
| Agfa Vista 200 | irregular | cubic | 650000 | 4.5 rms_diffuse |
| Agfa Vista 400 | irregular | cubic | 750000 | 4.5 rms_diffuse |
| CineStill 50D | tabular | tabular | 700000 | 6 rms_diffuse |
| CineStill 800T | irregular | tabular | 850000 | 7 rms_diffuse |

Original audit notes:

- `shape` mismatches (e.g. Kodak Ektar/Portra, Vision3, CineStill marked
  `irregular` but are tabular T-GRAIN).
- No film had a published graininess value stored; the app's `density_per_mm2`
  was unrelated to the RMS/PGI measures.
- Ilford, Agfa and some Fuji films published no numeric granularity in the
  initial source set; these were flagged `estimated`.

**Later changes (historical context):** v2.2 introduced the sourced grain model
(`grain_model.json`) and the renderer stopped using `density_per_mm2` for grain
count. v2.3.5 moved four stocks to measured values: Kodak Ektachrome E100
(E-4000), Ilford HP5 Plus and FP4 Plus (motion-picture fact sheets), and
Fujicolor C200 (AF3-0249E), bringing manufacturer-datasheet granularity to
21/37 stocks. Current coverage lives in
[`DATA_REQUIREMENTS.md`](../film-grain-generator/tools/DATA_REQUIREMENTS.md)
and the source catalogue in
[`SOURCES.md`](../film-grain-generator/tools/SOURCES.md).

## Estimation plausibility audit (historical snapshot)

During the initial estimation pass, legacy `fixed.json` sizes were compared with
the ISO/morphology size model (the model values were later refined with the
log-normal parameters now in `grain_model.json`).

| Film | Class | ISO | Old size (µm) | Model size (µm) | Clustering | Grain colour (RGB) | Verdict |
|---|---|---|---|---|---|---|---|
| Agfa CT Precisa 100 | Slide | 100 | 0.30 | 0.45 | none | (184, 184, 184) | ok |
| Agfa Vista 200 | Colour neg | 200 | 1.30 | 0.60 | light | (175, 180, 185) | size high |
| Agfa Vista 400 | Colour neg | 400 | 1.60 | 0.90 | moderate | (172, 176, 182) | size high |
| CineStill 400D | Colour neg | 400 | 1.05 | 0.81 | moderate | (184, 179, 168) | ok |
| CineStill 50D | Colour neg | 50 | 0.55 | 0.41 | light | (186, 186, 186) | ok |
| CineStill 800T | Colour neg | 800 | 1.25 | 0.99 | heavy | (180, 172, 155) | ok |
| Fuji Acros 100 | B&W | 100 | 0.50 | 0.47 | none | (183, 183, 183) | ok |
| Fuji C200 | Colour neg | 200 | 1.20 | 0.57 | light | (174, 186, 176) | size high |
| Fuji Natura 1600 | Colour neg | 1600 | 2.00 | 1.33 | heavy | (168, 180, 170) | size high |
| Fuji Neopan 1600 | B&W | 1600 | 1.65 | 1.40 | moderate | (169, 169, 169) | ok |
| Fuji Neopan 400 | B&W | 400 | 1.15 | 0.90 | light | (174, 174, 174) | ok |
| Fuji Pro 160S | Colour neg | 160 | 0.75 | 0.52 | light | (175, 188, 178) | ok |
| Fuji Pro 400H | Colour neg | 400 | 1.10 | 0.85 | light | (172, 185, 175) | ok |
| Fuji Provia 100F | Slide | 100 | 0.35 | 0.45 | none | (182, 185, 190) | ok |
| Fuji Provia 400X | Slide | 400 | 0.60 | 0.81 | none | (180, 182, 188) | ok |
| Fuji Superia 400 | Colour neg | 400 | 1.25 | 0.85 | moderate | (170, 182, 172) | ok |
| Fuji Velvia 100 | Slide | 100 | 0.35 | 0.45 | none | (188, 178, 168) | ok |
| Fuji Velvia 50 | Slide | 50 | 0.30 | 0.41 | none | (190, 180, 165) | ok |
| Ilford Delta 100 | B&W | 100 | 0.50 | 0.45 | none | (184, 184, 184) | ok |
| Ilford Delta 3200 | B&W | 3200 | 1.90 | 1.62 | moderate | (168, 168, 168) | ok |
| Ilford Delta 400 | B&W | 400 | 1.20 | 0.81 | light | (176, 176, 176) | ok |
| Ilford FP4 Plus | B&W | 125 | 0.65 | 0.55 | none | (182, 182, 182) | ok |
| Ilford HP5 Plus | B&W | 400 | 1.50 | 0.90 | light | (172, 172, 172) | ok |
| Ilford Pan F Plus 50 | B&W | 50 | 0.50 | 0.45 | light | (186, 186, 186) | ok |
| Kodak Ektachrome E100 | Slide | 100 | 0.35 | 0.45 | none | (185, 185, 188) | ok |
| Kodak Ektar 100 | Colour neg | 100 | 0.60 | 0.45 | none | (185, 182, 180) | ok |
| Kodak Gold 200 | Colour neg | 200 | 1.30 | 0.54 | light | (188, 180, 165) | size high |
| Kodak Portra 160 | Colour neg | 160 | 0.75 | 0.50 | light | (182, 178, 175) | ok |
| Kodak Portra 400 | Colour neg | 400 | 0.95 | 0.81 | light | (180, 175, 172) | ok |
| Kodak Portra 800 | Colour neg | 800 | 1.40 | 0.99 | moderate | (178, 172, 168) | ok |
| Kodak T-Max 100 | B&W | 100 | 0.65 | 0.45 | none | (185, 185, 185) | ok |
| Kodak T-Max 400 | B&W | 400 | 0.95 | 0.81 | none | (180, 180, 180) | ok |
| Kodak Tri-X 400 | B&W | 400 | 1.75 | 0.90 | moderate | (175, 175, 175) | size high |
| Kodak UltraMax 400 | Colour neg | 400 | 1.50 | 0.81 | moderate | (185, 175, 160) | size high |
| Kodak Vision3 250D | Colour neg | 250 | 0.82 | 0.63 | light | (186, 186, 186) | ok |
| Kodak Vision3 500T | Colour neg | 500 | 1.40 | 0.85 | moderate | (182, 175, 158) | ok |
| Kodak Vision3 50D | Colour neg | 50 | 0.55 | 0.41 | light | (186, 186, 186) | ok |

## Resolved legacy data issues (historical)

These issues were found during the original data review and have since been
resolved; they are kept here for provenance:

- **CineStill halation text:** legacy `fixed.json` once called CineStill 800T
  halation "cyan"; it now describes strong red/orange halation, and the renderer
  tints halation grains red-orange.
- **Legacy shape mismatches:** `fixed.json` still contains old `shape` strings
  for several tabular films (e.g. Portra/Vision3/Ektar), but the renderer now
  takes morphology from `grain_model.json` (`morphology_shape_key`) rather than
  `fixed.json`'s `shape`, so those fields no longer drive rendering.
- **Legacy density:** `fixed.json`'s `grains_per_mm2` values no longer drive
  grain count; count is derived from the sourced/estimated grain size in
  `grain_model.json`.
- **Ilford morphology:** Delta films use core-shell tabular morphology (mapped
  to the tabular shape key) rather than Kodak's T-GRAIN trademark.

## Legacy Windows installer history (pre-NSIS migration)

Before the standardized per-user NSIS installer, releases through v2.3.6
shipped both an NSIS `.exe` and a WiX `.msi` on Windows.

- **Identifier:** `com.filmgrain.generator` in every tagged release (never
  changed).
- **Publisher:** no tagged release configured `bundle.publisher`, so Tauri
  defaulted the publisher/manufacturer to `filmgrain` (the second identifier
  segment). Pre-release scaffolding once used "Film Grain Pro", but no tagged
  release shipped that way.
- **Product name:** `Film Grain Generator` through v2.1.0; `FilmGrainPro` from
  v2.1.1 onward. The v2.1.1 tag/release assets were versioned 2.1.0.
- **Main executable:** `film-grain-generator.exe` before v2.3.2 (no
  `mainBinaryName`); `FilmGrainPro.exe` from v2.3.2 onward.
- **Per-user NSIS layout (legacy):** install directory
  `%LOCALAPPDATA%\FilmGrainPro` (or `%LOCALAPPDATA%\Film Grain Generator` for
  the older product name); ARP entry under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\<productName>`;
  install location/language under
  `HKCU\Software\filmgrain\<productName>`; root Start Menu shortcut and
  optional desktop shortcut.
- **MSI layout (legacy):** WiX MSI entries under the Windows uninstall keys
  with `DisplayName` `FilmGrainPro` or `Film Grain Generator`, publisher
  `filmgrain`, and an `msiexec` uninstall string. The default WiX UpgradeCode
  was derived from `<productName>.exe.app.x64`, so the 2.1.1 rename also changed
  the UpgradeCode.

The current NSIS hooks (`film-grain-generator/src-tauri/nsis/hooks.nsh`,
`reinstall.nsh`, `installer.nsi`) detect and migrate these legacy installs.
Release assets and checksums are produced by
`.github/workflows/createInstaller.yml`; see the root `README.md` for install
and build instructions.
