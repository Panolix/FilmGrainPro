#!/usr/bin/env python3
"""
Build a sourced grain-characterisation dataset for the 57 film stocks in the app.

Outputs:
  - tools/grain_data.json : per-film grain model data with a source reference per field
  - tools/SOURCES.md      : catalogue of the primary documents used
  - grain_model.json      : slim app-facing copy consumed by the Rust backend

Only manufacturer-published values are treated as authoritative. Everything that
is not published by the manufacturer is explicitly marked as derived/estimated in
the `confidence` field and documented in `basis`.
"""

import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def read_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def write_json(path, value):
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(value, fh, indent=2, ensure_ascii=False)
        fh.write("\n")


def write_text(path, text):
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


# ---------------------------------------------------------------------------
# 1. Source catalogue
# ---------------------------------------------------------------------------
SOURCES = {
    "kodak_e4000": {
        "title": "KODAK PROFESSIONAL EKTACHROME Film E100 - Technical Data E-4000 (rev. 8-18)",
        "url": "https://business.kodakmoments.com/sites/default/files/files/products/e4000_ektachrome_100.pdf",
        "provides": "Diffuse RMS granularity 8 (48 um aperture, gross diffuse density 1.0)",
    },
    "ilford_hp5_mp": {
        "title": "ILFORD HP5 Plus negative motion picture film - Fact Sheet",
        "url": "https://bioskoplab.wordpress.com/wp-content/uploads/2011/10/hp5mpic.pdf",
        "provides": "Diffuse RMS granularity 16 (Kodak D-96, 6 min at 75F)",
    },
    "ilford_fp4_mp": {
        "title": "ILFORD FP4 Plus negative motion picture film - Fact Sheet",
        "url": "https://bioskoplab.wordpress.com/wp-content/uploads/2011/10/fp4mpic.pdf",
        "provides": "Diffuse RMS granularity 10 (Kodak D-96, 5.5 min at 75F)",
    },
    "fuji_af3_0249e": {
        "title": "FUJICOLOR C200 - Product Information Bulletin AF3-0249E",
        "url": "https://asset.fujifilm.com/www/us/files/2019-09/cce1e1943550fc3e76c22411066f0100/films_c200_datasheet_01.pdf",
        "provides": "Diffuse RMS granularity 4 (48 um aperture, density 1.0 above minimum density); resolving power 50/125; C-41 characteristic curves raster-digitized from the p. 6 chart (1843x1662 embedded image; assumed red D 0.85 anchor).",
    },
    "fuji_natura1600": {
        "title": "FUJICOLOR NATURA 1600, Product Information Bulletin 013AR313B (Japan, April 2006)",
        "url": "https://asset.fujifilm.com/www/jp/files/2024-04/96b634a89ec6a5abda6b70437f4d75a4/datasheet_natura1600_01.pdf",
        "provides": "p. 1: Nano-structured Sigma grain; p. 3, sections 9-11: anti-halation layer, diffuse RMS 7 (48 um diameter, D-min + 1.0), resolving power 50/125 lines/mm; C-41 characteristic curves vector-traced from the p. 4 chart (assumed red D 0.85 anchor).",
    },
    "fuji_neopan_guide": {
        "title": "Fujifilm Professional Data Guide AF3-207U (2005)",
        "url": "https://asset.fujifilm.com/www/us/files/2020-03/85d928f44b0df3b2a95913e46608881d/ProfessionalFilmDataGuide.pdf",
        "provides": "pp. 72–73: Neopan 400 Professional EI 200–3200 and Neopan 1600 Professional EI 400–3200; pp. 76–78: processing tables. Grain response remains estimated.",
    },
    "schmidt_granularity": {
        "title": "Bernhard W. Schmidt, Method grain, §3 results table",
        "url": "https://www.bernhard-w-schmidt.de/en/methodgrain",
        "provides": "Optional B&W developer references in developer_rms.json: fitted 48 µm equivalent RMS at optical D=1. Study conditions vary; base subtraction unspecified.",
    },
    "kodak_f4017": {
        "title": "KODAK PROFESSIONAL TRI-X 400 Film - Technical Data F-4017 (2007)",
        "url": "https://125px.com/docs/film/kodak/f4017-400TX-2007.pdf",
        "provides": "Diffuse RMS granularity (48 um aperture, net density 1.0, 12x, HC-110 B)",
    },
    "kodak_f4016": {
        "title": "KODAK PROFESSIONAL T-MAX 100 Film - Technical Data F-4016 (2018)",
        "url": "https://125px.com/docs/film/kodak/f4016_tmax_100-2018.pdf",
        "provides": "Diffuse RMS granularity + resolving power (D-76)",
    },
    "kodak_f4043": {
        "title": "KODAK PROFESSIONAL T-MAX 400 Film - Technical Data F-4043 (2016)",
        "url": "https://125px.com/docs/film/kodak/f4043_TMax_400-2016.pdf",
        "provides": "Diffuse RMS granularity + resolving power (D-76)",
    },
    "kodak_e4024": {
        "title": "KODAK EKTACHROME E100G Film - E-4024",
        "url": "https://125px.com/docs/film/kodak/e4024-Ektachrome_E100G.pdf",
        "provides": "Diffuse RMS granularity (rms 8)",
    },
    "kodak_e4046": {
        "title": "KODAK PROFESSIONAL EKTAR 100 Film - E-4046 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4046_ektar_100-2016.pdf",
        "provides": "35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: <25, 38, 66. The renderer retains 24 as its relative index input only.",
    },
    "kodak_e7022": {
        "title": "KODAK GOLD 200 Film - E-7022 (2016)",
        "url": "https://125px.com/docs/film/kodak/E7022_Gold_200-2016.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e7023": {
        "title": "KODAK ULTRA MAX 400 Film - E-7023 (2016)",
        "url": "https://125px.com/docs/film/kodak/E7023_max_400-2016.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x): 46; RGB characteristic curves replace the 2007 E-7019 edition used for C-41 layer guides.",
    },
    "kodak_e4051": {
        "title": "KODAK PROFESSIONAL PORTRA 160 Film - E-4051 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4051_Portra_160-2016.pdf",
        "provides": "35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: 28, 50, 79",
    },
    "kodak_e4050": {
        "title": "KODAK PROFESSIONAL PORTRA 400 Film - E-4050 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4050_portra_400-2016.pdf",
        "provides": "35 mm Print Grain Index at 4.4×, 8.8× and 17.8×: 37, 59, 89",
    },
    "kodak_e4040": {
        "title": "KODAK PROFESSIONAL PORTRA 800 Film - E-4040 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4040_portra_800-2016.pdf",
        "provides": "35 mm Print Grain Index at 4.4x, 8.8x and 17.8x: 48, 70, 99; p. 4 characteristic curves for EI 800, Push 1 (EI 1600) and Push 2 (EI 3200) vector-traced for Layered push tone response (normal curve also in c41_response.json).",
    },
    "kodak_5294_granularity": {
        "title": "KODAK EKTACHROME 100D Color Reversal Film 5294/7294 - Technical Data H-1-5294 (March 2026)",
        "url": "https://www.kodak.com/content/products-brochures/motion-picture/KODAK-EKTACHROME-100D-5294-7294-technical-information.pdf",
        "provides": "p. 3 rms Granularity: RGB granularity vs density curves (48 um aperture, tungsten filtered to 5500 K, E-6), approximate readings at D 1.4-3.4. Used only as a labelled sibling proxy for the high-density (D > 1.4) shape of Ektachrome E100 layered texture; E100 E-4000 supplies the scalar RMS 8 anchor at gross D=1.0. Kodak does not state the emulsions are identical.",
    },
    "kodak_e58": {
        "title": "KODAK Publication E-58 - Print Grain Index (2000)",
        "url": "https://125px.com/docs/techpubs/kodak/e58-2000_07.pdf",
        "provides": "PGI 25 is the approximate visual threshold; 2 units for a 50% just-noticeable difference (product sheets quote 4 units for 90% of observers)",
    },
    "kodak_vision3_500t": {
        "title": "KODAK VISION3 500T 5219 - Technical Information TI2647",
        "url": "https://125px.com/docs/motionpicture/kodak/5219-Vision3-500T-tech.pdf",
        "provides": "Diffuse RMS granularity curves (R/G/B, 48 um aperture) - curve only, no single value",
    },
    "kodak_vision3_50d": {
        "title": "KODAK VISION3 50D 5203 - Technical Information TI2657",
        "url": "https://125px.com/docs/motionpicture/kodak_2018/5203_ti2657.pdf",
        "provides": "Diffuse RMS granularity curves (R/G/B, 48 um aperture) - curve only, no single value",
    },
    "kodak_vision3_250d": {
        "title": "KODAK VISION3 250D 5207/7207 - Technical Information H-1-5207 (March 2026, AHU revision)",
        "url": "https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-250D-5207-7207-technical-information.pdf",
        "provides": "Diffuse RMS granularity curves (R/G/B, 48 um aperture) - curve only; EI 250 daylight / 64 tungsten (80A); "
        "anti-halation undercoat (AHU) replaces the remjet backing (no halation); reciprocity 1/1000-1 s",
    },
    "cinestill_400d": {
        "title": "CineStill 400Dynamic product launch (March 2022), launch FAQ and CineStill Help Center",
        "url": "https://cinestillfilm.com/blogs/news/more-color-film-introducing-cinestill-400dynamic",
        "provides": "ISO 400 daylight colour negative produced by Kodak for CineStill on Vision3 250D-derived emulsion technology; built as a distinct still-photography film and never had a rem-jet layer "
        "(process-surviving anti-static coating); EI 200-800 normal, push up to 3200; soft red halation can occur at overexposed highlights. "
        "CineStill publicly describes 400D as a new still-film design rather than a repackaged motion-picture stock; the VISION3 250D H-1 curves remain an explicit proxy.",
    },
    "cinestill_faq": {
        "title": "CineStill Film - Frequently Asked Questions",
        "url": "https://cinestillfilm.com/pages/frequently-asked-questions",
        "provides": "Halation explanation: CineStill colour films are made without the anti-halation/rem-jet layer and are more sensitive to halation than other colour films; 400D never had a rem-jet layer and has a process-surviving anti-static coating.",
    },
    "cinestill_premoval": {
        "title": "CineStill Help Center - Is the Cs41 kit for C-41 or ECN-2 processing?",
        "url": "https://help.cinestillfilm.com/hc/en-us/articles/360025781571-Is-the-Cs41-kit-for-C-41-or-ECN-2-processing",
        "provides": "CineStill 50D and 800T are made from Kodak Vision3 motion-picture emulsions with CineStill's proprietary premoval process to make them compatible with C-41 chemistry.",
    },
    "cinestill_800t_push": {
        "title": "CineStill Help Center - When should I push CineStill 800Tungsten? and 800T product page",
        "url": "https://help.cinestillfilm.com/hc/en-us/articles/360028874892-When-should-I-push-CineStill-800Tungsten",
        "provides": "Official 800T exposure/push guidance: no push EI 200-1000; +1 push EI 800-2000; +2 push EI 1250-3200; +3 push EI 1600-3200 (added contrast). Treat as high-speed ISO 800 in C-41.",
    },
    "cinestill_50d": {
        "title": "CineStill 50Daylight product page and CineStill blog 'Go Slow: CineStill 50Daylight'",
        "url": "https://cinestillfilm.com/products/50daylight-36exp-135-fine-grain-color-film-35mm-roll",
        "provides": "EI 50 daylight colour negative; rate EI 12-100 without push processing; push/pull processing supported (CineStill demonstrates +2 push to EI 200); lower EI increases halation.",
    },
    "cinestill_c41": {
        "title": "CineStill Cs2 / Cn2 product page and C-41 vs ECN-2 process notes",
        "url": "https://cinestillfilm.com/products/cs2-cine-simplified-ecn-2-bath-kit-low-contrast-motion-picture-color-negatives-for-ecp-scanning",
        "provides": "ECN-2 negatives have ~1.6 (6-stop) optical density range vs ~2.2 (8-stop) for C-41 (30%+ more tonal range); target C-41 gamma 0.60-0.65 vs ECN-2 0.45-0.55.",
    },
    "cinestill_c41_curves": {
        "title": "CineStill 800T 21-step sensitometric characteristic curves: Cs41 vs Cs2 (published product-page image)",
        "url": "https://cdn.shopify.com/s/files/1/0339/5113/files/Sensitometric_Curves_Small_e6f46c28-1473-4348-9cd4-bde75bc1c745_2048x2048.jpg?v=1607588302",
        "provides": "R/G/B Status M density curves for CineStill 800T processed in Cs41 (C-41) and Cs2 (ECN-2), 3200 K tungsten 1/50 s, camera stops -8..+8; top-left Cs41 panel raster-digitized here (1200x1200 source image, approx. +/-0.03 D). Central slopes measured ~0.59 R / 0.60 G / 0.64 B, consistent with CineStill's 0.60-0.65 Cs41 target gamma.",
    },
    "ilford_delta100": {
        "title": "ILFORD DELTA 100 PROFESSIONAL Technical Information",
        "url": "https://www.ilfordphoto.com/amfile/file/download/file/3/product/680/",
        "provides": "Exposure index range EI 50-200 and recommended development",
    },
    "ilford_delta400": {
        "title": "ILFORD DELTA 400 PROFESSIONAL Technical Information (2018)",
        "url": "https://ilfordphoto.com/amfile/file/download/file/1915/product/684",
        "provides": "Exposure index range EI 200-3200 with adapted development",
    },
    "ilford_delta3200": {
        "title": "ILFORD DELTA 3200 PROFESSIONAL Technical Information",
        "url": "https://www.ilfordphoto.com/amfile/file/download/file/1913/product/683",
        "provides": "Nominal ISO 1000, metering range EI 400-6400, ratings up to EI 25000",
    },
    "ilford_hp5": {
        "title": "ILFORD HP5 Plus Technical Information (2018)",
        "url": "https://www.ilfordphoto.com/amfile/file/download/file/1903/product/686",
        "provides": "Exposure index range EI 400-3200 with push processing",
    },
    "ilford_fp4": {
        "title": "ILFORD FP4 Plus Technical Information (2018)",
        "url": "https://www.ilfordphoto.com/amfile/file/download/file/1919/product/690/",
        "provides": "Exposure index range EI 50-200",
    },
    "ilford_panf": {
        "title": "ILFORD PAN F Plus Technical Information",
        "url": "https://ilfordphoto.com/amfile/file/download/file/1905/product/699",
        "provides": "Exposure index range EI 25-50",
    },
    "ilford_reciprocity": {
        "title": "ILFORD Film Reciprocity Failure Compensation (v2, 2024)",
        "url": "https://ilfordphoto.com/wp/wp-content/uploads/2024/05/Reciprocity-Failure-Compensation-v2.pdf",
        "provides": "Corrected long-exposure formula Ta = Tm^P with per-film factors: Pan F+ 1.33, Delta 100 1.26, "
        "Delta 400 1.41, Delta 3200 1.33, FP4+ 1.26, HP5+ 1.31",
    },
    "kodak_vision3_50d_curves": {
        "title": "Kodak Vision3 50D 5203 sensitometric curves (H-1-5203)",
        "url": "https://125px.com/docs/motionpicture/kodak/2018/5203_ti2657.pdf",
        "provides": "B/G/R sensitometric curves, page 4, raster-traced from the embedded chart bitmap against camera stops -8..+8 (Status M density; approx. +/-0.02-0.03 D pixel quantization; red curve dotted).",
    },
    "kodak_vision3_500t_curves": {
        "title": "Kodak Vision3 500T 5219 sensitometric curves (H-1-5219)",
        "url": "https://125px.com/docs/motionpicture/kodak/5219-Vision3-500T-tech.pdf",
        "provides": "B/G/R sensitometric curves, page 3, raster-traced from the embedded chart bitmap against camera stops -8..+8 (Status M density; approx. +/-0.02-0.03 D pixel quantization).",
    },
    "kodak_vision3_250d_curves": {
        "title": "Kodak Vision3 250D 5207/7207 sensitometric curves (H-1-5207)",
        "url": "https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-250D-5207-7207-technical-information.pdf",
        "provides": "B/G/R sensitometric curves, page 3, raster-traced from the embedded chart bitmap against camera stops -8..+8 (Status M density; approx. +/-0.02-0.03 D pixel quantization).",
    },
    "kodak_tmax100_curves": {
        "title": "Kodak T-Max 100 F-4016 characteristic curves (read visually)",
        "url": "https://125px.com/docs/film/kodak/f4016_tmax_100-2018.pdf",
        "provides": "Characteristic curves for 6 / 7.5 / 10 min D-76, page 8 (manual visual read, +/-0.05 density)",
    },
    "fuji_velvia50": {
        "title": "FUJICHROME Velvia 50 Professional [RVP50] - Product Information Bulletin",
        "url": "https://125px.com/docs/film/fuji/velvia_50_datasheet.pdf",
        "provides": "Diffuse RMS granularity 9 + resolving power",
    },
    "fuji_velvia100": {
        "title": "FUJICHROME Velvia 100 Professional [RVP100] - Product Information Bulletin",
        "url": "https://125px.com/docs/film/fuji/velvia_100_datasheet.pdf",
        "provides": "Diffuse RMS granularity 8 + resolving power",
    },
    "fuji_provia100f": {
        "title": "FUJICHROME PROVIA 100F Professional [RDP III] - Data Sheet",
        "url": "https://125px.com/docs/film/fuji/provia_100f_datasheet.pdf",
        "provides": "Diffuse RMS granularity 8 + resolving power",
    },
    "fuji_provia400x": {
        "title": "FUJICHROME PROVIA 400X Professional [RXP] - Product Information Bulletin",
        "url": "https://125px.com/docs/film/fuji/Provia_400X_PIB_1007.pdf",
        "provides": "Diffuse RMS granularity 11 + resolving power",
    },
    "fuji_provia400f": {
        "title": "FUJICHROME PROVIA 400F Professional [RHP III] - Data Sheet AF3-066E (2003) and Fujifilm Professional Data Guide push/pull table",
        "url": "https://125px.com/docs/film/fuji/PROVIA400FAF3-066E_1.pdf",
        "provides": "Push/pull -1/2 stop (EI 280) to +3 stops (EI 3200), up to +3-1/2 stops (EI 4800) depending on subject; first-developer times 5/6/7/8/11/14/15:30 min for -1/2, N, +1/2, +1, +2, +3, +3-1/2; no reciprocity correction 1/4000-32 s.",
    },
    "fuji_pro160s": {
        "title": "FUJICOLOR PRO 160S - Data Sheet",
        "url": "https://125px.com/docs/film/fuji/pro_160s_datasheet.pdf",
        "provides": "Diffuse RMS granularity 3 (Fujifilm colour-negative scale) + resolving power; C-41 characteristic curves vector-traced from the p. 8 chart (assumed red D 0.85 anchor).",
    },
    "fuji_pro400h": {
        "title": "FUJICOLOR PRO 400H - Data Sheet",
        "url": "https://125px.com/docs/film/fuji/pro_400h_datasheet.pdf",
        "provides": "Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power; C-41 characteristic curves vector-traced from the p. 8 chart (assumed red D 0.85 anchor).",
    },
    "fuji_superia400": {
        "title": "FUJICOLOR SUPERIA X-TRA 400 [CH] - Product Information Bulletin",
        "url": "https://125px.com/docs/film/fuji/superia_xtra400_datasheet.pdf",
        "provides": "Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power; C-41 characteristic curves vector-traced from the p. 6 chart (assumed red D 0.85 anchor).",
    },
    "fuji_acros": {
        "title": "FUJIFILM NEOPAN 100 ACROS - Data Sheet AF3-095E",
        "url": "https://125px.com/docs/film/fuji/NeopanAcros100.pdf",
        "provides": "Diffuse RMS granularity 7 + resolving power (read via OCR, page 4)",
    },
    "fuji_bw_guide": {
        "title": "Fujifilm Black-and-White Films Professional Data Guide (Neopan 100 Acros, Neopan 400, Neopan 1600)",
        "url": "https://www.bw-reeltime.com/tech/fuji-FilmNBDataGuide.pdf",
        "provides": "Neopan 100 Acros processing table: D-76 at 20 C, EI 100 = 8.5 min and EI 200 = 12 min; HC-110 dilution B includes EI 80 = 5.5 min; EI 100/200 supported. Different from the later Acros II AF3-0258E times.",
    },
    "agfa_films": {
        "title": "AGFA Professional Film range brochure (Optima II, Portrait XPS, Ultra, RSX II, APX, Scala)",
        "url": "https://125px.com/docs/film/agfa/agfa_films.pdf",
        "provides": "RMS granularity (x1000) + resolving power for Agfa emulsions; used as class data for the AgfaPhoto-era stocks",
    },
    "iso10505": {
        "title": "ISO 10505:2009 - Photography: Root mean square granularity of photographic films",
        "url": "https://www.iso.org/standard/41634.html",
        "provides": "Standard measurement definition for RMS granularity (48 um aperture, D=1.0)",
    },
    "wikipedia_filmgrain": {
        "title": "Wikipedia - Film grain (RMS granularity, Selwyn granularity)",
        "url": "https://en.wikipedia.org/wiki/Film_grain",
        "provides": "Physical definitions and Selwyn's law",
    },
    "wikipedia_tabular": {
        "title": "Wikipedia - Tabular-grain film",
        "url": "https://en.wikipedia.org/wiki/Tabular-grain_film",
        "provides": "Emulsion morphology: tabular vs cubic, T-GRAIN, core-shell",
    },
    "wikipedia_halation": {
        "title": "Wikipedia - Anti-halation backing / halation",
        "url": "https://en.wikipedia.org/wiki/Anti-halation_backing",
        "provides": "Halation mechanism (red blow-out around highlights when anti-halation/rem-jet is absent)",
    },
    "kodak_tgrain_paper": {
        "title": "Kofron & Booms, 'KODAK T-Grain Emulsions in Color Films', J. Soc. Photogr. Sci. Tech. Japan 49(6), 1986",
        "url": "https://www.jstage.jst.go.jp/article/photogrst1964/49/6/49_6_499/_pdf",
        "provides": "Tabular grain dimensions: equivalent circular diameter 2.33 um, thickness 0.12 um "
        "(aspect 22.6:1) for an experimental emulsion; 3:1-5:1 aspect for production tabular "
        "colour emulsions; cubic reference emulsions ~1-1.4 um. Class-level size ranges only.",
    },
}

# ---------------------------------------------------------------------------
# 2. Per-film collected data
#    grain: (metric, value, scale, source)  metric in {rms_diffuse, pgi, None}
#    morph: tabular | core_shell | cubic | sigma
# ---------------------------------------------------------------------------
# Emulsion class: bw_neg | color_neg | color_rev
SOURCES.update(
    {
        "kodak_5222": {
            "title": "EASTMAN DOUBLE-X Negative Film 5222 / 7222 Technical Data (H-1-5222)",
            "publisher": "Eastman Kodak Company",
            "url": "https://www.kodak.com/content/products-brochures/motion-picture/EASTMAN-DOUBLE-X-technical-information.pdf",
            "provides": "H-1-5222, March 2026, p. 2: RMS 14 at net visual D=1.0, 48 µm aperture, tungsten, D-96 at 21 °C. Resolving power 32/100 lines/mm. Parent reference for BwXX.",
        },
        "cinestill_bwxx": {
            "title": "New Black and White Film from CineStill! Limited Release of Double-X",
            "url": "https://cinestillfilm.com/blogs/news/new-black-and-white-film-from-cinestill-limited-release-of-double-x",
            "provides": "BwXX and Eastman Double-X 5222; EI 250 daylight / 200 tungsten, push up to EI 1600 with some developers.",
        },
        "grainifier_bwxx": {
            "title": "grainifier v0.1.0 measured Double-X 5222 profile (bwxx-1pass.json, CC BY 4.0)",
            "publisher": "Pontus Fyhr (Zenodo DOI 10.5281/zenodo.22170495)",
            "url": "https://doi.org/10.5281/zenodo.22170495",
            "provides": "124 single-pass 4000 dpi Nikon Coolscan V ED frames of Double-X 5222 EI 250: density-binned sigma_D, scanner noise estimate, autocorrelation, 2-D NPS.",
        },
        "kodak_f4001": {
            "title": "KODAK PROFESSIONAL T-MAX P3200 Film - Technical Data F-4001 (Rev. 3-18)",
            "url": "https://business.kodakmoments.com/sites/default/files/files/products/F4001.pdf",
            "provides": "Image Structure: diffuse RMS granularity 18 (48 um aperture, net diffuse D=1.0, D-76 at 20 C, EI 800).",
        },
        "kodak_aerocolor": {
            "title": "KODAK AEROCOLOR IV Negative Film 2460 - Data Sheet AS-2652 (New 10-09)",
            "url": "https://www.kodak.com/content/pdfs/amc/KODAK-AEROCOLOR-IV-Negative-Film-2460-datasheet-en.pdf",
            "provides": "Image Structure & Processing: net green diffuse RMS 8.5 at ISO A 80 (C-41 3:15), 13.0 at ISO A 100 (+60 s), 15.5 at ISO A 125 (+120 s); 48 um aperture, D=1.0. C-41 push table (p. 4): Push 0-4 at 3:15/3:45/4:15/4:45/5:15 min, contrast 0.63/0.70/0.78/0.84/0.90, ISO A 80/90/100/110/125; RMS is printed only for Push 0/2/4.",
        },
        "agfa_films_2002": {
            "title": "AGFA consumer film range, F-AF-E5 (10/2002, 5th edition, Leverkusen)",
            "url": "https://pixls-discuss.s3.dualstack.us-east-1.amazonaws.com/original/3X/d/7/d7e48196d8cbed1b113474864c6db16606702a46.pdf",
            "provides": "48 um diffuse RMS at visual diffuse D=1.0: Agfacolor Vista 100 4.0, Vista 200 4.3, Vista 400 4.5, Vista 800 5.0; Agfachrome CTprecisa 100 10.0, 200 12.0. Pre-2005 Leverkusen only.",
        },
        "agfa_films_2003": {
            "title": "AGFA Professional film range, F-PF-E3 (2003, Leverkusen)",
            "url": "https://www.tate.org.uk/documents/598/page_6_7_agfa_stocks_0.pdf",
            "provides": "48 um diffuse RMS at visual diffuse D=1.0: Agfapan APX 400 14.0. Original Leverkusen APX; distinct from later AgfaPhoto APX New.",
        },
        "fuji_af3_141e": {
            "title": "Fujifilm Professional Data Guide AF3-141E (2002-10-07)",
            "url": "https://files.fotopolis.pl/download/FUJIFILM_PROFESSIONAL_DATA_GUIDE_2002.pdf",
            "provides": "Diffuse RMS granularity at D-min + 1.0 (48 um aperture): Fujicolor NPC 160 Professional 4.0; Fujicolor Superia X-TRA 800 / Press 800 5.0.",
        },
        "agfa_aviphot_x100": {
            "title": "Agfa Aviphot Color X100 PE1 - Technical Data (2004-06-15)",
            "url": "http://www.agfa.com/docs/sp/aerial/aviphot_x100_2004-06-15_en.pdf",
            "provides": "Granularity section: 48 um diffuse RMS 6.0 at visual diffuse D=1.0, 5500 K daylight, AP 70 / C-41 3:17; ISO 100 at 3:15 and ISO 160 at 5:20 (push capable); unmasked polyester base (0.10 mm base, 0.127 mm total).",
        },
        "fuji_neopan400": {
            "title": "FUJIFILM DATA SHEET - NEOPAN 400 Professional (AF3-706E)",
            "url": "https://125px.com/docs/film/fuji/Neopan400.pdf",
            "provides": "p. 8 Characteristic Curves, 135 size, D-76 20°C small tank: 12 min (G=0.83), 8¾ min (G=0.65) and 7½ min (G=0.54) curves; 8¾-minute curve raster-digitized for H&D slope modulation. Also p. 4 processing tables (EI/developer times).",
        },
        "fuji_neopan1600": {
            "title": "FUJIFILM DATA SHEET - NEOPAN 1600 Professional (AF3-608E(N))",
            "url": "https://125px.com/docs/film/fuji/Neopan1600.pdf",
            "provides": "PDF p. 7 (8-page 125px scan) Characteristic Curves, D-76 20°C small tank: 7½ min (G=0.81), 5¾ min (G=0.59) and 4 min (G=0.48) curves; 5¾-minute curve raster-digitized at 300 dpi for H&D slope modulation.",
        },
        "fuji_af3_207u": {
            "title": "Fujifilm Professional Film Data Guide AF3-207U",
            "url": "https://asset.fujifilm.com/www/us/files/2020-03/3ab271f46f8d71c7e4c91bcedb7de050/ProfessionalFilmDataGuide.pdf",
            "provides": "Technical data pp. 48-69 (48 um aperture, 12x, density 1.0 above minimum): confirms Velvia 50 9; Velvia 100 / 100F 8; Provia 100F 8; Astia 100F 7; Provia 400F and Sensia 400 13; Pro 160S / 160C 3; NPL 160 4; Pro 400H 4; Pro 800Z 5; Superia 100 4; Superia 200 4; Superia X-TRA 400 4; True Definition 400 5; Superia X-TRA 800 5; Superia 1600 7, plus resolving power. pp. 72-78: Neopan 400/1600 exposure-index ranges. pp. 120-121: useable EI ranges for RVP (35-100), RVP100F (70-200), RDPIII (70-400), RAP100F (70-400), RHPIII (280-4800), RTPII (45-125). C-41 characteristic curves vector-traced from pp. 31/34 (PDF indices 30/33) for Pro 800Z, Superia 1600 and Superia X-TRA 800 (assumed red D 0.85 anchor).",
        },
        "kodak_e163": {
            "title": "KODAK PROFESSIONAL EKTACHROME Film E100VS - Technical Data E-163 (September 2005)",
            "url": "https://125px.com/docs/film/kodak/e163-Ektachrome_E100VS.pdf",
            "provides": "Diffuse rms granularity 11 (gross diffuse visual D=1.0, 48 um aperture, 12x); T-GRAIN emulsion; vivid VS palette; no reciprocity correction 1/10,000-10 s.",
        },
        "kodak_e28": {
            "title": "KODAK PROFESSIONAL EKTACHROME Film E200 - Technical Data E-28 (September 2005)",
            "url": "https://125px.com/docs/film/kodak/e28-Ektachrome_E200.pdf",
            "provides": "Diffuse rms granularity 12 (gross diffuse visual D=1.0, 48 um aperture, 12x); T-GRAIN emulsion; push-processing table to EI 800 (EI 320/640/800 at push 1/2/3); no reciprocity correction 1/10,000-10 s.",
        },
    }
)

FILMS = [
    # ---- Kodak B&W -------------------------------------------------------
    {
        "name": "Kodak Tri-X 400",
        "type": "bw_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 17, "kodak_bw_rms_48um", "kodak_f4017"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "high",
        "hal": False,
        "note": "Classic cubic-silver emulsion; coarse grain is a defining feature.",
    },
    {
        "name": "Kodak T-Max 100",
        "type": "bw_neg",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 8, "kodak_bw_rms_48um", "kodak_f4016"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "Kodak T-GRAIN tabular emulsion.",
    },
    {
        "name": "Kodak T-Max 400",
        "type": "bw_neg",
        "iso": 400,
        "morph": "tabular",
        "grain": ("rms_diffuse", 10, "kodak_bw_rms_48um", "kodak_f4043"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "Kodak T-GRAIN tabular emulsion.",
    },
    # ---- Kodak colour negative ------------------------------------------
    {
        "name": "Kodak Ektar 100",
        "type": "color_neg",
        "iso": 100,
        "morph": "tabular",
        "grain": ("pgi", 24, "kodak_pgi_35mm_4x6", "kodak_e4046"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "high",
        "hal": False,
        "note": "Datasheet states PGI is 'less than 25' (at/below the visual grain threshold).",
    },
    {
        "name": "Kodak Gold 200",
        "type": "color_neg",
        "iso": 200,
        "morph": "tabular",
        "grain": ("pgi", 44, "kodak_pgi_35mm_4x6", "kodak_e7022"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "",
    },
    {
        "name": "Kodak UltraMax 400",
        "type": "color_neg",
        "iso": 400,
        "morph": "tabular",
        "grain": ("pgi", 46, "kodak_pgi_35mm_4x6", "kodak_e7023"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium-high",
        "hal": False,
        "note": "",
    },
    {
        "name": "Kodak Portra 160",
        "type": "color_neg",
        "iso": 160,
        "morph": "tabular",
        "grain": ("pgi", 28, "kodak_pgi_35mm_4x6", "kodak_e4051"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "low",
        "hal": False,
        "note": "",
    },
    {
        "name": "Kodak Portra 400",
        "type": "color_neg",
        "iso": 400,
        "morph": "tabular",
        "grain": ("pgi", 37, "kodak_pgi_35mm_4x6", "kodak_e4050"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "",
    },
    {
        "name": "Kodak Portra 800",
        "type": "color_neg",
        "iso": 800,
        "morph": "tabular",
        "grain": ("pgi", 48, "kodak_pgi_35mm_4x6", "kodak_e4040"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "",
    },
    # ---- Kodak colour reversal ------------------------------------------
    {
        "name": "Kodak Ektachrome E100",
        "type": "color_rev",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 8, "reverse_rms_48um", "kodak_e4000"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "high",
        "hal": False,
        "note": "Diffuse RMS granularity 8 from the Kodak Ektachrome E100 Technical Data E-4000 (48 um aperture, gross diffuse density 1.0).",
    },
    # ---- Kodak cinema ----------------------------------------------------
    {
        "name": "Kodak Vision3 500T",
        "type": "color_neg",
        "iso": 500,
        "morph": "tabular",
        "grain": ("rms_diffuse", 7.03, "kodak_mp_neg_rms_48um", "kodak_vision3_500t"),
        "conf": "estimated_from_curve",
        "cluster": "moderate",
        "contrast": "medium-high",
        "hal": False,
        "note": "Datasheet gives R/G/B granularity curves only; ~7 sigma*1000 at D=1.0 read from curve.",
    },
    {
        "name": "Kodak Vision3 50D",
        "type": "color_neg",
        "iso": 50,
        "morph": "tabular",
        "grain": ("rms_diffuse", 4.36, "kodak_mp_neg_rms_48um", "kodak_vision3_50d"),
        "conf": "estimated_from_curve",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Green-channel RMS 4.36 at D-min + 1.0, digitized from H-1-5203t.",
    },
    {
        "name": "Kodak Vision3 250D",
        "type": "color_neg",
        "iso": 250,
        "morph": "tabular",
        "grain": ("rms_diffuse", 5.97, "kodak_mp_neg_rms_48um", "kodak_vision3_250d"),
        "conf": "estimated_from_curve",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Green-channel RMS 5.97 at D-min + 1.0, digitized from H-1-5207, March 2026 AHU revision.",
    },
    {
        "name": "CineStill 400D",
        "type": "color_neg",
        "iso": 400,
        "morph": "tabular",
        "grain": ("rms_diffuse", 5.97, "kodak_mp_neg_rms_48um", "kodak_vision3_250d"),
        "conf": "derived",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": True,
        "hal_intensity": "soft",
        "note": "Kodak-produced for CineStill on Vision3 250D-derived still-film emulsion technology; manufactured without a rem-jet layer "
        "(never applied, process-surviving anti-static coating). CineStill describes 400D as a distinct still-film design, not a repackaged "
        "motion-picture stock. Granularity is proxied from VISION3 250D H-1 curves; C-41 results may differ. Rated ISO 400 "
        "(EI 200-800 normal, push to 3200); soft red halation can occur at overexposed highlights.",
    },
    # ---- Fujifilm B&W ----------------------------------------------------
    {
        "name": "Fuji Acros 100",
        "type": "bw_neg",
        "iso": 100,
        "morph": "sigma",
        "grain": ("rms_diffuse", 7, "fuji_bw_rms_48um", "fuji_acros"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "Neopan 100 Acros (original AF3-095E); Super Fine Sigma grain. Original data-guide push/pull: EI 80-200; D-76 at 20 C EI 100 = 8.5 min, EI 200 = 12 min; HC-110 includes EI 80. Do not apply Acros II AF3-0258E times (7.25/10 min).",
    },
    {
        "name": "Fuji Neopan 400",
        "type": "bw_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 12, "fuji_bw_rms_48um", None),
        "conf": "estimated",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "No numeric granularity in available AF datasheet; estimated from class (cubic ISO 400).",
    },
    {
        "name": "Fuji Neopan 1600",
        "type": "bw_neg",
        "iso": 1600,
        "morph": "cubic",
        "grain": ("rms_diffuse", 18, "fuji_bw_rms_48um", None),
        "conf": "estimated",
        "cluster": "moderate",
        "contrast": "medium-high",
        "hal": False,
        "note": "No numeric granularity in available AF datasheet; estimated from class (fast cubic B&W).",
    },
    # ---- Fujifilm colour negative ---------------------------------------
    {
        "name": "Fuji Pro 160S",
        "type": "color_neg",
        "iso": 160,
        "morph": "sigma",
        "grain": ("rms_diffuse", 3, "fuji_colneg_rms_48um", "fuji_pro160s"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "low",
        "hal": False,
        "note": "",
    },
    {
        "name": "Fuji Pro 400H",
        "type": "color_neg",
        "iso": 400,
        "morph": "sigma",
        "grain": ("rms_diffuse", 4, "fuji_colneg_rms_48um", "fuji_pro400h"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "low-medium",
        "hal": False,
        "note": "Known for a pastel/green-cyan palette, not neutral colour.",
    },
    {
        "name": "Fuji Superia 400",
        "type": "color_neg",
        "iso": 400,
        "morph": "sigma",
        "grain": ("rms_diffuse", 4, "fuji_colneg_rms_48um", "fuji_superia400"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "Superia X-TRA 400; 4th cyan-sensitive layer.",
    },
    {
        "name": "Fuji C200",
        "type": "color_neg",
        "iso": 200,
        "morph": "sigma",
        "grain": ("rms_diffuse", 4, "fuji_colneg_rms_48um", "fuji_af3_0249e"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Consumer C-41 film; diffuse RMS granularity 4 from Fujicolor C200 Product Information Bulletin AF3-0249E (48 um aperture, density 1.0 above minimum density).",
    },
    {
        "name": "Fuji Natura 1600",
        "type": "color_neg",
        "iso": 1600,
        "morph": "sigma",
        "grain": ("rms_diffuse", 7, "fuji_colneg_rms_48um", "fuji_natura1600"),
        "conf": "datasheet",
        "cluster": "heavy",
        "contrast": "medium-high",
        "hal": False,
        "note": "Japan-market NATURA 1600, nano-structured Sigma grain and a fourth cyan-sensitive layer. Bulletin 013AR313B, pp. 1, 3.",
    },
    # ---- Fujifilm colour reversal ---------------------------------------
    {
        "name": "Fuji Velvia 50",
        "type": "color_rev",
        "iso": 50,
        "morph": "tabular",
        "grain": ("rms_diffuse", 9, "reverse_rms_48um", "fuji_velvia50"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "very high",
        "hal": False,
        "note": "",
    },
    {
        "name": "Fuji Velvia 100",
        "type": "color_rev",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 8, "reverse_rms_48um", "fuji_velvia100"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "very high",
        "hal": False,
        "note": "",
    },
    {
        "name": "Fuji Provia 100F",
        "type": "color_rev",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 8, "reverse_rms_48um", "fuji_provia100f"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "",
    },
    {
        "name": "Fuji Provia 400X",
        "type": "color_rev",
        "iso": 400,
        "morph": "tabular",
        "grain": ("rms_diffuse", 11, "reverse_rms_48um", "fuji_provia400x"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "",
    },
    # ---- Ilford (Delta/Pan F estimates; HP5/FP4 from motion-picture fact sheets) ----
    {
        "name": "Ilford Delta 100",
        "type": "bw_neg",
        "iso": 100,
        "morph": "core_shell",
        "grain": ("rms_diffuse", 7, "third_party_estimate", None),
        "conf": "estimated",
        "cluster": "none",
        "contrast": "medium-high",
        "hal": False,
        "note": "Ilford does not publish numeric RMS; estimated from class (core-shell tabular ISO 100).",
    },
    {
        "name": "Ilford Delta 400",
        "type": "bw_neg",
        "iso": 400,
        "morph": "core_shell",
        "grain": ("rms_diffuse", 11, "third_party_estimate", None),
        "conf": "estimated",
        "cluster": "light",
        "contrast": "low-medium",
        "hal": False,
        "note": "Ilford does not publish numeric RMS; estimated from class.",
    },
    {
        "name": "Ilford Delta 3200",
        "type": "bw_neg",
        "iso": 3200,
        "morph": "core_shell",
        "grain": ("rms_diffuse", 22, "third_party_estimate", None),
        "conf": "estimated",
        "cluster": "moderate",
        "contrast": "medium-high",
        "hal": False,
        "note": "Ilford does not publish numeric RMS; estimated from class (nominal ISO 1000, EI 3200).",
    },
    {
        "name": "Ilford HP5 Plus",
        "type": "bw_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 16, "ilford_bw_rms_48um", "ilford_hp5_mp"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Diffuse RMS granularity 16 from the ILFORD HP5 Plus negative motion picture film Fact Sheet (Kodak D-96, 6 min at 75F).",
    },
    {
        "name": "Ilford FP4 Plus",
        "type": "bw_neg",
        "iso": 125,
        "morph": "cubic",
        "grain": ("rms_diffuse", 10, "ilford_bw_rms_48um", "ilford_fp4_mp"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "Diffuse RMS granularity 10 from the ILFORD FP4 Plus negative motion picture film Fact Sheet (Kodak D-96, 5.5 min at 75F).",
    },
    {
        "name": "Ilford Pan F Plus 50",
        "type": "bw_neg",
        "iso": 50,
        "morph": "cubic",
        "grain": ("rms_diffuse", 7, "third_party_estimate", None),
        "conf": "estimated",
        "cluster": "light",
        "contrast": "high",
        "hal": False,
        "note": "Ilford does not publish numeric RMS; estimated from class (slow cubic).",
    },
    # ---- Agfa (rebadged / no datasheet) ---------------------------------
    {
        "name": "Agfa CT Precisa 100",
        "type": "color_rev",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 10, "agfa_reverse_rms_48um", "agfa_films_2002"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "very high",
        "hal": False,
        "note": "Original Agfa-Gevaert Leverkusen CTprecisa 100 (F-AF-E5, 10/2002): 48 µm diffuse RMS 10 at visual diffuse D=1.0. Later AgfaPhoto-era rolls came from other manufacturers; density basis assumed net.",
    },
    {
        "name": "Agfa Vista 200",
        "type": "color_neg",
        "iso": 200,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.0, "fuji_colneg_rms_48um", "fuji_af3_207u"),
        "conf": "derived",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "AgfaPhoto Vista Plus 200 (2010-2018, Lupus Imaging & Media): trade-identified as a Fujicolor Superia-family OEM film "
        "(reported C200 / Superia 200, unconfirmed by Fujifilm or Lupus); 48 um diffuse RMS 4.0 at D=1.0 above D-min via the reported Fuji parent. "
        "2006-2010 AgfaPhoto Vista was Ferrania Solaris FG (unmeasured); earlier packages differ.",
    },
    {
        "name": "Agfa Vista 400",
        "type": "color_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.0, "fuji_colneg_rms_48um", "fuji_af3_207u"),
        "conf": "derived",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "AgfaPhoto Vista Plus 400 (2010-2018, Lupus Imaging & Media): trade-identified as a Fujicolor Superia-family OEM film "
        "(reported Superia X-TRA 400, some sources say Superia 400; unconfirmed by Fujifilm or Lupus); 48 um diffuse RMS 4.0 at D=1.0 above D-min via the reported Fuji parent. "
        "2006-2010 AgfaPhoto Vista was Ferrania Solaris FG (unmeasured); earlier packages differ.",
    },
    # ---- CineStill (derived from Kodak Vision3) -------------------------
    {
        "name": "CineStill 50D",
        "type": "color_neg",
        "iso": 50,
        "morph": "tabular",
        "grain": ("rms_diffuse", 4.36, "kodak_mp_neg_rms_48um", "kodak_vision3_50d"),
        "conf": "derived",
        "cluster": "light",
        "contrast": "medium",
        "hal": True,
        "hal_intensity": "soft",
        "note": "Kodak Vision3 50D motion-picture emulsion adapted by CineStill with its proprietary premoval process for C-41; rated EI 50 "
        "(normal EI 12-100, push/pull supported); granularity derived from the Vision3 50D H-1 curve; soft red halation from the removed rem-jet/anti-halation layer.",
    },
    {
        "name": "CineStill 800T",
        "type": "color_neg",
        "iso": 800,
        "morph": "tabular",
        "grain": ("rms_diffuse", 7.03, "kodak_mp_neg_rms_48um", "kodak_vision3_500t"),
        "conf": "derived",
        "cluster": "heavy",
        "contrast": "medium-high",
        "hal": True,
        "hal_intensity": "strong",
        "note": "Kodak Vision3 500T motion-picture emulsion adapted by CineStill with its proprietary premoval process for C-41, rated EI 800; "
        "CineStill publish Cs41 and Cs2 21-step curves and the Cs41 curve is digitized here (C-41 layer guide); "
        "grain strength is derived from the Vision3 500T H-1 curve; strong red halation from the removed rem-jet/anti-halation layer; official push guidance to EI 3200.",
    },
    {
        "name": "CineStill BwXX",
        "type": "bw_neg",
        "iso": 250,
        "morph": "cubic",
        "grain": ("rms_diffuse", 14, "kodak_bw_rms_48um", "kodak_5222"),
        "conf": "derived",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
    },
    # ---- Verified 48 um references added from the 2026-12 datasheet review ----
    {
        "name": "Kodak T-Max P3200",
        "type": "bw_neg",
        "iso": 800,
        "morph": "tabular",
        "grain": ("rms_diffuse", 18, "kodak_bw_rms_48um", "kodak_f4001"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "Kodak F-4001 Rev. 3-18: diffuse RMS 18 at EI 800 (nominal multi-speed rating), 48 um aperture, net diffuse D=1.0, D-76 at 20 C. Push values are qualitative only.",
    },
    {
        "name": "Kodak Aerocolor IV 2460",
        "type": "color_neg",
        "iso": 80,
        "morph": "sigma",
        "grain": ("rms_diffuse", 8.5, "kodak_mp_neg_rms_48um", "kodak_aerocolor"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Kodak AS-2652 (10-09): aerial colour negative on clear Estar base; net green diffuse RMS 8.5 at ISO A 80 (C-41 3:15, D=1.0, 48 um). Measured series: 13.0 at +60 s (ISO A 100) and 15.5 at +120 s (ISO A 125); positive development scales amplitude from that series; spatial change with push is unmeasured. Full C-41 push table (p. 4): Push 0-4 = 3:15/3:45/4:15/4:45/5:15 min, approximate contrast 0.63/0.70/0.78/0.84/0.90, ISO A 80/90/100/110/125; RMS is printed only for Push 0/2/4.",
    },
    {
        "name": "Agfacolor Vista 100",
        "type": "color_neg",
        "iso": 100,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.0, "agfa_colneg_rms_48um", "agfa_films_2002"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Original pre-2005 Agfa-Gevaert (Leverkusen) Agfacolor Vista 100; F-AF-E5 (10/2002): 48 um diffuse RMS 4.0 at visual diffuse D=1.0. Density basis assumed net.",
    },
    {
        "name": "Agfacolor Vista 800",
        "type": "color_neg",
        "iso": 800,
        "morph": "cubic",
        "grain": ("rms_diffuse", 5.0, "agfa_colneg_rms_48um", "agfa_films_2002"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "Original pre-2005 Agfa-Gevaert (Leverkusen) Agfacolor Vista 800; F-AF-E5 (10/2002): 48 um diffuse RMS 5.0 at visual diffuse D=1.0. Density basis assumed net.",
    },
    {
        "name": "Agfachrome CTprecisa 200",
        "type": "color_rev",
        "iso": 200,
        "morph": "tabular",
        "grain": ("rms_diffuse", 12, "agfa_reverse_rms_48um", "agfa_films_2002"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "high",
        "hal": False,
        "note": "Original pre-2005 Agfa-Gevaert (Leverkusen) Agfachrome CTprecisa 200; F-AF-E5 (10/2002): 48 um diffuse RMS 12.0 at visual diffuse D=1.0. Density basis assumed net.",
    },
    {
        "name": "Agfapan APX 400",
        "type": "bw_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 14, "agfa_bw_rms_48um", "agfa_films_2003"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "Original Leverkusen Agfapan APX 400; F-PF-E3 (2003): 48 um diffuse RMS 14.0 at visual diffuse D=1.0, daylight, V(lambda). Distinct from later AgfaPhoto APX 400 New; density basis assumed net.",
    },
    {
        "name": "Fujicolor NPC 160 Professional",
        "type": "color_neg",
        "iso": 160,
        "morph": "sigma",
        "grain": ("rms_diffuse", 4, "fuji_colneg_rms_48um", "fuji_af3_141e"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "low-medium",
        "hal": False,
        "note": "Fujifilm AF3-141E (Oct 2002), NPC 160: 48 um diffuse RMS 4 at D-min + 1.0, Daylight type, CN-16 / C-41.",
    },
    {
        "name": "Fujicolor Superia X-TRA 800",
        "type": "color_neg",
        "iso": 800,
        "morph": "sigma",
        "grain": ("rms_diffuse", 5, "fuji_colneg_rms_48um", "fuji_af3_141e"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "Fujifilm AF3-141E (Oct 2002), Superia X-TRA 800 / Press 800: 48 um diffuse RMS 5 at D-min + 1.0, Daylight type, CN-16 / C-41.",
    },
    {
        "name": "Fujichrome Provia 400F",
        "type": "color_rev",
        "iso": 400,
        "morph": "tabular",
        "grain": ("rms_diffuse", 13, "reverse_rms_48um", "fuji_af3_207u"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "Fujifilm AF3-207U, Provia 400F (RHP III): 48 um diffuse RMS 13 at +1.0 above D-min, 12x, E-6 / CR-56. Same value reported for Sensia 400. Push/pull -1/2 (EI 280) to +3 (EI 3200), up to +3.5 (EI 4800) per AF3-066E/data guide; first developer 5/6/7/8/11/14/15:30 min. No reciprocity correction 1/4000-32 s.",
    },
    # ---- Original Agfa 2002 colour-negative editions + Aviphot aerial ----
    {
        "name": "Agfacolor Vista 200",
        "type": "color_neg",
        "iso": 200,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.3, "agfa_colneg_rms_48um", "agfa_films_2002"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Original pre-2005 Agfa-Gevaert (Leverkusen) Agfacolor Vista 200; F-AF-E5 (10/2002): 48 um diffuse RMS 4.3 at visual diffuse D=1.0. Distinct from the later AgfaPhoto-era Agfa Vista 200 proxy; density basis assumed net.",
    },
    {
        "name": "Agfacolor Vista 400",
        "type": "color_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.5, "agfa_colneg_rms_48um", "agfa_films_2002"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "Original pre-2005 Agfa-Gevaert (Leverkusen) Agfacolor Vista 400; F-AF-E5 (10/2002): 48 um diffuse RMS 4.5 at visual diffuse D=1.0. Distinct from the later AgfaPhoto-era Agfa Vista 400 proxy; density basis assumed net.",
    },
    {
        "name": "Agfa Aviphot Color X100 PE1",
        "type": "color_neg",
        "iso": 100,
        "morph": "cubic",
        "grain": ("rms_diffuse", 6.0, "agfa_colneg_rms_48um", "agfa_aviphot_x100"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Agfa Aviphot Color X100 PE1 technical data (2004-06-15): 48 um diffuse RMS 6.0 at visual diffuse D=1.0, 5500 K daylight, AP 70 / C-41 3:17; ISO 100 at 3:15 and ISO 160 at 5:20 AP 70 (push capable, push grain increase noted but RMS not measured at 160). Unmasked aerial film on a 0.10 mm polyester base; density basis assumed net.",
    },
    # ---- Additional datasheet-verified stocks (2026-12) ------------------
    {
        "name": "Fuji Sensia 400",
        "type": "color_rev",
        "iso": 400,
        "morph": "tabular",
        "grain": ("rms_diffuse", 13, "reverse_rms_48um", "fuji_af3_207u"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "FUJICHROME Sensia 400 [RH] consumer E-6 slide film; AF3-207U technical data: diffuse RMS 13 at 1.0 above minimum density (48 um, 12x), resolving power 55/135 lines/mm.",
    },
    {
        "name": "Fuji Astia 100F",
        "type": "color_rev",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 7, "reverse_rms_48um", "fuji_af3_207u"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "low",
        "hal": False,
        "note": "FUJICHROME Astia 100F [RAP100F]: subdued colour and softest tone among 100F films; AF3-207U reports RMS 7 (48 um, 1.0 above minimum density), resolving power 60/140 lines/mm, and push processing up to +2 stops.",
    },
    {
        "name": "Fuji Superia 1600",
        "type": "color_neg",
        "iso": 1600,
        "morph": "sigma",
        "grain": ("rms_diffuse", 7, "fuji_colneg_rms_48um", "fuji_af3_207u"),
        "conf": "datasheet",
        "cluster": "heavy",
        "contrast": "medium-high",
        "hal": False,
        "note": "FUJICOLOR SUPERIA 1600 [CU] export-market high-speed film; AF3-207U: diffuse RMS 7 at 1.0 above minimum density (48 um, 12x), resolving power 50/125 lines/mm. Same published values as the Japan-market Natura 1600 bulletin; kept as a separate export-catalogue entry.",
    },
    {
        "name": "Fuji Superia 200",
        "type": "color_neg",
        "iso": 200,
        "morph": "sigma",
        "grain": ("rms_diffuse", 4, "fuji_colneg_rms_48um", "fuji_af3_207u"),
        "conf": "datasheet",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "FUJICOLOR SUPERIA 200 [CA] consumer colour negative; AF3-207U: diffuse RMS 4 at 1.0 above minimum density (48 um, 12x), resolving power 50/125 lines/mm.",
    },
    {
        "name": "Fuji Pro 800Z",
        "type": "color_neg",
        "iso": 800,
        "morph": "sigma",
        "grain": ("rms_diffuse", 5, "fuji_colneg_rms_48um", "fuji_af3_207u"),
        "conf": "datasheet",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "FUJICOLOR PRO 800Z PROFESSIONAL [PRO 800Z]; AF3-207U: diffuse RMS 5 at 1.0 above minimum density (48 um, 12x), resolving power 50/115 lines/mm.",
    },
    {
        "name": "Kodak Ektachrome E100VS",
        "type": "color_rev",
        "iso": 100,
        "morph": "tabular",
        "grain": ("rms_diffuse", 11, "reverse_rms_48um", "kodak_e163"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "high",
        "hal": False,
        "note": "KODAK PROFESSIONAL EKTACHROME Film E100VS, E-163 (September 2005): diffuse rms 11 at gross diffuse visual D=1.0 (48 um aperture, 12x); T-GRAIN emulsion; vivid 'VS' palette; no reciprocity correction 1/10,000-10 s.",
    },
    {
        "name": "Kodak Ektachrome E200",
        "type": "color_rev",
        "iso": 200,
        "morph": "tabular",
        "grain": ("rms_diffuse", 12, "reverse_rms_48um", "kodak_e28"),
        "conf": "datasheet",
        "cluster": "none",
        "contrast": "medium",
        "hal": False,
        "note": "KODAK PROFESSIONAL EKTACHROME Film E200, E-28 (September 2005): diffuse rms 12 at gross diffuse visual D=1.0 (48 um aperture, 12x); T-GRAIN emulsion; push table gives EI 320/640/800; no reciprocity correction 1/10,000-10 s.",
    },
]

# ---------------------------------------------------------------------------
# 2b. Additional manufacturer-published data (extracted from the same PDFs)
#     push: rated EI + EI reached per push stop, from datasheet push tables
#     ei_range: recommended working exposure-index range
#     anti_halation: only where the datasheet states it
# ---------------------------------------------------------------------------
PUSH = {
    "Kodak Tri-X 400": {
        "rated": 400,
        "ei": [400, 800, 1600, 3200],
        "stops": 3,
        "src": "kodak_f4017",
    },
    "Kodak T-Max 100": {
        "rated": 100,
        "ei": [100, 200, 400, 800],
        "stops": 3,
        "src": "kodak_f4016",
    },
    "Kodak T-Max 400": {
        "rated": 400,
        "ei": [400, 800, 1600, 3200],
        "stops": 3,
        "src": "kodak_f4043",
    },
    "Kodak Portra 800": {
        "rated": 800,
        "ei": [800, 1600, 3200],
        "stops": 2,
        "src": "kodak_e4040",
    },
    "Kodak Ektachrome E100": {
        "rated": 100,
        "ei": [100, 200],
        "stops": 1,
        "src": "kodak_e4000",
    },
    "Fuji Provia 400X": {
        "rated": 400,
        "ei": [280, 1600],
        "stops": 2,
        "src": "fuji_provia400x",
    },
    "Fuji Provia 100F": {
        "rated": 100,
        "ei": [100, 400],
        "stops": 2,
        "src": "fuji_provia100f",
    },
    "Fuji Velvia 50": {
        "rated": 50,
        "ei": [50, 100],
        "stops": 1,
        "src": "fuji_velvia50",
    },
    "Fuji Velvia 100": {
        "rated": 100,
        "ei": [100, 200],
        "stops": 1,
        "src": "fuji_velvia100",
    },
    "CineStill 400D": {
        "rated": 400,
        "ei": [400, 800, 1600, 3200],
        "stops": 3,
        "src": "cinestill_400d",
    },
    "CineStill 800T": {
        "rated": 800,
        "ei": [800, 1600, 3200],
        "stops": 2,
        "src": "cinestill_800t_push",
    },
    "CineStill 50D": {
        "rated": 50,
        "ei": [50, 100, 200],
        "stops": 2,
        "src": "cinestill_50d",
    },
    "Fujichrome Provia 400F": {
        "rated": 400,
        "ei": [280, 400, 560, 800, 1600, 3200, 4800],
        "stops": 3.5,
        "src": "fuji_provia400f",
    },
    "Agfa Aviphot Color X100 PE1": {
        "rated": 100,
        "ei": [100, 160],
        "stops": 0.68,
        "src": "agfa_aviphot_x100",
    },
    "Fuji Acros 100": {
        "rated": 100,
        "ei": [80, 100, 200],
        "stops": 1,
        "src": "fuji_bw_guide",
    },
    "Fuji Astia 100F": {
        "rated": 100,
        "ei": [100, 200, 400],
        "stops": 2,
        "src": "fuji_af3_207u",
    },
    "Kodak Ektachrome E200": {
        "rated": 200,
        "ei": [200, 320, 640, 800],
        "stops": 2,
        "src": "kodak_e28",
    },
}
EI_RANGE = {
    "Fuji Neopan 400": {
        "min": 200,
        "max": 3200,
        "source": "fuji_neopan_guide",
        "confidence": "datasheet",
    },
    "Fuji Neopan 1600": {
        "min": 400,
        "max": 3200,
        "source": "fuji_neopan_guide",
        "confidence": "datasheet",
    },
    "Ilford Delta 100": {"min": 50, "max": 200, "source": "ilford_delta100"},
    "Ilford Delta 400": {"min": 200, "max": 3200, "source": "ilford_delta400"},
    "Ilford Delta 3200": {"min": 1000, "max": 6400, "source": "ilford_delta3200"},
    "Ilford HP5 Plus": {"min": 400, "max": 3200, "source": "ilford_hp5"},
    "Ilford FP4 Plus": {"min": 50, "max": 200, "source": "ilford_fp4"},
    "Ilford Pan F Plus 50": {"min": 25, "max": 50, "source": "ilford_panf"},
    "Kodak Tri-X 400": {"min": 400, "max": 3200, "source": "kodak_f4017"},
    "Kodak T-Max 100": {"min": 100, "max": 800, "source": "kodak_f4016"},
    "Kodak T-Max 400": {"min": 400, "max": 3200, "source": "kodak_f4043"},
    "Kodak Portra 800": {"min": 800, "max": 3200, "source": "kodak_e4040"},
    "Kodak Ektachrome E100": {"min": 100, "max": 200, "source": "kodak_e4000"},
    "Fuji Provia 400X": {"min": 280, "max": 1600, "source": "fuji_provia400x"},
    "Fuji Provia 100F": {"min": 70, "max": 400, "source": "fuji_af3_207u"},
    "Fuji Velvia 50": {"min": 35, "max": 100, "source": "fuji_af3_207u"},
    "Fuji Astia 100F": {"min": 70, "max": 400, "source": "fuji_af3_207u"},
    "CineStill 400D": {"min": 200, "max": 800, "source": "cinestill_400d"},
    "CineStill 800T": {"min": 200, "max": 1000, "source": "cinestill_800t_push"},
    "CineStill 50D": {"min": 12, "max": 100, "source": "cinestill_50d"},
    "Fujichrome Provia 400F": {"min": 280, "max": 4800, "source": "fuji_provia400f"},
    "Agfa Aviphot Color X100 PE1": {
        "min": 100,
        "max": 160,
        "source": "agfa_aviphot_x100",
    },
    "Fuji Acros 100": {"min": 80, "max": 200, "source": "fuji_bw_guide"},
    "Kodak Aerocolor IV 2460": {
        "min": 80,
        "max": 125,
        "source": "kodak_aerocolor",
        "confidence": "datasheet",
    },
    "Kodak T-Max P3200": {
        "min": 800,
        "max": 6400,
        "source": "kodak_f4001",
        "confidence": "datasheet",
    },
}
# Measured extended-development series on one stock/process/aperture/density.
# Values are absolute 48 um RMS in the same units as graininess.rms_diffuse.
DEVELOPMENT_SERIES = {
    "Kodak Aerocolor IV 2460": {
        "points": [
            {"stops": 0.0, "rms": 8.5, "label": "Push 0, 3:15 (195 s), ISO A 80"},
            {"stops": 0.322, "rms": 13.0, "label": "Push 2, +60 s (4:15), ISO A 100"},
            {"stops": 0.644, "rms": 15.5, "label": "Push 4, +120 s (5:15), ISO A 125"},
        ],
        "source": "kodak_aerocolor",
        "conditions": "C-41 at 38 C; net green diffuse D=1.0; 48 um aperture. Stops are log2(EI/80) shifts realized by the datasheet development times.",
    },
}

ANTI_HALATION = {
    "Fuji Natura 1600": "Anti-halation layer above film base (013AR313B, §9).",
    "Ilford HP5 Plus": "Anti-halation backing that clears during development (sheet film).",
    "Ilford FP4 Plus": "Anti-halation backing that clears during development (sheet film).",
    "CineStill 50D": "Rem-jet/anti-halation layer removed by CineStill premoval; soft red halation.",
    "CineStill 800T": "Rem-jet/anti-halation layer removed by CineStill premoval; strong red halation.",
    "CineStill 400D": "Never had a rem-jet/anti-halation layer (still-film design, process-surviving anti-static coating); soft halation can occur at overexposed highlights.",
}
RESOLVING = {
    "CineStill BwXX": (32, 100),
    "Kodak T-Max 100": (63, 200),
    "Kodak T-Max 400": (50, 200),
    "Fuji Acros 100": (60, 200),
    "Fuji Velvia 50": (80, 160),
    "Fuji Velvia 100": (80, 160),
    "Fuji Provia 100F": (60, 140),
    "Fuji Provia 400X": (55, 135),
    "Fuji Pro 160S": (63, 125),
    "Fuji Pro 400H": (50, 125),
    "Fuji Superia 400": (50, 125),
    "Fuji C200": (50, 125),
    "Fuji Natura 1600": (50, 125),
    "Kodak T-Max P3200": (40, 125),
    "Fuji Sensia 400": (55, 135),
    "Fuji Astia 100F": (60, 140),
    "Fuji Superia 1600": (50, 125),
    "Fuji Superia 200": (50, 125),
    "Fuji Pro 800Z": (50, 115),
}

# Long/short-exposure (reciprocity) compensation, where the datasheet is explicit.
RECIPROCITY = {
    "Fuji Pro 400H": {"4s": "+1/2 stop", "16s": "+1 stop", "source": "fuji_pro400h"},
    "Fuji Superia 400": {
        "4s": "+1/3 stop",
        "16s": "+2/3 stop",
        "64s": "+1 stop",
        "source": "fuji_superia400",
    },
    "Fuji Pro 160S": {"4s": "+1/2 stop", "16s": "+1 stop", "source": "fuji_pro160s"},
    "Ilford Delta 100": {"formula": "Ta = Tm^1.26", "source": "ilford_reciprocity"},
    "Ilford Delta 400": {"formula": "Ta = Tm^1.41", "source": "ilford_reciprocity"},
    "Ilford Delta 3200": {"formula": "Ta = Tm^1.33", "source": "ilford_reciprocity"},
    "Ilford HP5 Plus": {"formula": "Ta = Tm^1.31", "source": "ilford_reciprocity"},
    "Ilford FP4 Plus": {"formula": "Ta = Tm^1.26", "source": "ilford_reciprocity"},
    "Ilford Pan F Plus 50": {"formula": "Ta = Tm^1.33", "source": "ilford_reciprocity"},
    "Kodak T-Max 100": {
        "1/10000s": "+1/3 stop",
        "10s": "+1/3 stop",
        "100s": "+1 stop",
        "source": "kodak_f4016",
    },
    "Kodak Tri-X 400": {
        "1/100000s": "+1 stop",
        "1/10000s": "+1/2 stop",
        "source": "kodak_f4017",
    },
    "Kodak T-Max 400": {
        "1/10000s": "+1/3 stop",
        "10s": "+1/3 stop",
        "100s": "+1 stop",
        "source": "kodak_f4043",
    },
    "Kodak Vision3 500T": {"10s": "+1 stop", "source": "kodak_vision3_500t"},
    "Kodak Vision3 50D": {
        "note": "no adjustment 1/1000-1s",
        "source": "kodak_vision3_50d",
    },
    "Kodak Vision3 250D": {
        "note": "no adjustment 1/1000-1s",
        "source": "kodak_vision3_250d",
    },
    "Kodak Ektachrome E100VS": {
        "note": "no correction 1/10,000-10 s",
        "source": "kodak_e163",
    },
    "Kodak Ektachrome E200": {
        "note": "no correction 1/10,000-10 s",
        "source": "kodak_e28",
    },
}

# ---------------------------------------------------------------------------
# 3. Derived grain size model (NOT manufacturer data) -----------------------
# ---------------------------------------------------------------------------
ISO_SIZE = {
    50: 0.45,
    80: 0.48,
    100: 0.50,
    125: 0.55,
    160: 0.55,
    200: 0.60,
    250: 0.70,
    400: 0.90,
    500: 0.95,
    800: 1.10,
    1600: 1.40,
    3200: 1.80,
}
FAMILY_FACTOR = {"tabular": 0.9, "core_shell": 0.9, "sigma": 0.95, "cubic": 1.0}


def grain_size(iso, morph):
    base = ISO_SIZE.get(iso, 0.9)
    mean = round(base * FAMILY_FACTOR.get(morph, 1.0), 2)
    if morph in ("tabular", "core_shell"):
        note = (
            "Tabular emulsion: class data from Kodak's T-Grain paper (diameter up to ~2.3 um, "
            "thickness ~0.12 um, product aspect 3:1-5:1) scaled by ISO; not a per-film measurement."
        )
    else:
        note = (
            "Cubic/sigma emulsion: class range from emulsion literature "
            "(cubic reference grains ~1-1.4 um) scaled by ISO; not a per-film measurement."
        )
    return {
        "min": round(mean * 0.4, 2),
        "mean": mean,
        "max": round(mean * 2.2, 2),
        "distribution": "lognormal",
        "sigma": 0.35,
        "confidence": "estimated",
        "basis": note,
        "source": "kodak_tgrain_paper",
    }


# ---------------------------------------------------------------------------
# 4. Assemble
# ---------------------------------------------------------------------------
cur = read_json(os.path.join(ROOT, "fixed.json"))
col = read_json(os.path.join(ROOT, "color.json"))
var = read_json(os.path.join(ROOT, "variation.json"))
more = read_json(os.path.join(ROOT, "more.json"))
img = read_json(os.path.join(ROOT, "imagecolors.json"))

MORPHOLOGY_KEYS = {
    "tabular": "tabular",
    "core_shell": "tabular",
    "sigma": "Sigma grain",
    "cubic": "irregular",
}
MORPHOLOGY_CRYSTAL = {
    "tabular": "Tabular silver halide (T-grain platelet)",
    "core_shell": "Core-shell tabular silver halide",
    "sigma": "Sigma grain (super-fine silver halide)",
    "cubic": "Cubic silver halide",
}
PROCESS_BASE = {"bw_neg": "B&W", "color_neg": "C-41", "color_rev": "E-6"}

# Kodak 135-format tables only. Keep print perception separate from density RMS.
LARGER_PRINT_PGI = {
    "Kodak Ektar 100": (38, 66),
    "Kodak Portra 160": (50, 79),
    "Kodak Portra 400": (59, 89),
    "Kodak Portra 800": (70, 99),
}

conditions = {
    "Kodak Vision3 500T": "Green-channel RMS at D-min+1.0 vector-digitized from H-1-5219t p.4 chart TI2647C; modified measuring techniques.",
    "Kodak Vision3 50D": "Green-channel RMS at D-min+1.0 vector-digitized from H-1-5203t p.4; modified measuring techniques.",
    "Kodak Vision3 250D": "Green-channel RMS at D-min+1.0 raster-digitized from H-1-5207 March 2026 AHU revision p.3; modified measuring techniques.",
    "Fuji Natura 1600": "Fujicolor NATURA 1600, 013AR313B, p. 3, §10",
    "CineStill 400D": "Derived proxy from Kodak Vision3 250D H-1-5207 green-channel curve (5.97 at D-min+1.0); 400D is a CineStill still-film design manufactured without rem-jet (never applied); C-41 results may differ.",
    "CineStill 50D": "Derived proxy from Kodak Vision3 50D H-1-5203t green-channel curve (4.36 at D-min+1.0); CineStill premoval, C-41.",
    "CineStill 800T": "Derived proxy from Kodak Vision3 500T H-1-5219t green-channel curve (7.03 at D-min+1.0); CineStill premoval, rated EI 800 in C-41.",
    "Agfa Vista 200": "Reported Fujicolor Superia OEM (2010-2018 AgfaPhoto Vista Plus); parent unconfirmed; 48 um, D=1.0 above D-min via reported parent.",
    "Agfa Vista 400": "Reported Fujicolor Superia OEM (2010-2018 AgfaPhoto Vista Plus); parent unconfirmed; 48 um, D=1.0 above D-min via reported parent.",
    "CineStill BwXX": "Eastman Double-X 5222 reference, tungsten, D-96 at 21 °C (Kodak H-1-5222, March 2026, p. 2). Scan profiles take priority at EI 250 and EI 1000.",
    "Kodak Tri-X 400": "HC-110 dilution B at 20 °C, 12× magnification",
    "Kodak T-Max 100": "D-76 at 20 °C, 12× magnification",
    "Kodak T-Max 400": "D-76 at 20 °C, 12× magnification",
    "Fuji Acros 100": "Microfine, 12× magnification",
    "Fuji Provia 400X": "Fujifilm reports +1.0; interpreted as density above minimum",
    "Kodak T-Max P3200": "EI 800 nominal; D-76 at 20 °C, 12× magnification",
    "Kodak Aerocolor IV 2460": "Aerial negative on clear Estar base; net green diffuse D=1.0, C-41 3:15 at 38 °C; 48 µm",
    "Agfacolor Vista 100": "Diffuse visual D=1.0, daylight; base subtraction not stated, assumed net; pre-2005 Leverkusen",
    "Agfacolor Vista 800": "Diffuse visual D=1.0, daylight; base subtraction not stated, assumed net; pre-2005 Leverkusen",
    "Agfachrome CTprecisa 200": "Diffuse visual D=1.0, daylight reversal; base subtraction not stated, assumed net; pre-2005 Leverkusen",
    "Agfa CT Precisa 100": "Diffuse visual D=1.0, daylight reversal; base subtraction not stated, assumed net; pre-2005 Leverkusen",
    "Agfapan APX 400": "Diffuse visual D=1.0, daylight, V(λ); base subtraction not stated, assumed net; original Leverkusen",
    "Fujicolor NPC 160 Professional": "AF3-141E (Oct 2002): D-min + 1.0, 48 µm, Daylight, CN-16 / C-41",
    "Fujicolor Superia X-TRA 800": "AF3-141E (Oct 2002): D-min + 1.0, 48 µm, Daylight, CN-16 / C-41",
    "Fujichrome Provia 400F": "AF3-207U: +1.0 above D-min, 48 µm, 12×; same value reported for Sensia 400",
    "Agfacolor Vista 200": "Diffuse visual D=1.0, daylight; base subtraction not stated, assumed net; pre-2005 Leverkusen",
    "Agfacolor Vista 400": "Diffuse visual D=1.0, daylight; base subtraction not stated, assumed net; pre-2005 Leverkusen",
    "Agfa Aviphot Color X100 PE1": "5500 K daylight; diffuse visual D=1.0; base subtraction not stated, assumed net; unmasked polyester base, 3:17 AP 70 / C-41",
    "Fuji Sensia 400": "AF3-207U: D=1.0 above minimum, 48 µm, 12×, E-6/CR-56; resolving power 55/135",
    "Fuji Astia 100F": "AF3-207U: D=1.0 above minimum, 48 µm, 12×, E-6/CR-56; resolving power 60/140",
    "Fuji Superia 1600": "AF3-207U: D=1.0 above minimum, 48 µm, 12×, C-41/CN-16; resolving power 50/125",
    "Fuji Superia 200": "AF3-207U: D=1.0 above minimum, 48 µm, 12×, C-41/CN-16; resolving power 50/125",
    "Fuji Pro 800Z": "AF3-207U: D=1.0 above minimum, 48 µm, 12×, C-41; resolving power 50/115",
    "Kodak Ektachrome E100VS": "E-163 (Sept 2005): gross diffuse visual D=1.0, 48 µm, 12×, E-6",
    "Kodak Ektachrome E200": "E-28 (Sept 2005): gross diffuse visual D=1.0, 48 µm, 12×, E-6; push to EI 800",
}
# Existing stocks whose granularity is independently repeated in AF3-207U.
CORROBORATION = {
    "Fuji Velvia 50": ["fuji_af3_207u"],
    "Fuji Velvia 100": ["fuji_af3_207u"],
    "Fuji Provia 100F": ["fuji_af3_207u"],
    "Fuji Pro 160S": ["fuji_af3_207u"],
    "Fuji Pro 400H": ["fuji_af3_207u"],
    "Fuji Superia 400": ["fuji_af3_207u"],
    "Fujicolor Superia X-TRA 800": ["fuji_af3_207u"],
}
films = {}
for f in FILMS:
    name = f["name"]
    metric, value, scale, src = f["grain"]
    c = col.get(name, {}).get("base_grain_color", {})
    fx = cur.get(name, {})
    gc = fx.get("grain_characteristics", {})
    dd = fx.get("density_distribution", {})
    ts = fx.get("technical_specs", {})
    fi = fx.get("film_info", {})
    mo = more.get(name, {}).get("clustering_data", {})
    va = var.get(name, {})
    image_color = img.get(name, {})

    # What the app stored for the five hard-to-source fields. These values
    # ship in the repo as a baseline to be measured/validated, never as truth.
    app_baseline = {
        "grain_size_um": gc.get("size_um"),
        "clustering": {
            "level": dd.get("clustering"),
            "cluster_size": dd.get("cluster_size"),
            "fractal_dimension": mo.get("fractal_dimension"),
            "spatial_correlation": mo.get("spatial_correlation"),
            "cluster_probability": mo.get("cluster_probability"),
        },
        "grain_color": {
            "base_rgb": [c.get("r"), c.get("g"), c.get("b")] if c else None,
            "variation_rgb": col.get(name, {}).get("color_variation"),
            "size_variation_coeff": va.get("size_variation_coeff"),
            "opacity_variation": va.get("opacity_variation"),
        },
        "halation_text": ts.get("halation"),
        "push": {
            "processing": fi.get("processing"),
            "iso_grain_relationship": ts.get("iso_grain_relationship"),
            "exposure_response": image_color.get("exposure_response"),
        },
        "source": "app repo baseline (fixed.json/color.json/variation.json/more.json/imagecolors.json)",
        "confidence": "unverified",
    }

    rp = RESOLVING.get(name)
    hal_enabled = bool(f["hal"])
    hal_intensity = f.get("hal_intensity", "strong") if hal_enabled else None
    ei = EI_RANGE.get(name)
    push = PUSH.get(name)
    measurement = {
        "at_density": 1.0 if metric else None,
        "aperture_um": 48 if metric else None,
        "density_basis": None,
    }
    if metric == "pgi":
        measurement = {
            "at_density": None,
            "aperture_um": None,
            "density_basis": None,
            "print_size_in": "4x6",
            "viewing_distance_in": 14,
        }
        if name == "Kodak Ektar 100":
            measurement["upper_bound_exclusive"] = 25
        if name in LARGER_PRINT_PGI:
            measurement["pgi_8x10"], measurement["pgi_16x20"] = LARGER_PRINT_PGI[name]
    elif name in (
        "Kodak Ektachrome E100",
        "Fuji Velvia 100",
        "Kodak Ektachrome E100VS",
        "Kodak Ektachrome E200",
    ):
        measurement.update(at_density=1.0, aperture_um=48, density_basis="gross")
    elif name in (
        "Kodak Tri-X 400",
        "Kodak T-Max 100",
        "Kodak T-Max 400",
        "Kodak T-Max P3200",
        "Kodak Aerocolor IV 2460",
        "CineStill BwXX",
        "Agfacolor Vista 100",
        "Agfacolor Vista 200",
        "Agfacolor Vista 400",
        "Agfacolor Vista 800",
        "Agfachrome CTprecisa 200",
        "Agfa CT Precisa 100",
        "Agfapan APX 400",
        "Agfa Aviphot Color X100 PE1",
    ) or (
        name.startswith(("Fuji ", "Fujicolor ", "Fujichrome "))
        and f["conf"] == "datasheet"
    ):
        measurement.update(at_density=1.0, aperture_um=48, density_basis="net")
    elif name in ("Ilford HP5 Plus", "Ilford FP4 Plus"):
        measurement.update(
            at_density=None,
            aperture_um=None,
            conditions="Kodak D-96, 6:00 at 75°F"
            if name == "Ilford HP5 Plus"
            else "Kodak D-96, 5:30 at 75°F",
        )
    elif f["conf"] != "datasheet":
        measurement.update(at_density=None, aperture_um=None)
    if name in conditions:
        measurement["conditions"] = conditions[name]

    graininess = {
        "metric": metric,
        "value": value,
        "scale": scale,
        **measurement,
        "source": src,
        "confidence": f["conf"],
    }
    if name in CORROBORATION:
        graininess["corroborating_sources"] = CORROBORATION[name]

    films[name] = {
        "type": f["type"],
        "iso": f["iso"],
        "graininess": graininess,
        "resolving_power_lines_mm": (
            {
                "toc_1_6_to_1": rp[0],
                "toc_1000_to_1": rp[1],
                "source": src,
            }
            if rp
            else None
        ),
        "morphology": {
            "family": f["morph"],
            "crystal": {
                "tabular": "tabular_silver_halide_T-grain",
                "core_shell": "core-shell_tabular",
                "sigma": "sigma/super-fine",
                "cubic": "cubic_silver_halide",
            }[f["morph"]],
            "source": "fuji_natura1600"
            if name == "Fuji Natura 1600"
            else "wikipedia_tabular",
            "confidence": "documented_general",
        },
        "grain_size_um": grain_size(f["iso"], f["morph"]),
        "clustering": {
            "level": f["cluster"],
            "source": "app_baseline",
            "confidence": "unverified",
        },
        "contrast_level": f["contrast"],
        "color_cast": cur.get(name, {}).get("visual_properties", {}).get("color_cast"),
        "color_rgb": [c.get("r"), c.get("g"), c.get("b")] if c else None,
        "halation": {
            "enabled": hal_enabled,
            "intensity": hal_intensity,
            "color": "#ff3b1f" if hal_enabled else None,
            "radius_um": 120 if hal_enabled else 0,
            "source": "wikipedia_halation" if hal_enabled else None,
            "confidence": "derived" if hal_enabled else "assumed",
        },
        "push": (
            {
                **push,
                "confidence": "datasheet" if f["conf"] == "datasheet" else "derived",
            }
            if push
            else None
        ),
        "push_stops": push["stops"] if push else None,
        "ei_range": (
            {
                "min": ei["min"],
                "max": ei["max"],
                "source": ei["source"],
                "confidence": ei.get(
                    "confidence", "datasheet" if f["conf"] == "datasheet" else "derived"
                ),
            }
            if ei
            else None
        ),
        "anti_halation": ANTI_HALATION.get(name),
        "development_series": DEVELOPMENT_SERIES.get(name),
        "reciprocity": RECIPROCITY.get(name),
        "notes": f.get("note", ""),
        "app_baseline": app_baseline,
    }

bwxx = films["CineStill BwXX"]
bwxx["morphology"]["source"] = "kodak_5222"
bwxx["grain_size_um"].pop("source")
bwxx["grain_size_um"].update(
    min=0.3,
    mean=0.72,
    max=1.6,
    sigma=0.32,
    basis="Classic cubic motion-picture B&W emulsion range scaled to ISO 250; crystal size not directly published on H-1-5222.",
)
bwxx["clustering"] = {**bwxx["clustering"], "source": "grainifier_bwxx"}
bwxx["push"] = {
    "rated": 250,
    "ei": [250, 500, 1000],
    "stops": 2,
    "src": "cinestill_bwxx",
    "confidence": "derived",
}
bwxx["push_stops"] = 2
bwxx["ei_range"] = {
    "min": 200,
    "max": 1600,
    "source": "cinestill_bwxx",
    "confidence": "derived",
}
if films.keys() != cur.keys():
    raise SystemExit("Film catalogue mismatch; refusing to drop a stock on rebuild")

out = {
    "schema_version": 1,
    "description": f"Sourced grain characterisation for the app's {len(films)} film stocks. "
    "'datasheet' = manufacturer-published value; 'derived' = computed from a "
    "published parent film; 'estimated' = not published, literature/class based.",
    "methodology_sources": [
        "iso10505",
        "kodak_e58",
        "wikipedia_filmgrain",
        "wikipedia_tabular",
        "wikipedia_halation",
        "kodak_tgrain_paper",
    ],
    "sources": SOURCES,
    "films": films,
}

# Reference curves read from datasheet charts (see extracted/manual_curves.json).
# These are visual readings, flagged accordingly, not machine-traced.
_manual_path = os.path.join(HERE, "extracted", "manual_curves.json")
if os.path.exists(_manual_path):
    _manual = read_json(_manual_path)
    for _name, _sets in _manual.items():
        if _name.startswith("_") or _name not in out["films"]:
            continue
        out["films"][_name]["curves"] = _sets

write_json(os.path.join(HERE, "grain_data.json"), out)

# Slim, app-facing copy consumed by the Rust backend (src-tauri/src/main.rs).
slim = {"schema_version": 1, "films": {}}
for name, f in films.items():
    slim["films"][name] = {
        "iso": f["iso"],
        "type": f["type"],
        "graininess": f["graininess"],
        "morphology": {"family": f["morphology"]["family"]},
        "grain_size_um": f["grain_size_um"],
        "clustering": f["clustering"],
        "push": f["push"],
        "ei_range": f["ei_range"],
        "resolving_power_lines_mm": f["resolving_power_lines_mm"],
        "anti_halation": f["anti_halation"],
        "halation": f["halation"],
        "development_series": f["development_series"],
    }
    if name == "CineStill BwXX":
        # The scan measures texture, not a cluster count or a developer table.
        item = slim["films"][name]
        item.pop("anti_halation")
        item["clustering"] = {"confidence": "unverified"}
        item["push"] = {k: v for k, v in f["push"].items() if k != "src"}
        item["ei_range"] = {k: v for k, v in f["ei_range"].items() if k != "source"}
write_json(os.path.join(ROOT, "grain_model.json"), slim)


# Keep the legacy app data in sync with the sourced model so fixed.json no
# longer contradicts grain_model.json (shape, ISO-independent metadata,
# push text, halation description, cluster sizes, grain size).
def sync_fixed_metadata(fixed, model_films):
    for name, f in model_films.items():
        fx = fixed.get(name)
        if fx is None:
            continue
        gc = fx.setdefault("grain_characteristics", {})
        sz = f["grain_size_um"]
        gc["size_um"] = {"min": sz["min"], "max": sz["max"], "average": sz["mean"]}
        gc["shape"] = MORPHOLOGY_KEYS[f["morphology"]["family"]]
        dd = fx.setdefault("density_distribution", {})
        if dd.get("clustering") == "none" or not dd.get("cluster_size"):
            dd["cluster_size"] = (
                "single_grains" if dd.get("clustering") == "none" else "2-4_grains"
            )
        fi = fx.setdefault("film_info", {})
        processing = [PROCESS_BASE[f["type"]]]
        if f["push"]:
            ei = f["push"]["ei"]
            stops = f["push"]["stops"]
            unit = "stop" if stops == 1 else "stops"
            processing.append(f"push up to {stops:g} {unit} (EI {ei[0]}-{ei[-1]})")
        elif f["ei_range"]:
            ei = f["ei_range"]
            if ei["max"] > f["iso"]:
                stops = math.log2(ei["max"] / f["iso"])
                processing.append(
                    f"EI {ei['min']}-{ei['max']} (push up to {stops:.1f} stops)"
                )
            else:
                processing.append(f"EI {ei['min']}-{ei['max']}")
        fi["processing"] = (
            ["B&W", "D-96", "D-76", "HC-110"]
            if name == "CineStill BwXX"
            else processing
        )
        ts = fx.setdefault("technical_specs", {})
        ts["crystal_structure"] = MORPHOLOGY_CRYSTAL[f["morphology"]["family"]]
        # The runtime reads contrast and clustering from this legacy mirror, so
        # keep them identical to the sourced catalogue values (single source of truth).
        fx.setdefault("visual_properties", {})["contrast"] = f["contrast_level"]
        if f["clustering"].get("level"):
            dd["clustering"] = f["clustering"]["level"]
        hal = f["halation"]
        if name == "CineStill BwXX":
            ts["halation"] = "none (grey acetate base with anti-halation dye)"
        elif hal["enabled"]:
            ts["halation"] = f"{hal['intensity']} red/orange halation around highlights"
        else:
            ts["halation"] = "none (anti-halation layer)"


sync_fixed_metadata(cur, films)
write_json(os.path.join(ROOT, "fixed.json"), cur)

# Validate source references so provenance cannot silently dangle.
PSEUDO_SOURCES = {"app_baseline", "app_baseline (unverified)"}
allowed = set(SOURCES) | PSEUDO_SOURCES | set(out["methodology_sources"])
missing = []


def check_source(ref, path):
    if isinstance(ref, str) and ref not in allowed:
        missing.append(f"{path}: {ref}")


for name, f in out["films"].items():
    check_source(f["graininess"]["source"], f"{name}.graininess.source")
    for ref in f["graininess"].get("corroborating_sources", []):
        check_source(ref, f"{name}.graininess.corroborating_sources")
    if f["resolving_power_lines_mm"]:
        check_source(
            f["resolving_power_lines_mm"]["source"], f"{name}.resolving_power.source"
        )
    check_source(f["morphology"]["source"], f"{name}.morphology.source")
    if (
        f["grain_size_um"].get("source")
        or f["grain_size_um"]["confidence"] != "estimated"
    ):
        check_source(f["grain_size_um"]["source"], f"{name}.grain_size_um.source")
    check_source(f["clustering"]["source"], f"{name}.clustering.source")
    if f["halation"]["source"] is not None:
        check_source(f["halation"]["source"], f"{name}.halation.source")
    if f["push"]:
        check_source(f["push"]["src"], f"{name}.push.src")
    if f["ei_range"]:
        check_source(f["ei_range"]["source"], f"{name}.ei_range.source")
    if f["development_series"]:
        check_source(
            f["development_series"]["source"], f"{name}.development_series.source"
        )
    for key in ("base_rgb", "variation_rgb"):
        _ = f["app_baseline"]["grain_color"].get(key)
    rec = f["reciprocity"]
    if rec and "source" in rec:
        check_source(rec["source"], f"{name}.reciprocity.source")
    for _chart_name, _chart in f.get("curves", {}).items():
        check_source(_chart.get("source"), f"{name}.curves.{_chart_name}.source")
if missing:
    raise SystemExit("Dangling source references:\n" + "\n".join(missing))

# ---------------------------------------------------------------------------
# 5. SOURCES.md
# ---------------------------------------------------------------------------
lines = [
    "# Grain data sources",
    "",
    (
        f"Sources for {len(films)} stocks. See `DATA_REQUIREMENTS.md` for catalogue confidence "
        "and `SIMULATION_MODEL.md` for scan profiles, optional developer fits and colour models."
    ),
    "",
]
for sid, s in SOURCES.items():
    lines += [
        f"## {sid}",
        f"- **{s['title']}**",
        f"- {s['url']}",
        f"- Provides: {s['provides']}",
        "",
    ]
write_text(os.path.join(HERE, "SOURCES.md"), "\n".join(lines) + "\n")

print(
    f"Wrote tools/grain_data.json ({len(films)} films), tools/SOURCES.md, grain_model.json, fixed.json"
)
published = sum(1 for f in FILMS if f["conf"] == "datasheet")
print(f"  datasheet-backed graininess: {published}/{len(FILMS)}")
