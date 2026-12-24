"""Build local RGB fluctuations from the Kodak ECN-2 dye and granularity plots.

No external imports or network. Rows are in RMS units (1000 sigma_D), not a
colour correction matrix. They act on three independent random dye fields.
"""
import json
import math
from itertools import pairwise
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CHANNELS = ('red', 'green', 'blue')


def solve(matrix, target):
    """Three-variable linear system with partial pivoting."""
    a = [list(row) + [value] for row, value in zip(matrix, target, strict=True)]
    for i in range(3):
        pivot = max(range(i, 3), key=lambda j: abs(a[j][i]))
        a[i], a[pivot] = a[pivot], a[i]
        if abs(a[i][i]) < 1e-10:
            raise ValueError('Degenerate dye response')
        a[i] = [v / a[i][i] for v in a[i]]
        for j in range(3):
            if j != i:
                a[j] = [x - a[j][i] * y for x, y in zip(a[j], a[i], strict=True)]
    return [row[-1] for row in a]


def interpolate(points, log_e, key):
    if log_e <= points[0]['log_e']:
        return points[0][key]
    for a, b in pairwise(points):
        if log_e <= b['log_e']:
            f = (log_e - a['log_e']) / (b['log_e'] - a['log_e'])
            return a[key] + f * (b[key] - a[key])
    return points[-1][key]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


def sensitivities(stock, status_m, densities):
    # The weights are normalized through the clear film base. The derivative
    # of -log10(weighted transmission) is the transmitted-light-weighted
    # average dye absorption, including off-channel dye tails.
    dyes = [stock[k] for k in ('cyan', 'magenta', 'yellow')]
    base = [10**(-d) for d in stock['minimum']]
    bands = []
    for ch in CHANNELS:
        start, values = status_m[ch]
        first = (start - 410) // 10
        band = [0.] * len(base)
        for i, weight in enumerate(values, first):
            band[i] = weight * base[i]
        bands.append([v / sum(band) for v in band])
    amounts = list(densities)
    for _ in range(10):
        trans = [10**(-dot(amounts, row)) for row in zip(*dyes, strict=True)]
        signal = [dot(band, trans) for band in bands]
        error = [d + math.log10(t) for d, t in zip(densities, signal, strict=True)]
        jacobian = []
        for band, level in zip(bands, signal, strict=True):
            weights = [w * t / level for w, t in zip(band, trans, strict=True)]
            jacobian.append([dot(weights, dye) for dye in dyes])
        if max(map(abs, error)) < 1e-8:
            if min(amounts) < 0:
                raise ValueError('Negative dye amount')
            return jacobian
        amounts = [a + b for a, b in zip(amounts, solve(jacobian, error), strict=True)]
    raise ValueError('Density fit did not converge')


def build():
    reference = json.loads((HERE / 'extracted' / 'dye_spectra.json').read_text(encoding='utf8'))
    curves = json.loads((ROOT / 'measured_profiles.json').read_text(encoding='utf8'))
    result = {}
    for name, stock in reference['stocks'].items():
        channels = curves['datasheet_granularity_curves'][name]['channels']
        points = [channels[c]['points'] for c in CHANNELS]
        # The three records have different bases and slopes. Match them at the
        # same log exposure, then use green net density to index the lookup.
        knots = {pt['log_e'] for channel in points for pt in channel}
        knots.update(i / 20 for i in range(100))
        records = []
        for e in sorted(knots):
            if not points[1][0]['log_e'] <= e <= points[1][-1]['log_e']:
                continue
            densities = [interpolate(c, e, 'd_above_dmin') for c in points]
            rms = [interpolate(c, e, 'rms') for c in points]
            jac = sensitivities(stock, reference['status_m'], densities)
            # Solve diag(J diag(v) J^T) = sigma_RGB². Only the marginal
            # deviations were measured; correlations follow from the model.
            variance = solve([[v*v for v in row] for row in jac], [s*s for s in rms])
            if min(variance) < 0:
                raise ValueError(f'{name} log E {e}: incompatible noise powers')
            matrix = [[round(a * math.sqrt(v), 6) for a, v in zip(row, variance, strict=True)]
                      for row in jac]
            records.append({'d': round(densities[1], 7), 'log_e': e, 'mix': matrix})
        result[name] = records
    return result


if __name__ == '__main__':
    profiles = build()
    (ROOT / 'dye_response.json').write_text(json.dumps(profiles, allow_nan=False) + '\n', encoding='utf8')
    for key, bins in profiles.items():
        center = next(b for b in bins if b['d'] == 1)['mix']
        print(key, len(bins), 'samples; RMS at green D-min+1:', [round(math.hypot(*r), 2) for r in center])
