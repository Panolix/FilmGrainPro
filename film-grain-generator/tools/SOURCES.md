# Grain data sources

Sources for 57 stocks. See `DATA_REQUIREMENTS.md` for catalogue confidence and `SIMULATION_MODEL.md` for scan profiles, optional developer fits and colour models.

## kodak_e4000
- **KODAK PROFESSIONAL EKTACHROME Film E100 - Technical Data E-4000 (rev. 8-18)**
- https://business.kodakmoments.com/sites/default/files/files/products/e4000_ektachrome_100.pdf
- Provides: Diffuse RMS granularity 8 (48 um aperture, gross diffuse density 1.0)

## ilford_hp5_mp
- **ILFORD HP5 Plus negative motion picture film - Fact Sheet**
- https://bioskoplab.wordpress.com/wp-content/uploads/2011/10/hp5mpic.pdf
- Provides: Diffuse RMS granularity 16 (Kodak D-96, 6 min at 75F)

## ilford_fp4_mp
- **ILFORD FP4 Plus negative motion picture film - Fact Sheet**
- https://bioskoplab.wordpress.com/wp-content/uploads/2011/10/fp4mpic.pdf
- Provides: Diffuse RMS granularity 10 (Kodak D-96, 5.5 min at 75F)

## fuji_af3_0249e
- **FUJICOLOR C200 - Product Information Bulletin AF3-0249E**
- https://asset.fujifilm.com/www/us/files/2019-09/cce1e1943550fc3e76c22411066f0100/films_c200_datasheet_01.pdf
- Provides: Diffuse RMS granularity 4 (48 um aperture, density 1.0 above minimum density); resolving power 50/125; C-41 characteristic curves raster-digitized from the p. 6 chart (1843x1662 embedded image; assumed red D 0.85 anchor).

## fuji_natura1600
- **FUJICOLOR NATURA 1600, Product Information Bulletin 013AR313B (Japan, April 2006)**
- https://asset.fujifilm.com/www/jp/files/2024-04/96b634a89ec6a5abda6b70437f4d75a4/datasheet_natura1600_01.pdf
- Provides: p. 1: Nano-structured Sigma grain; p. 3, sections 9-11: anti-halation layer, diffuse RMS 7 (48 um diameter, D-min + 1.0), resolving power 50/125 lines/mm; C-41 characteristic curves vector-traced from the p. 4 chart (assumed red D 0.85 anchor).

## fuji_neopan_guide
- **Fujifilm Professional Data Guide AF3-207U (2005)**
- https://asset.fujifilm.com/www/us/files/2020-03/85d928f44b0df3b2a95913e46608881d/ProfessionalFilmDataGuide.pdf
- Provides: pp. 72–73: Neopan 400 Professional EI 200–3200 and Neopan 1600 Professional EI 400–3200; pp. 76–78: processing tables. Grain response remains estimated.

## schmidt_granularity
- **Bernhard W. Schmidt, Method grain, §3 results table**
- https://www.bernhard-w-schmidt.de/en/methodgrain
- Provides: Optional B&W developer references in developer_rms.json: fitted 48 µm equivalent RMS at optical D=1. Study conditions vary; base subtraction unspecified.

## kodak_f4017
- **KODAK PROFESSIONAL TRI-X 400 Film - Technical Data F-4017 (2007)**
- https://125px.com/docs/film/kodak/f4017-400TX-2007.pdf
- Provides: Diffuse RMS granularity (48 um aperture, net density 1.0, 12x, HC-110 B)

## kodak_f4016
- **KODAK PROFESSIONAL T-MAX 100 Film - Technical Data F-4016 (2018)**
- https://125px.com/docs/film/kodak/f4016_tmax_100-2018.pdf
- Provides: Diffuse RMS granularity + resolving power (D-76)

## kodak_f4043
- **KODAK PROFESSIONAL T-MAX 400 Film - Technical Data F-4043 (2016)**
- https://125px.com/docs/film/kodak/f4043_TMax_400-2016.pdf
- Provides: Diffuse RMS granularity + resolving power (D-76)

