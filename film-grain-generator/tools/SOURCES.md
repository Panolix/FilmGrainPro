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
- Provides: Diffuse RMS granularity 4 (48 um aperture, density 1.0 above minimum density); resolving power 50/125

## fuji_natura1600
- **FUJICOLOR NATURA 1600, Product Information Bulletin 013AR313B (Japan, April 2006)**
- https://asset.fujifilm.com/www/jp/files/2024-04/96b634a89ec6a5abda6b70437f4d75a4/datasheet_natura1600_01.pdf
- Provides: p. 1: Nano-structured Sigma grain; p. 3, §§9–11: anti-halation layer, diffuse RMS 7 (48 µm diameter, D-min + 1.0), resolving power 50/125 lines/mm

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

## kodak_e7019
- **KODAK ULTRA MAX 400 Film - E-7019**
- https://125px.com/docs/film/kodak/E7019_en-Ultra_Max_400.pdf
- Provides: Print Grain Index table (35 mm, 4x6 in / 4.4x)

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
- Provides: 35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: 48, 70, 99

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
- **CineStill 400Dynamic product launch (March 2022)**
- https://cinestillfilm.com/blogs/news/more-color-film-introducing-cinestill-400dynamic
- Provides: ISO 400 daylight colour negative based on Vision3 250D with the anti-halation layer removed, designed for C-41; EI 200-800 (push to 3200); soft red halation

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
- **Kodak Vision3 50D 5203 sensitometric curves (read visually)**
- https://125px.com/docs/motionpicture/kodak/2018/5203_ti2657.pdf
- Provides: B/G/R sensitometric curves, page 4 (manual visual read, +/-0.05 density)

## kodak_vision3_500t_curves
- **Kodak Vision3 500T 5219 sensitometric curves (read visually)**
- https://125px.com/docs/motionpicture/kodak/5219-Vision3-500T-tech.pdf
- Provides: B/G/R sensitometric curves, page 3 (manual visual read, +/-0.05 density)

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

## fuji_pro160s
- **FUJICOLOR PRO 160S - Data Sheet**
- https://125px.com/docs/film/fuji/pro_160s_datasheet.pdf
- Provides: Diffuse RMS granularity 3 (Fujifilm colour-negative scale) + resolving power

## fuji_pro400h
- **FUJICOLOR PRO 400H - Data Sheet**
- https://125px.com/docs/film/fuji/pro_400h_datasheet.pdf
- Provides: Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power

## fuji_superia400
- **FUJICOLOR SUPERIA X-TRA 400 [CH] - Product Information Bulletin**
- https://125px.com/docs/film/fuji/superia_xtra400_datasheet.pdf
- Provides: Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power

## fuji_acros
- **FUJIFILM NEOPAN 100 ACROS - Data Sheet AF3-095E**
- https://125px.com/docs/film/fuji/NeopanAcros100.pdf
- Provides: Diffuse RMS granularity 7 + resolving power (read via OCR, page 4)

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
- Provides: Image Structure & Processing: net green diffuse RMS 8.5 at ISO A 80 (C-41 3:15), 13.0 at ISO A 100 (+60 s), 15.5 at ISO A 125 (+120 s); 48 um aperture, D=1.0.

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
- Provides: Granularity section: 48 um diffuse RMS 6.0 at visual diffuse D=1.0, 5500 K daylight, AP 70 / C-41 3:17, unmasked polyester base (0.10 mm base, 0.127 mm total).

## fuji_af3_207u
- **Fujifilm Professional Film Data Guide AF3-207U**
- https://asset.fujifilm.com/www/us/files/2020-03/3ab271f46f8d71c7e4c91bcedb7de050/ProfessionalFilmDataGuide.pdf
- Provides: Technical data pp. 48-69 (48 um aperture, 12x, density 1.0 above minimum): confirms Velvia 50 9; Velvia 100 / 100F 8; Provia 100F 8; Astia 100F 7; Provia 400F and Sensia 400 13; Pro 160S / 160C 3; NPL 160 4; Pro 400H 4; Pro 800Z 5; Superia 100 4; Superia 200 4; Superia X-TRA 400 4; True Definition 400 5; Superia X-TRA 800 5; Superia 1600 7, plus resolving power. pp. 72-78: Neopan 400/1600 exposure-index ranges.

## kodak_e163
- **KODAK PROFESSIONAL EKTACHROME Film E100VS - Technical Data E-163 (September 2005)**
- https://125px.com/docs/film/kodak/e163-Ektachrome_E100VS.pdf
- Provides: Diffuse rms granularity 11 (gross diffuse visual D=1.0, 48 um aperture, 12x); T-GRAIN emulsion; vivid VS palette; no reciprocity correction 1/10,000-10 s.

## kodak_e28
- **KODAK PROFESSIONAL EKTACHROME Film E200 - Technical Data E-28 (September 2005)**
- https://125px.com/docs/film/kodak/e28-Ektachrome_E200.pdf
- Provides: Diffuse rms granularity 12 (gross diffuse visual D=1.0, 48 um aperture, 12x); T-GRAIN emulsion; push-processing table to EI 800 (EI 320/640/800 at push 1/2/3); no reciprocity correction 1/10,000-10 s.

