# Data requirements for accurate grain simulation

Generated from `grain_data.json`. This lists, per film, which grain-relevant fields are sourced (manufacturer datasheet) versus modelled/estimated, and what is still missing to simulate grain accurately.

## Fields the renderer needs

| Field | Used for | Current source | Status |
|---|---|---|---|
| Catalogue granularity (RMS or PGI) | grain amplitude | datasheet / derived / estimated | 42/57 datasheet |
| Grain size distribution (mean, spread) | grain size + count | literature/ISO model | **all estimated** |
| Morphology (tabular/cubic/core-shell/sigma) | grain shape | general emulsion references | documented |
| Clustering probability / correlation length | cluster pass | app_baseline | **all unverified** |
| Overlay grain colour | particle tint | color.json | **all unverified** |
| Halation (radius, intensity) | highlight glow | derived; CineStill only | 3 films |
| Development range (stops or EI) | push latitude | datasheet / derived; grain increase modelled | 22/57 |

## Graininess coverage

- datasheet: 42  |  derived: 6  |  estimated from curve: 3  |  estimated: 6

- **Black & white** (15): datasheet=8, derived=1, estimated=6
- **Colour negative** (30): datasheet=22, derived=5, estimated_from_curve=3
- **Colour slide** (12): datasheet=12

## Per-film status

Catalogue defaults only. Colour describes overlay tint. The simulation can use other references depending on the active settings.

| Film | Class | Graininess | Confidence | Size | Clustering | Colour | Halation | Push |
|---|---|---|---|---|---|---|---|---|
| Agfa Aviphot Color X100 PE1 | Colour negative | 6 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfa CT Precisa 100 | Colour slide | 10 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfa Vista 200 | Colour negative | 4.5 rms_diffuse | derived | estimated | unverified | unverified | - | - |
| Agfa Vista 400 | Colour negative | 4.5 rms_diffuse | derived | estimated | unverified | unverified | - | - |
| Agfachrome CTprecisa 200 | Colour slide | 12 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfacolor Vista 100 | Colour negative | 4 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfacolor Vista 200 | Colour negative | 4.3 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfacolor Vista 400 | Colour negative | 4.5 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfacolor Vista 800 | Colour negative | 5 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Agfapan APX 400 | Black & white | 14 rms_diffuse | datasheet | estimated | unverified | n/a | - | - |
| CineStill 400D | Colour negative | 5.97 rms_diffuse | derived | estimated | unverified | unverified | yes | yes |
| CineStill 50D | Colour negative | 4.36 rms_diffuse | derived | estimated | unverified | unverified | yes | - |
| CineStill 800T | Colour negative | 7.03 rms_diffuse | derived | estimated | unverified | unverified | yes | - |
| CineStill BwXX | Black & white | 14 rms_diffuse | derived | estimated | unverified | n/a | - | yes |
| Fuji Acros 100 | Black & white | 7 rms_diffuse | datasheet | estimated | unverified | n/a | - | - |
| Fuji Astia 100F | Colour slide | 7 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Fuji C200 | Colour negative | 4 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Natura 1600 | Colour negative | 7 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Neopan 1600 | Black & white | 18 rms_diffuse | estimated | estimated | unverified | n/a | - | yes |
| Fuji Neopan 400 | Black & white | 12 rms_diffuse | estimated | estimated | unverified | n/a | - | yes |
| Fuji Pro 160S | Colour negative | 3 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Pro 400H | Colour negative | 4 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Pro 800Z | Colour negative | 5 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Provia 100F | Colour slide | 8 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Fuji Provia 400X | Colour slide | 11 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Fuji Sensia 400 | Colour slide | 13 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Superia 1600 | Colour negative | 7 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Superia 200 | Colour negative | 4 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Superia 400 | Colour negative | 4 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fuji Velvia 100 | Colour slide | 8 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Fuji Velvia 50 | Colour slide | 9 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Fujichrome Provia 400F | Colour slide | 13 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fujicolor NPC 160 Professional | Colour negative | 4 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Fujicolor Superia X-TRA 800 | Colour negative | 5 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Ilford Delta 100 | Black & white | 7 rms_diffuse | estimated | estimated | unverified | n/a | - | yes |
| Ilford Delta 3200 | Black & white | 22 rms_diffuse | estimated | estimated | unverified | n/a | - | yes |
| Ilford Delta 400 | Black & white | 11 rms_diffuse | estimated | estimated | unverified | n/a | - | yes |
| Ilford FP4 Plus | Black & white | 10 rms_diffuse | datasheet | estimated | unverified | n/a | - | yes |
| Ilford HP5 Plus | Black & white | 16 rms_diffuse | datasheet | estimated | unverified | n/a | - | yes |
| Ilford Pan F Plus 50 | Black & white | 7 rms_diffuse | estimated | estimated | unverified | n/a | - | yes |
| Kodak Aerocolor IV 2460 | Colour negative | 8.5 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Kodak Ektachrome E100 | Colour slide | 8 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Kodak Ektachrome E100VS | Colour slide | 11 rms_diffuse | datasheet | estimated | unverified | unverified | - | - |
| Kodak Ektachrome E200 | Colour slide | 12 rms_diffuse | datasheet | estimated | unverified | unverified | - | yes |
| Kodak Ektar 100 | Colour negative | <25 pgi (8×10: 38, 16×20: 66) | datasheet | estimated | unverified | unverified | - | - |
| Kodak Gold 200 | Colour negative | 44 pgi | datasheet | estimated | unverified | unverified | - | - |
| Kodak Portra 160 | Colour negative | 28 pgi (8×10: 50, 16×20: 79) | datasheet | estimated | unverified | unverified | - | - |
| Kodak Portra 400 | Colour negative | 37 pgi (8×10: 59, 16×20: 89) | datasheet | estimated | unverified | unverified | - | - |
| Kodak Portra 800 | Colour negative | 48 pgi (8×10: 70, 16×20: 99) | datasheet | estimated | unverified | unverified | - | yes |
| Kodak T-Max 100 | Black & white | 8 rms_diffuse | datasheet | estimated | unverified | n/a | - | yes |
| Kodak T-Max 400 | Black & white | 10 rms_diffuse | datasheet | estimated | unverified | n/a | - | yes |
| Kodak T-Max P3200 | Black & white | 18 rms_diffuse | datasheet | estimated | unverified | n/a | - | yes |
| Kodak Tri-X 400 | Black & white | 17 rms_diffuse | datasheet | estimated | unverified | n/a | - | yes |
| Kodak UltraMax 400 | Colour negative | 46 pgi | datasheet | estimated | unverified | unverified | - | - |
| Kodak Vision3 250D | Colour negative | 5.97 rms_diffuse | estimated_from_curve | estimated | unverified | unverified | - | - |
| Kodak Vision3 500T | Colour negative | 7.03 rms_diffuse | estimated_from_curve | estimated | unverified | unverified | - | - |
| Kodak Vision3 50D | Colour negative | 4.36 rms_diffuse | estimated_from_curve | estimated | unverified | unverified | - | - |