## kodak_e4024
- **KODAK EKTACHROME E100G Film - E-4024**
- https://125px.com/docs/film/kodak/e4024-Ektachrome_E100G.pdf
- Provides: Diffuse RMS granularity (rms 8)

## kodak_e4046
- **KODAK PROFESSIONAL EKTAR 100 Film - E-4046 (2016)**
- https://125px.com/docs/film/kodak/e4046_ektar_100-2016.pdf
- Provides: 35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: <25, 38, 66. The renderer retains 24 as its relative index input only.

## kodak_e7022
- **KODAK GOLD 200 Film - E-7022 (2016)**
- https://125px.com/docs/film/kodak/E7022_Gold_200-2016.pdf
- Provides: Print Grain Index table (35 mm, 4x6 in / 4.4x)

## kodak_e7023
- **KODAK ULTRA MAX 400 Film - E-7023 (2016)**
- https://125px.com/docs/film/kodak/E7023_max_400-2016.pdf
- Provides: Print Grain Index table (35 mm, 4x6 in / 4.4x): 46; RGB characteristic curves replace the 2007 E-7019 edition used for C-41 layer guides.

## kodak_e4051
- **KODAK PROFESSIONAL PORTRA 160 Film - E-4051 (2016)**
- https://125px.com/docs/film/kodak/e4051_Portra_160-2016.pdf
- Provides: 35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: 28, 50, 79

## kodak_e4050
- **KODAK PROFESSIONAL PORTRA 400 Film - E-4050 (2016)**
- https://125px.com/docs/film/kodak/e4050_portra_400-2016.pdf
- Provides: 35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: 37, 59, 89

## kodak_e4040
- **KODAK PROFESSIONAL PORTRA 800 Film - E-4040 (2016)**
- https://125px.com/docs/film/kodak/e4040_portra_800-2016.pdf
- Provides: 35 mm Print Grain Index at 4.4x, 8.8x and 17.8x: 48, 70, 99; p. 4 characteristic curves for EI 800, Push 1 (EI 1600) and Push 2 (EI 3200) vector-traced for Layered push tone response (normal curve also in c41_response.json).

## kodak_5294_granularity
- **KODAK EKTACHROME 100D Color Reversal Film 5294/7294 - Technical Data H-1-5294 (March 2026)**
- https://www.kodak.com/content/products-brochures/motion-picture/KODAK-EKTACHROME-100D-5294-7294-technical-information.pdf
- Provides: p. 3 rms Granularity: RGB granularity vs density curves (48 um aperture, tungsten filtered to 5500 K, E-6), approximate readings at D 1.4-3.4. Used only as a labelled sibling proxy for the high-density (D > 1.4) shape of Ektachrome E100 layered texture; E100 E-4000 supplies the scalar RMS 8 anchor at gross D=1.0. Kodak does not state the emulsions are identical.

## kodak_e58
- **KODAK Publication E-58 - Print Grain Index (2000)**
- https://125px.com/docs/techpubs/kodak/e58-2000_07.pdf
- Provides: PGI 25 is the approximate visual threshold; 2 units for a 50% just-noticeable difference (product sheets quote 4 units for 90% of observers)

## kodak_vision3_500t
- **KODAK VISION3 500T 5219 - Technical Information TI2647**
- https://125px.com/docs/motionpicture/kodak/5219-Vision3-500T-tech.pdf
- Provides: Diffuse RMS granularity curves (R/G/B, 48 um aperture) - curve only, no single value

## kodak_vision3_50d
- **KODAK VISION3 50D 5203 - Technical Information TI2657**
- https://125px.com/docs/motionpicture/kodak_2018/5203_ti2657.pdf
- Provides: Diffuse RMS granularity curves (R/G/B, 48 um aperture) - curve only, no single value

## kodak_vision3_250d
- **KODAK VISION3 250D 5207/7207 - Technical Information H-1-5207 (March 2026, AHU revision)**
- https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-250D-5207-7207-technical-information.pdf
- Provides: Diffuse RMS granularity curves (R/G/B, 48 um aperture) - curve only; EI 250 daylight / 64 tungsten (80A); anti-halation undercoat (AHU) replaces the remjet backing (no halation); reciprocity 1/1000-1 s

