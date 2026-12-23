#!/usr/bin/env python3
"""
Build a sourced grain-characterisation dataset for the 37 film stocks in the app.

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
        "provides": "Diffuse RMS granularity 4 (48 um aperture, density 1.0 above minimum density); resolving power 50/125",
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
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e7022": {
        "title": "KODAK GOLD 200 Film - E-7022 (2016)",
        "url": "https://125px.com/docs/film/kodak/E7022_Gold_200-2016.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e7019": {
        "title": "KODAK ULTRA MAX 400 Film - E-7019",
        "url": "https://125px.com/docs/film/kodak/E7019_en-Ultra_Max_400.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e4051": {
        "title": "KODAK PROFESSIONAL PORTRA 160 Film - E-4051 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4051_Portra_160-2016.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e4050": {
        "title": "KODAK PROFESSIONAL PORTRA 400 Film - E-4050 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4050_portra_400-2016.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e4040": {
        "title": "KODAK PROFESSIONAL PORTRA 800 Film - E-4040 (2016)",
        "url": "https://125px.com/docs/film/kodak/e4040_portra_800-2016.pdf",
        "provides": "Print Grain Index table (35 mm, 4x6 in / 4.4x)",
    },
    "kodak_e58": {
        "title": "KODAK Publication E-58 - Print Grain Index (2000)",
        "url": "https://125px.com/docs/techpubs/kodak/e58-2000_07.pdf",
        "provides": "PGI method/scale: 2 units = 1 jnd, PGI 25 = visual graininess threshold",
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
        "title": "CineStill 400Dynamic product launch (March 2022)",
        "url": "https://cinestillfilm.com/blogs/news/more-color-film-introducing-cinestill-400dynamic",
        "provides": "ISO 400 daylight colour negative based on Vision3 250D with the anti-halation layer removed, "
        "designed for C-41; EI 200-800 (push to 3200); soft red halation",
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
        "title": "Kodak Vision3 50D 5203 sensitometric curves (read visually)",
        "url": "https://125px.com/docs/motionpicture/kodak/2018/5203_ti2657.pdf",
        "provides": "B/G/R sensitometric curves, page 4 (manual visual read, +/-0.05 density)",
    },
    "kodak_vision3_500t_curves": {
        "title": "Kodak Vision3 500T 5219 sensitometric curves (read visually)",
        "url": "https://125px.com/docs/motionpicture/kodak/5219-Vision3-500T-tech.pdf",
        "provides": "B/G/R sensitometric curves, page 3 (manual visual read, +/-0.05 density)",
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
    "fuji_pro160s": {
        "title": "FUJICOLOR PRO 160S - Data Sheet",
        "url": "https://125px.com/docs/film/fuji/pro_160s_datasheet.pdf",
        "provides": "Diffuse RMS granularity 3 (Fujifilm colour-negative scale) + resolving power",
    },
    "fuji_pro400h": {
        "title": "FUJICOLOR PRO 400H - Data Sheet",
        "url": "https://125px.com/docs/film/fuji/pro_400h_datasheet.pdf",
        "provides": "Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power",
    },
    "fuji_superia400": {
        "title": "FUJICOLOR SUPERIA X-TRA 400 [CH] - Product Information Bulletin",
        "url": "https://125px.com/docs/film/fuji/superia_xtra400_datasheet.pdf",
        "provides": "Diffuse RMS granularity 4 (Fujifilm colour-negative scale) + resolving power",
    },
    "fuji_acros": {
        "title": "FUJIFILM NEOPAN 100 ACROS - Data Sheet AF3-095E",
        "url": "https://125px.com/docs/film/fuji/NeopanAcros100.pdf",
        "provides": "Diffuse RMS granularity 7 + resolving power (read via OCR, page 4)",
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
        "grain": ("pgi", 46, "kodak_pgi_35mm_4x6", "kodak_e7019"),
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
        "grain": ("rms_diffuse", 7, "kodak_mp_neg_rms_48um", "kodak_vision3_500t"),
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
        "grain": ("rms_diffuse", 6, "kodak_mp_neg_rms_48um", "kodak_vision3_50d"),
        "conf": "estimated_from_curve",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Datasheet gives R/G/B granularity curves only; ~6 sigma*1000 at D=1.0 read from curve.",
    },
    {
        "name": "Kodak Vision3 250D",
        "type": "color_neg",
        "iso": 250,
        "morph": "tabular",
        "grain": ("rms_diffuse", 6.5, "kodak_mp_neg_rms_48um", "kodak_vision3_250d"),
        "conf": "estimated_from_curve",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "Datasheet gives R/G/B granularity curves only (H-1-5207, March 2026 AHU revision); ~6.5 "
        "sigma*1000 at D=1.0 read from the curve, between the app's Vision3 50D (6) and 500T (7) "
        "reads. AHU undercoat replaces remjet; no halation.",
    },
    {
        "name": "CineStill 400D",
        "type": "color_neg",
        "iso": 400,
        "morph": "tabular",
        "grain": ("rms_diffuse", 6.5, "kodak_mp_neg_rms_48um", "kodak_vision3_250d"),
        "conf": "derived",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": True,
        "hal_intensity": "soft",
        "note": "Based on Kodak Vision3 250D with rem-jet removed and designed for C-41; granularity derived "
        "from Vision3 250D. Rated ISO 400 (EI 200-800, push to 3200); soft red halation.",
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
        "note": "Neopan 100 Acros; Super Fine Sigma grain.",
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
        "grain": ("rms_diffuse", 6, "fuji_colneg_rms_48um", None),
        "conf": "estimated",
        "cluster": "heavy",
        "contrast": "medium-high",
        "hal": False,
        "note": "Japan-market high-speed film; no PIB in archive. Estimated on the Fujifilm colour-negative scale for ISO 1600.",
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
        "grain": ("rms_diffuse", 10, "reverse_rms_48um", "agfa_films"),
        "conf": "derived",
        "cluster": "none",
        "contrast": "very high",
        "hal": False,
        "note": "AgfaPhoto-era reversal film. Value taken from Agfa's own RSX II 100 reversal class (RMS 10).",
    },
    {
        "name": "Agfa Vista 200",
        "type": "color_neg",
        "iso": 200,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.5, "fuji_colneg_rms_48um", "agfa_films"),
        "conf": "derived",
        "cluster": "light",
        "contrast": "medium",
        "hal": False,
        "note": "AgfaPhoto-branded consumer film. Value from Agfa's Optima II 200 colour-negative class (RMS 4.5).",
    },
    {
        "name": "Agfa Vista 400",
        "type": "color_neg",
        "iso": 400,
        "morph": "cubic",
        "grain": ("rms_diffuse", 4.5, "fuji_colneg_rms_48um", "agfa_films"),
        "conf": "derived",
        "cluster": "moderate",
        "contrast": "medium",
        "hal": False,
        "note": "AgfaPhoto-branded consumer film. Value from Agfa's Optima II 400 colour-negative class (RMS 4.5).",
    },
    # ---- CineStill (derived from Kodak Vision3) -------------------------
    {
        "name": "CineStill 50D",
        "type": "color_neg",
        "iso": 50,
        "morph": "tabular",
        "grain": ("rms_diffuse", 6, "kodak_mp_neg_rms_48um", "kodak_vision3_50d"),
        "conf": "derived",
        "cluster": "light",
        "contrast": "medium",
        "hal": True,
        "hal_intensity": "soft",
        "note": "Rebadged Kodak Vision3 50D (ECN-2) with rem-jet removed; granularity derived from Vision3 50D.",
    },
    {
        "name": "CineStill 800T",
        "type": "color_neg",
        "iso": 800,
        "morph": "tabular",
        "grain": ("rms_diffuse", 7, "kodak_mp_neg_rms_48um", "kodak_vision3_500t"),
        "conf": "derived",
        "cluster": "heavy",
        "contrast": "medium-high",
        "hal": True,
        "hal_intensity": "strong",
        "note": "Rebadged Kodak Vision3 500T (ECN-2), rated ISO 800, rem-jet removed -> strong halation.",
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
        "rated": 400, "ei": [400, 800, 1600, 3200], "stops": 3, "src": "kodak_f4017"
    },
    "Kodak T-Max 100": {
        "rated": 100, "ei": [100, 200, 400, 800], "stops": 3, "src": "kodak_f4016"
    },
    "Kodak T-Max 400": {
        "rated": 400, "ei": [400, 800, 1600, 3200], "stops": 3, "src": "kodak_f4043"
    },
    "Kodak Portra 800": {
        "rated": 800, "ei": [800, 1600, 3200], "stops": 2, "src": "kodak_e4040"
    },
    "Kodak Ektachrome E100": {"rated": 100, "ei": [100, 200], "stops": 1, "src": "kodak_e4000"},
    "Fuji Provia 400X": {"rated": 400, "ei": [280, 1600], "stops": 2, "src": "fuji_provia400x"},
    "Fuji Provia 100F": {"rated": 100, "ei": [100, 400], "stops": 2, "src": "fuji_provia100f"},
    "Fuji Velvia 50": {"rated": 50, "ei": [50, 100], "stops": 1, "src": "fuji_velvia50"},
    "Fuji Velvia 100": {"rated": 100, "ei": [100, 200], "stops": 1, "src": "fuji_velvia100"},
    "CineStill 400D": {
        "rated": 400,
        "ei": [400, 800, 1600, 3200],
        "stops": 3,
        "src": "cinestill_400d",
    },
}
EI_RANGE = {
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
    "CineStill 400D": {"min": 200, "max": 800, "source": "cinestill_400d"},
}
ANTI_HALATION = {
    "Ilford HP5 Plus": "Anti-halation backing that clears during development (sheet film).",
    "Ilford FP4 Plus": "Anti-halation backing that clears during development (sheet film).",
    "CineStill 50D": "Anti-halation layer removed, producing soft halation.",
    "CineStill 800T": "Anti-halation layer removed, producing strong halation.",
    "CineStill 400D": "Anti-halation layer removed, producing soft halation.",
}
RESOLVING = {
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
}

# ---------------------------------------------------------------------------
# 3. Derived grain size model (NOT manufacturer data) -----------------------
# ---------------------------------------------------------------------------
ISO_SIZE = {
    50: 0.45,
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
    derived = f["conf"] in ("derived", "estimated", "estimated_from_curve")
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
    elif name == "Kodak Ektachrome E100":
        measurement.update(at_density=1.0, aperture_um=48, density_basis="gross")
    elif name == "Kodak Tri-X 400":
        measurement.update(at_density=1.0, aperture_um=48, density_basis="net")
    elif name in ("Ilford HP5 Plus", "Ilford FP4 Plus"):
        measurement.update(
            at_density=None,
            aperture_um=None,
            conditions="Kodak D-96, 6:00 at 75°F" if name == "Ilford HP5 Plus" else "Kodak D-96, 5:30 at 75°F",
        )
    elif f["conf"] != "datasheet":
        measurement.update(at_density=None, aperture_um=None)

    films[name] = {
        "type": f["type"],
        "iso": f["iso"],
        "graininess": {
            "metric": metric,
            "value": value,
            "scale": scale,
            **measurement,
            "source": src,
            "confidence": f["conf"],
        },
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
            "source": "wikipedia_tabular",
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
            {**push, "confidence": "derived" if derived else "datasheet"}
            if push
            else None
        ),
        "push_stops": push["stops"] if push else None,
        "ei_range": (
            {
                "min": ei["min"],
                "max": ei["max"],
                "source": ei["source"],
                "confidence": "derived" if derived else "datasheet",
            }
            if ei
            else None
        ),
        "anti_halation": ANTI_HALATION.get(name),
        "reciprocity": RECIPROCITY.get(name),
        "notes": f.get("note", ""),
        "app_baseline": app_baseline,
    }

out = {
    "schema_version": 1,
    "description": "Sourced grain characterisation for the app's 37 film stocks. "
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
    }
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
            dd["cluster_size"] = "single_grains" if dd.get("clustering") == "none" else "2-4_grains"
        fi = fx.setdefault("film_info", {})
        processing = [PROCESS_BASE[f["type"]]]
        if f["push"]:
            ei = f["push"]["ei"]
            processing.append(f"push up to {f['push']['stops']} stops (EI {ei[0]}-{ei[-1]})")
        elif f["ei_range"]:
            ei = f["ei_range"]
            if ei["max"] > f["iso"]:
                stops = math.log2(ei["max"] / f["iso"])
                processing.append(f"EI {ei['min']}-{ei['max']} (push up to {stops:.1f} stops)")
            else:
                processing.append(f"EI {ei['min']}-{ei['max']}")
        fi["processing"] = processing
        ts = fx.setdefault("technical_specs", {})
        ts["crystal_structure"] = MORPHOLOGY_CRYSTAL[f["morphology"]["family"]]
        hal = f["halation"]
        if hal["enabled"]:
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
    if f["resolving_power_lines_mm"]:
        check_source(f["resolving_power_lines_mm"]["source"], f"{name}.resolving_power.source")
    check_source(f["morphology"]["source"], f"{name}.morphology.source")
    check_source(f["grain_size_um"]["source"], f"{name}.grain_size_um.source")
    check_source(f["clustering"]["source"], f"{name}.clustering.source")
    if f["halation"]["source"] is not None:
        check_source(f["halation"]["source"], f"{name}.halation.source")
    if f["push"]:
        check_source(f["push"]["src"], f"{name}.push.src")
    if f["ei_range"]:
        check_source(f["ei_range"]["source"], f"{name}.ei_range.source")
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
    ("Collected to characterise the 37 film stocks. Primary sources are manufacturer "
    "data sheets; anything not published by the manufacturer is marked `estimated`/`derived`."),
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
