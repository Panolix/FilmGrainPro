#!/usr/bin/env python3
"""Digitize Fuji C-41 characteristic curves from local primary PDFs.

Maintainer only: python tools/extract_fuji_c41.py PDF_DIRECTORY

Expected PDF filenames in PDF_DIRECTORY:
  pro_400h.pdf, pro_160s.pdf, superia_xtra400.pdf, natura1600.pdf,
  fuji_af3_207u.pdf

The curves are extracted from vector path geometry where available. The PDF
charts are printed with absolute log exposure (lux-seconds) on the x axis and
Status M density on the y axis. The 18% gray-card anchor is assumed at a red
density of 0.85 (the midpoint of Fuji's published 0.75-0.95 range for Superia
X-TRA 400; Fuji's other sheets reviewed do not print a numeric gray-card
density). That anchor only sets the mapping from renderer tone to log H; the
curve shape and absolute density values come from the PDF paths.

Writes the extracted entries into ../c41_response.json (preserving the Kodak
entries) and saves an inspectable copy in tools/extracted/fuji_c41_curves.json.
"""
import json
import math
import os
import sys

import numpy as np
import pymupdf

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ANCHOR_RED = 0.85

# name, filename, page index, grid-frame drawing index, curve drawing(s),
# x range (log H), y range (Status M density), source id in build_grain_data.py
CONFIGS = [
    ("Fuji Pro 400H", "pro_400h.pdf", 7, 20, 66, (-4.0, 1.0), (0.0, 3.5), "fuji_pro400h"),
    ("Fuji Pro 160S", "pro_160s.pdf", 7, 20, 68, (-4.0, 0.5), (0.0, 4.0), "fuji_pro160s"),
    ("Fuji Superia 400", "superia_xtra400.pdf", 5, 21, [40, 41, 39], (-4.0, 0.5), (0.0, 4.0), "fuji_superia400"),
    ("Fuji Natura 1600", "natura1600.pdf", 3, 20, 23, (-4.0, 0.5), (0.0, 4.0), "fuji_natura1600"),
    ("Fuji Pro 800Z", "fuji_af3_207u.pdf", 30, 24, 23, (-4.0, 1.0), (0.0, 4.0), "fuji_af3_207u"),
    ("Fuji Superia 1600", "fuji_af3_207u.pdf", 33, 26, 25, (-4.0, 1.0), (0.0, 4.0), "fuji_af3_207u"),
    ("Fujicolor Superia X-TRA 800", "fuji_af3_207u.pdf", 33, 57, 56, (-4.0, 1.0), (0.0, 4.0), "fuji_af3_207u"),
]


def curves_from_drawing(drawing):
    curves = []
    for kind, start, *points in drawing["items"]:
        if kind not in ("l", "c"):
            continue
        if not curves or math.dist(curves[-1][-1], start) > 0.01:
            curves.append([(float(start[0]), float(start[1]))])
        if kind == "l":
            point = points[0]
            curves[-1].append((float(point[0]), float(point[1])))
        else:
            a, b, c = points
            x0, y0 = start
            for i in range(1, 33):
                t = i / 32
                u = 1 - t
                curves[-1].append(
                    (
                        u**3 * x0 + 3 * u * u * t * a[0] + 3 * u * t * t * b[0] + t**3 * c[0],
                        u**3 * y0 + 3 * u * u * t * a[1] + 3 * u * t * t * b[1] + t**3 * c[1],
                    )
                )
    return curves


def extract(pdf, page_index, grid_index, curve_indices, x_range, y_range):
    if isinstance(curve_indices, int):
        curve_indices = [curve_indices]
    doc = pymupdf.open(pdf)
    page = doc[page_index]
    drawings = page.get_drawings()
    frame = drawings[grid_index]["rect"]
    left, top, right, bottom = frame.x0, frame.y0, frame.x1, frame.y1
    xmin, xmax = x_range
    ymin, ymax = y_range
    curves = []
    for index in curve_indices:
        for curve in curves_from_drawing(drawings[index]):
            xs = np.array([point[0] for point in curve])
            ys = np.array([point[1] for point in curve])
            log_h = xmin + (xs - left) / (right - left) * (xmax - xmin)
            density = ymin + (bottom - ys) / (bottom - top) * (ymax - ymin)
            order = np.argsort(log_h)
            curves.append((log_h[order], density[order]))
    return curves


def make_chart(name, curves, source):
    if len(curves) != 3:
        raise ValueError(f"{name}: expected three curves, got {len(curves)}")
    # Negative film: red has the lowest density at high exposure, blue the highest.
    curves = sorted(curves, key=lambda curve: float(np.mean(curve[1][-8:])))
    xs, densities = curves[0]
    crossing = np.where(np.diff(np.sign(densities - ANCHOR_RED)) != 0)[0]
    if not len(crossing):
        raise ValueError(f"{name}: red curve does not cross anchor {ANCHOR_RED}")
    i = int(crossing[0])
    t = (ANCHOR_RED - densities[i]) / (densities[i + 1] - densities[i])
    anchor = float(xs[i] + t * (xs[i + 1] - xs[i]))
    lo = math.ceil(10 * (max(curve[0].min() for curve in curves) - anchor))
    hi = math.floor(10 * (min(curve[0].max() for curve in curves) - anchor))
    rgb = []
    for k in range(lo, hi + 1):
        x = anchor + k / 10
        row = []
        for log_h, density in curves:
            if x < log_h[0] - 1e-6 or x > log_h[-1] + 1e-6:
                raise ValueError(f"{name}: sample outside path range at {x:.2f}")
            row.append(round(float(np.interp(x, log_h, density)), 3))
        if not (0 < row[0] < row[1] < row[2] < 4):
            raise ValueError(f"{name}: invalid RGB density order {row}")
        rgb.append(row)
    return {
        "source": source,
        "red_gray_range": [round(ANCHOR_RED - 1e-4, 4), round(ANCHOR_RED + 1e-4, 4)],
        "first_log_h": round(lo / 10, 1),
        "rgb": rgb,
        "anchor_log_h": round(anchor, 3),
        "anchor_basis": (
            "Assumed 18% gray-card red density 0.85 (Fuji's published Superia X-TRA 400 "
            "gray-card red range is 0.75-0.95; other reviewed Fuji C-41 sheets give no numeric gray-card density)."
        ),
    }


def main(directory):
    extracted = {}
    for name, filename, page, grid, curves, xr, yr, source in CONFIGS:
        pdf = os.path.join(directory, filename)
        chart = make_chart(name, extract(pdf, page, grid, curves, xr, yr), source)
        extracted[name] = chart
        print(
            f"{name}: anchor logH {chart['anchor_log_h']}, first_log_h {chart['first_log_h']}, "
            f"{len(chart['rgb'])} samples, RGB base {chart['rgb'][0]}, end {chart['rgb'][-1]}"
        )
    out = os.path.join(HERE, "extracted", "fuji_c41_curves.json")
    with open(out, "w", encoding="utf8") as fh:
        json.dump(extracted, fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    target = os.path.join(ROOT, "c41_response.json")
    existing = json.load(open(target, encoding="utf8"))
    existing.update(extracted)
    with open(target, "w", encoding="utf8") as fh:
        fh.write(json.dumps(existing, ensure_ascii=False) + "\n")
    print(f"Updated {target} ({len(existing)} C-41 curve sets)")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: extract_fuji_c41.py PDF_DIRECTORY")
    main(sys.argv[1])
