#!/usr/bin/env python3
"""Cross-file validation for FilmGrainPro data and provenance.

Exits non-zero with a list of problems if the film data files drift apart,
carry dangling source references, or use values the renderer cannot handle.
"""
import json
import math
import os
import sys
from itertools import pairwise

from build_dye_response import build, interpolate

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
check(len(base) == 57, f"expected 57 films, found {len(base)} in fixed.json")
for label, names in sets.items():
    check(names == base, f"{label} film keys differ: missing={sorted(base - names)} extra={sorted(names - base)}")

sources = grain_data["sources"]
study = read_json(os.path.join(ROOT, 'developer_rms.json'))
check(study['source'] in sources and study['aperture_um'] == 48
      and study['optical_density'] == 1.0 and study['density_basis'] == 'unspecified',
      'Check developer study source and density assumptions')
check(len(study['films']) == 6, 'Developer study coverage')
for name, choices in study['films'].items():
    check(grain_model.get(name, {}).get('type') == 'bw_neg', f'{name}: expected B&W stock')
    check(set(choices) == {'D-76', 'XTOL', 'Rodinal'} and all(0 < v < 50 for v in choices.values()),
          f'{name}: invalid developer RMS references')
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
    if film.get("development_series"):
        refs.append(("development_series", film["development_series"].get("source")))
    if film.get("reciprocity"):
        refs.append(("reciprocity", film["reciprocity"].get("source")))
    for i, ref in enumerate(film["graininess"].get("corroborating_sources", [])):
        refs.append((f"graininess.corroborating_sources[{i}]", ref))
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
        if name == 'Kodak Ektar 100':
            check(graininess.get('upper_bound_exclusive') == 25 and graininess['value'] < 25,
                  'Ektar 100: Kodak reports a bound for 4×6, not a point measurement')
        if name.startswith(('Kodak Portra', 'Kodak Ektar')):
            check(graininess['value'] < graininess.get('pgi_8x10', 0) < graininess.get('pgi_16x20', 0),
                  f'{name}: check the 135-format PGI enlargement table')
        check(graininess.get("aperture_um") is None and graininess.get("at_density") is None,
              f"{name}: PGI must not carry a transmission aperture/density")
    if name in ("Ilford HP5 Plus", "Ilford FP4 Plus"):
        check(graininess.get("aperture_um") is None and graininess.get("at_density") is None,
              f"{name}: motion-picture fact sheet does not specify aperture/density")
    if graininess.get('aperture_um') is not None:
        basis = 'gross' if name in (
            'Kodak Ektachrome E100', 'Fuji Velvia 100',
            'Kodak Ektachrome E100VS', 'Kodak Ektachrome E200',
        ) else 'net'
        check(graininess.get('density_basis') == basis and graininess.get('at_density') == 1.0,
              f'{name}: check 48 µm reference density and basis')
    if 'corroborating_sources' in graininess:
        extra = graininess['corroborating_sources']
        check(isinstance(extra, list) and extra and len(extra) == len(set(extra)),
              f'{name}: corroborating_sources must be a non-empty unique list')
        check(graininess.get('source') not in extra,
              f'{name}: primary source must not repeat as corroboration')
    if name == 'CineStill BwXX':
        check(graininess.get('value') == 14 and g_conf == 'derived' and graininess.get('source') == 'kodak_5222',
              'BwXX must identify its Kodak H-1-5222 parent measurement')
    if name == 'Fuji Natura 1600':
        check(graininess.get('source') == 'fuji_natura1600' and g_conf == 'datasheet'
              and graininess.get('value') == 7 and graininess.get('aperture_um') == 48,
              'NATURA 1600: verify against Fujifilm 013AR313B §10')
    if name in ('Fuji Neopan 400', 'Fuji Neopan 1600'):
        ei = film['ei_range']
        check(ei['source'] == 'fuji_neopan_guide' and ei['min'] == (200 if name.endswith(' 400') else 400)
              and ei['max'] == 3200 and ei['confidence'] == 'datasheet' and g_conf == 'estimated',
              f'{name}: EI range and grain strength have different sources')
    series = film.get("development_series")
    if series:
        pts = series.get("points", [])
        check(len(pts) >= 2 and pts[0]["stops"] == 0 and pts[0]["rms"] == film["graininess"]["value"],
              f"{name}: development series must start at normal development and match graininess value")
        check(all(a["stops"] < b["stops"] and a["rms"] < b["rms"] for a, b in pairwise(pts)),
              f"{name}: development series must rise monotonically")
        check(series.get("source") in sources, f"{name}: development series source missing")
        check(grain_model[name].get("development_series") == series,
              f"{name}: grain_model development_series differs from grain_data")
    else:
        check(grain_model[name].get("development_series") is None,
              f"{name}: unexpected development_series in grain_model")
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
                              "fuji_bw_rms_48um", "agfa_colneg_rms_48um", "agfa_reverse_rms_48um",
                              "agfa_bw_rms_48um", "third_party_estimate"), f"{name}: unknown scale")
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

