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
        f"- **{cls}** ({sum(c.values())}): " + ", ".join(f"{k}={v}" for k, v in sorted(c.items()))
    )
lines.append("")

lines.append("## Per-film status\n")
lines.append("Catalogue defaults only. Colour describes overlay tint. The simulation can use other references depending on the active settings.\n")
lines.append(
    "| Film | Class | Graininess | Confidence | Size | Clustering | Colour | Halation | Push |"
)
lines.append("|---|---|---|---|---|---|---|---|---|")
for r in rows:
    v, metric, conf = r["graininess"]
    g = f"{v:g} {metric}" if v is not None else "not published"
    grain = films[r['name']]['graininess']
    if 'upper_bound_exclusive' in grain:
        g = f"<{grain['upper_bound_exclusive']} {metric}"
    if 'pgi_8x10' in grain:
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
    "`tools/scan_pass_uncertainty.json` (generated by `tools/scan_pass_uncertainty.py`)."
)
lines.append(
    "- VISION3 50D/250D/500T use digitized ECN-2 RGB curves and calculated dye overlap. "
    "CineStill 50D/400D/800T use the corresponding Kodak proxies."
)
lines.append(
    "- `developer_rms.json` adds optional D-76, XTOL and Rodinal fits for Tri-X, both T-Max stocks, "
    "Delta 100/400 and Pan F Plus. These independent references leave the catalogue defaults intact."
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
    "- See [SIMULATION_MODEL.md](SIMULATION_MODEL.md) for how measurements, proxies and estimates "
    "are applied and where the 500T model differs from independent observations."
)

out_path = os.path.join(HERE, "DATA_REQUIREMENTS.md")
with open(out_path, "w", encoding="utf-8") as fh:
    fh.write("\n".join(lines) + "\n")

print("Wrote DATA_REQUIREMENTS.md")
print("graininess:", dict(gi))