## What is still needed, by priority

1. **Grain size distribution per film (mean + spread, µm).** Not published by any manufacturer; currently per-film literature/ISO-class estimates (all `estimated` in `grain_data.json`). Obtain by **scan measurement** of each stock (autocorrelation / power-spectral density) - see `MEASUREMENT.md`.
2. **Clustering (probability + correlation length).** Currently taken unverified from the `fixed.json`/`more.json` baseline. Obtain by measuring spatial statistics from scans.
3. **Colour covariance and spatial spectra.** Look for independent RGB flat-field statistics with known exposure, process, scan pitch, scanner response and colour encoding. Marginal RMS curves alone leave cross-channel correlation undetermined.
4. **Graininess for the 6 estimated + 6 derived + 3 curve-estimated films.** Estimated: Fuji Neopan 1600, Fuji Neopan 400, Ilford Delta 100, Ilford Delta 3200, Ilford Delta 400, Ilford Pan F Plus 50. Derived: Agfa Vista 200, Agfa Vista 400, CineStill 400D, CineStill 50D, CineStill 800T, CineStill BwXX. Curve-estimated: Kodak Vision3 250D, Kodak Vision3 500T, Kodak Vision3 50D. Obtain by measurement or a documented manufacturer value.
5. **Halation radius/intensity for CineStill** (and any other halating stock). Currently derived; measure from a highlight on real footage/scans.
6. **Push-response curves (grain vs push) for the remaining films.** Datasheet or derived push/EI data is already extracted for 22/57 films; extend to the rest, and refine the exposure-slider mapping.

## Additional references used in 35 mm simulation

- Three grainifier profiles supply tone-dependent strength and spatial spectra for HP5 Plus at EI 1600 and Double-X (BwXX) at EI 250 and 1000. Their scan conditions differ. Single-pass per-roll spread and the 1-/3-pass comparison are recorded in `tools/scan_pass_uncertainty.json` (generated by `tools/scan_pass_uncertainty.py`).
- VISION3 50D/250D/500T use digitized ECN-2 RGB curves and calculated dye overlap. CineStill 50D/400D/800T use the corresponding Kodak proxies.
- `developer_rms.json` adds optional D-76, XTOL and Rodinal fits for Tri-X, both T-Max stocks, Delta 100/400 and Pan F Plus. These independent references leave the catalogue defaults intact.

## Limits of the available data

- **Literature (class level, not per film):** Kodak's T-Grain paper (Kofron & Booms, *J. Soc. Photogr. Sci. Tech. Japan* 49(6), 1986) gives tabular grain dimensions - ~2.33 um equivalent diameter x 0.12 um thickness (aspect 22.6:1), 3:1-5:1 aspect for production tabular colour emulsions - and cubic reference emulsions ~1-1.4 um. This is used to justify the grain-size model, but it is not per film.
- Datasheet **spectral-sensitivity / MTF / granularity curves** can be digitised for colour and granularity *trends*, but they do not yield grain size or clustering.
- Fujifilm's Professional Data Guide AF3-207U confirms seven existing catalogue values and supplies five new datasheet entries (Sensia 400, Astia 100F, Pro 800Z, Superia 200/1600). NATURA 1600 has a separate bulletin. Neopan 400/1600 exposure ranges are documented, but their graininess and push gains remain estimates.
- See [SIMULATION_MODEL.md](SIMULATION_MODEL.md) for how measurements, proxies and estimates are applied and where the 500T model differs from independent observations.