## cinestill_400d
- **CineStill 400Dynamic product launch (March 2022), launch FAQ and CineStill Help Center**
- https://cinestillfilm.com/blogs/news/more-color-film-introducing-cinestill-400dynamic
- Provides: ISO 400 daylight colour negative produced by Kodak for CineStill on Vision3 250D-derived emulsion technology; built as a distinct still-photography film and never had a rem-jet layer (process-surviving anti-static coating); EI 200-800 normal, push up to 3200; soft red halation can occur at overexposed highlights. CineStill publicly describes 400D as a new still-film design rather than a repackaged motion-picture stock; the VISION3 250D H-1 curves remain an explicit proxy.

## cinestill_faq
- **CineStill Film - Frequently Asked Questions**
- https://cinestillfilm.com/pages/frequently-asked-questions
- Provides: Halation explanation: CineStill colour films are made without the anti-halation/rem-jet layer and are more sensitive to halation than other colour films; 400D never had a rem-jet layer and has a process-surviving anti-static coating.

## cinestill_premoval
- **CineStill Help Center - Is the Cs41 kit for C-41 or ECN-2 processing?**
- https://help.cinestillfilm.com/hc/en-us/articles/360025781571-Is-the-Cs41-kit-for-C-41-or-ECN-2-processing
- Provides: CineStill 50D and 800T are made from Kodak Vision3 motion-picture emulsions with CineStill's proprietary premoval process to make them compatible with C-41 chemistry.

## cinestill_800t_push
- **CineStill Help Center - When should I push CineStill 800Tungsten? and 800T product page**
- https://help.cinestillfilm.com/hc/en-us/articles/360028874892-When-should-I-push-CineStill-800Tungsten
- Provides: Official 800T exposure/push guidance: no push EI 200-1000; +1 push EI 800-2000; +2 push EI 1250-3200; +3 push EI 1600-3200 (added contrast). Treat as high-speed ISO 800 in C-41.

## cinestill_50d
- **CineStill 50Daylight product page and CineStill blog 'Go Slow: CineStill 50Daylight'**
- https://cinestillfilm.com/products/50daylight-36exp-135-fine-grain-color-film-35mm-roll
- Provides: EI 50 daylight colour negative; rate EI 12-100 without push processing; push/pull processing supported (CineStill demonstrates +2 push to EI 200); lower EI increases halation.

## cinestill_c41
- **CineStill Cs2 / Cn2 product page and C-41 vs ECN-2 process notes**
- https://cinestillfilm.com/products/cs2-cine-simplified-ecn-2-bath-kit-low-contrast-motion-picture-color-negatives-for-ecp-scanning
- Provides: ECN-2 negatives have ~1.6 (6-stop) optical density range vs ~2.2 (8-stop) for C-41 (30%+ more tonal range); target C-41 gamma 0.60-0.65 vs ECN-2 0.45-0.55.

## cinestill_c41_curves
- **CineStill 800T 21-step sensitometric characteristic curves: Cs41 vs Cs2 (published product-page image)**
- https://cdn.shopify.com/s/files/1/0339/5113/files/Sensitometric_Curves_Small_e6f46c28-1473-4348-9cd4-bde75bc1c745_2048x2048.jpg?v=1607588302
- Provides: R/G/B Status M density curves for CineStill 800T processed in Cs41 (C-41) and Cs2 (ECN-2), 3200 K tungsten 1/50 s, camera stops -8..+8; top-left Cs41 panel raster-digitized here (1200x1200 source image, approx. +/-0.03 D). Central slopes measured ~0.59 R / 0.60 G / 0.64 B, consistent with CineStill's 0.60-0.65 Cs41 target gamma.

## ilford_delta100
- **ILFORD DELTA 100 PROFESSIONAL Technical Information**
- https://www.ilfordphoto.com/amfile/file/download/file/3/product/680/
- Provides: Exposure index range EI 50-200 and recommended development

