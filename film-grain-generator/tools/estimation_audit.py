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
    "# Estimating the un-lookupable grain fields",
    "",
    "Most of these stocks are discontinued and cannot be scanned, so the fields no",
    "manufacturer publishes - grain size, clustering, per-channel colour and",
    "halation - are estimated from emulsion class and ISO. Current values and their",
    "provenance live in `grain_data.json` and the app-facing `grain_model.json`;",
    "current coverage is summarised in `DATA_REQUIREMENTS.md`. Historical old-value",
    "audits are archived in [`docs/HISTORY.md`](../../docs/HISTORY.md).",
    "",
    "## Why educated estimation is fine",
    "",
    "- These properties are **strongly constrained by class + ISO + morphology**: a",
    "  tabular ISO 100 film is fine-grained and lightly clustered; a cubic/push",
    "  ISO 1600 film is coarse and heavily clustered. The ordering is what a viewer",
    "  perceives.",
    "- Absolute µm accuracy barely changes the look; the realistic **range** and the",
    "  **relative ordering** between stocks do. Class/ISO rules get both right.",
    "- Manufacturer datasheets already pin the dominant cue (graininess/RMS-PGI) for",
    f"  {datasheet} of {len(gm)} stocks, which the app uses directly. Size, clustering and colour are",
    "  secondary modifiers.",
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
    "**Per-channel grain colour** - B&W developed silver is neutral grey (~175-185,",
    "near-equal channels, slight warm/cool tone only). Colour negative and slide",
    "grain renders near-neutral with the stock's documented cast (e.g. Fuji green",
    "bias, Kodak Gold warm, CineStill 800T tungsten). Per-grain per-channel jitter",
    "from `color.json` is applied at render time on top of a deterministic film tint.",
    "",
    "**Halation** - only the three CineStill stocks (anti-halation layer removed) get",
    "a red-orange glow: soft for 50D/400D and strong for 800T, radius derived from",
    "film class; all other stocks have halation disabled (`assumed`).",
    "",
    "## Recommendation",
    "",
    "- Keep class/ISO-based estimates for the non-measurable fields; they are within",
    "  realistic ranges and correctly ordered. Keep them marked `estimated` /",
    "  `unverified` with provenance (done for the grain-data fields).",
    f"- Graininess uses manufacturer-published values for {datasheet}/{len(gm)} stocks; the remaining",
    f"  {other} are `derived`, curve-estimated or `estimated` (see `DATA_REQUIREMENTS.md`).",
    f"- Push / EI data is available for {len(push_films)}/{len(gm)} stocks; the rest use documented",
    "  class fallbacks and are marked as such in `grain_model.json`.",
    "- If you later shoot/scan any of these stocks, replace only that film's",
    "  size/clustering/colour with measured values (`MEASUREMENT.md`); the rest stay",
    "  estimated.",
    "",
]

out_path = os.path.join(HERE, "ESTIMATION.md")
with open(out_path, "w", encoding="utf-8") as fh:
    fh.write("\n".join(lines))

print("Wrote ESTIMATION.md")
print(f"films={len(gm)} datasheet={datasheet} halating={len(halating)} push_or_ei={len(push_films)}")
