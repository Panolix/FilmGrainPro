# 35 mm grain research review · 2026-12-23

**Decision (2026-12-23):** retain the render calibration. The report highlights a real switch between two measurement methods on BwXX. It does not establish how much to rescale either method. It also identifies useful original Agfa data for a different generation of film. See the [development sweep](#development-sweep) for the repeatable local check.

**Update 2026-12-24:** twelve directly applicable missing stocks from the report's verified JSON records were added (catalogue 38 → 50), Agfa CT Precisa 100 adopted its original 2002 datasheet value, and Aerocolor IV's measured C-41 push series is used in Film Simulation. The report's unsupported rescaling/halation recommendations remain rejected. See [Catalogue update](#catalogue-update--2026-12-24).

Reviewed the user’s `35mm Film Grain Measurements.md` and 114-page PDF, titled *Measured Grain, Development Response, and Optical Constraints for 35 mm Film Simulation*. These are two exports of the same research. The 28 JSON records in §7 include instruments, software and films outside our catalogue. Their `source_id` values differ from the numbered bibliography (e.g. Agfa 634 vs 15). Check the actual document, page and product before using a record. The review below covers the decisions affecting this app; it does not certify every reference or rule out the existence of further data.

## What happened to the 28 JSON records?

The counts below account for the whole table in report §7. They describe applicability, not 28 independently verified measurements. At review time no stock values were imported; the targeted imports made on 2026-12-24 are noted in the right-hand column and detailed in [Catalogue update](#catalogue-update--2026-12-24). Their main contribution was identifying which assumptions to test and where different editions or measurement methods could be confused.

| Records | Where they stand |
|---:|---|
| 6 | Existing references: Pro 400H, Provia 100F, Velvia 50, Acros 100, Double-X 5222 (parent of BwXX), Tri-X 400. Do not count these twice. |
| 2 | HP5 Plus and FP4 Plus motion-picture scalars exist in the catalogue. Missing aperture and density prevent direct 48 µm calibration. |
| 6 | Original Agfa Vista 100/200/400/800 and CTprecisa 100/200. 2026-12-24: Vista 100 (4.0), Vista 200 (4.3), Vista 400 (4.5) and Vista 800 (5.0) imported as original Leverkusen Agfacolor stocks; CTprecisa 200 (12.0) imported as Agfachrome CTprecisa 200; Agfa CT Precisa 100 promoted from derived RSX II class to the 2002 CTprecisa 100 datasheet value (10.0). Basis assumed net (sheet does not say above D-min). |
| 10 | Other products: three Aerocolor IV conditions, Scala 200x, APX 400, Aviphot X100, NPC 160, Superia X-TRA 800, Provia 400F and T-Max P3200. Never substitute for similarly named films. 2026-12-24: Aerocolor IV 2460 (normal 8.5 plus measured +0.322/+0.644-stop series in Film Simulation), APX 400 (14), Aviphot Color X100 PE1 (6.0, unmasked aerial), NPC 160 (4), Superia X-TRA 800 (5), Provia 400F (13) and T-Max P3200 (18) imported as separate stocks. Scala 200x (B&W reversal) remains unmodelled. |
| 3 | Print-grain weighting, VISION2 base thickness and historical Par Speed directional density. Useful for understanding methods and limits, without establishing new stock-specific settings. |
| 1 | grainifier archive metadata. The app already uses statistics from that collection. The archive size is not another grain observation. |

## BwXX and HP5: what the renderer actually uses

- **Scan profiles.** The [pinned grainifier calculation](https://github.com/grainifier/grainifier/blob/671c52f5c674bd7bfe19473f1dfe1f1f37292e91/grainifier/profile.py#L80-L95) estimates the signal common to the RGB channels of B&W scans using their covariances. It separately estimates green scanner noise. [Our importer](../../film-grain-generator/tools/build_scan_kernels.py) uses `sigma_grain_common` for strength, and the green noise spectrum for spatial shape. I compared all 89 imported deviations with the three [source profiles](https://github.com/grainifier/grainifier/tree/671c52f5c674bd7bfe19473f1dfe1f1f37292e91/grainifier/profiles); all matched. At density bin 1.55, the normal BwXX common deviation is 0.12751 versus 0.12871 for total `sigma_d`. The +2 values are 0.11125 and 0.11199. Subtracting scanner variance again could remove real signal.
- **Remaining uncertainty.** This statistical separation does not calibrate the scan to a diffuse densitometer. The scanner optics, density convention, processing and different pass counts still matter. A Callier correction would require a measured relation between directional and diffuse density for this particular setup. The report does not supply one. The linked radiographic paper was inaccessible during this review. A generic slope or a three-pass noise factor cannot identify the cause of the observed difference.
- **Parent film.** [Kodak H-1-5222, March 2026, p. 2](https://www.kodak.com/content/products-brochures/motion-picture/EASTMAN-DOUBLE-X-technical-information.pdf) confirms 14 at net diffuse visual density 1.0, 48 µm aperture, tungsten and D-96 at 21 °C. The renderer already uses that parent reference outside BwXX’s two scan settings in RMS mode. It gives no matched +2 value. [Ilford HP5 Plus](https://bioskoplab.wordpress.com/wp-content/uploads/2011/10/hp5mpic.pdf) and [FP4 Plus](https://bioskoplab.wordpress.com/wp-content/uploads/2011/10/fp4mpic.pdf), p. 2, give 16 and 10 respectively, without aperture and patch density. Using 16 as a calibrated 48 µm HP5 target as suggested in §8.1 would contradict this limitation.
- **Reference version.** The report used the Classic example from an earlier brief. Its 2.68× ratio compares 14.46 with an inferred unpushed baseline of about 5.40. Neither that baseline nor the ratio is an observed adjacent step in today’s Film Simulation. The default is Layered. It changes both grain size and strength with development, so dividing by the strength multiplier alone cannot recover the baseline.

## Which stock values apply?

| Verified evidence | Decision for FilmGrainPro |
|---|---|
| [Agfa standard films, October 2002, fifth edition](https://pixls-discuss.s3.dualstack.us-east-1.amazonaws.com/original/3X/d/7/d7e48196d8cbed1b113474864c6db16606702a46.pdf), p. 4: visual V(λ), daylight, diffuse D=1.0, 48 µm. P. 6: original Vista 200 **4.3**, Vista 400 **4.5**. P. 8: CTprecisa 100 **10.0**. The back page identifies F-AF-E5; some internal footers read E4. | The two Vista records in `fixed.json` describe AgfaPhoto c. 2005–2019; CT Precisa spans eras and the builder targets the later edition. Keep the proxies. If intentionally modelling original Agfa, first identify the edition explicitly and document the density basis; the sheet does not say “above D-min.” Do not infer a later OEM from a matching number. |
| [Tri-X F-4017](https://business.kodakmoments.com/sites/default/files/files/resources/f4017_TriX.pdf), pp. 4, 6; [T-Max 100 F-4016](https://125px.com/docs/film/kodak/f4016_tmax_100-2018.pdf), pp. 1, 8; [T-Max 400 F-4043](https://125px.com/docs/film/kodak/f4043_TMax_400-2016.pdf), pp. 1, 7. Values **17, 8, 10** respectively. The sheets allow one stop of underexposure with normal processing in stated conditions. | All three strength values are already present. A photographer rating Tri-X at EI 800 and developing normally would leave Development at 0. The slider represents an intentional development change. Do not silently turn +1 into zero. |
| [Kodak Aerocolor IV AS-2652](https://www.kodak.com/content/pdfs/amc/KODAK-AEROCOLOR-IV-Negative-Film-2460-datasheet-en.pdf), p. 2: 8.5, 13, 15.5 at C-41 times of 3:15, 4:15, 5:15. [Agfa Professional Films](https://www.tate.org.uk/documents/598/page_6_7_agfa_stocks_0.pdf), p. 4: Scala 200x −10% at ISO 100. The linked PDF is F-PF-E4, August 2004, per p. 12. | These measurements concern an aerial colour negative and a B&W reversal film. Neither establishes the response of our pictorial negatives. [Kodak’s ECN-2 guidance](https://www.kodak.com/en/motion/page/push-pull-processing/) supports a direction of change but gives no applicable measured half-stop series. |

The report did not locate comparable strength measurements for Neopan 400/1600 or Delta 3200, nor a matched development series for the priority stocks. Leave those gaps explicit. Keep Kodak PGI on its print scale.

## Colour and highlight checks

- **Dye fitting already exists.** [The table builder](../../film-grain-generator/tools/build_dye_response.py) solves for non-negative dye amounts at each exposure, computes the local transmission response and fits three independent variances to the published RGB marginals. `simulation.rs::dye_mix` leaves the shared noise coefficient zero. The nominal 0.64 shared-field correlation belongs to the fallback model. A second decorrelation step would change a different model.
- **Numerical check.** Rebuilding all 237 rows reproduced the stored tables. Multiplying the cyan/magenta/yellow absorption curves by 0.75/1.15/1.30 and refitting changed zero stored coefficients at six decimal places. The fitted concentrations and variances compensate for constant positive scale factors. Shape errors, spectral sampling and measured cross-channel covariance remain open. [Kane & Cookingham, pp. 1–2 of PDF](https://www.imaging.org/common/uploaded%20files/pdfs/Papers/1998/PICS-0-43/628.pdf) describe a print-grain model. Applying its weights to our existing inputs reproduces 4.96, 7.10 and 8.94; this is a calculation on the same data, not independent validation.
- **Editions.** Kodak’s [5203](https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-50D-5203-7203-technical-information.pdf) and [5207](https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-250D-5207-7207-technical-information.pdf) sheets available in March 2026 editions describe the anti-halation undercoat on p. 1 and measurement caveats on p. 3. Keep the exact edition per curve. Avoid relabelling all values as 2022 data.
- **Halation.** [Bodden & Michno, Fig. 3](https://www.imaging.org/common/uploaded%20files/pdfs/Papers/2006/ICIS-0-736/33687.pdf) shows a 5.25 mil support on **VISION2 5201**. Under idealized assumptions, `2t / sqrt(n² − 1)` gives about 239 µm for that thickness and an index of 1.50. This is a ray displacement at a critical angle. It does not locate a measured CineStill halo peak, set a blur radius or give the energy in each channel. Keep the highlight model estimated. Likewise a contrast difference between two processes does not establish a lower bound on grain deviation.

## Development sweep

The [manual Rust test](../../film-grain-generator/src-tauri/src/simulation.rs) runs the production Film Simulation renderer on uniform sRGB patches. From `film-grain-generator/src-tauri/`:

```sh
cargo test --locked --offline development_sweep -- --ignored --nocapture
```

Rows beginning `sweep,` form a CSV table. The 648 combinations cover BwXX, HP5 Plus, Tri-X 400 and VISION3 500T; all nine half stops; sRGB 64, 119 and 192; seeds 35, 1776 and 9001; and widths 5669 and 3000 (approximately 6.35 and 12 µm/pixel). Height is 320 for the original 5669-wide midtone example and 96 elsewhere. The test reports full-patch green statistics (neutral residual for B&W), rounded 8-bit deviation, native 16-bit deviation, horizontal/vertical correlations and a virtual 48 µm readback. `mean8` is the 16-bit mean expressed on a 0–255 scale. The 48 µm figure reverses the assumed local tone slope; it cannot turn scanner density into diffuse density. Overlapping aperture samples are correlated. There is no imposed monotonicity threshold.

### Results

Full 5669 × 320 patch, sRGB 119, average of three seed-specific standard deviations, in 8-bit codes. This differs slightly from the earlier viewport crop. The tone maps to model D ≈ 1.55, **not** Kodak's net D = 1 reference point.

| Stock | −2 | −1.5 | −1 | −0.5 | 0 | +0.5 | +1 | +1.5 | +2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| BwXX | 4.60 | 5.01 | 5.43 | 5.85 | **14.50** | **7.01** | 7.76 | 8.51 | 12.65 |
| HP5 Plus | 8.30 | 9.00 | 9.71 | 10.40 | 11.07 | 12.29 | 13.50 | 14.72 | 14.47 |
| Tri-X 400 | 5.21 | 5.66 | 6.11 | 6.56 | 6.97 | 7.74 | 8.50 | 9.27 | 10.04 |
| VISION3 500T (green) | 2.59 | 2.81 | 3.04 | 3.27 | 3.49 | 3.87 | 4.26 | 4.64 | 5.02 |

(After the 2026-12-24 sampling fix; two cells moved by 0.01 from rounding.)

- **BwXX 0 → +0.5:** native 16-bit deviation fell by 33–54% in all 18 tone/width/seed combinations. The virtual aperture reading fell by 39–50%. Quantizing to 8 bits or viewing at one particular size cannot account for the effect. The output changes reference and texture at this step.
- **BwXX 0 → +2:** at the illustrated midtone the 8-bit deviation fell from 14.50 to 12.65, while virtual aperture readings were close (32.69 and 32.45). Across the full sweep the 16-bit ratio ranged from 0.872 to 1.061. The direction depends on tone and sampling. There is no basis here to force a particular monotonic relationship or the report's proposed 1.00–1.25 bound.
- **HP5 +1.5 → +2:** native deviation fell by about 2–19% in all 18 cases. Tri-X and 500T green increased throughout all 18 sweeps each. These are software observations; the control films do not establish physical ground truth.
- **Separate sampling question (resolved 2026-12-24):** before the fix, 500T green at this midtone changed horizontal neighbour correlation from 0.40 to 0.58 at 0 → +0.5 on the 5669 px patch while staying near 0.19 at 3000 px. The higher-resolution case had crossed the threshold where `Tile::sample` started bilinear interpolation of unfiltered lattice noise. That was a sampler defect, not a development effect; see the [sampling fix](#native-pitch-sampling-fix--2026-12-24). After the fix the same case moves ρx 0.396 → 0.426 (the expected smooth change as the pushed cell becomes slightly coarser than a pixel) and 0.193 → 0.198 at 3000 px.

### Native-pitch sampling fix · 2026-12-24

The fixed-seed check originally reproduced a jump at 36,000 / 6.35 ≈ 5669.3 pixels with 500T development held at 0: one extra pixel raised horizontal correlation 0.396 → 0.579 and the virtual 48 µm reading 8.10 → 9.13. Tri-X 400 behaved the same at 5509 → 5510 px (0.406 → 0.549, 17.61 → 19.07). Reproduction command from `film-grain-generator/src-tauri/` is now the standard test `cargo test --locked --offline layered_native_pitch_is_continuous -- --nocapture`.

Bilinear interpolation of the lattice noise smoothed each fractional phase differently; rescaling variance kept pixel deviation steady but raised adjacent correlation. Finite windowed-sinc interpolation of the filtered lattice field was tried and rejected (phase-dependent variance, correlation still jumped ≈0.04). The adopted fix, only for modelled **Film Simulation** layers with `step < 1`, samples the band-limited continuous field directly on the pixel grid: each 7 × 7 layer kernel becomes `g[n] = Σ_k taps[k]·sinc(step·n − k)`, truncated and normalized, then convolved with pixel-grid white noise. Variance is one and covariance is phase-independent; at `step → 1` it reduces to the lattice taps. Classic and measured-profile settings keep the old path. Details, tolerances and results are in the [handoff](../HANDOFF.md#current-checkpoint) and [model notes](../../film-grain-generator/tools/SIMULATION_MODEL.md#texture-synthesis).

| Fixed seed 1776, 96 rows, sRGB 119 | Horizontal ρ | Vertical ρ | Virtual 48 µm | Pixel deviation |
|---|---:|---:|---:|---:|
| 500T 5669 → 5670 px, before | 0.3962 → 0.5786 | 0.3956 → 0.4094 | 8.104 → 9.128 | 3.477 → 3.476 |
| 500T 5669 → 5670 px, after | 0.3962 → 0.3964 | 0.3956 → 0.3958 | 8.104 → 8.103 | 3.477 → 3.477 |
| Tri-X 5509 → 5510 px, before | 0.4059 → 0.5492 | 0.4050 → 0.4077 | 17.607 → 19.070 | 6.987 → 6.990 |
| Tri-X 5509 → 5510 px, after | 0.4059 → 0.4061 | 0.4050 → 0.4052 | 17.607 → 17.607 | 6.987 → 6.988 |

The 648-row sweep was rerun after the fix. Only rows with `step < 1` in the modelled path changed (at 5669 px: 500T 36/81, HP5 Plus 45/81, Tri-X 54/81, BwXX 9/81); 3000 px and measured-profile rows were identical. The BwXX 0 → +0.5 drop remains 33–54% in native deviation (mean 46.6%) and 39–50% at the virtual aperture across all 18 cases, and HP5 Plus +1.5 → +2 still falls by 2–19% in all 18. The next separate question is unchanged: compare the parent and scan reference paths at equal development, without forcing monotonic output or rescaling measured amplitudes. If the sources cannot be combined, explain in the film panel when the source switches without claiming a calibrated conversion. Measured-profile settings (HP5 Plus +2, BwXX 0/+2) still use the older bilinear path when `step < 1`; extending the new sampler there would change measured outputs and needs its own decision.


## Catalogue update · 2026-12-24

After the user asked to implement the collected data and continue improving realism, twelve stocks and one upgraded existing entry were imported from the report's verified §7 records. No new measurement or speculative value was introduced.

| Change | Data used | Notes |
|---|---|---|
| Kodak T-Max P3200 added | RMS 18, 48 µm, net D=1.0, D-76 20 °C, EI 800; EI range 800–6400; resolving power 40/125 | Kodak F-4001 Rev. 3-18 |
| Kodak Aerocolor IV 2460 added | RMS 8.5 (ISO A 80, C-41 3:15); measured series 13.0 at +0.322 stops (4:15) and 15.5 at +0.644 stops (5:15), net green D=1.0 | Kodak AS-2652. Aerial negative on clear Estar base. Measured series drives positive development in Film Simulation: linear interpolation in stops, 0.35× last-segment slope beyond +0.644, cell size held fixed (size change unmeasured). |
| Agfacolor Vista 100, Vista 200, Vista 400, Vista 800 added | RMS 4.0, 4.3, 4.5, 5.0, 48 µm, visual diffuse D=1.0 | Original pre-2005 Leverkusen Agfa F-AF-E5 (10/2002). D-min subtraction not stated: net basis assumed and marked in conditions. The existing Agfa Vista 200/400 stay as explicit AgfaPhoto-era proxies. |
| Agfa Aviphot Color X100 PE1 added | RMS 6.0, 48 µm, visual diffuse D=1.0 | Agfa Aviphot X100 technical data (2004-06-15); unmasked aerial colour negative on 0.10 mm polyester base, AP 70 / C-41 3:17. |
| Agfachrome CTprecisa 200 added | RMS 12.0, 48 µm, visual diffuse D=1.0 | Same 2002 sheet. Original pre-2005 Leverkusen. |
| Agfa CT Precisa 100 upgraded | RMS 10.0, 48 µm, visual diffuse D=1.0 | Existing stock moved from derived RSX II class value to its own 2002 F-AF-E5 datasheet entry; now on the 48 µm calibration path. Only rendering change to an existing stock; 74/76 earlier Classic fingerprints unchanged, the two changed are this stock. |
| Agfapan APX 400 added | RMS 14.0, 48 µm, visual diffuse D=1.0 | Original Leverkusen Agfa F-PF-E3 (2003), not later AgfaPhoto APX New. |
| Fujicolor NPC 160 Professional, Superia X-TRA 800, Fujichrome Provia 400F added | RMS 4, 5, 13 (48 µm, D-min + 1.0) | Fujifilm AF3-141E (Oct 2002) and AF3-207U. |

Coverage after the update: 50 stocks, 56 sources, 35/50 with datasheet granularity (22/38 before), 27 with 48 µm aperture calibration targets (14 before) and 20 with documented development/EI data. New Agfa scales keep origin labels and opposite-value normalisation honest. The film panel shows the Aerocolor measured development series separately.

**Not imported or rejected.** The report's Change 1 (rescaling the BwXX/HP5 measured scan profiles to the 48 µm parent scale) remains rejected: the scanner optical MTF, Callier conversion and pass-count mixing needed for a common scale are not measured. The BwXX 0 → +0.5 drop (33–54% in native deviation across 18 cases) persists; the app now says at non-profile settings that no scan profile exists and the response is estimated. Change 3 (VISION3 dye-overlap alternative) lacks independent covariance measurements. Change 4 (fixed 240 µm CineStill halo radius from bare-base geometry) is an onset bound, not a measured profile, so halation stays estimated. Only Scala 200x (B&W reversal, wrong film model) and Fomapan 100/400 (RMS confirmed by Foma but aperture unconfirmed) remain unmodelled from the candidate list.