## ilford_delta400
- **ILFORD DELTA 400 PROFESSIONAL Technical Information (2018)**
- https://ilfordphoto.com/amfile/file/download/file/1915/product/684
- Provides: Exposure index range EI 200-3200 with adapted development

## ilford_delta3200
- **ILFORD DELTA 3200 PROFESSIONAL Technical Information**
- https://www.ilfordphoto.com/amfile/file/download/file/1913/product/683
- Provides: Nominal ISO 1000, metering range EI 400-6400, ratings up to EI 25000

## ilford_hp5
- **ILFORD HP5 Plus Technical Information (2018)**
- https://www.ilfordphoto.com/amfile/file/download/file/1903/product/686
- Provides: Exposure index range EI 400-3200 with push processing

## ilford_fp4
- **ILFORD FP4 Plus Technical Information (2018)**
- https://www.ilfordphoto.com/amfile/file/download/file/1919/product/690/
- Provides: Exposure index range EI 50-200

## ilford_panf
- **ILFORD PAN F Plus Technical Information**
- https://ilfordphoto.com/amfile/file/download/file/1905/product/699
- Provides: Exposure index range EI 25-50

## ilford_reciprocity
- **ILFORD Film Reciprocity Failure Compensation (v2, 2024)**
- https://ilfordphoto.com/wp/wp-content/uploads/2024/05/Reciprocity-Failure-Compensation-v2.pdf
- Provides: Corrected long-exposure formula Ta = Tm^P with per-film factors: Pan F+ 1.33, Delta 100 1.26, Delta 400 1.41, Delta 3200 1.33, FP4+ 1.26, HP5+ 1.31

## kodak_vision3_50d_curves
- **Kodak Vision3 50D 5203 sensitometric curves (H-1-5203)**
- https://125px.com/docs/motionpicture/kodak/2018/5203_ti2657.pdf
- Provides: B/G/R sensitometric curves, page 4, raster-traced from the embedded chart bitmap against camera stops -8..+8 (Status M density; approx. +/-0.02-0.03 D pixel quantization; red curve dotted).

## kodak_vision3_500t_curves
- **Kodak Vision3 500T 5219 sensitometric curves (H-1-5219)**
- https://125px.com/docs/motionpicture/kodak/5219-Vision3-500T-tech.pdf
- Provides: B/G/R sensitometric curves, page 3, raster-traced from the embedded chart bitmap against camera stops -8..+8 (Status M density; approx. +/-0.02-0.03 D pixel quantization).

## kodak_vision3_250d_curves
- **Kodak Vision3 250D 5207/7207 sensitometric curves (H-1-5207)**
- https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-250D-5207-7207-technical-information.pdf
- Provides: B/G/R sensitometric curves, page 3, raster-traced from the embedded chart bitmap against camera stops -8..+8 (Status M density; approx. +/-0.02-0.03 D pixel quantization).

## kodak_tmax100_curves
- **Kodak T-Max 100 F-4016 characteristic curves (read visually)**
- https://125px.com/docs/film/kodak/f4016_tmax_100-2018.pdf
- Provides: Characteristic curves for 6 / 7.5 / 10 min D-76, page 8 (manual visual read, +/-0.05 density)

## fuji_velvia50
- **FUJICHROME Velvia 50 Professional [RVP50] - Product Information Bulletin**
- https://125px.com/docs/film/fuji/velvia_50_datasheet.pdf
- Provides: Diffuse RMS granularity 9 + resolving power

## fuji_velvia100
- **FUJICHROME Velvia 100 Professional [RVP100] - Product Information Bulletin**
- https://125px.com/docs/film/fuji/velvia_100_datasheet.pdf
- Provides: Diffuse RMS granularity 8 + resolving power

## fuji_provia100f
- **FUJICHROME PROVIA 100F Professional [RDP III] - Data Sheet**
- https://125px.com/docs/film/fuji/provia_100f_datasheet.pdf
- Provides: Diffuse RMS granularity 8 + resolving power

