#!/usr/bin/env python3
"""Raster-digitize the official CineStill 800T 21-step chart (Cs41 and Cs2).

Maintainer only: python tools/extract_cinestill_cs41.py IMAGE_PATH

Requires Pillow and numpy. The expected image is CineStill's published
`Sensitometric_Curves_Small_e6f46c28-1473-4348-9cd4-bde75bc1c745_2048x2048.jpg`
(the 1200x1200 copy is enough). Top-left panel = Cs41 (C-41); top-right panel
= Cs2 (ECN-2). Both are exposed at 3200 K, 1/50 s, camera stops -8..+8.

The top-left Cs41 curves are merged into ../c41_response.json as the 15th
C-41 curve set. The top-right Cs2 curve is saved as a reference-only file in
tools/extracted/cinestill_800t_cs2_curve.json (the app does not load it); it is
used to compare CineStill's ECN-2 response with the Kodak Vision3 500T H-1
curves.

Raster masks follow the red/green/blue curve ink. Legend/text artifacts are
excluded by density and x-position filters. Accuracy is approximately +/-0.03 D.
"""

import json
import math
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
MASKS = {
    "red": lambda r, g, b: (r > 150) & (g < 100) & (b < 100),
    "green": lambda r, g, b: (g > 100) & (r < 80) & (b < 100),
    "blue": lambda r, g, b: (b > 150) & (r < 100) & (g < 100),
}
# Top-left (Cs41) panel frame; top-right (Cs2) is shifted right in the same grid.
FRAME = (86.5, 563.5, 56.5, 541.5)
CS2_DX = 578.0


def extract_panel(image, frame, x_legend, y_legend_cut):
    xl, xr, yt, yb = frame
    height, width, _ = image.shape
    red, green, blue = image[:, :, 0], image[:, :, 1], image[:, :, 2]
    curves = {}
    x_start = int(math.ceil(xl))
    x_stop = int(math.floor(xr)) + 1  # exclusive; matches previous Cs41 extraction
    for name, mask_fn in MASKS.items():
        mask = mask_fn(red.astype(int), green.astype(int), blue.astype(int))
        xs, densities = [], []
        for x in range(x_start, min(x_stop, width)):
            ys = np.where(mask[: min(height, int(math.ceil(yb)) + 4), x])[0]
            if x > x_legend:
                ys = ys[ys < y_legend_cut]
            if len(ys) == 0:
                continue
            y = float(np.median(ys))
            xs.append(x)
            densities.append((yb - y) / (yb - yt) * 3.5)
        xs = np.array(xs, float)
        densities = np.array(densities, float)
        stops = -8 + (xs - xl) / (xr - xl) * 16
        log_h = stops * math.log10(2)
        grid = np.round(np.arange(-2.4, 2.4001, 0.1), 1)
        curves[name] = (grid, np.interp(grid, log_h, densities))
        print(
            f"{name}: x {int(xs.min())}-{int(xs.max())}, D start/end "
            f"{curves[name][1][0]:.3f}/{curves[name][1][-1]:.3f}, D(0)={np.interp(0, grid, curves[name][1]):.3f}"
        )
    anchor_index = int(np.argmin(np.abs(curves["red"][0])))
    rgb = [
        [
            round(float(curves["red"][1][i]), 3),
            round(float(curves["green"][1][i]), 3),
            round(float(curves["blue"][1][i]), 3),
        ]
        for i in range(len(curves["red"][0]))
    ]
    return curves, rgb, anchor_index


def cs41_entry(rgb, anchor_index):
    # Keep the original entry shape/values used by c41_response.json.
    anchor_red = rgb[anchor_index][0]
    return {
        "source": "cinestill_c41_curves",
        "red_gray_range": [
            round(anchor_red - 0.0001, 4),
            round(anchor_red + 0.0001, 4),
        ],
        "first_log_h": -2.4,
        "rgb": rgb,
        "anchor_log_h": -1.535,
        "anchor_basis": (
            "CineStill published 21-step Cs41 chart (image 1200x1200, top-left panel); "
            "camera-stop 0 / DlogH Ref -1.535 used as 18% gray anchor."
        ),
    }


def cs2_entry(rgb, anchor_index):
    anchor_red = rgb[anchor_index][0]
    slopes = []
    grid = np.round(np.arange(-2.4, 2.4001, 0.1), 1)
    arr = np.array(rgb)
    for channel in range(3):
        mask = (grid >= -0.5) & (grid <= 0.5)
        slopes.append(round(float(np.polyfit(grid[mask], arr[mask, channel], 1)[0]), 3))
    return {
        "source": "cinestill_c41_curves",
        "panel": "Cs2 (ECN-2)",
        "process": "CineStill Cs2 (ECN-2); 3200 K tungsten, 1/50 s, 21-step chart",
        "first_log_h": -2.4,
        "anchor_log_h": -1.535,
        "red_gray_range": [
            round(anchor_red - 0.0001, 4),
            round(anchor_red + 0.0001, 4),
        ],
        "anchor_basis": (
            "Raster-digitized top-right Cs2 panel of the same CineStill 21-step chart; "
            "camera-stop 0 / DlogH Ref -1.535 used as anchor for comparison."
        ),
        "central_slopes_rgb": slopes,
        "rgb": rgb,
        "note": (
            "Reference only; not loaded by the app. Approximate raster readout (+/-0.03 D) "
            "used to cross-check CineStill's ECN-2 response against Kodak Vision3 500T H-1."
        ),
    }


def main(image_path):
    image = np.array(Image.open(image_path).convert("RGB"))
    _curves_cs41, rgb_cs41, anchor_cs41 = extract_panel(
        image, FRAME, x_legend=380, y_legend_cut=430
    )
    print(f"Cs41: anchor row {rgb_cs41[anchor_cs41]}, samples {len(rgb_cs41)}")
    entry_cs41 = cs41_entry(rgb_cs41, anchor_cs41)
    out_cs41 = os.path.join(HERE, "extracted", "cinestill_800t_cs41_curve.json")
    with open(out_cs41, "w", encoding="utf8") as fh:
        json.dump(entry_cs41, fh, indent=2, ensure_ascii=False)
        fh.write("\n")

    target = os.path.join(ROOT, "c41_response.json")
    with open(target, encoding="utf8") as fh:
        data = json.load(fh)
    data["CineStill 800T"] = entry_cs41
    with open(target, "w", encoding="utf8") as fh:
        fh.write(json.dumps(data, ensure_ascii=False) + "\n")

    cs2_frame = (
        FRAME[0] + CS2_DX,
        FRAME[1] + CS2_DX,
        FRAME[2],
        FRAME[3],
    )
    _, rgb_cs2, anchor_cs2 = extract_panel(
        image, cs2_frame, x_legend=380 + CS2_DX, y_legend_cut=430
    )
    entry_cs2 = cs2_entry(rgb_cs2, anchor_cs2)
    print(
        f"Cs2: anchor row {rgb_cs2[anchor_cs2]}, samples {len(rgb_cs2)}, "
        f"central slopes {entry_cs2['central_slopes_rgb']}"
    )
    out_cs2 = os.path.join(HERE, "extracted", "cinestill_800t_cs2_curve.json")
    with open(out_cs2, "w", encoding="utf8") as fh:
        json.dump(entry_cs2, fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    print(f"Updated {target} ({len(data)} C-41 curve sets); wrote {out_cs2}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: extract_cinestill_cs41.py IMAGE_PATH")
    main(sys.argv[1])
