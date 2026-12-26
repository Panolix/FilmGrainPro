#!/usr/bin/env python3
"""Raster-digitize the Fujicolor C200 C-41 characteristic curves from AF3-0249E.

Maintainer only: python tools/extract_c200_c41.py PDF_PATH

Requires pymupdf, numpy, scipy and Pillow (for example
`uv run --with pymupdf --with numpy --with scipy --with pillow tools/extract_c200_c41.py PDF`).
The PDF is Fujicolor C200 Product Information Bulletin AF3-0249E. Page 6
(index 5) contains an embedded 1843x1662 chart bitmap (not vector paths). The
script extracts that bitmap, traces each red/green/blue curve against the
printed grid, smooths each track with a robust spline, samples at 0.1 log H and
merges the result into ../c41_response.json. It also writes an inspectable copy
to tools/extracted/fuji_c200_curve.json.

The 18% gray-card anchor is assumed at red density 0.85 (Fujifilm's published
Superia X-TRA 400 gray-card range is 0.75-0.95; the C200 sheet gives no numeric
gray-card density). Accuracy is approximately +/-0.02-0.05 D.
"""

import io
import json
import math
import os
import sys

import numpy as np
import pymupdf
from PIL import Image
from scipy.interpolate import UnivariateSpline

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PAGE_INDEX = 5
CHART_PIXELS = (1843, 1662)
XL, XR, YT, YB = 210.0, 1835.0, 32.0, 1470.0
GRID_ROWS = np.array([32, 211, 390, 571, 752, 931, 1114, 1293, 1470], float)
GRID_COLS = np.array([210, 390, 572, 755, 932, 1114, 1294, 1475, 1654, 1835], float)


def extract_chart(pdf_path):
    doc = pymupdf.open(pdf_path)
    page = doc[PAGE_INDEX]
    xref = None
    for info in page.get_images(full=True):
        if tuple(info[2:4]) == CHART_PIXELS and page.get_image_rects(info[0]):
            xref = info[0]
            break
    if xref is None:
        raise ValueError("C200 chart bitmap not found on page 6")
    image = doc.extract_image(xref)
    return np.array(Image.open(io.BytesIO(image["image"])).convert("L"))


def candidates(gray, x):
    column = gray[40:1465, x]
    idx = np.where(column < 70)[0] + 40
    runs = []
    if len(idx):
        start = prev = idx[0]
        for i in idx[1:]:
            if i - prev > 1:
                runs.append((int(start), int(prev)))
                start = i
            prev = i
        runs.append((int(start), int(prev)))
    out = []
    for start, prev in runs:
        thickness = prev - start + 1
        center = (start + prev) / 2
        if (
            5 <= thickness <= 25
            and np.min(np.abs(center - GRID_ROWS)) > 5
            and np.min(np.abs(x - GRID_COLS)) > 5
        ):
            density = (YB - center) / (YB - YT) * 4.0
            if -0.02 <= density <= 3.2:
                out.append(density)
    return sorted(out)


def trace(gray):
    # Coarse hand-checked landmarks only seed the curve association and robust
    # spline; all final samples are fitted to actual dark pixels in the PDF
    # bitmap. They are not stored as data.
    coarse = {
        "red": [
            (-3.58, 0.14),
            (-3.0, 0.15),
            (-2.4, 0.32),
            (-2.0, 0.50),
            (-1.6, 0.73),
            (-1.0, 1.04),
            (-0.4, 1.45),
            (0.15, 1.79),
        ],
        "green": [
            (-3.58, 0.43),
            (-3.0, 0.45),
            (-2.4, 0.60),
            (-2.0, 0.83),
            (-1.6, 1.08),
            (-1.0, 1.42),
            (-0.4, 1.83),
            (0.15, 2.23),
        ],
        "blue": [
            (-3.58, 0.73),
            (-3.0, 0.77),
            (-2.4, 0.91),
            (-2.0, 1.18),
            (-1.6, 1.44),
            (-1.0, 1.79),
            (-0.4, 2.20),
            (0.15, 2.60),
        ],
    }
    result = {}
    for name, prior_points in coarse.items():
        prior = np.array(prior_points)
        seed = UnivariateSpline(prior[:, 0], prior[:, 1], k=3, s=0.01)
        detections = []
        for x in range(360, 1712, 2):
            log_h = -4 + (x - XL) / (XR - XL) * 4.5
            if log_h < -3.58 or log_h > 0.15:
                continue
            seed_density = float(np.asarray(seed(log_h)).item())
            for density in candidates(gray, x):
                if abs(density - seed_density) < 0.07:
                    detections.append((log_h, density))
        detections = np.array(detections)
        fit = seed
        for _ in range(3):
            fit = UnivariateSpline(
                detections[:, 0], detections[:, 1], k=4, s=len(detections) * 0.0004
            )
            residual = detections[:, 1] - fit(detections[:, 0])
            detections = detections[np.abs(residual) < 0.06]
        print(
            f"{name}: {len(detections)} detections from {detections[:, 0].min():.2f} to {detections[:, 0].max():.2f}"
        )
        xs = np.arange(-3.55, 0.16, 0.05)
        result[name] = (xs, fit(xs))
    return result


def make_entry(tracks):
    curves = [tracks[channel] for channel in ("red", "green", "blue")]
    xs, densities = curves[0]
    crossing = np.where(np.diff(np.sign(densities - 0.85)) != 0)[0][0]
    t = (0.85 - densities[crossing]) / (densities[crossing + 1] - densities[crossing])
    anchor = float(xs[crossing] + t * (xs[crossing + 1] - xs[crossing]))
    lo = math.ceil(10 * (max(curve[0].min() for curve in curves) - anchor))
    hi = math.floor(10 * (min(curve[0].max() for curve in curves) - anchor))
    rgb = []
    for k in range(lo, hi + 1):
        x = anchor + k / 10
        row = [round(float(np.interp(x, curve[0], curve[1])), 3) for curve in curves]
        if not (0 < row[0] < row[1] < row[2] < 4):
            raise ValueError(f"invalid RGB density order at {x:.2f}: {row}")
        rgb.append(row)
    return {
        "source": "fuji_af3_0249e",
        "red_gray_range": [0.8499, 0.8501],
        "first_log_h": round(lo / 10, 1),
        "rgb": rgb,
        "anchor_log_h": round(anchor, 3),
        "anchor_basis": (
            "Assumed 18% gray-card red density 0.85 (Fuji's published Superia X-TRA 400 range 0.75-0.95; "
            "C200 sheet gives no numeric gray-card density). Raster chart digitized from embedded 1843x1662 image; "
            "grid calibration; estimated +/-0.02-0.05 D."
        ),
    }


def main(pdf_path):
    entry = make_entry(trace(extract_chart(pdf_path)))
    out = os.path.join(HERE, "extracted", "fuji_c200_curve.json")
    with open(out, "w", encoding="utf8") as fh:
        json.dump(entry, fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    target = os.path.join(ROOT, "c41_response.json")
    with open(target, encoding="utf8") as fh:
        data = json.load(fh)
    data["Fuji C200"] = entry
    with open(target, "w", encoding="utf8") as fh:
        fh.write(json.dumps(data, ensure_ascii=False) + "\n")
    print(
        f"Fuji C200: anchor relative log H {entry['anchor_log_h']}, first_log_h {entry['first_log_h']}, "
        f"{len(entry['rgb'])} samples; updated {target}"
    )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: extract_c200_c41.py PDF_PATH")
    main(sys.argv[1])
