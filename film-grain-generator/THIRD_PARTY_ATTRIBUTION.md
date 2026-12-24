# Third-Party Data Attribution

## grainifier Measured Film Grain Profiles (CC BY 4.0)

`measured_profiles.json` includes compact density-binned summary statistics derived from the `grainifier` v0.1.0 measured film-grain profiles and frame statistics dataset:

- **Author:** Pontus Fyhr (`https://orcid.org/0009-0009-8733-214X`)
- **Dataset:** *grainifier frame statistics dataset* (2026)
- **Repository:** https://github.com/grainifier/grainifier
- **Dataset DOI:** https://doi.org/10.5281/zenodo.22170495
- **Software DOI:** https://doi.org/10.5281/zenodo.22171275
- **License:** Creative Commons Attribution 4.0 International (**CC BY 4.0**) — https://creativecommons.org/licenses/by/4.0/
- **Changes made:** Extracted populated density-bin statistics (`d_mid`, `n_sel`, `sigma_d`, `sigma_grain_common`, `sigma_scanner_g`, `skewness`, `kurtosis`) and summary metadata from `hp5-plus-ei1600-1pass.json`, `bwxx-1pass.json`, and `bwxx-push2.json` for attribution display and optional density-aware composite grain modulation. No raw scan images are included.

### Scope Caveat

The `Ilford HP5 Plus` profile reflects **EI 1600 (push +2)**, lab development, and a single-pass Nikon Coolscan V ED (LS-50) scan at 4000 dpi (6.35 µm pitch). It is not a measurement of box-speed EI 400 HP5 Plus or of any other film stock.

The `Kodak Double-X 5222` profiles are used for CineStill BwXX at EI 250 and EI 1000 (+2). The latter has 37 frames from softer three-pass scans. Scanner and development differences cannot be separated here.

