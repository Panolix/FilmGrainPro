#!/usr/bin/env python3
"""Generate ESTIMATION.md - what is estimated vs sourced for the grain model.

The script reads fixed.json, color.json and grain_model.json so the generated
document can never drift from the shipped data. It intentionally produces
deterministic output (no timestamps).
"""

import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def read_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


fixed = read_json(os.path.join(ROOT, "fixed.json"))
col = read_json(os.path.join(ROOT, "color.json"))
gm = read_json(os.path.join(ROOT, "grain_model.json"))["films"]

TYPES = {"bw_neg": "B&W", "color_neg": "Colour neg", "color_rev": "Slide"}
datasheet = sum(1 for f in gm.values() if f["graininess"]["confidence"] == "datasheet")
other = len(gm) - datasheet
sizes = [f["grain_size_um"]["mean"] for f in gm.values()]
halating = [name for name, f in gm.items() if f["halation"]["enabled"]]
push_films = [name for name, f in gm.items() if f["push"] or f["ei_range"]]

# Sanity checks: every film has the data the document relies on.
if not (set(fixed) == set(gm) == set(col)):
    raise SystemExit("film key mismatch between data files")
for name, film in gm.items():
    if film["type"] not in TYPES:
        raise SystemExit(f"unknown type for {name}")
    if film["iso"] <= 0:
        raise SystemExit(f"missing ISO for {name}")
    sz = film["grain_size_um"]
    if not sz["min"] < sz["mean"] < sz["max"]:
        raise SystemExit(f"invalid grain size range for {name}")

size_span_min = min(sizes) * 0.4
size_span_max = max(sizes) * 2.2

lines = [
    "# Assumptions behind the grain estimates",
    "",
    "Published evidence varies by stock and development. Catalogue values and their",
    "provenance live in `grain_data.json` and the app-facing `grain_model.json`;",
    "current coverage is summarised in `DATA_REQUIREMENTS.md`. Historical old-value",
    "audits are archived in [`docs/HISTORY.md`](../../docs/HISTORY.md).",
    "",
    "## Limits of stock comparisons",
    "",
    "- ISO and morphology give starting estimates. Developer choice can change the order",
    "  of stocks by granularity. Optional six-developer microscope fits (36 values) in",
    "  `developer_rms.json` illustrate this variation at a single optical density.",
    "- Published RMS, Print Grain Index and scan statistics have different measurement",
    "  conditions. See [SIMULATION_MODEL.md](SIMULATION_MODEL.md) for how each is used.",
    "",
    "## Estimation rules (documented)",
    "",
    "**Grain size** - base by ISO, scaled by morphology (tabular/core-shell ×0.9,",
    "sigma ×0.95, cubic ×1.0); tabular class data comes from Kodak's T-Grain paper",
    "(~2.3 µm diameter × 0.12 µm thickness; product aspect 3:1-5:1), cubic reference",
    "grains ~1-1.4 µm. Values are sampled log-normally (σ = 0.35) and span roughly",
    f"{size_span_min:.2f}-{size_span_max:.2f} µm across the {len(gm)} stocks. All per-film grain-size values are marked",
    "`estimated`.",
    "",
    "**Clustering** - retained from the unverified `fixed.json`/`more.json` baseline",
    "rather than derived by a fixed formula. In practice tabular and core-shell films",
    "tend toward none/light clustering, while fast stocks (for example Portra 800,",
    "UltraMax 400, Vision3 500T, CineStill 800T/400D and Delta 3200) are moderate to",
    "heavy; cluster sizes range from 2-4 to 3-6 grains. All clustering entries are",
    "marked `unverified` (`app_baseline`) until measured from scans.",
    "",
    "**Per-channel grain colour** - Overlay particles use `color.json` for tint and",
    "variation. The 35 mm simulation uses a neutral B&W residual, calculated dye",
    "overlap on supported ECN-2 curves and proxies, or fixed RGB correlation.",
    "",
    "**Characteristic-curve and proxy layers** - 15 C-41/ECN-2 mean-density curve sets",
    "guide Layered layer balance and local H&D slope (six Kodak print stocks, eight",
    "Fujifilm C-41 stocks including C200, and CineStill 800T Cs41); three VISION3 H-1",
    "RGB sensitometric curves drive density indexing, per-channel local inverse",
    "slopes and a bounded highlight residual for exact VISION3 50D/250D/500T in",
    "Layered RMS, and CineStill 800T's own Cs41 curve does the same for 800T (with",
    "the VISION3 500T H-1 granularity/dye table as a labelled proxy). E-4040 Portra 800",
    "Push 1/2 curves are selected at positive push and linearly interpolated at half",
    "stops. Ektachrome 5294 granularity is an explicitly labelled sibling proxy for",
    "Ektachrome E100 Layered texture above D≈1.4 (identity at/below 1.4; RMS 8 anchor",
    "at D=1.0 unchanged). A further 26 primary-source curves (12 reversal, 14 B&W; 16",
    "vector, 10 raster) guide only the local H&D slope in Layered: B&W replaces the",
    "class slope and uses the same variance-preserving blend; reversal multiplies the",
    "finite-dye amplitude directly; measured profiles, Classic, C-41/H1 paths and Grain",
    "Overlay bypass them. These curves measure mean density or granularity shape; they",
    "do not supply measured RGB noise covariance.",
    "",
    "**Halation** - the three CineStill colour stocks (made without an anti-halation/rem-jet",
    "layer) get a red-orange glow: soft for 50D/400D and strong for 800T, radius derived",
    "from film class; all other stocks have halation disabled (`assumed`).",
    "",
    "## Recommendation",
    "",
    "- Keep model assumptions marked `estimated` or `unverified` until supported",
    "  by measurements under documented conditions.",
    f"- Graininess uses manufacturer-published values for {datasheet}/{len(gm)} stocks; the remaining",
    f"  {other} are `derived`, curve-estimated or `estimated` (see `DATA_REQUIREMENTS.md`).",
    f"- Push / EI data is available for {len(push_films)}/{len(gm)} stocks; the rest use documented",
    "  class fallbacks and are marked as such in `grain_model.json`.",
    "- Treat published scan statistics as specific to the stock, exposure, processing",
    "  and scan setup. The bundled data require no user calibration.",
    "",
]

out_path = os.path.join(HERE, "ESTIMATION.md")
with open(out_path, "w", encoding="utf-8") as fh:
    fh.write("\n".join(lines))

print("Wrote ESTIMATION.md")
print(
    f"films={len(gm)} datasheet={datasheet} halating={len(halating)} push_or_ei={len(push_films)}"
)
