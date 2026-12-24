"""Offline build step for the bundled CC BY 4.0 grainifier spatial filters.

Only this maintainer command downloads data; the application works offline.
See THIRD_PARTY_ATTRIBUTION.md. Uses only Python's standard library.
"""
import concurrent.futures
import json
import math
from pathlib import Path
from urllib.request import urlopen

REV = '671c52f5c674bd7bfe19473f1dfe1f1f37292e91'
ROOT = Path(__file__).resolve().parents[1]
NAMES = ('hp5-plus-ei1600-1pass', 'bwxx-1pass', 'bwxx-push2')


def kernel(spectrum):
    # Real inverse DFT of sqrt(power). Reconstruct the missing half by conjugate
    # symmetry. Retain the central 7x7 taps and normalize to unit white-noise gain.
    n = len(spectrum)
    if n != 32 or any(len(row) != 17 for row in spectrum):
        raise ValueError('Expected a 32 x 17 real Fourier spectrum')
    basis = [(y, x, math.sqrt(v) * (1 if x in (0, n//2) else 2))
             for y, row in enumerate(spectrum) for x, v in enumerate(row)]
    weights = [sum(v * math.cos(math.tau * (y*i + x*j) / n) for y, x, v in basis)
               for i in range(-3, 4) for j in range(-3, 4)]
    norm = math.hypot(*weights)
    return [round(w / norm, 7) for w in weights]


def download(name):
    url = f'https://raw.githubusercontent.com/grainifier/grainifier/{REV}/grainifier/profiles/{name}.json'
    # Fixed HTTPS host, revision and set of profile names above.
    with urlopen(url, timeout=45) as response:  # nosec B310
        p = json.load(response)
    if p['pixel_pitch_um'] != 6.35:
        raise ValueError('Unexpected source scan pitch')
    power = p['nps_green']
    result = []
    for index, spectrum in zip(power['bins_with_data'], power['spectra'], strict=True):
        b = p['per_bin'][index]
        if b['n_sel'] < 20 or not b.get('sigma_grain_common'):
            continue
        result.append({'d': round(b['d_mid'], 3), 'sigma': b['sigma_grain_common'],
                       'skew': b['skew'], 'kurtosis': b['kurtosis'], 'count': b['n_sel'],
                       'x': b['autocorr_x'][1], 'y': b['autocorr_y'][1], 'taps': kernel(spectrum)})
    if len(result) < 20:
        raise ValueError('Insufficient density coverage')
    print(name, len(result), 'usable density bins')
    return name, result


if __name__ == '__main__':
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        profiles = dict(pool.map(download, NAMES))
    (ROOT / 'scan_kernels.json').write_text(json.dumps(profiles, allow_nan=False) + '\n')
