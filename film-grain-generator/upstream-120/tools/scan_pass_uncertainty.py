#!/usr/bin/env python3
"""Validate single-pass calibration against grainifier pass/roll statistics.

Maintainer-only, network build step. It downloads the pinned CC BY 4.0
grainifier profiles and writes `tools/scan_pass_uncertainty.json`, a compact
offline record used by `validate_data.py` and the attribution docs. The app
never downloads anything; `measured_profiles.json` carries the short
provenance fields shown in the film-info panel.
"""
import json
import os
import statistics
from itertools import pairwise
from urllib.request import urlopen

REV = '671c52f5c674bd7bfe19473f1dfe1f1f37292e91'
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HERE = os.path.dirname(os.path.abspath(__file__))
FILES = (
    'hp5-plus-ei1600-1pass',
    'hp5-plus-ei1600',
    'bwxx-1pass',
    'bwxx',
    'bwxx-push2',
)


def fetch(name):
    url = f'https://raw.githubusercontent.com/grainifier/grainifier/{REV}/grainifier/profiles/{name}.json'
    # Fixed HTTPS host and pinned revision.
    with urlopen(url, timeout=45) as response:  # nosec B310
        profile = json.load(response)
    if profile.get('pixel_pitch_um') != 6.35 or profile.get('dpi') != 4000:
        raise ValueError(f'{name}: unexpected scan scale')
    return profile


def summarize(values):
    values = sorted(float(v) for v in values if v is not None)
    if not values:
        return None
    return {
        'n': len(values),
        'min': round(values[0], 6),
        'median': round(statistics.median(values), 6),
        'max': round(values[-1], 6),
    }


def profile_sigma_at_d1(profile):
    bins = sorted(
        (float(b['d_mid']), float(b['sigma_grain_common']))
        for b in profile['per_bin']
        if b.get('sigma_grain_common') is not None and b.get('n_sel', 0) >= 20
    )
    for (d0, s0), (d1, s1) in pairwise(bins):
        if d0 <= 1.0 <= d1:
            return s0 + (s1 - s0) * (1.0 - d0) / (d1 - d0)
    raise ValueError(f"{profile['name']}: no sigma_grain_common around D=1.0")


def profile_summary(name, profile):
    rolls = list(profile['per_roll'].values())
    return {
        'stock': profile['stock'],
        'exposure_index': profile['exposure_index'],
        'developer': profile['developer'],
        'n_frames': profile['n_frames'],
        'n_rolls': len(rolls),
        'scan_software': sorted({soft for roll in rolls for soft in roll.get('scan_software', [])}),
        'per_roll_sigma_d_at_1_0': summarize(roll.get('sigma_d@1.0') for roll in rolls),
        'per_roll_sigma_sqrt_area_at_1_0': summarize(roll.get('sigma_sqrt_area@1.0') for roll in rolls),
        'profile_sigma_grain_common_at_1_0': round(profile_sigma_at_d1(profile), 6),
        'source_file': f'grainifier/profiles/{name}.json',
    }


def compare(profiles, raw, single_name, mixed_name):
    single = profiles[single_name]
    mixed = profiles[mixed_name]
    single_rolls = raw[single_name]['per_roll']
    mixed_rolls = raw[mixed_name]['per_roll']
    added = [roll for key, roll in mixed_rolls.items() if key not in single_rolls]
    return {
        'single_pass_profile': single_name,
        'mixed_pass_profile': mixed_name,
        'single_pass_sigma_at_1_0': single['profile_sigma_grain_common_at_1_0'],
        'mixed_pass_sigma_at_1_0': mixed['profile_sigma_grain_common_at_1_0'],
        'mixed_over_single_per_pixel_sigma': round(
            mixed['profile_sigma_grain_common_at_1_0'] / single['profile_sigma_grain_common_at_1_0'], 4
        ),
        'single_pass_roll_sigma_d_at_1_0': single['per_roll_sigma_d_at_1_0'],
        'single_pass_roll_sigma_sqrt_area_at_1_0': single['per_roll_sigma_sqrt_area_at_1_0'],
        'added_rolls': len(added),
        'added_roll_sigma_d_at_1_0': summarize(roll.get('sigma_d@1.0') for roll in added),
        'added_roll_sigma_sqrt_area_at_1_0': summarize(roll.get('sigma_sqrt_area@1.0') for roll in added),
        'mixed_over_single_aperture_invariant_median': round(
            mixed['per_roll_sigma_sqrt_area_at_1_0']['median']
            / single['per_roll_sigma_sqrt_area_at_1_0']['median'],
            4,
        ),
    }


def main():
    raw = {name: fetch(name) for name in FILES}
    profiles = {name: profile_summary(name, raw[name]) for name in FILES}
    artifact = {
        'schema_version': 1,
        'source': {
            'repository': 'https://github.com/grainifier/grainifier',
            'revision': REV,
            'dataset_doi': '10.5281/zenodo.22170495',
            'software_doi': '10.5281/zenodo.22171275',
            'license': 'CC BY 4.0',
            'author': 'Pontus Fyhr',
        },
        'density_reference': 'per-roll summary at D~1.0; profile sigma_grain_common interpolated to D=1.0',
        'profiles': profiles,
        'comparisons': {
            'ilford_hp5_plus': compare(profiles, raw, 'hp5-plus-ei1600-1pass', 'hp5-plus-ei1600'),
            'cinestill_bwxx': compare(profiles, raw, 'bwxx-1pass', 'bwxx'),
        },
        'three_pass_registration_blur_um': {
            'x': 2.7,
            'y': 3.2,
            'source': 'grainifier docs/research-notes.md (2026-08-29): separable-Gaussian fit of 3-pass vs 1-pass HP5 spectra, sigma 0.42 px (x) and 0.50 px (y) at 6.35 um/px.',
        },
        'extra_scan_softness_control_um': {
            'min': 0.0,
            'max': 8.0,
            'covers_measured_blur': True,
        },
        'conclusion': (
            'The clean single-pass profiles stay the calibration reference. '
            'The combined profiles add 3-pass rolls; their per-pixel sigma is ~25% lower while '
            'sigma*sqrt(correlation area) stays within ~3%, consistent with registration blur '
            'rather than weaker emulsion grain. The 0-8 um extra scan softness control covers '
            'the measured 2.7 x 3.2 um blur.'
        ),
    }
    # Sanity checks: do not emit a misleading conclusion if the public profiles change.
    for key in ('ilford_hp5_plus', 'cinestill_bwxx'):
        cmp = artifact['comparisons'][key]
        if not (0.65 <= cmp['mixed_over_single_per_pixel_sigma'] <= 0.85):
            raise ValueError(f'{key}: unexpected mixed/single per-pixel ratio')
        if not (0.90 <= cmp['mixed_over_single_aperture_invariant_median'] <= 1.10):
            raise ValueError(f'{key}: mixed/single aperture-invariant ratio drifted')
    if artifact['three_pass_registration_blur_um']['y'] > artifact['extra_scan_softness_control_um']['max']:
        raise ValueError('softness control does not cover three-pass blur')

    out = os.path.join(HERE, 'scan_pass_uncertainty.json')
    with open(out, 'w', encoding='utf-8') as fh:
        json.dump(artifact, fh, indent=2, ensure_ascii=False)
        fh.write('\n')
    print(f'wrote {out}')
    for key, cmp in artifact['comparisons'].items():
        print(
            f"  {key}: mixed/single per-pixel={cmp['mixed_over_single_per_pixel_sigma']}, "
            f"aperture-invariant={cmp['mixed_over_single_aperture_invariant_median']}"
        )


if __name__ == '__main__':
    main()