## fuji_provia400x
- **FUJICHROME PROVIA 400X Professional [RXP] - Product Information Bulletin**
- https://125px.com/docs/film/fuji/Provia_400X_PIB_1007.pdf
- Provides: Diffuse RMS granularity 11 + resolving power

## fuji_provia400f
- **FUJICHROME PROVIA 400F Professional [RHP III] - Data Sheet AF3-066E (2003) and Fujifilm Professional Data Guide push/pull table**
- https://125px.com/docs/film/fuji/PROVIA400FAF3-066E_1.pdf
- Provides: Push/pull -1/2 stop (EI 280) to +3 stops (EI 3200), up to +3-1/2 stops (EI 4800) depending on subject; first-developer times 5/6/7/8/11/14/15:30 min for -1/2, N, +1/2, +1, +2, +3, +3-1/2; no reciprocity correction 1/4000-32 s.

## fuji_pro160s
- **FUJICOLOR PRO 160S - Data Sheet**
- https://125px.com/docs/film/fuji/pro_160s_datasheet.pdf
- Provides: Diffuse RMS granularity 3 (Fujifilm colour-negative scale) + resolving power; C-41 characteristic curves vector-traced from the p. 8 chart (assumed red D 0.85 anchor).

## fuji_pro400h
- **FUJICOLOR PRO 400H - Data Sheet**
- https://125px.com/docs/film/fuji/pro_400h_datasheet.pdf
- Provides: Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power; C-41 characteristic curves vector-traced from the p. 8 chart (assumed red D 0.85 anchor).

## fuji_superia400
- **FUJICOLOR SUPERIA X-TRA 400 [CH] - Product Information Bulletin**
- https://125px.com/docs/film/fuji/superia_xtra400_datasheet.pdf
- Provides: Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power; C-41 characteristic curves vector-traced from the p. 6 chart (assumed red D 0.85 anchor).

## fuji_acros
- **FUJIFILM NEOPAN 100 ACROS - Data Sheet AF3-095E**
- https://125px.com/docs/film/fuji/NeopanAcros100.pdf
- Provides: Diffuse RMS granularity 7 + resolving power (read via OCR, page 4)

## fuji_bw_guide
- **Fujifilm Black-and-White Films Professional Data Guide (Neopan 100 Acros, Neopan 400, Neopan 1600)**
- https://www.bw-reeltime.com/tech/fuji-FilmNBDataGuide.pdf
- Provides: Neopan 100 Acros processing table: D-76 at 20 C, EI 100 = 8.5 min and EI 200 = 12 min; HC-110 dilution B includes EI 80 = 5.5 min; EI 100/200 supported. Different from the later Acros II AF3-0258E times.

## agfa_films
- **AGFA Professional Film range brochure (Optima II, Portrait XPS, Ultra, RSX II, APX, Scala)**
- https://125px.com/docs/film/agfa/agfa_films.pdf
- Provides: RMS granularity (x1000) + resolving power for Agfa emulsions; used as class data for the AgfaPhoto-era stocks

## iso10505
- **ISO 10505:2009 - Photography: Root mean square granularity of photographic films**
- https://www.iso.org/standard/41634.html
- Provides: Standard measurement definition for RMS granularity (48 um aperture, D=1.0)

## wikipedia_filmgrain
- **Wikipedia - Film grain (RMS granularity, Selwyn granularity)**
- https://en.wikipedia.org/wiki/Film_grain
- Provides: Physical definitions and Selwyn's law

## wikipedia_tabular
- **Wikipedia - Tabular-grain film**
- https://en.wikipedia.org/wiki/Tabular-grain_film
- Provides: Emulsion morphology: tabular vs cubic, T-GRAIN, core-shell

## wikipedia_halation
- **Wikipedia - Anti-halation backing / halation**
- https://en.wikipedia.org/wiki/Anti-halation_backing
- Provides: Halation mechanism (red blow-out around highlights when anti-halation/rem-jet is absent)