c41 = read_json(os.path.join(ROOT, 'c41_response.json'))
check(set(c41) == {k for k, v in grain_model.items() if v['graininess']['metric'] == 'pgi'},
      'C-41 characteristic curves must cover the six Kodak print films')
for name, chart in c41.items():
    samples = chart['rgb']
    check(chart['source'] == grain_model[name]['graininess']['source'], f'{name}: mismatched C-41 edition')
    check(len(samples) >= 35 and -2 <= chart['first_log_h'] <= -1.5, f'{name}: incomplete exposure span')
    check(all(len(row) == 3 and 0 < row[0] < row[1] < row[2] < 4 for row in samples),
          f'{name}: invalid Status M densities')
    # The printed Gold blue curve has a small dip near the toe.
    check(all(-0.025 <= b-a < 0.15 for col in zip(*samples, strict=True) for a,b in pairwise(col)),
          f'{name}: irregular curve step')
    anchor = round(-10 * chart['first_log_h'])
    check(abs(samples[anchor][0] - sum(chart['red_gray_range']) / 2) < 0.001,
          f'{name}: invalid gray-card reference')

profiles = read_json(os.path.join(ROOT, 'measured_profiles.json'))
kernels = read_json(os.path.join(ROOT, 'scan_kernels.json'))
check(set(kernels) == {'hp5-plus-ei1600-1pass', 'bwxx-1pass', 'bwxx-push2'}, 'scan kernel coverage')
for profile in [*profiles['scan_profiles'].values(), *profiles['reference_scan_profiles'].values()]:
    name = profile['id']
    check(profile['dpi'] == 4000 and profile['pixel_pitch_um'] == 6.35, f'{name}: unexpected scan scale')
    bins = {b['d_mid']: b for b in profile['density_bins']}
    last = -1
    for b in kernels[name]:
        check(b['d'] > last and b['count'] >= 20, f'{name}: invalid density bin')
        check(len(b['taps']) == 49 and abs(sum(v*v for v in b['taps'])-1) < 1e-5, f'{name}: invalid spatial kernel')
        check(abs(b['sigma']-bins[b['d']]['sigma_grain_common']) < 1e-5, f'{name}: amplitude mismatch')
        last = b['d']
    check(len(kernels[name]) >= 20, f'{name}: incomplete density profile')

# Single-pass calibration validation from grainifier per-roll / mixed-pass stats.
pass_uncertainty = read_json(os.path.join(HERE, 'scan_pass_uncertainty.json'))
unc_source = pass_uncertainty['source']
check(pass_uncertainty['schema_version'] == 1
      and unc_source['dataset_doi'] == '10.5281/zenodo.22170495'
      and unc_source['license'] == 'CC BY 4.0'
      and len(unc_source['revision']) == 40,
      'scan_pass_uncertainty: invalid source metadata')
blur = pass_uncertainty['three_pass_registration_blur_um']
softness = pass_uncertainty['extra_scan_softness_control_um']
check(blur['x'] == 2.7 and blur['y'] == 3.2 and softness['min'] == 0.0
      and softness['max'] >= blur['y'] and softness['covers_three_pass_blur'],
      'scan_pass_uncertainty: softness control must cover measured three-pass blur')
for key in ('ilford_hp5_plus', 'cinestill_bwxx'):
    cmp = pass_uncertainty['comparisons'][key]
    check(0.65 <= cmp['mixed_over_single_per_pixel_sigma'] <= 0.85,
          f'scan_pass_uncertainty.{key}: mixed/single per-pixel sigma out of range')
    check(0.90 <= cmp['mixed_over_single_aperture_invariant_median'] <= 1.10,
          f'scan_pass_uncertainty.{key}: aperture-invariant median drifted')
    check(cmp['added_rolls'] > 0, f'scan_pass_uncertainty.{key}: missing mixed-pass rolls')


