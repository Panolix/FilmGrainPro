#!/usr/bin/env python3
"""Digitize primary-source characteristic curves for reversal and B&W films.

Maintainer only:
    python tools/extract_reversal_bw_curves.py --pdf-dir PATH_TO_SOURCE_PDFS
        [--output tools/extracted/reversal_bw_curves.json] [--debug-dir DIR]

The script reads the manufacturer PDFs listed in VECTOR_CHARTS and RASTER_CHARTS
(see source filenames and page numbers below) and writes a new, inspectable
reference file, tools/extracted/reversal_bw_curves.json.

The resulting curves are used ONLY for local H&D slope modulation in the
layered texture model. They do not replace any measured RMS granularity value,
do not feed C-41 density-fill or ECN-2 dye-mix tables, and do not claim that two
films are identical. Raster readings are approximate (+/- 0.03-0.05 D); vector
readings reproduce the printed paths at 0.1 log H steps.

Dependencies: pymupdf, numpy, Pillow (scipy is optional, for diagnostics only).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import sys

import numpy as np
import pymupdf
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OUTPUT = os.path.join(HERE, "extracted", "reversal_bw_curves.json")

# The projected-positive 18% gray reference transmittance implies D ~ 0.745.
REVERSAL_MIDGRAY_D = -math.log10(0.18)
# Renderer-mid-gray negative density (simulation.rs negative_density(0.18)).
NEG_MIDGRAY_D = 0.03 + 2.57 * (0.18 ** (1.0 / 1.45))


# ---------------------------------------------------------------------------
# Vector charts
# ---------------------------------------------------------------------------
# Calibration modes:
#   ticks: explicit (value, pixel) lists for the x and y tick labels, fit by OLS.
#   frame: pixel rectangle (x0, y0, x1, y1) and its axis values (x_min, x_max,
#          y_top, y_bottom).
# Segment specs: [drawing_index, subpath_index]. "base" is a full curve;
# "overrides" are distinct segments used wherever they exist (curves that
# merge into the base curve are not drawn separately by the publisher).
# The printed axis of each chart is in absolute log H (lux-seconds) except
# Velvia 50's raster chart, which is also absolute.
LABELS = {
    "Kodak Ektachrome E100": "Kodak Ektachrome E100 E-6 characteristic curves",
    "Kodak Ektachrome E100VS": "Kodak Ektachrome E100VS characteristic curves",
    "Kodak Ektachrome E200": "Kodak Ektachrome E200 characteristic curves",
    "Fuji Provia 100F": "Fujichrome Provia 100F E-6 characteristic curves",
    "Fujichrome Provia 400F": "Fujichrome Provia 400F E-6 characteristic curves",
    "Fuji Provia 400X": "Fujichrome Provia 400X E-6 characteristic curves",
    "Fuji Velvia 100": "Fujichrome Velvia 100 E-6 characteristic curves",
    "Fuji Astia 100F": "Fujichrome Astia 100F E-6 characteristic curves",
    "Fuji Sensia 400": "Fujichrome Sensia 400 E-6 characteristic curves",
    "Agfa CT Precisa 100": "Agfachrome CTprecisa 100 colour-density curves",
    "Agfachrome CTprecisa 200": "Agfachrome CTprecisa 200 colour-density curves",
    "Fuji Velvia 50": "Fujichrome Velvia 50 E-6 characteristic curves (raster)",
    "Kodak Tri-X 400": "Kodak Tri-X 400 D-76 8-minute characteristic curve",
    "Kodak T-Max 100": "Kodak T-Max 100 D-76 7.5-minute characteristic curve",
    "Kodak T-Max 400": "Kodak T-Max 400 D-76 8-minute characteristic curve",
    "Kodak T-Max P3200": "Kodak T-Max P3200 D-76 10-minute characteristic curve",
    "Agfapan APX 400": "Agfapan APX 400 characteristic curve (developer not printed)",
    "Fuji Acros 100": "Fujifilm Neopan 100 Acros D-76 7-minute characteristic curve (raster)",
    "Fuji Neopan 400": "Fujifilm Neopan 400 D-76 8¾-minute characteristic curve (raster)",
    "Fuji Neopan 1600": "Fujifilm Neopan 1600 D-76 5¾-minute characteristic curve (raster)",
    "Ilford Delta 100": "Ilford Delta 100 ILFOTEC HC characteristic curve (raster)",
    "Ilford Delta 400": "Ilford Delta 400 ID-11 characteristic curve (raster)",
    "Ilford Delta 3200": "Ilford Delta 3200 ILFOTEC DD-X 9-minute characteristic curve (raster)",
    "Ilford HP5 Plus": "Ilford HP5 Plus ILFOTEC HC characteristic curve (raster)",
    "Ilford FP4 Plus": "Ilford FP4 Plus ILFOTEC HC characteristic curve (raster)",
    "Ilford Pan F Plus 50": "Ilford Pan F Plus ILFOTEC HC characteristic curve (raster)",
}


VECTOR_CHARTS = [
    {
        "film": "Kodak Ektachrome E100",
        "type": "color_rev",
        "iso": 100,
        "file": "e4000_e100.pdf",
        "page": 3,
        "source": "kodak_e4000",
        "process": "E-6",
        "conditions": (
            "KODAK PROFESSIONAL EKTACHROME Film E100, E-4000 p. 3 Characteristic "
            "Curves; Exposure: Daylight 1/100 second; Process: E-6; Densitometry: "
            "Status A; legend B/G/R at upper left."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [[-3, 367.7], [-2, 414.1], [-1, 460.5], [0, 508.4], [1, 553.4]],
            "yticks": [[4, 360.3], [3, 405.2], [2, 451.5], [1, 495.5], [0, 543.3]],
        },
        "channels": {
            "red": {"segments": [[64, 0]]},
            "green": {"segments": [[65, 0]]},
            "blue": {"segments": [[66, 0]]},
        },
        "legend": {"red": "R (lowest Dmax)", "green": "G", "blue": "B (highest Dmax)"},
    },
    {
        "film": "Kodak Ektachrome E100VS",
        "type": "color_rev",
        "iso": 100,
        "file": "e163_e100vs.pdf",
        "page": 5,
        "source": "kodak_e163",
        "process": "E-6",
        "conditions": (
            "KODAK PROFESSIONAL EKTACHROME Film E100VS, E-163 p. 5 Characteristic "
            "Curves; legend B/G/R at upper left."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [[-3, 86.5], [-2, 132.7], [-1, 178.0], [0, 225.3], [1, 270.2]],
            "yticks": [[4, 128.4], [3, 174.5], [2, 220.0], [1, 266.3], [0, 313.2]],
        },
        "channels": {
            "red": {"segments": [[4, 0]]},
            "green": {"segments": [[3, 0]]},
            "blue": {"segments": [[3, 1]]},
        },
        "legend": {"red": "R (lowest Dmax)", "green": "G", "blue": "B (highest Dmax)"},
    },
    {
        "film": "Kodak Ektachrome E200",
        "type": "color_rev",
        "iso": 200,
        "file": "e28_e200.pdf",
        "page": 5,
        "source": "kodak_e28",
        "process": "E-6",
        "conditions": (
            "KODAK PROFESSIONAL EKTACHROME Film E200, E-28 p. 5 Characteristic "
            "Curves; legend B/G/R at upper left."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [[-3, 86.5], [-2, 132.7], [-1, 178.0], [0, 225.3], [1, 270.2]],
            "yticks": [[4, 111.9], [3, 158.0], [2, 203.5], [1, 249.8], [0, 296.7]],
        },
        "channels": {
            "red": {"segments": [[12, 0]]},
            "green": {"segments": [[14, 0]]},
            "blue": {"segments": [[13, 0]]},
        },
        "legend": {"red": "R (lowest Dmax)", "green": "G", "blue": "B (highest Dmax)"},
    },
    {
        "film": "Fuji Provia 100F",
        "type": "color_rev",
        "iso": 100,
        "file": "af3_207u.pdf",
        "page": 25,
        "source": "fuji_af3_207u",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME PROVIA 100F Professional [RDPIII]; AF3-207U PDF p. 25 right "
            "panel; Exposure: Daylight 1/50 sec; Process: E-6/CR-56; Densitometry: "
            "Status A; legend Red solid / Green dash-dot / Blue dashed."
        ),
        "calibration": {
            "mode": "frame",
            "frame": [339.8, 248.7, 480.2, 361.5],
            "x": [-3.5, 1.5],
            "y": [4.0, 0.0],
        },
        "channels": {
            "red": {"segments": [[47, 0]]},
            "green": {"base": [47, 0], "overrides": [[46, 0]]},
            "blue": {"base": [47, 0], "overrides": [[45, 0]]},
        },
        "legend": {
            "red": "Red solid",
            "green": "Green dash-dot where separated from red",
            "blue": "Blue dashed where separated from red",
        },
    },
    {
        "film": "Fujichrome Provia 400F",
        "type": "color_rev",
        "iso": 400,
        "file": "af3_207u.pdf",
        "page": 26,
        "source": "fuji_provia400f",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME PROVIA 400F Professional [RHPIII]; AF3-207U PDF p. 26 right "
            "panel; Exposure: Daylight 1/50 sec; Process: E-6/CR-56; Densitometry: "
            "Status A; legend Red solid / Green dash-dot / Blue dashed."
        ),
        "calibration": {
            "mode": "frame",
            "frame": [340.6, 251.9, 481.0, 364.7],
            "x": [-4.5, 0.5],
            "y": [4.0, 0.0],
        },
        "channels": {
            "red": {"segments": [[51, 0]]},
            "green": {"base": [51, 0], "overrides": [[49, 0]]},
            "blue": {"base": [51, 0], "overrides": [[50, 0]]},
        },
        "legend": {
            "red": "Red solid",
            "green": "Green dash-dot where separated from red",
            "blue": "Blue dashed where separated from red",
        },
    },
    {
        "film": "Fuji Provia 400X",
        "type": "color_rev",
        "iso": 400,
        "file": "provia400x.pdf",
        "page": 7,
        "source": "fuji_provia400x",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME PROVIA 400X Professional [RXP]; p. 7 Characteristic Curves; "
            "Exposure: Daylight, 1/50 sec; Process: E-6/CR-56; Densitometry: Fuji "
            "FAD-30S (Status A); legend R solid / G dash-dot / B dashed."
        ),
        "calibration": {
            "mode": "frame",
            "frame": [82.4, 109.1, 286.4, 287.1],
            "x": [-4.0, 0.0],
            "y": [3.5, 0.0],
        },
        "channels": {
            "red": {"segments": [[14, 0]]},
            "green": {"segments": [[12, 0]]},
            "blue": {"segments": [[13, 0]]},
        },
        "legend": {"red": "R solid", "green": "G dash-dot", "blue": "B dashed"},
    },
    {
        "film": "Fuji Velvia 100",
        "type": "color_rev",
        "iso": 100,
        "file": "velvia100.pdf",
        "page": 8,
        "source": "fuji_velvia100",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME Velvia 100 Professional [RVP100]; p. 8 Characteristic Curves; "
            "Exposure: Daylight; Process: E-6/CR-56; Densitometry: Status A; legend "
            "R solid / G dash-dot / B dashed."
        ),
        "calibration": {
            "mode": "frame",
            "frame": [86.0, 174.2, 281.9, 347.5],
            "x": [-3.0, 1.0],
            "y": [4.0, 0.0],
        },
        "channels": {
            "red": {"segments": [[143, 0]]},
            "green": {"segments": [[142, 0]]},
            "blue": {"segments": [[144, 0]]},
        },
        "legend": {"red": "R solid", "green": "G dash-dot", "blue": "B dashed"},
    },
    {
        "film": "Fuji Astia 100F",
        "type": "color_rev",
        "iso": 100,
        "file": "af3_207u.pdf",
        "page": 26,
        "source": "fuji_af3_207u",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME ASTIA 100F Professional [RAP100F]; AF3-207U PDF p. 26 left "
            "panel; Exposure: Daylight 1/50 sec; Process: E-6/CR-56; Densitometry: "
            "Status A; legend Red solid / Green dash-dot / Blue dashed."
        ),
        "calibration": {
            "mode": "frame",
            "frame": [49.1, 250.8, 190.1, 363.6],
            "x": [-3.5, 1.5],
            "y": [4.0, 0.0],
        },
        "channels": {
            "red": {"segments": [[22, 0], [21, 0]]},
            "green": {"segments": [[25, 0], [24, 0]]},
            "blue": {"segments": [[23, 0], [24, 0]]},
        },
        "legend": {
            "red": "Red solid (21/22)",
            "green": "Green dash-dot (25) + shared merged continuation (24)",
            "blue": "Blue dashed (23) + shared merged continuation (24)",
        },
    },
    {
        "film": "Fuji Sensia 400",
        "type": "color_rev",
        "iso": 400,
        "file": "af3_207u.pdf",
        "page": 28,
        "source": "fuji_af3_207u",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME Sensia 400 [RH]; AF3-207U PDF p. 28 right panel; Exposure: "
            "Daylight 1/50 sec; Process: E-6/CR-56; Densitometry: Status A; legend "
            "Red solid / Green dash-dot / Blue dashed."
        ),
        "calibration": {
            "mode": "frame",
            "frame": [339.7, 250.2, 480.6, 363.0],
            "x": [-4.0, 1.0],
            "y": [4.0, 0.0],
        },
        "channels": {
            "red": {"segments": [[40, 0]]},
            "green": {"base": [40, 0], "overrides": [[39, 0]]},
            "blue": {"base": [40, 0], "overrides": [[38, 0], [38, 1]]},
        },
        "legend": {
            "red": "Red solid (40)",
            "green": "Green dash-dot where separated (39), else red",
            "blue": "Blue dashed segments (38) where visible, else red",
        },
    },
    {
        "film": "Agfa CT Precisa 100",
        "type": "color_rev",
        "iso": 100,
        "file": "agfa_2002.pdf",
        "page": 8,
        "source": "agfa_films_2002",
        "process": "E-6 (Agfachrome process)",
        "conditions": (
            "AGFACHROME CTprecisa 100, F-AF-E5 (10/2002) p. 8, 'Colour density curves'; "
            "x-axis lg exposure (Lx·s); Speed ISO 100/21°; legend Green solid / Red "
            "dash-dot / Blue dashed."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 54.7],
                [-3, 79.8],
                [-2, 105.0],
                [-1, 130.2],
                [0, 155.3],
                [1, 179.0],
            ],
            "yticks": [[4, 445.4], [3, 470.6], [2, 495.7], [1, 520.9], [0, 546.0]],
        },
        "channels": {
            "red": {"segments": [[38, 0]]},
            "green": {"segments": [[36, 0]]},
            "blue": {"segments": [[37, 0]]},
        },
        "legend": {
            "red": "Red dash-dot",
            "green": "Green solid (highest Dmax)",
            "blue": "Blue dashed",
        },
    },
    {
        "film": "Agfachrome CTprecisa 200",
        "type": "color_rev",
        "iso": 200,
        "file": "agfa_2002.pdf",
        "page": 8,
        "source": "agfa_films_2002",
        "process": "E-6 (Agfachrome process)",
        "conditions": (
            "AGFACHROME CTprecisa 200, F-AF-E5 (10/2002) p. 8, 'Colour density curves'; "
            "x-axis lg exposure (Lx·s); Speed ISO 200/24°; legend Green solid / Red "
            "dash-dot / Blue dashed."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 230.5],
                [-3, 255.6],
                [-2, 280.7],
                [-1, 305.9],
                [0, 331.0],
                [1, 354.8],
            ],
            "yticks": [[4, 445.4], [3, 470.6], [2, 495.7], [1, 520.9], [0, 546.0]],
        },
        "channels": {
            "red": {"segments": [[79, 0]]},
            "green": {"segments": [[75, 0]]},
            "blue": {"segments": [[76, 0]]},
        },
        "legend": {
            "red": "Red dash-dot",
            "green": "Green solid (highest Dmax)",
            "blue": "Blue dashed",
        },
    },
    # ---- B&W vector curves ------------------------------------------------
    {
        "film": "Kodak Tri-X 400",
        "type": "bw_neg",
        "iso": 400,
        "file": "f4017_trix400.pdf",
        "page": 12,
        "source": "kodak_f4017",
        "process": "D-76",
        "conditions": (
            "KODAK PROFESSIONAL TRI-X 400 Film / 400TX 35 mm, F-4017 p. 12 "
            "Characteristic Curves; KODAK PROFESSIONAL D-76 Developer, Large Tank, "
            "20°C (68°F), agitation at 1-minute intervals; 8-minute curve (short "
            "dash); Densitometry: Diffuse visual. (Datasheet processing tables list "
            "shorter small-tank times; this is the printed 8-minute chart curve.)"
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 80.7],
                [-3, 117.7],
                [-2, 154.5],
                [-1, 191.4],
                [0, 228.5],
                [1, 264.4],
            ],
            "yticks": [[4, 71.1], [3, 117.2], [2, 162.7], [1, 209.0], [0, 255.9]],
        },
        "channels": {"gray": {"segments": [[17, 0]]}},
        "legend": {"gray": "8 minutes (short dash); 8-minute chart curve"},
    },
    {
        "film": "Kodak T-Max 100",
        "type": "bw_neg",
        "iso": 100,
        "file": "f4016_tmax100.pdf",
        "page": 8,
        "source": "kodak_f4016",
        "process": "D-76",
        "conditions": (
            "KODAK PROFESSIONAL T-MAX 100 Film, F-4016 p. 8 Characteristic Curves; "
            "KODAK PROFESSIONAL Developer D-76, Small Tank; 20°C (68°F); 7.5-minute "
            "curve (medium dash); Exposure: Daylight; Densitometry: Diffuse Visual."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 355.7],
                [-3, 392.5],
                [-2, 429.5],
                [-1, 466.4],
                [0, 503.2],
                [1, 539.2],
            ],
            "yticks": [[4, 57.0], [3, 103.1], [2, 148.7], [1, 194.9], [0, 241.9]],
        },
        "channels": {"gray": {"segments": [[112, 0]]}},
        "legend": {"gray": "7.5 minutes (medium dash); 7.5-minute chart curve"},
    },
    {
        "film": "Kodak T-Max 400",
        "type": "bw_neg",
        "iso": 400,
        "file": "f4043_tmax400.pdf",
        "page": 8,
        "source": "kodak_f4043",
        "process": "D-76",
        "conditions": (
            "KODAK PROFESSIONAL T-MAX 400 Film, F-4043 p. 8 Characteristic Curves; "
            "KODAK PROFESSIONAL Developer D-76, Small Tank, 20°C (68°F); "
            "8-minute curve (medium dash); Exposure: Daylight; Densitometry: Diffuse "
            "Visual."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 80.1],
                [-3, 118.6],
                [-2, 156.2],
                [-1, 192.9],
                [0, 229.9],
                [1, 264.5],
            ],
            "yticks": [[4, 55.8], [3, 103.1], [2, 149.4], [1, 195.0], [0, 241.3]],
        },
        "channels": {"gray": {"segments": [[12, 0]]}},
        "legend": {"gray": "8 minutes (medium dash); 8-minute chart curve"},
    },
    {
        "film": "Kodak T-Max P3200",
        "type": "bw_neg",
        "iso": 800,
        "file": "f4001_p3200.pdf",
        "page": 8,
        "source": "kodak_f4001",
        "process": "D-76",
        "conditions": (
            "KODAK PROFESSIONAL T-MAX P3200 Film, F-4001 p. 8 Characteristic Curves; "
            "KODAK PROFESSIONAL Developer D-76, Small Tank, 20°C (68°F); 10-minute "
            "curve (solid); Exposure: Daylight; Densitometry: Diffuse Visual."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 73.1],
                [-3, 107.8],
                [-2, 142.8],
                [-1, 177.6],
                [0, 212.3],
                [1, 246.3],
            ],
            "yticks": [[4, 73.3], [3, 116.9], [2, 159.8], [1, 203.5], [0, 247.9]],
        },
        "channels": {"gray": {"segments": [[8, 0]]}},
        "legend": {"gray": "10 minutes (solid); 10-minute chart curve"},
    },
    {
        "film": "Agfapan APX 400",
        "type": "bw_neg",
        "iso": 400,
        "file": "agfa_2003.pdf",
        "page": 9,
        "source": "agfa_films_2003",
        "process": "unspecified on chart",
        "conditions": (
            "AGFAPAN APX 400, F-PF-E3 (2003) p. 9 Characteristic curve; x-axis lg "
            "exposure (Lx·s); developer and development time are not printed on this "
            "chart. Single unlabeled curve."
        ),
        "calibration": {
            "mode": "ticks",
            "xticks": [
                [-4, 244.3],
                [-3, 265.8],
                [-2, 287.0],
                [-1, 308.1],
                [0, 330.7],
                [1, 350.6],
                [2, 371.7],
            ],
            "yticks": [[3, 220.7], [2, 241.9], [1, 263.1], [0, 284.3]],
        },
        "channels": {"gray": {"segments": [[27, 0]]}},
        "legend": {"gray": "Single curve; developer not stated"},
    },
]


# ---------------------------------------------------------------------------
# Raster charts
# ---------------------------------------------------------------------------
# Pixel geometry is pinned to the embedded chart bitmap (or the rendered page
# clip for the scanned Neopan 400/1600 sheets) so runs are deterministic.
RASTER_CHARTS = [
    {
        "film": "Fuji Velvia 50",
        "type": "color_rev",
        "iso": 50,
        "file": "velvia50.pdf",
        "page": 8,
        "xref": 41,
        "source": "fuji_velvia50",
        "process": "E-6/CR-56",
        "conditions": (
            "FUJICHROME Velvia 50 Professional [RVP50], p. 8 Characteristic Curves; "
            "Exposure: Daylight; Process: E-6/CR-56; Densitometry: Status A; legend "
            "R solid / G dash-dot / B dashed; embedded raster chart."
        ),
        "invert": True,
        "rows": [39, 221.5, 403.5, 586.5, 772, 955.5, 1142.5, 1326.5, 1511.5],
        "cols": [226, 408, 593.5, 774.5, 960.5, 1143.5, 1329, 1513, 1696, 1878.5],
        "x0": -3.0,
        "xstep": 183.6,
        "dt": 4.0,
        "exclusions": [
            [150, 1050, 560, 1460],
            [950, 80, 1790, 330],
            [0, 0, 1896, 58],
            [0, 1494, 1896, 1702],
        ],
        "mode": "snap",
        "win_d": 0.035,
        "curves": {
            "red": [
                [-2.9, 3.35],
                [-2.69, 3.344],
                [-2.53, 3.339],
                [-2.36, 3.334],
                [-2.2, 3.325],
                [-2.04, 3.305],
                [-1.93, 3.281],
                [-1.82, 3.235],
                [-1.71, 3.166],
                [-1.6, 2.911],
                [-1.49, 2.639],
                [-1.38, 2.332],
                [-1.27, 2.10],
                [-1.16, 1.835],
                [-1.06, 1.60],
                [-0.89, 1.315],
                [-0.73, 1.046],
                [-0.57, 0.83],
                [-0.40, 0.63],
                [-0.24, 0.46],
                [-0.08, 0.318],
                [0.09, 0.242],
                [0.25, 0.186],
                [0.42, 0.16],
                [0.58, 0.153],
                [0.74, 0.153],
                [1.0, 0.155],
            ],
            "green": [
                [-2.9, 3.815],
                [-2.69, 3.802],
                [-2.53, 3.79],
                [-2.36, 3.773],
                [-2.2, 3.735],
                [-2.04, 3.60],
                [-1.93, 3.568],
                [-1.82, 3.446],
                [-1.71, 3.30],
                [-1.6, 3.05],
                [-1.49, 2.70],
                [-1.38, 2.42],
                [-1.27, 2.14],
                [-1.16, 1.875],
                [-1.06, 1.64],
                [-0.89, 1.345],
                [-0.73, 1.08],
                [-0.57, 0.85],
                [-0.40, 0.64],
                [-0.24, 0.467],
                [-0.08, 0.33],
                [0.09, 0.242],
                [0.25, 0.186],
                [0.42, 0.16],
                [0.58, 0.153],
                [0.74, 0.153],
                [1.0, 0.155],
            ],
            "blue": [
                [-2.9, 3.71],
                [-2.69, 3.698],
                [-2.53, 3.685],
                [-2.36, 3.67],
                [-2.2, 3.631],
                [-2.04, 3.56],
                [-1.93, 3.469],
                [-1.82, 3.344],
                [-1.71, 3.22],
                [-1.6, 3.0],
                [-1.49, 2.70],
                [-1.38, 2.42],
                [-1.27, 2.14],
                [-1.16, 1.875],
                [-1.06, 1.64],
                [-0.89, 1.345],
                [-0.73, 1.08],
                [-0.57, 0.85],
                [-0.40, 0.64],
                [-0.24, 0.467],
                [-0.08, 0.33],
                [0.09, 0.242],
                [0.25, 0.186],
                [0.42, 0.16],
                [0.58, 0.153],
                [0.74, 0.153],
                [1.0, 0.155],
            ],
        },
        "legend": {
            "red": "R solid (lowest Dmax)",
            "green": "G dash-dot (highest Dmax)",
            "blue": "B dashed",
        },
        "note": (
            "Raster chart; channels are resolved where the curves separate (high-density "
            "shoulder) and follow the common drawn bundle where they overlap within the "
            "raster stroke width in the mid-scale and toe."
        ),
    },
    {
        "film": "Fuji Acros 100",
        "type": "bw_neg",
        "iso": 100,
        "file": "acros100.pdf",
        "page": 5,
        "xref": 14,
        "source": "fuji_acros",
        "process": "D-76",
        "conditions": (
            "FUJIFILM NEOPAN 100 ACROS, p. 5 Characteristic Curves, 135 size, D-76; "
            "Processing: D-76, 20°C (68°F), small tank development; printed curves "
            "10 min (G-bar 0.69), 7 min (G-bar 0.63), 4 min (G-bar 0.52); the "
            "7-minute (G-bar 0.63) curve is extracted; embedded raster chart."
        ),
        "invert": True,
        "rows": [15, 90.5, 166.5, 242, 317.5, 393.5, 468.5],
        "cols": [108, 183.5, 259, 334.5, 410, 486, 561.5, 637, 712.5, 788, 863.5],
        "x0": -4.0,
        "xstep": 75.5,
        "dt": 3.0,
        "exclusions": [[0, 0, 883, 25], [105, 25, 660, 110], [0, 480, 883, 560]],
        "mode": "snap",
        "win_d": 0.055,
        "ymax": 469,
        "curves": {
            "gray": [
                [-3.7, 0.14],
                [-3.4, 0.14],
                [-3.0, 0.15],
                [-2.5, 0.20],
                [-2.07, 0.31],
                [-1.74, 0.46],
                [-1.40, 0.64],
                [-0.87, 0.94],
                [-0.61, 1.11],
                [-0.34, 1.29],
                [-0.08, 1.46],
                [0.19, 1.65],
                [0.45, 1.83],
            ]
        },
        "legend": {"gray": "D-76 7 min (G-bar 0.63); middle of three curves"},
    },
    {
        "film": "Fuji Neopan 400",
        "type": "bw_neg",
        "iso": 400,
        "file": "neopan400.pdf",
        "page": 8,
        "render_clip": [112, 270, 420, 472],
        "render_dpi": 300,
        "source": "fuji_neopan400",
        "process": "D-76",
        "conditions": (
            "FUJIFILM NEOPAN 400 Professional, AF3-706E, p. 8 Characteristic Curves, "
            "135 size, D-76; Small Tank Development: 20°C (68°F); printed curves "
            "12 min (G=0.83), 8¾ min (G=0.65), 7½ min (G=0.54); the 8¾-minute "
            "(G=0.65) curve is extracted; page rendered at 300 dpi from the scanned "
            "datasheet PDF."
        ),
        "invert": False,
        "rows": [124, 242, 359, 476, 593, 711, 827],
        "cols": [57, 175, 291, 407, 523, 638.5, 756.5, 874.5, 993, 1111, 1229.5],
        "x0": -3.5,
        "xstep": 117.25,
        "dt": 3.0,
        "exclusions": [[0, 0, 1284, 112], [0, 832, 1284, 1000], [1048, 0, 1284, 832]],
        "mode": "snap",
        "win_d": 0.05,
        "ymin": 112,
        "ymax": 830,
        "curves": {
            "gray": [
                [-2.7, 0.24],
                [-2.5, 0.40],
                [-2.38, 0.50],
                [-2.21, 0.68],
                [-2.04, 0.743],
                [-1.87, 0.875],
                [-1.70, 0.99],
                [-1.36, 1.242],
                [-1.18, 1.351],
                [-0.84, 1.553],
                [-0.67, 1.645],
                [-0.5, 1.735],
                [-0.33, 1.812],
                [-0.16, 1.884],
                [0.01, 1.954],
                [0.18, 2.018],
                [0.35, 2.08],
                [0.52, 2.138],
                [0.65, 2.181],
                [0.72, 2.20],
            ]
        },
        "legend": {"gray": "D-76 8¾ min (G=0.65); middle of three curves"},
        "note": (
            "Scanned datasheet page; pixel readings are approximate (+/- 0.05 D). "
            "Grid lines were masked; the 8¾-minute middle curve was traced with "
            "hand-entered guide waypoints and snapped to the printed ink."
        ),
    },
    {
        "film": "Fuji Neopan 1600",
        "type": "bw_neg",
        "iso": 1600,
        "file": "neopan1600.pdf",
        "page": 7,
        "render_clip": [108, 50, 412, 275],
        "render_dpi": 300,
        "source": "fuji_neopan1600",
        "process": "D-76",
        "conditions": (
            "FUJIFILM NEOPAN 1600 Professional, AF3-608E(N), PDF p. 7 Characteristic "
            "Curves, D-76; Processing: D-76, 20°C (68°F), small tank development; "
            "printed curves 7½ min (G-bar 0.81), 5¾ min (G-bar 0.59), 4 min "
            "(G-bar 0.48); the 5¾-minute (G-bar 0.59) curve is extracted; page scanned "
            "bitmap rendered at 300 dpi."
        ),
        "invert": False,
        "rows": [109, 225, 339, 453, 568.5, 683, 800],
        "cols": [71, 186, 301.5, 417, 534, 649, 765.5, 881.5, 996, 1109, 1225.5],
        "x0": -4.0,
        "xstep": 115.45,
        "dt": 3.0,
        "exclusions": [[0, 0, 1267, 100], [0, 825, 1267, 938]],
        "mode": "snap",
        "win_d": 0.04,
        "ymin": 105,
        "ymax": 805,
        "curves": {
            "gray": [
                [-3.5, 0.05],
                [-2.74, 0.312],
                [-2.36, 0.548],
                [-1.86, 0.883],
                [-1.74, 0.94],
                [-1.61, 1.014],
                [-1.36, 1.16],
                [-1.23, 1.215],
                [-1.0, 1.33],
                [-0.73, 1.435],
                [-0.23, 1.613],
                [0.03, 1.68],
                [0.15, 1.712],
                [0.28, 1.76],
            ]
        },
        "legend": {"gray": "D-76 5¾ min (G-bar 0.59); middle of three curves"},
    },
    # ---- Ilford single-curve charts --------------------------------------
    {
        "film": "Ilford Delta 100",
        "type": "bw_neg",
        "iso": 100,
        "file": "ilford_delta100.pdf",
        "page": 4,
        "xref": 37,
        "source": "ilford_delta100",
        "process": "ILFOTEC HC (1+31)",
        "conditions": (
            "ILFORD DELTA 100 PROFESSIONAL Technical Information p. 4 Characteristic "
            "Curve; ILFORD ILFOTEC HC (1+31), 6½ minutes at 20°C/68°F, intermittent "
            "agitation; embedded raster chart. Relative log exposure x-axis (arbitrary "
            "origin)."
        ),
        "invert": False,
        "rows": [10.5, 57, 104.5, 151.5, 198.5, 246, 293.5],
        "cols": [10.5, 56, 104.5, 152.5, 200.5, 248.5, 297, 345.5, 393.5, 441.5],
        "dt": 3.0,
        "mode": "auto_single",
        "legend": {"gray": "Single curve"},
    },
    {
        "film": "Ilford Delta 400",
        "type": "bw_neg",
        "iso": 400,
        "file": "ilford_delta400.pdf",
        "page": 6,
        "xref": 24,
        "source": "ilford_delta400",
        "process": "ID-11 stock",
        "conditions": (
            "ILFORD DELTA 400 PROFESSIONAL Technical Information p. 6 Characteristic "
            "Curve; ILFORD ID-11 stock, 8 minutes at 24°C/75°F, intermittent "
            "agitation; embedded raster chart. Relative log exposure x-axis."
        ),
        "invert": False,
        "rows": [10, 57, 104, 151, 199, 246, 293],
        "cols": [10, 56, 104, 152, 200, 248, 296, 344, 392, 440],
        "dt": 3.0,
        "mode": "auto_single",
        "legend": {"gray": "Single curve"},
    },
    {
        "film": "Ilford Delta 3200",
        "type": "bw_neg",
        "iso": 3200,
        "file": "ilford_delta3200.pdf",
        "page": 5,
        "xref": 47,
        "source": "ilford_delta3200",
        "process": "ILFOTEC DD-X (1+4)",
        "conditions": (
            "ILFORD DELTA 3200 PROFESSIONAL Technical Information p. 5 Characteristic "
            "Curves, ILFOTEC DD-X 1+4 at 20°C/68°F; printed curves 7, 9, 12 and 16 min; "
            "the 9-minute curve is extracted (datasheet processing table lists 9½ min "
            "at EI 3200); embedded raster chart. Relative log exposure x-axis."
        ),
        "invert": False,
        "rows": [11, 64, 118, 172, 226, 280, 334],
        "cols": [7, 59, 114, 169, 224, 279, 334, 389, 443, 498],
        "x0": 0.0,
        "xstep": 54.55,
        "dt": 3.0,
        "mode": "snap",
        "win_d": 0.04,
        "exclusions": [[0, 345, 580, 417]],
        "ymax": 334,
        "curves": {
            "gray": [
                [0.3, 0.30],
                [0.5, 0.325],
                [0.67, 0.362],
                [0.85, 0.46],
                [1.04, 0.58],
                [1.22, 0.706],
                [1.59, 0.952],
                [1.95, 1.18],
                [2.32, 1.38],
                [2.69, 1.56],
                [3.05, 1.70],
                [3.42, 1.834],
                [3.79, 1.937],
                [4.06, 2.0],
                [4.3, 2.05],
            ]
        },
        "legend": {
            "gray": "ILFOTEC DD-X 1+4, 9 min; third of four curves (from top: 16/12/9/7)"
        },
    },
    {
        "film": "Ilford HP5 Plus",
        "type": "bw_neg",
        "iso": 400,
        "file": "ilford_hp5.pdf",
        "page": 5,
        "xref": 18,
        "source": "ilford_hp5",
        "process": "ILFOTEC HC (1+31)",
        "conditions": (
            "ILFORD HP5 PLUS Technical Information p. 5 Characteristic Curve; ILFORD "
            "ILFOTEC HC (1+31) stock, 6½ minutes at 20°C/68°F, intermittent "
            "agitation; embedded raster chart. Relative log exposure x-axis."
        ),
        "invert": False,
        "rows": [7, 53, 98, 142, 186, 231, 276],
        "cols": [8, 53, 98, 144, 189, 234, 279, 324, 370, 414],
        "dt": 3.0,
        "mode": "auto_single",
        "legend": {"gray": "Single curve"},
    },
    {
        "film": "Ilford FP4 Plus",
        "type": "bw_neg",
        "iso": 125,
        "file": "ilford_fp4.pdf",
        "page": 5,
        "xref": 38,
        "source": "ilford_fp4",
        "process": "ILFOTEC HC (1+31)",
        "conditions": (
            "ILFORD FP4 PLUS Technical Information p. 5 Characteristic Curve; ILFORD "
            "ILFOTEC HC (1+31) stock, 8 minutes at 20°C/68°F, intermittent agitation; "
            "embedded raster chart. Relative log exposure x-axis."
        ),
        "invert": False,
        "rows": [7, 51, 94, 136, 178, 220, 263],
        "cols": [8, 51, 94, 137, 180, 224, 267, 310, 353, 395],
        "dt": 3.0,
        "mode": "auto_single",
        "legend": {"gray": "Single curve"},
    },
    {
        "film": "Ilford Pan F Plus 50",
        "type": "bw_neg",
        "iso": 50,
        "file": "ilford_panf.pdf",
        "page": 4,
        "xref": 48,
        "source": "ilford_panf",
        "process": "ILFOTEC HC (1+31)",
        "conditions": (
            "ILFORD PAN F PLUS Technical Information p. 4 Characteristic Curve; ILFORD "
            "ILFOTEC HC (1+31) stock, 4 minutes at 20°C/68°F, intermittent agitation; "
            "embedded raster chart. Relative log exposure x-axis."
        ),
        "invert": False,
        "rows": [42, 88, 133, 179, 225, 270, 317],
        "cols": [11, 56, 101, 146, 191, 236, 282, 327, 372, 417],
        "dt": 3.0,
        "mode": "auto_single",
        "legend": {"gray": "Single curve"},
    },
]


# ---------------------------------------------------------------------------
# Vector helpers
# ---------------------------------------------------------------------------
def cubic_subpaths(drawing):
    """Return vector paths of a PyMuPDF drawing as lists of (x, y) points."""
    paths = []
    for item in drawing["items"]:
        kind = item[0]
        if kind not in ("l", "c"):
            continue
        start = item[1]
        if not paths or math.dist(paths[-1][-1], start) > 0.02:
            paths.append([(float(start[0]), float(start[1]))])
        if kind == "l":
            p = item[2]
            paths[-1].append((float(p[0]), float(p[1])))
        else:
            a, b, c = item[2:5]
            x0, y0 = start
            for i in range(1, 17):
                t = i / 16.0
                u = 1.0 - t
                paths[-1].append(
                    (
                        u**3 * x0
                        + 3 * u * u * t * a[0]
                        + 3 * u * t * t * b[0]
                        + t**3 * c[0],
                        u**3 * y0
                        + 3 * u * u * t * a[1]
                        + 3 * u * t * t * b[1]
                        + t**3 * c[1],
                    )
                )
    return [np.array(p, dtype=float) for p in paths]


def fit_ticks(ticks):
    values = np.array([t[0] for t in ticks], dtype=float)
    pixels = np.array([t[1] for t in ticks], dtype=float)
    slope, intercept = np.polyfit(values, pixels, 1)
    return slope, intercept


def vector_calibration(spec):
    cal = spec["calibration"]
    if cal["mode"] == "ticks":
        xs, xi = fit_ticks(cal["xticks"])
        ys, yi = fit_ticks(cal["yticks"])
        return (
            lambda x: (x - xi) / xs,
            lambda y: (y - yi) / ys,
        )
    x0, y0, x1, y1 = cal["frame"]
    xmin, xmax = cal["x"]
    ytop, ybottom = cal["y"]
    return (
        lambda x: xmin + (x - x0) / (x1 - x0) * (xmax - xmin),
        lambda y: ybottom + (y1 - y) / (y1 - y0) * (ytop - ybottom),
    )


def sorted_curve(arr, to_log_h, to_density):
    lh = to_log_h(arr[:, 0])
    d = to_density(arr[:, 1])
    order = np.argsort(lh)
    return lh[order], d[order]


def vector_segments(doc, spec):
    page = doc[spec["page"] - 1]
    drawings = page.get_drawings()
    to_lh, to_d = vector_calibration(spec)
    cache = {}

    def segment(pair):
        key = tuple(pair)
        if key not in cache:
            drawing = drawings[pair[0]]
            paths = cubic_subpaths(drawing)
            if pair[1] >= len(paths):
                raise ValueError(
                    f"{spec['film']}: drawing {pair[0]} has {len(paths)} subpaths, need {pair[1]}"
                )
            cache[key] = sorted_curve(paths[pair[1]], to_lh, to_d)
        return cache[key]

    return segment


def eval_grid(lh, d, grid):
    return np.interp(grid, lh, d)


def extract_vector_chart(doc, spec):
    segment = vector_segments(doc, spec)
    out_channels = {}
    for channel, cspec in spec["channels"].items():
        if "base" in cspec:
            base_lh, base_d = segment(cspec["base"])
            overrides = [segment(p) for p in cspec.get("overrides", [])]
            lo = min([base_lh.min()] + [o[0].min() for o in overrides])
            hi = max([base_lh.max()] + [o[0].max() for o in overrides])
            grid = np.round(
                np.arange(
                    math.ceil(lo * 10 - 1e-9) / 10,
                    math.floor(hi * 10 + 1e-9) / 10 + 0.05,
                    0.1,
                ),
                1,
            )
            # Make sure each override's own range is included in the grid.
            for olh, _ in overrides:
                extra = np.round(
                    np.arange(
                        math.ceil(olh.min() * 10 - 1e-9) / 10,
                        math.floor(olh.max() * 10 + 1e-9) / 10 + 0.05,
                        0.1,
                    ),
                    1,
                )
                if extra.min() < grid.min() or extra.max() > grid.max():
                    grid = np.round(
                        np.arange(
                            min(grid.min(), extra.min()),
                            max(grid.max(), extra.max()) + 0.05,
                            0.1,
                        ),
                        1,
                    )
            values = eval_grid(base_lh, base_d, grid)
            for olh, od in overrides:
                # Include grid samples within half a step of each distinct
                # segment so the first/last row does not fall back to the base
                # curve and create a one-step jump.
                mask = (grid >= olh.min() - 0.05) & (grid <= olh.max() + 0.05)
                values[mask] = eval_grid(olh, od, grid[mask])
            out_channels[channel] = (grid, values)
        else:
            pairs = cspec["segments"]
            segs = [segment(p) for p in pairs]
            if len(segs) == 1:
                lh, d = segs[0]
                lo, hi = lh.min(), lh.max()
                grid = np.round(
                    np.arange(
                        math.ceil(lo * 10 - 1e-9) / 10,
                        math.floor(hi * 10 + 1e-9) / 10 + 0.05,
                        0.1,
                    ),
                    1,
                )
                out_channels[channel] = (grid, eval_grid(lh, d, grid))
            else:
                # Chained distinct segments (e.g. Astia left + shared continuation).
                pts = []
                for lh, d in segs:
                    pts.extend(zip(lh.tolist(), d.tolist()))
                pts.sort()
                lh = np.array([p[0] for p in pts])
                d = np.array([p[1] for p in pts])
                lo, hi = lh.min(), lh.max()
                grid = np.round(
                    np.arange(
                        math.ceil(lo * 10 - 1e-9) / 10,
                        math.floor(hi * 10 + 1e-9) / 10 + 0.05,
                        0.1,
                    ),
                    1,
                )
                out_channels[channel] = (grid, eval_grid(lh, d, grid))
    return out_channels, "vector"


# ---------------------------------------------------------------------------
# Raster helpers
# ---------------------------------------------------------------------------
def load_raster(doc, spec):
    if "render_clip" in spec:
        page = doc[spec["page"] - 1]
        clip = pymupdf.Rect(*spec["render_clip"])
        pix = page.get_pixmap(clip=clip, dpi=spec.get("render_dpi", 300))
        img = np.frombuffer(pix.samples, dtype=np.uint8)
        if pix.n == 1:
            arr = img.reshape(pix.height, pix.width).astype(np.float32)
        else:
            arr = (
                img.reshape(pix.height, pix.width, pix.n)[:, :, :3]
                .astype(np.float32)
                .mean(axis=2)
            )
    else:
        pix = pymupdf.Pixmap(doc, spec["xref"])
        if pix.n > 1:
            pix = pymupdf.Pixmap(pymupdf.csGRAY, pix)
        arr = (
            np.frombuffer(pix.samples, dtype=np.uint8)
            .reshape(pix.height, pix.width)
            .astype(np.float32)
        )
    if spec.get("invert", False):
        arr = 255.0 - arr
    return arr


def raster_axes(spec, arr):
    rows = sorted(spec["rows"])
    cols = sorted(spec["cols"])
    ytop, ybot = rows[0], rows[-1]
    dt = spec["dt"]
    if "x0" in spec:
        x0, xstep = spec["x0"], spec["xstep"]

        def to_lh(x):
            return x0 + (x - cols[0]) / xstep * 0.5
    else:
        # auto_single relative log exposure: first grid line = 0.0, 0.5/step.
        a, b = np.polyfit(np.arange(len(cols)) * 0.5, cols, 1)

        def to_lh(x):
            return (x - b) / a

    def to_d(y):
        return dt * (ybot - y) / (ybot - ytop)

    def to_y(d):
        return ybot - d / dt * (ybot - ytop)

    return to_lh, to_d, to_y, (ytop, ybot, cols[0], cols[-1])


def make_mask(arr, spec, grid_thickness=3, threshold=110):
    mask = arr < threshold
    rows, cols = spec["rows"], spec["cols"]
    for r in rows:
        rr = int(round(r))
        mask[max(0, rr - grid_thickness) : rr + grid_thickness + 1, :] = False
    for c in cols:
        cc = int(round(c))
        mask[:, max(0, cc - grid_thickness) : cc + grid_thickness + 1] = False
    for x0, y0, x1, y1 in spec.get("exclusions", []):
        mask[y0:y1, x0:x1] = False
    return mask


def snap_clusters(mask, x, ymin, ymax, gap=2, minth=2):
    col = mask[int(ymin) : int(ymax) + 1, int(x)]
    idx = np.where(col)[0]
    out = []
    if len(idx) == 0:
        return out
    cur = [idx[0]]
    for i in idx[1:]:
        if i - cur[-1] <= gap + 1:
            cur.append(i)
        else:
            if cur[-1] - cur[0] + 1 >= minth:
                out.append((ymin + (cur[0] + cur[-1]) / 2.0, int(cur[-1] - cur[0] + 1)))
            cur = [i]
    if cur[-1] - cur[0] + 1 >= minth:
        out.append((ymin + (cur[0] + cur[-1]) / 2.0, int(cur[-1] - cur[0] + 1)))
    return out


def local_quadratic(points, grid, span=0.22):
    lh, d = points[:, 0], points[:, 1]
    out = []
    for g in grid:
        if g < lh.min() - 0.07 or g > lh.max() + 0.07:
            out.append(None)
            continue
        half = span
        sel = np.abs(lh - g) <= half
        while sel.sum() < 8 and half < 0.8:
            half += 0.1
            sel = np.abs(lh - g) <= half
        if sel.sum() < 3:
            out.append(None)
            continue
        u = lh[sel] - g
        w = (1.0 - np.clip(np.abs(u) / (half + 1e-9), 0.0, 1.0) ** 3) ** 3
        if (w > 0).sum() < 3:
            out.append(float(np.interp(g, lh, d)))
            continue
        A = np.column_stack([np.ones_like(u), u, u * u])
        coef, *_ = np.linalg.lstsq(A * w[:, None], d[sel] * w, rcond=None)
        out.append(float(coef[0]))
    return out


def trace_snapped(spec, arr, waypoints, debug=None):
    mask = make_mask(arr, spec, grid_thickness=3, threshold=110)
    to_lh, to_d, to_y, (ytop, ybot, xleft, xright) = raster_axes(spec, arr)
    px_per_d = (ybot - ytop) / spec["dt"]
    wl = np.array([p[0] for p in waypoints], dtype=float)
    wd = np.array([p[1] for p in waypoints], dtype=float)
    ymin = spec.get("ymin", ytop)
    ymax = spec.get("ymax", ybot)
    win_px = spec.get("win_d", 0.05) * px_per_d
    pts = []
    for x in range(int(xleft) + 4, int(xright) - 3):
        L = to_lh(x)
        if L < wl.min() - 1e-9 or L > wl.max() + 1e-9:
            continue
        py = to_y(np.interp(L, wl, wd))
        cand = [
            (y, t)
            for y, t in snap_clusters(mask, x, ymin, ymax)
            if abs(y - py) <= win_px
        ]
        if not cand:
            continue
        y, t = min(cand, key=lambda c: abs(c[0] - py))
        pts.append((L, to_d(y), t, x, y))
    if len(pts) < 10:
        raise RuntimeError(f"{spec['film']}: too few raster points ({len(pts)})")
    pts = np.array(pts, dtype=float)
    grid = np.round(
        np.arange(
            math.ceil(pts[:, 0].min() * 10 - 1e-9) / 10,
            math.floor(pts[:, 0].max() * 10 + 1e-9) / 10 + 0.02,
            0.1,
        ),
        1,
    )
    values = np.array(local_quadratic(pts[:, :2], grid), dtype=float)
    if debug is not None:
        debug.append((spec["film"], pts, grid, values, to_lh, to_d))
    return grid, values, len(pts)


def trace_auto_single(spec, arr, debug=None):
    """Column-wise trace for the single-curve Ilford charts."""
    rows = sorted(spec["rows"])
    cols = sorted(spec["cols"])
    ytop, ybot = rows[0], rows[-1]
    xleft, xright = cols[0], cols[-1]
    to_lh, to_d, to_y, _ = raster_axes(spec, arr)
    dark = arr < 110
    # Remove grid rows/columns narrowly; then bridge the ~3 px gaps while tracing.
    mask = dark.copy()
    for r in rows:
        rr = int(round(r))
        mask[max(0, rr - 1) : rr + 2, :] = False
    for c in cols:
        cc = int(round(c))
        mask[:, max(0, cc - 1) : cc + 2] = False
    pts = []
    for x in range(int(xleft), int(xright) + 1):
        seg = mask[int(ytop) - 2 : int(ybot) + 3, x]
        idx = np.where(seg)[0]
        if len(idx) == 0:
            continue
        runs = []
        cur = [idx[0]]
        for i in idx[1:]:
            if i - cur[-1] <= 5:
                cur.append(i)
            else:
                runs.append(cur)
                cur = [i]
        runs.append(cur)
        runs = [r for r in runs if len(r) >= 2]
        if not runs:
            continue
        run = max(runs, key=lambda r: r[-1] - r[0])
        yc = (run[0] + run[-1]) / 2.0 + (int(ytop) - 2)
        pts.append((to_lh(x), to_d(yc), x, yc))
    if len(pts) < 30:
        raise RuntimeError(f"{spec['film']}: too few raster points ({len(pts)})")
    pts = np.array(pts, dtype=float)
    grid = np.round(
        np.arange(
            math.ceil(pts[:, 0].min() * 10 - 1e-9) / 10,
            math.floor(pts[:, 0].max() * 10 + 1e-9) / 10 + 0.02,
            0.1,
        ),
        1,
    )
    values = np.array(local_quadratic(pts[:, :2], grid, span=0.28), dtype=float)
    if debug is not None:
        debug.append((spec["film"], pts, grid, values, to_lh, to_d))
    return grid, values, len(pts)


# ---------------------------------------------------------------------------
# Anchor placement and output
# ---------------------------------------------------------------------------
def crossing_log_h(grid, values, target):
    """First log H where values cross target, scanning from high to low density."""
    for i in range(1, len(grid)):
        a, b = values[i - 1], values[i]
        if (a - target) * (b - target) <= 0 and abs(b - a) > 1e-9:
            t = (target - a) / (b - a)
            return round(float(grid[i - 1] + t * (grid[i] - grid[i - 1])), 3)
    idx = int(np.argmin(np.abs(np.asarray(values) - target)))
    return round(float(grid[idx]), 3)


def gray_anchor_bw(mono_grid, mono_values):
    return crossing_log_h(mono_grid, mono_values, NEG_MIDGRAY_D)


def finish_entry(spec, channels, method, point_notes=None):
    film = spec["film"]
    iso = spec["iso"]
    is_rev = spec["type"] == "color_rev"
    chart_key = "rgb" if is_rev else "density"
    # Common chart-log-H grid across channels.
    if is_rev:
        keys = ["red", "green", "blue"]
        lo = max(channels[k][0].min() for k in keys)
        hi = min(channels[k][0].max() for k in keys)
        # Round to common bounds so every channel has the same grid length.
        start = math.ceil(lo * 10 - 1e-9) / 10.0
        end = math.floor(hi * 10 + 1e-9) / 10.0
        grid = np.round(np.arange(start, end + 0.05, 0.1), 1)
        rows = []
        raw = {}
        for k in keys:
            cg, cv = channels[k]
            vals = np.interp(grid, cg, cv)
            raw[k] = vals
            rows.append(vals)
        if is_rev:
            gray_log_h = crossing_log_h(grid, raw["green"], REVERSAL_MIDGRAY_D)
            gray_basis = (
                "Assumed 18% scene-gray projection reference: the 18% gray card projects "
                "as 18% transmittance, i.e. D = -log10(0.18) = 0.745 on the green/visual "
                "curve. That chart log H is treated as the 18% gray exposure. This is a "
                "tone-mapping anchor assumption, not a film-speed claim; slope is "
                "normalized at the stock RMS reference density."
            )
            chart_at_gray = [
                round(float(np.interp(gray_log_h, grid, raw[k])), 3) for k in keys
            ]
        data = {
            "rgb": [[round(float(v), 3) for v in row] for row in zip(*rows)],
        }
        ch_meta = {}
        for i, k in enumerate(keys):
            ch_meta[k] = spec["legend"][k]
    else:
        cg, cv = channels["gray"]
        start = math.ceil(cg.min() * 10 - 1e-9) / 10.0
        end = math.floor(cg.max() * 10 + 1e-9) / 10.0
        grid = np.round(np.arange(start, end + 0.05, 0.1), 1)
        vals = np.interp(grid, cg, cv)
        gray_log_h = gray_anchor_bw(grid, vals)
        gray_basis = (
            "Assumed 18% scene-gray anchor placed where the chart's mono density equals "
            f"the renderer nominal mid-gray negative density {NEG_MIDGRAY_D:.3f} "
            "(-log10 of the positive scan mapping at tone 0.18). Relative-log-exposure "
            "charts (Ilford) and absolute-log-H charts alike are aligned this way; it maps "
            "output tone to the curve and is not an ISO speed claim. Slope is normalized at "
            "the stock RMS reference density."
        )
        chart_at_gray = round(float(np.interp(gray_log_h, grid, vals)), 3)
        data = {"density": [round(float(v), 3) for v in vals]}
        ch_meta = {"gray": spec["legend"]["gray"]}

    first_log_h = round(float(start - gray_log_h), 3)
    chart_range = [round(float(grid.min()), 2), round(float(grid.max()), 2)]
    shifted_range = [
        round(float(grid.min() - gray_log_h), 2),
        round(float(grid.max() - gray_log_h), 2),
    ]
    entry = {
        "source": spec["source"],
        "label": LABELS[film],
        "type": spec["type"],
        "process": spec["process"],
        "method": method,
        "iso": iso,
        "conditions": spec["conditions"],
        "legend": ch_meta,
        **data,
        "first_log_h": first_log_h,
        "step_log_h": 0.1,
        "chart_log_h_range": chart_range,
        "gray_log_h": gray_log_h,
        "gray_basis": gray_basis,
        "chart_density_at_gray": chart_at_gray,
        "stored_log_h_range": shifted_range,
    }
    if "note" in spec:
        entry["note"] = spec["note"]
    if point_notes:
        entry.update(point_notes)
    return entry


# ---------------------------------------------------------------------------
# Debug overlay
# ---------------------------------------------------------------------------
def save_debug(debug_dir, arr, spec, pts, grid, values, to_lh, to_d):
    os.makedirs(debug_dir, exist_ok=True)
    h, w = arr.shape
    if h > 900 or w > 1400:
        scale = min(1.0, 1100.0 / w)
        img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGB")
        img = img.resize((int(w * scale), int(h * scale)))
    else:
        scale = 1.0
        img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGB")
    # arr is already inverted for black-curve display; make curves red for clarity.
    base = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGB")
    draw = ImageDraw.Draw(base)
    rows = spec["rows"]
    cols = spec["cols"]
    ytop, ybot = min(rows), max(rows)

    def y_px(L, D):
        return ybot - (D / spec["dt"]) * (ybot - ytop)

    xleft, xright = min(cols), max(cols)

    def x_px(L):
        return cols[0] + (L - spec.get("x0", 0.0)) / 0.5 * spec.get("xstep", 100.0)

    for L, D, *_ in pts:
        px, py = x_px(L), y_px(L, D)
        draw.ellipse((px - 1.5, py - 1.5, px + 1.5, py + 1.5), fill=(0, 220, 0))
    for L, D in zip(grid, values):
        px, py = x_px(L), y_px(L, D)
        draw.ellipse((px - 3, py - 3, px + 3, py + 3), outline=(255, 0, 0), width=2)
    safe = spec["film"].lower().replace(" ", "_").replace("-", "_")
    base.save(os.path.join(debug_dir, safe + "_overlay.png"))


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------
def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--pdf-dir", required=True, help="directory containing the source PDFs"
    )
    ap.add_argument("--output", default=DEFAULT_OUTPUT)
    ap.add_argument(
        "--debug-dir", default=None, help="optional directory for trace overlays"
    )
    args = ap.parse_args(argv)

    pdf_dir = os.path.abspath(args.pdf_dir)
    docs = {}

    def get_doc(filename):
        if filename not in docs:
            path = os.path.join(pdf_dir, filename)
            if not os.path.exists(path):
                raise FileNotFoundError(path)
            docs[filename] = pymupdf.open(path)
        return docs[filename]

    films = {}

    for spec in VECTOR_CHARTS:
        doc = get_doc(spec["file"])
        channels, method = extract_vector_chart(doc, spec)
        films[spec["film"]] = finish_entry(spec, channels, method)
        e = films[spec["film"]]
        print(
            f"vector  {spec['film']:<28} {spec['file']} p.{spec['page']}  "
            f"n={len(e.get('rgb', e.get('density')))}  "
            f"first={e['first_log_h']:+.2f}  grayD={e['chart_density_at_gray']}"
        )

    for spec in RASTER_CHARTS:
        doc = get_doc(spec["file"])
        arr = load_raster(doc, spec)
        debug = [] if args.debug_dir else None
        channels = {}
        if spec["mode"] == "snap":
            if "gray" in spec["curves"]:
                wps = spec["curves"]["gray"]
            else:
                wps = None
            if wps is not None:
                g, v, npts = trace_snapped(spec, arr, wps, debug)
                channels["gray"] = (g, v)
                print(f"  raster {spec['film']}: snapped gray from {npts} ink columns")
            else:
                for ch in ("green", "blue", "red"):
                    g, v, npts = trace_snapped(spec, arr, spec["curves"][ch], debug)
                    channels[ch] = (g, v)
                    print(
                        f"  raster {spec['film']}: snapped {ch} from {npts} ink columns"
                    )
        elif spec["mode"] == "auto_single":
            g, v, npts = trace_auto_single(spec, arr, debug)
            channels["gray"] = (g, v)
            print(f"  raster {spec['film']}: auto-single from {npts} columns")
        else:
            raise ValueError(spec["mode"])
        if debug and args.debug_dir:
            for film, pts, grid, values, to_lh, to_d in debug:
                save_debug(args.debug_dir, arr, spec, pts, grid, values, to_lh, to_d)
        films[spec["film"]] = finish_entry(spec, channels, "raster")
        e = films[spec["film"]]
        print(
            f"raster  {spec['film']:<28} {spec['file']} p.{spec['page']}  "
            f"n={len(e.get('rgb', e.get('density')))}  "
            f"first={e['first_log_h']:+.2f}  grayD={e['chart_density_at_gray']}"
        )

    out = {
        "schema_version": 1,
        "description": (
            "Characteristic curves digitized from primary manufacturer datasheets for "
            "reversal and black-and-white stocks. Used only for local H&D slope "
            "modulation of layered texture in simulation.rs; not used for C-41 layer fill, "
            "ECN-2 dye mixing, or measured RMS granularity endpoints."
        ),
        "anchor_notes": {
            "reversal": (
                "Stored log H is relative to the chart log H where the green/visual "
                "density equals the assumed 18% gray projection density "
                f"{REVERSAL_MIDGRAY_D:.3f} (-log10 0.18). Chart log H can be recovered "
                "as stored log H + gray_log_h. This is a tone-mapping anchor assumption, "
                "not a film-speed claim."
            ),
            "bw_neg": (
                "Stored log H is relative to the chart position where mono density "
                f"equals the renderer's nominal mid-gray negative density {NEG_MIDGRAY_D:.3f}. "
                "For absolute-log-H charts this is an assumed tone alignment, not an ISO "
                "speed claim; for Ilford relative-log-exposure charts only the relative "
                "curve shape is used."
            ),
            "slope_normalization": (
                "The renderer normalizes the local H&D slope ratio at the stock's RMS "
                "reference density, so 48 um RMS readbacks at the anchor are unchanged."
            ),
        },
        "films": films,
    }
    with open(args.output, "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    print(f"\nWrote {args.output} with {len(films)} films")


if __name__ == "__main__":
    main()