## kodak_tgrain_paper
- **Kofron & Booms, 'KODAK T-Grain Emulsions in Color Films', J. Soc. Photogr. Sci. Tech. Japan 49(6), 1986**
- https://www.jstage.jst.go.jp/article/photogrst1964/49/6/49_6_499/_pdf
- Provides: Tabular grain dimensions: equivalent circular diameter 2.33 um, thickness 0.12 um (aspect 22.6:1) for an experimental emulsion; 3:1-5:1 aspect for production tabular colour emulsions; cubic reference emulsions ~1-1.4 um. Class-level size ranges only.

## kodak_5222
- **EASTMAN DOUBLE-X Negative Film 5222 / 7222 Technical Data (H-1-5222)**
- https://www.kodak.com/content/products-brochures/motion-picture/EASTMAN-DOUBLE-X-technical-information.pdf
- Provides: H-1-5222, March 2026, p. 2: RMS 14 at net visual D=1.0, 48 µm aperture, tungsten, D-96 at 21 °C. Resolving power 32/100 lines/mm. Parent reference for BwXX.

## cinestill_bwxx
- **New Black and White Film from CineStill! Limited Release of Double-X**
- https://cinestillfilm.com/blogs/news/new-black-and-white-film-from-cinestill-limited-release-of-double-x
- Provides: BwXX and Eastman Double-X 5222; EI 250 daylight / 200 tungsten, push up to EI 1600 with some developers.

## grainifier_bwxx
- **grainifier v0.1.0 measured Double-X 5222 profile (bwxx-1pass.json, CC BY 4.0)**
- https://doi.org/10.5281/zenodo.22170495
- Provides: 124 single-pass 4000 dpi Nikon Coolscan V ED frames of Double-X 5222 EI 250: density-binned sigma_D, scanner noise estimate, autocorrelation, 2-D NPS.

## kodak_f4001
- **KODAK PROFESSIONAL T-MAX P3200 Film - Technical Data F-4001 (Rev. 3-18)**
- https://business.kodakmoments.com/sites/default/files/files/products/F4001.pdf
- Provides: Image Structure: diffuse RMS granularity 18 (48 um aperture, net diffuse D=1.0, D-76 at 20 C, EI 800).

## kodak_aerocolor
- **KODAK AEROCOLOR IV Negative Film 2460 - Data Sheet AS-2652 (New 10-09)**
- https://www.kodak.com/content/pdfs/amc/KODAK-AEROCOLOR-IV-Negative-Film-2460-datasheet-en.pdf
- Provides: Image Structure & Processing: net green diffuse RMS 8.5 at ISO A 80 (C-41 3:15), 13.0 at ISO A 100 (+60 s), 15.5 at ISO A 125 (+120 s); 48 um aperture, D=1.0. C-41 push table (p. 4): Push 0-4 at 3:15/3:45/4:15/4:45/5:15 min, contrast 0.63/0.70/0.78/0.84/0.90, ISO A 80/90/100/110/125; RMS is printed only for Push 0/2/4.

## agfa_films_2002
- **AGFA consumer film range, F-AF-E5 (10/2002, 5th edition, Leverkusen)**
- https://pixls-discuss.s3.dualstack.us-east-1.amazonaws.com/original/3X/d/7/d7e48196d8cbed1b113474864c6db16606702a46.pdf
- Provides: 48 um diffuse RMS at visual diffuse D=1.0: Agfacolor Vista 100 4.0, Vista 200 4.3, Vista 400 4.5, Vista 800 5.0; Agfachrome CTprecisa 100 10.0, 200 12.0. Pre-2005 Leverkusen only.

## agfa_films_2003
- **AGFA Professional film range, F-PF-E3 (2003, Leverkusen)**
- https://www.tate.org.uk/documents/598/page_6_7_agfa_stocks_0.pdf
- Provides: 48 um diffuse RMS at visual diffuse D=1.0: Agfapan APX 400 14.0. Original Leverkusen APX; distinct from later AgfaPhoto APX New.

