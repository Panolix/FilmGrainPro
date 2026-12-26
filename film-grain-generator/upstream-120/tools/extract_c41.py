"""Rebuild the six C-41 layer guides from local Kodak PDFs, page 4.

Maintainer only: uv run --with pymupdf tools/extract_c41.py PDF_DIRECTORY
Use the editions in SOURCES.md, named kodak_e4050.pdf etc. No downloads here.
"""
import importlib
import json
import math
import sys
from itertools import pairwise
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Figure bounds (PDF points), log exposure span, first curve path, normal
# process gray-card red density range from "Judging Negative Exposures".
# Only the *span* is needed: two x labels are transposed on E-4040, and
# negative signs are missing on E-7022. Both plots have evenly spaced ticks.
CHARTS = {
    'kodak_e4050': ((81.16, 102.85, 265.61, 287.37), 5, 36, (0.77, 0.87)),
    'kodak_e4051': ((81.45, 102.12, 266.01, 286.60), 5, 33, (0.79, 0.89)),
    'kodak_e4040': ((81.64, 74.47, 266.17, 258.89), 5, 11, (0.75, 0.95)),
    'kodak_e4046': ((81.19, 107.92, 265.70, 292.41), 5, 33, (0.77, 0.87)),
    'kodak_e7022': ((81.68, 101.30, 266.18, 285.81), 4, 35, (0.85, 1.05)),
    # E-7023 (Feb 2016) supersedes the 2007 E-7019 edition used earlier.
    'kodak_e7023': ((81.1, 112.7, 265.9, 297.4), 5, 33, (0.80, 1.00)),
}


def paths(drawings):
    curves = []
    for drawing in drawings:
        for kind, start, *points in drawing['items']:
            if not curves or math.dist(curves[-1][-1], start) > 0.01:
                curves.append([tuple(start)])
            if kind == 'l':
                curves[-1].append(tuple(points[0]))
            elif kind == 'c':
                a, b, c = points
                for i in range(1, 33):
                    t = i / 32
                    u = 1 - t
                    curves[-1].append(tuple(u**3 * start[j] + 3*u*u*t*a[j] + 3*u*t*t*b[j]
                                            + t**3*c[j] for j in range(2)))
            else:
                raise ValueError('Unexpected PDF drawing command')
    if len(curves) != 3 or any(x1 < x0 for curve in curves for (x0, _), (x1, _) in pairwise(curve)):
        raise ValueError('Check PDF edition and RGB path indices')
    return curves[::-1]  # artwork draws B, G, R


def read_chart(page, source):
    (left, top, right, bottom), span, start, gray = CHARTS[source]
    drawings = page.get_drawings()
    curves = paths(drawings[start:start + 3])
    red_mid = bottom - (bottom - top) * sum(gray) / 8
    anchor = next(x + (red_mid-y)*(xx-x)/(yy-y) for (x, y), (xx, yy) in pairwise(curves[0])
                  if yy <= red_mid < y)
    dx = (right-left) / span
    # Stay within the printed paths. No extrapolation beyond either end.
    lo = math.ceil(10 * (max(c[0][0] for c in curves)-anchor) / dx)
    hi = math.floor(10 * (min(c[-1][0] for c in curves)-anchor) / dx)
    samples = []
    for i in range(lo, hi+1):
        x = anchor + i * dx / 10
        rgb = []
        for curve in curves:
            y = next(y0 + (x-x0)*(y1-y0)/(x1-x0) for (x0,y0), (x1,y1) in pairwise(curve)
                     if x0 <= x < x1)
            # Independently verify each intersection against the printed ink.
            pix = page.get_pixmap(clip=(x-1, y-1, x+1, y+1), dpi=288)
            if min(pix.samples) > 95:
                raise ValueError(f'{source}: no curve at {x}, {y}')
            rgb.append(round((bottom-y)*4/(bottom-top), 3))
        samples.append(rgb)
    return {'source': source, 'red_gray_range': gray, 'first_log_h': lo/10, 'rgb': samples}


def main(directory):
    pdf = importlib.import_module('pymupdf')
    films = json.loads((ROOT / 'grain_model.json').read_text(encoding='utf8'))['films']
    output = {}
    for name, film in films.items():
        source = film['graininess']['source']
        if source in CHARTS:
            with pdf.open(directory / f'{source}.pdf') as doc:
                output[name] = read_chart(doc[3], source)
    if len(output) != len(CHARTS):
        raise ValueError('Incomplete C-41 catalogue')
    (ROOT / 'c41_response.json').write_text(json.dumps(output, allow_nan=False) + '\n', encoding='utf8')


if __name__ == '__main__':
    main(Path(sys.argv[1]))
