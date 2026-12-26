#!/usr/bin/env python3
"""Generate DATA_REQUIREMENTS.md - coverage of sourced vs estimated grain data.

Reads tools/grain_data.json (built by build_grain_data.py) and writes a
deterministic report (no timestamps).
"""

import collections
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, "grain_data.json"), encoding="utf-8") as fh:
    data = json.load(fh)
with open(os.path.join(HERE, "..", "c41_response.json"), encoding="utf-8") as fh:
    c41_curves = json.load(fh)
with open(
    os.path.join(HERE, "extracted", "reversal_bw_curves.json"), encoding="utf-8"
) as fh:
    extra_curves = json.load(fh)["films"]
spectral_path = os.path.join(HERE, "spectral_validation.json")
with open(spectral_path, encoding="utf-8") as fh:
    spectral = json.load(fh)
films = data["films"]

CLASS = {
    "bw_neg": "Black & white",
    "color_neg": "Colour negative",
    "color_rev": "Colour slide",
}


def graininess_conf(f):
    return f["graininess"]["confidence"]


def push_ok(f):
    return bool(f.get("push") or f.get("ei_range"))


def has_color(f):
    return f["type"] != "bw_neg"


rows = []
for name in sorted(films):
    f = films[name]
    rows.append(
        {
            "name": name,
            "class": CLASS.get(f["type"], f["type"]),
            "graininess": (
                f["graininess"]["value"],
                f["graininess"]["metric"],
                graininess_conf(f),
            ),
            "size": f["grain_size_um"]["confidence"],
            "clustering": f["clustering"]["confidence"],
            "color": "n/a" if not has_color(f) else "unverified",
            "halation": "yes" if f["halation"]["enabled"] else "-",
            "push": "yes" if push_ok(f) else "-",
        }
    )

gi = collections.Counter(r["graininess"][2] for r in rows)
by_class = collections.defaultdict(collections.Counter)
for r in rows:
    by_class[r["class"]][r["graininess"][2]] += 1
total = len(rows)
datasheet = gi["datasheet"]
push_count = sum(1 for r in rows if r["push"] == "yes")
halation_count = sum(1 for r in rows if r["halation"] == "yes")

lines = []
lines.append("# Data requirements for accurate grain simulation\n")
lines.append(
    "Generated from `grain_data.json`. This lists, per film, which grain-relevant "
    "fields are sourced (manufacturer datasheet) versus modelled/estimated, and what is "
    "still missing to simulate grain accurately.\n"
)

lines.append("## Fields the renderer needs\n")
lines.append("| Field | Used for | Current source | Status |")
lines.append("|---|---|---|---|")
lines.append(
    f"| Catalogue granularity (RMS or PGI) | grain amplitude | datasheet / derived / estimated | {datasheet}/{total} datasheet |"
)
lines.append(
    "| Grain size distribution (mean, spread) | grain size + count | literature/ISO model | **all estimated** |"
)
lines.append(
    f"| Characteristic curves (mean density) | layer-balance and local H&D slope guide (C-41); local H&D slope only for reversal/B&W | Kodak/Fujifilm/CineStill/Agfa/Kodak-B&W/Ilford datasheet charts | {len(c41_curves)} C-41/ECN-2 stocks + {len(extra_curves)} reversal/B&W stocks |"
)
lines.append(
    "| Morphology (tabular/cubic/core-shell/sigma) | grain shape | general emulsion references | documented |"
)
lines.append(
    "| Clustering probability / correlation length | cluster pass | app_baseline | **all unverified** |"
)
lines.append(
    "| Overlay grain colour | particle tint | color.json | **all unverified** |"
)
lines.append(
    f"| Halation (radius, intensity) | highlight glow | derived; CineStill only | {halation_count} films |"
)
lines.append(
    f"| Development range (stops or EI) | push latitude | datasheet / derived; grain increase modelled | {push_count}/{total} |"
)
lines.append("")

lines.append("## Graininess coverage\n")
lines.append(
    f"- datasheet: {gi['datasheet']}  |  derived: {gi['derived']}  |  "
    f"estimated from curve: {gi['estimated_from_curve']}  |  estimated: {gi['estimated']}\n"
)
for cls in ["Black & white", "Colour negative", "Colour slide"]:
    c = by_class[cls]
    lines.append(
        f"- **{cls}** ({sum(c.values())}): "
        + ", ".join(f"{k}={v}" for k, v in sorted(c.items()))
    )
lines.append("")

lines.append("## Per-film status\n")
lines.append(
    "Catalogue defaults only. Colour describes overlay tint. The simulation can use other references depending on the active settings.\n"
)
lines.append(
    "| Film | Class | Graininess | Confidence | Size | Clustering | Colour | Halation | Push |"
)
lines.append("|---|---|---|---|---|---|---|---|---|")
for r in rows:
    v, metric, conf = r["graininess"]
    g = f"{v:g} {metric}" if v is not None else "not published"
    grain = films[r["name"]]["graininess"]
    if "upper_bound_exclusive" in grain:
        g = f"<{grain['upper_bound_exclusive']} {metric}"
    if "pgi_8x10" in grain:
        g += f" (8×10: {grain['pgi_8x10']}, 16×20: {grain['pgi_16x20']})"
    lines.append(
        f"| {r['name']} | {r['class']} | {g} | {conf} | {r['size']} | "
        f"{r['clustering']} | {r['color']} | {r['halation']} | {r['push']} |"
    )