## fuji_af3_141e
- **Fujifilm Professional Data Guide AF3-141E (2002-10-07)**
- https://files.fotopolis.pl/download/FUJIFILM_PROFESSIONAL_DATA_GUIDE_2002.pdf
- Provides: Diffuse RMS granularity at D-min + 1.0 (48 um aperture): Fujicolor NPC 160 Professional 4.0; Fujicolor Superia X-TRA 800 / Press 800 5.0.

## agfa_aviphot_x100
- **Agfa Aviphot Color X100 PE1 - Technical Data (2004-06-15)**
- http://www.agfa.com/docs/sp/aerial/aviphot_x100_2004-06-15_en.pdf
- Provides: Granularity section: 48 um diffuse RMS 6.0 at visual diffuse D=1.0, 5500 K daylight, AP 70 / C-41 3:17; ISO 100 at 3:15 and ISO 160 at 5:20 (push capable); unmasked polyester base (0.10 mm base, 0.127 mm total).

## fuji_neopan400
- **FUJIFILM DATA SHEET - NEOPAN 400 Professional (AF3-706E)**
- https://125px.com/docs/film/fuji/Neopan400.pdf
- Provides: p. 8 Characteristic Curves, 135 size, D-76 20°C small tank: 12 min (G=0.83), 8¾ min (G=0.65) and 7½ min (G=0.54) curves; 8¾-minute curve raster-digitized for H&D slope modulation. Also p. 4 processing tables (EI/developer times).

## fuji_neopan1600
- **FUJIFILM DATA SHEET - NEOPAN 1600 Professional (AF3-608E(N))**
- https://125px.com/docs/film/fuji/Neopan1600.pdf
- Provides: PDF p. 7 (8-page 125px scan) Characteristic Curves, D-76 20°C small tank: 7½ min (G=0.81), 5¾ min (G=0.59) and 4 min (G=0.48) curves; 5¾-minute curve raster-digitized at 300 dpi for H&D slope modulation.

## fuji_af3_207u
- **Fujifilm Professional Film Data Guide AF3-207U**
- https://asset.fujifilm.com/www/us/files/2020-03/3ab271f46f8d71c7e4c91bcedb7de050/ProfessionalFilmDataGuide.pdf
- Provides: Technical data pp. 48-69 (48 um aperture, 12x, density 1.0 above minimum): confirms Velvia 50 9; Velvia 100 / 100F 8; Provia 100F 8; Astia 100F 7; Provia 400F and Sensia 400 13; Pro 160S / 160C 3; NPL 160 4; Pro 400H 4; Pro 800Z 5; Superia 100 4; Superia 200 4; Superia X-TRA 400 4; True Definition 400 5; Superia X-TRA 800 5; Superia 1600 7, plus resolving power. pp. 72-78: Neopan 400/1600 exposure-index ranges. pp. 120-121: useable EI ranges for RVP (35-100), RVP100F (70-200), RDPIII (70-400), RAP100F (70-400), RHPIII (280-4800), RTPII (45-125). C-41 characteristic curves vector-traced from pp. 31/34 (PDF indices 30/33) for Pro 800Z, Superia 1600 and Superia X-TRA 800 (assumed red D 0.85 anchor).

## kodak_e163
- **KODAK PROFESSIONAL EKTACHROME Film E100VS - Technical Data E-163 (September 2005)**
- https://125px.com/docs/film/kodak/e163-Ektachrome_E100VS.pdf
- Provides: Diffuse rms granularity 11 (gross diffuse visual D=1.0, 48 um aperture, 12x); T-GRAIN emulsion; vivid VS palette; no reciprocity correction 1/10,000-10 s.

## kodak_e28
- **KODAK PROFESSIONAL EKTACHROME Film E200 - Technical Data E-28 (September 2005)**
- https://125px.com/docs/film/kodak/e28-Ektachrome_E200.pdf
- Provides: Diffuse rms granularity 12 (gross diffuse visual D=1.0, 48 um aperture, 12x); T-GRAIN emulsion; push-processing table to EI 800 (EI 320/640/800 at push 1/2/3); no reciprocity correction 1/10,000-10 s.

