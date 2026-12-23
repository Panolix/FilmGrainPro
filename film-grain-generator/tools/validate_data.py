#!/usr/bin/env python3
"""Cross-file validation for FilmGrainPro data and provenance.

Exits non-zero with a list of problems if the film data files drift apart,
carry dangling source references, or use values the renderer cannot handle.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
TOOLS = HERE


def read_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


errors = []


def check(condition, message):
    if not condition:
        errors.append(message)


fixed = read_json(os.path.join(ROOT, "fixed.json"))
grain_model = read_json(os.path.join(ROOT, "grain_model.json"))["films"]
grain_data = read_json(os.path.join(TOOLS, "grain_data.json"))
color = read_json(os.path.join(ROOT, "color.json"))
more = read_json(os.path.join(ROOT, "more.json"))
variation = read_json(os.path.join(ROOT, "variation.json"))
imagecolors = read_json(os.path.join(ROOT, "imagecolors.json"))
manual_curves = read_json(os.path.join(TOOLS, "extracted", "manual_curves.json"))

sets = {
    "fixed.json": set(fixed),
    "grain_model.json": set(grain_model),
    "grain_data.json": set(grain_data["films"]),
    "color.json": set(color),
    "more.json": set(more),
    "variation.json": set(variation),
    "imagecolors.json": set(imagecolors),
}
base = sets["fixed.json"]
check(len(base) == 37, f"expected 37 films, found {len(base)} in fixed.json")
for label, names in sets.items():
    check(names == base, f"{label} film keys differ: missing={sorted(base - names)} extra={sorted(names - base)}")

sources = grain_data["sources"]
allowed_sources = set(sources) | {"app_baseline", "app_baseline (unverified)"} | set(
    grain_data.get("methodology_sources", [])
)
for name, film in grain_data["films"].items():
    refs = [
        ("graininess", film["graininess"].get("source")),
        ("morphology", film["morphology"].get("source")),
        ("grain_size_um", film["grain_size_um"].get("source")),
        ("clustering", film["clustering"].get("source")),
    ]
    if film.get("resolving_power_lines_mm"):
        refs.append(("resolving_power", film["resolving_power_lines_mm"].get("source")))
    if film.get("push"):
        refs.append(("push", film["push"].get("src")))
    if film.get("ei_range"):
        refs.append(("ei_range", film["ei_range"].get("source")))
    if film.get("reciprocity"):
        refs.append(("reciprocity", film["reciprocity"].get("source")))
    for chart_name, chart in film.get("curves", {}).items():
        refs.append((f"curves.{chart_name}", chart.get("source")))
    for field, ref in refs:
        if ref is not None:
            check(ref in allowed_sources, f"{name}.{field}: dangling source reference {ref!r}")

    graininess = film["graininess"]
    g_metric = graininess.get("metric")
    g_conf = graininess.get("confidence")
    check(g_metric in ("rms_diffuse", "pgi"), f"{name}.graininess invalid metric {g_metric!r}")
    check(g_conf in ("datasheet", "derived", "estimated_from_curve", "estimated"), f"{name}.graininess invalid confidence {g_conf!r}")
    check(graininess.get("density_basis") in (None, "net", "gross"), f"{name}.graininess invalid density_basis")
    if g_metric == "pgi":
        check(graininess.get("aperture_um") is None and graininess.get("at_density") is None,
              f"{name}: PGI must not carry a transmission aperture/density")
    if name in ("Ilford HP5 Plus", "Ilford FP4 Plus"):
        check(graininess.get("aperture_um") is None and graininess.get("at_density") is None,
              f"{name}: motion-picture fact sheet does not specify aperture/density")
    if name == "Kodak Ektachrome E100":
        check(graininess.get("density_basis") == "gross", f"{name}: E100 density must be labelled gross")
    if name == "Kodak Tri-X 400":
        check(graininess.get("density_basis") == "net", f"{name}: Tri-X density must be labelled net")
    if name in grain_model:
        gm_cluster = grain_model[name].get("clustering")
        check(isinstance(gm_cluster, dict) and gm_cluster.get("confidence") == "unverified",
              f"{name}: grain_model must retain unverified clustering provenance")
        check(grain_model[name].get("graininess") == graininess,
              f"{name}: grain_model graininess metadata differs from grain_data")

    hal = film["halation"]
    check(isinstance(hal["enabled"], bool), f"{name}.halation.enabled must be bool")
    if hal["enabled"]:
        check(hal["intensity"] in ("soft", "strong"), f"{name}.halation.intensity invalid")
        check(hal["source"] in sources, f"{name}.halation.source missing from sources")
    else:
        check(hal["intensity"] is None and hal["color"] is None, f"{name}.halation disabled fields")
        check(hal["confidence"] == "assumed", f"{name}.halation.confidence should be assumed")
    check(film["morphology"]["confidence"] == "documented_general", f"{name}.morphology confidence")

for name, chart in manual_curves.items():
    if name.startswith("_"):
        continue
    check(name in base, f"manual_curves unknown film {name}")
    for cname, cdata in chart.items():
        check(cdata.get("source") in sources, f"manual_curves {name}.{cname}: dangling source")

# grain_model.json sanity
for name, model in grain_model.items():
    check(model["type"] in ("bw_neg", "color_neg", "color_rev"), f"{name}: invalid type")
    check(model["iso"] > 0, f"{name}: invalid iso")
    sz = model["grain_size_um"]
    check(0 < sz["min"] < sz["mean"] < sz["max"], f"{name}: invalid grain size range")
    gi = model["graininess"] or {}
    check(gi.get("scale") in ("kodak_pgi_35mm_4x6", "fuji_colneg_rms_48um", "kodak_mp_neg_rms_48um",
                              "reverse_rms_48um", "kodak_bw_rms_48um", "ilford_bw_rms_48um",
                              "fuji_bw_rms_48um", "third_party_estimate"), f"{name}: unknown scale")
    check(model["halation"]["enabled"] in (True, False), f"{name}: halation enabled not bool")
    if model["type"] == "color_neg" and model["graininess"]["scale"] == "reverse_rms_48um":
        errors.append(f"{name}: colour negative must not use reverse_rms_48um")
    if model["type"] != "color_neg" and model["graininess"]["scale"] == "kodak_mp_neg_rms_48um":
        errors.append(f"{name}: non-colour-negative using kodak_mp_neg_rms_48um")

# fixed.json consistency with grain_model.json
shape_keys = {"tabular": "tabular", "core_shell": "tabular", "sigma": "Sigma grain", "cubic": "irregular"}
process_keys = {"bw_neg": "B&W", "color_neg": "C-41", "color_rev": "E-6"}
for name, model in grain_model.items():
    fx = fixed[name]
    check(fx["grain_characteristics"]["shape"] == shape_keys[model["morphology"]["family"]],
          f"{name}: fixed.json shape disagrees with grain_model morphology")
    check(fx["film_info"]["processing"][0] == process_keys[model["type"]],
          f"{name}: fixed.json processing base disagrees with grain_model type")
    dd = fx["density_distribution"]
    check(dd.get("cluster_size") is not None, f"{name}: fixed.json cluster_size is null")
    if dd.get("clustering") == "none":
        check(dd.get("cluster_size") == "single_grains", f"{name}: none clustering needs single_grains")
    check(not fx["technical_specs"]["halation"].startswith("moderate"),
          f"{name}: fixed.json still claims moderate halation")

# renderer safety ranges
for name, v in variation.items():
    check(v["size_variation_coeff"] > 0 and v["size_variation_coeff"] < 2.0,
          f"{name}: size_variation_coeff out of safe range")
    check(v["opacity_variation"] > 0 and v["opacity_variation"] <= 1.0,
          f"{name}: opacity_variation out of safe range")
for name, c in color.items():
    for ch in ("r", "g", "b"):
        check(c["color_variation"][ch] >= 0, f"{name}: negative colour variation")
    for ch in ("r", "g", "b"):
        check(0 <= c["base_grain_color"][ch] <= 255, f"{name}: base colour out of range")
for name, m in more.items():
    co = m["color_crossover"]
    model = grain_model[name]
    if model["type"] == "bw_neg":
        check(all(abs(val - 1.0) < 1e-9 for val in co.values()), f"{name}: B&W crossover must be 1.0 sentinel")
    else:
        check(all(0.0 <= val < 1.0 for val in co.values()), f"{name}: colour crossover out of range")

if errors:
    print(f"Data validation failed with {len(errors)} problem(s):", file=sys.stderr)
    for err in errors:
        print(f"  - {err}", file=sys.stderr)
    sys.exit(1)

print(f"Data validation passed: {len(base)} films, {len(sources)} sources, {len(manual_curves) - 1} manual curve sets")