lines.append("")

est_names = [r["name"] for r in rows if r["graininess"][2] == "estimated"]
der_names = [r["name"] for r in rows if r["graininess"][2] == "derived"]
curve_names = [r["name"] for r in rows if r["graininess"][2] == "estimated_from_curve"]

lines.append("## What is still needed, by priority\n")
lines.append(
    "1. **Grain size distribution per film (mean + spread, µm).** Not published by any "
    "manufacturer; currently per-film literature/ISO-class estimates (all `estimated` "
    "in `grain_data.json`). Obtain by **scan measurement** of each stock "
    "(autocorrelation / power-spectral density) - see `MEASUREMENT.md`."
)
lines.append(
    "2. **Clustering (probability + correlation length).** Currently taken unverified from "
    "the `fixed.json`/`more.json` baseline. Obtain by measuring spatial statistics from scans."
)
lines.append(
    "3. **Colour covariance and spatial spectra.** Look for independent RGB flat-field statistics "
    "with known exposure, process, scan pitch, scanner response and colour encoding. "
    "Marginal RMS curves alone leave cross-channel correlation undetermined."
)
lines.append(
    f"4. **Graininess for the {gi['estimated']} estimated + {gi['derived']} derived + "
    f"{gi['estimated_from_curve']} curve-estimated films.** "
    f"Estimated: {', '.join(est_names)}. "
    f"Derived: {', '.join(der_names)}. "
    f"Curve-estimated: {', '.join(curve_names)}. "
    "Obtain by measurement or a documented manufacturer value."
)
lines.append(
    "5. **Halation radius/intensity for CineStill** (and any other halating stock). "
    "Currently derived; measure from a highlight on real footage/scans."
)
lines.append(
    "6. **Push-response curves (grain vs push) for the remaining films.** Datasheet or "
    f"derived push/EI data is already extracted for {push_count}/{total} films; extend to the "
    "rest, and refine the exposure-slider mapping."
)
lines.append("")