def check_range_fields(actual, expected, path):
    check(isinstance(actual, dict) and all(k in actual for k in ('min', 'median', 'max')),
          f'{path}: missing range fields')
    if isinstance(actual, dict):
        for field in ('min', 'median', 'max'):
            check(abs(actual.get(field, -1) - expected[field]) < 1e-5,
                  f'{path}.{field}: {actual.get(field)} != {expected[field]}')


def check_pass_uncertainty(profile, expected, path, single_pass=True):
    actual = profile.get('pass_uncertainty')
    check(isinstance(actual, dict), f'{path}: missing pass_uncertainty')
    if not isinstance(actual, dict):
        return
    check(isinstance(actual.get('note'), str) and len(actual['note']) > 20,
          f'{path}: missing pass uncertainty note')
    if not single_pass:
        check('single_pass_rolls' not in actual and 'sigma_d_at_1_0' not in actual,
              f'{path}: three-pass reference must not claim single-pass roll statistics')
        return
    roll_stat = expected['single_pass_roll_sigma_d_at_1_0']
    area_stat = expected['single_pass_roll_sigma_sqrt_area_at_1_0']
    check(actual.get('single_pass_rolls') == roll_stat['n'], f'{path}: roll count mismatch')
    check_range_fields(actual.get('sigma_d_at_1_0'), roll_stat,
                       f'{path}.sigma_d_at_1_0')
    check_range_fields(actual.get('sigma_sqrt_area_at_1_0'), area_stat,
                       f'{path}.sigma_sqrt_area_at_1_0')
    check(actual.get('three_pass_blur_um') == {'x': blur['x'], 'y': blur['y']},
          f'{path}: three-pass blur mismatch')


hp5 = pass_uncertainty['comparisons']['ilford_hp5_plus']
bwxx = pass_uncertainty['comparisons']['cinestill_bwxx']
check_pass_uncertainty(profiles['scan_profiles']['Ilford HP5 Plus'], hp5,
                       'scan_profiles.Ilford HP5 Plus')
check_pass_uncertainty(profiles['scan_profiles']['CineStill BwXX'], bwxx,
                       'scan_profiles.CineStill BwXX')
check_pass_uncertainty(profiles['reference_scan_profiles']['Kodak Double-X 5222 (EI 250)'],
                       bwxx, 'reference_scan_profiles.Kodak Double-X 5222 (EI 250)')
check_pass_uncertainty(profiles['reference_scan_profiles']['Kodak Double-X 5222 (EI 1000 push +2)'],
                       pass_uncertainty['profiles']['bwxx-push2'],
                       'reference_scan_profiles.Kodak Double-X 5222 (EI 1000 push +2)',
                       single_pass=False)
dyes = read_json(os.path.join(ROOT, 'dye_response.json'))
check(dyes == build(), 'Dye coefficients have changed: run python3 tools/build_dye_response.py')
check(dyes.keys() == profiles['datasheet_granularity_curves'].keys(), 'Missing VISION3 dye response')
for name, curve in profiles['datasheet_granularity_curves'].items():
    check(name in grain_model, f'{name}: missing film model')
    for channel in ('red', 'green', 'blue'):
        points = curve['channels'][channel]['points']
        ds = [pt['d_above_dmin'] for pt in points]
        check(ds == sorted(set(ds)) and len(ds)>1 and all(pt['rms']>0 for pt in points), f'{name}: unusable {channel} curve')
        es = [pt['log_e'] for pt in points]
        check(es == sorted(set(es)), f'{name}: expected increasing {channel} log exposure')
    previous = -1
    for record in dyes[name]:
        check(record['d'] > previous, f'{name}: invalid order in dye response')
        previous = record['d']
        for ch, row in zip(('red', 'green', 'blue'), record['mix'], strict=True):
            expected = interpolate(curve['channels'][ch]['points'], record['log_e'], 'rms')
            check(len(row) == 3 and abs(math.hypot(*row)-expected) < 2e-6, f'{name}: {ch} RMS mismatch')

if errors:
    print(f"Data validation failed with {len(errors)} problem(s):", file=sys.stderr)
    for err in errors:
        print(f"  - {err}", file=sys.stderr)
    sys.exit(1)

print(f"Data validation passed: {len(base)} films, {len(sources)} sources, {len(manual_curves) - 1} manual curve sets")