`scan_kernels.json` derives from [the three profiles at this revision](https://github.com/grainifier/grainifier/tree/671c52f5c674bd7bfe19473f1dfe1f1f37292e91/grainifier/profiles), by Pontus Fyhr under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). `tools/build_scan_kernels.py` selects bins with at least 20 patches, extracts common grain deviation, shape and correlation statistics, and converts the square root of each green-channel noise power spectrum to a cropped, normalized 7 × 7 spatial kernel. The original profile license applies to these data. No raw frames or third-party renderer are included.

`tools/scan_pass_uncertainty.json` is derived from the same pinned revision's five profiles (`hp5-plus-ei1600-1pass.json`, `hp5-plus-ei1600.json`, `bwxx-1pass.json`, `bwxx.json`, `bwxx-push2.json`) by `tools/scan_pass_uncertainty.py`. It records per-roll summary statistics (no frame names or images), single-pass versus mixed 1-/3-pass profile deviations, and grainifier's fitted three-pass registration blur (2.7 × 3.2 µm). The combined mixed-pass profiles are documentation only and are not bundled into `scan_kernels.json` or used for calibration.

## Developer and stock references

`developer_rms.json` records 18 numerical results from Bernhard W. Schmidt, [Method grain, §3](https://www.bernhard-w-schmidt.de/en/methodgrain), cross-checked against [Results: grain structure](https://www.bernhard-w-schmidt.de/en/grainresults). Schmidt derives a 48 µm equivalent RMS from microscope images of uniform film at optical density 1. FilmGrainPro uses only the RMS values for D-76, XTOL and Rodinal. The [development conditions](https://www.bernhard-w-schmidt.de/en/linkstofilms) vary by sample. Base subtraction is unspecified; the app assumes gross density. The author's photographs and charts are excluded.

Fujifilm's [Professional Data Guide AF3-207U](https://asset.fujifilm.com/www/us/files/2020-03/3ab271f46f8d71c7e4c91bcedb7de050/ProfessionalFilmDataGuide.pdf), technical data pp. 48–69, supplies 48 µm diffuse RMS granularity and resolving-power figures for the new Sensia 400, Astia 100F, Superia 200/1600 and Pro 800Z entries and independently confirms the values already cited for Velvia 50/100, Provia 100F, Pro 160S/400H and Superia X-TRA 400/800. pp. 72–78 give exposure-index ranges for Neopan 400 and 1600 without numeric granularity. NATURA 1600 has its own Japanese [bulletin 013AR313B](https://asset.fujifilm.com/www/jp/files/2024-04/96b634a89ec6a5abda6b70437f4d75a4/datasheet_natura1600_01.pdf), p. 3.

Kodak Professional Ektachrome E100VS [publication E-163 (September 2005)](https://125px.com/docs/film/kodak/e163-Ektachrome_E100VS.pdf) and Ektachrome E200 [publication E-28 (September 2005)](https://125px.com/docs/film/kodak/e28-Ektachrome_E200.pdf) supply the 48 µm diffuse rms granularity values (11 and 12 at gross diffuse visual D=1.0, 12×), T-GRAIN morphology and E200's push table. See `SOURCES.md` in the bundled licenses folder for the catalogue references.

## Reference photograph

`public/rocket.jpg` is SpaceX's DSCOVR launch photograph at Cape Canaveral, redistributed unchanged from [scikit-image 0.25.2](https://github.com/scikit-image/scikit-image/blob/v0.25.2/skimage/data/rocket.jpg). [Source and public domain statement](https://scikit-image.org/docs/stable/api/skimage.data.html#skimage.data.rocket). It is a preview subject, not a film measurement.

## Kodak VISION3 500T Vector-Digitized Granularity Curves

`measured_profiles.json` also includes R/G/B diffuse RMS granularity curve readouts digitized directly from the vector paths of Kodak publication `H-1-5219t` (PDF p. 4, chart `TI2647C`, Process ECN-2). Footnote 4 of that datasheet notes that the curve represents granularity based on modified measuring techniques.

Other ECN-2 references: VISION3 50D, H-1-5203t p. 4 (vector readout), and 250D, H-1-5207 March 2026 p. 3 (raster readout). For CineStill 50D, 400D and 800T these are proxy curves, not measurements of the modified stocks in C-41.

## Colour-negative spatial and spectral model

The two-scale noise spectrum follows Ian Stephenson & Arthur Saunders, [Simulating Film Grain using the Noise-Power Spectrum](https://doi.org/10.2312/LocalChapterEvents/TPCG/TPCG07/069-072), TPCG 2007, pp. 69–72. The 6.5 and 15 µm diameters are illustrative modelling parameters. Stock and scanner scaling are FilmGrainPro estimates.

The spectral input in `tools/extracted/dye_spectra.json` contains approximate 10 nm readings of peak-normalized ECN-2 cyan, magenta, yellow and minimum-density curves from Eastman Kodak technical publications. The coefficients in `dye_response.json` are calculated from these samples, not direct measurements of inter-channel correlations. The source charts are not redistributed.

- [VISION3 50D, H-1-5203, March 2026](https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-50D-5203-7203-technical-information.pdf), pp. 3–4.
- [VISION3 250D, H-1-5207, March 2026](https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-250D-5207-7207-technical-information.pdf), pp. 3–4.
- [VISION3 500T, H-1-5219t, July 2015](https://www.kodak.com/content/products-brochures/Film/VISION3-500T-Color-Negative-Film-7219-TECHNICAL-DATA.pdf), pp. 4–5.

The nonzero Status M spectral weights were extracted from [python-colormath, density_standards.py](https://github.com/gtaylor/python-colormath/blob/6d3261f9c8a2449bdffdf563eb541c8b6846af2d/colormath/density_standards.py). The following [license](https://github.com/gtaylor/python-colormath/blob/6d3261f9c8a2449bdffdf563eb541c8b6846af2d/LICENSE.txt) accompanies those data:

```text
Copyright (c) 2008-2023, Greg Taylor
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

 * Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
 * Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
 * Neither the name of the python-colormath nor the names of its
   contributors may be used to endorse or promote products derived from this
   software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