lines.append("## Additional references used in 35 mm simulation\n")
lines.append(
    "- Three grainifier profiles supply tone-dependent strength and spatial spectra for HP5 Plus "
    "at EI 1600 and Double-X (BwXX) at EI 250 and 1000. Their scan conditions differ. "
    "Single-pass per-roll spread and the 1-/3-pass comparison are recorded in "
    "`tools/scan_pass_uncertainty.json` (generated by `tools/scan_pass_uncertainty.py`). "
    "Intermediate BwXX pushes (0 < push < 2) linearly blend the two measured profiles and are "
    "labelled `bwxx-interpolated`; this is an engineering interpolation, not a separate measurement."
)
lines.append(
    "- VISION3 50D/250D/500T use digitized ECN-2 RGB granularity curves, calculated dye overlap, and digitized "
    "H-1 RGB sensitometric curves (`vision3_response.json`, built by `tools/build_vision3_response.py` from "
    "`tools/extracted/manual_curves.json`) for density indexing, per-channel local inverse slopes and a bounded "
    "highlight residual in Layered RMS. CineStill 50D/400D use the corresponding Kodak ECN-2 proxies and keep "
    "generic density indexing/slope. CineStill 800T has a digitized official Cs41 characteristic curve for density "
    "indexing, local inverse slopes and layer fill in RMS (tone/slope in Relative), while its grain strength, "
    "H-1 granularity/dye table and spatial shape remain VISION3 500T ECN-2 proxies; its RMS highlight residual "
    "uses the same bound."
)
lines.append(
    f"- `c41_response.json` holds {len(c41_curves)} mean-density curve sets: 6 Kodak print stocks, "
    "7 vector-traced Fujifilm C-41 stocks, raster-traced Fuji C200 and CineStill 800T Cs41. "
    "Fuji C200 and CineStill Cs41 can be regenerated with `tools/extract_c200_c41.py` and "
    "`tools/extract_cinestill_cs41.py`; their inspectable copies live in `tools/extracted/`."
)
lines.append(
    "- Kodak E-4040 Push 1/2 curves (`tools/extracted/kodak_portra800_push_curves.json`) are used "
    "for Portra 800 Layered tone response at positive push, linearly interpolated at half stops. "
    "Ektachrome 5294 granularity (`tools/extracted/kodak_5294_granularity_curves.json`) is used only "
    "as a labelled sibling proxy for Ektachrome E100 Layered texture above D≈1.4 (identity at or "
    "below 1.4, so the RMS 8 anchor at D=1.0 is unchanged). The Cs2 panel is extracted as a "
    "reference-only cross-check against Vision3 500T ECN-2 curves and does not drive the renderer."
)
extra_vec = sum(1 for v in extra_curves.values() if v["method"] == "vector")
extra_ras = len(extra_curves) - extra_vec
lines.append(
    f"- `tools/extracted/reversal_bw_curves.json` adds {len(extra_curves)} primary-source characteristic-curve "
    f"sets for reversal ({sum(1 for v in extra_curves.values() if v['type'] == 'color_rev')}) and B&W "
    f"({sum(1 for v in extra_curves.values() if v['type'] == 'bw_neg')}) stocks: {extra_vec} vector-traced "
    f"and {extra_ras} raster-traced (approx. +/-0.03-0.05 D). Generated by "
    "`tools/extract_reversal_bw_curves.py --pdf-dir DIR`. Layered uses them only for local H&D slope, "
    "normalized at the RMS reference tone: B&W replaces the class slope with the variance-preserving "
    "blend; reversal multiplies the finite-dye amplitude directly by q (and E100's 5294 factor above "
    "D=1.4). Reversal anchors assume the 18% gray projection density 0.745 on the green curve; B&W "
    "anchors assume the renderer's nominal mid-gray negative density 0.818. Measured profiles, Classic, "
    "C-41/H1 paths and Grain Overlay do not use these curves."
)
lines.append(
    "- `tools/spectral_validation.json` (from `tools/validate_spectral_kernels.py --profiles-dir DIR`) "
    "checks the bundled 7x7 kernels against the full 32x32 measured NPS: 99.57% kernel variance captured "
    "on interior bins, median normalized PSD L2 error 0.103 (HP5 0.095, BwXX EI 250 0.098, push-2 0.128), "
    "lag-1 correlation median error 0.0031-0.0039; 9x9/11x11 lower L2 to 0.092/0.086 at 1.65x/2.47x taps; "
    "Gaussian/AR(1) parametric fits are worse (0.14-0.18 / 0.27-0.32). Monte Carlo/Sobol for 48 um RMS "
    "gives HP5 29.2 +/- 2.1 (per-roll amplitude S1 0.49, y-width 0.24, anchor density 0.23) and BwXX "
    "27.4 +/- 5.4 / 28.8 +/- 5.7 (per-roll amplitude 0.97-0.98; push-2 uses EI 250 roll spread as prior); "
    "7x7 truncation biases the 48 um gain by +1.6% to +2.6%. Reference only: kernels unchanged."
)
lines.append(
    "- `developer_rms.json` adds optional six-developer fits (D-76, XTOL, Rodinal, FX-39 II, "
    "Wehner/Jobo Alpha, SPUR SD2525) for Tri-X, both T-Max stocks, Delta 100/400 and Pan F Plus "
    "(36 values). These independent references leave the catalogue defaults intact; the D-76 "
    "value anchors the Film Simulation RMS default for the three estimated Ilford stocks."
)
lines.append("")
lines.append("## Limits of the available data\n")
lines.append(
    "- **Literature (class level, not per film):** Kodak's T-Grain paper "
    "(Kofron & Booms, *J. Soc. Photogr. Sci. Tech. Japan* 49(6), 1986) gives tabular "
    "grain dimensions - ~2.33 um equivalent diameter x 0.12 um thickness (aspect 22.6:1), "
    "3:1-5:1 aspect for production tabular colour emulsions - and cubic reference "
    "emulsions ~1-1.4 um. This is used to justify the grain-size model, but it is not "
    "per film."
)
lines.append(
    "- Datasheet **spectral-sensitivity / MTF / granularity curves** can be digitised for "
    "colour and granularity *trends*, but they do not yield grain size or clustering."
)
lines.append(
    "- Fujifilm's Professional Data Guide AF3-207U confirms seven existing catalogue values "
    "and supplies five new datasheet entries (Sensia 400, Astia 100F, Pro 800Z, Superia 200/1600). "
    "NATURA 1600 has a separate bulletin. Neopan 400/1600 exposure ranges are documented, but "
    "their graininess and push gains remain estimates."
)
lines.append(
    "- 48 um RMS determines Selwyn granularity G = sigma_D*sqrt(2A) = RMS/1000 * 60.16 um, "
    "not a grain diameter: the 51 diffuse-RMS stocks have G 0.180-1.323 um, estimated mean "
    "size 0.41-1.62 um, ratio G/d 0.27-1.47 (median 0.80), Pearson r = 0.406. "
    "`tools/selwyn_constraint.py` reproduces this constraint; grain sizes stay estimated."
)
lines.append(
    "- The HP5 Plus EI 1600 profile is scanner-limited above D~2.3: scanner noise exceeds 50% "
    "of total sigma_d from D = 2.45. High-density bins are retained as measured common-component "
    "lower bounds; no midtone amplitudes were rescaled. See `tools/audit_measured_profiles.py`."
)
lines.append(
    "- See [SIMULATION_MODEL.md](SIMULATION_MODEL.md) for how measurements, proxies and estimates "
    "are applied and where the 500T model differs from independent observations."
)

out_path = os.path.join(HERE, "DATA_REQUIREMENTS.md")
with open(out_path, "w", encoding="utf-8") as fh:
    fh.write("\n".join(lines) + "\n")

print("Wrote DATA_REQUIREMENTS.md")
print("graininess:", dict(gi))
