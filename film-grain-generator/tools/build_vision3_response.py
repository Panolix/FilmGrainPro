#!/usr/bin/env python3
"""Build the relative-log-H Vision3 sensitometric curve table from the
raster-traced H-1 curves in `tools/extracted/manual_curves.json`.

Camera-stop 0 is the chart's 18% grey reference (same relative exposure anchor
as Chart::position). The renderer samples the curves on a 0.1 log-H grid.
Read-only maintenance step; standard library only, no network required.
"""

from __future__ import annotations

import json
import math
from pathlib import Path


def interpolate(x: float, xs: list[float], ys: list[float]) -> float:
    if x <= xs[0]:
        return ys[0]
    for i in range(1, len(xs)):
        if x <= xs[i]:
            t = (x - xs[i - 1]) / (xs[i] - xs[i - 1])
            return ys[i - 1] + t * (ys[i] - ys[i - 1])
    return ys[-1]


HERE = Path(__file__).resolve().parent
GEN = HERE.parent
extracted = json.loads(
    (HERE / "extracted/manual_curves.json").read_text(encoding="utf-8")
)
log2 = math.log10(2.0)
grid = [round(-2.4 + 0.1 * i, 1) for i in range(49)]
films = {}
for stock in ("Kodak Vision3 50D", "Kodak Vision3 250D", "Kodak Vision3 500T"):
    record = extracted[stock]["sensitometric_curves"]
    curves = record["curves"]
    rows = []
    for log_h in grid:
        stop = log_h / log2
        row = []
        for channel in ("R", "G", "B"):
            points = curves[channel]
            row.append(
                round(
                    interpolate(stop, [p[0] for p in points], [p[1] for p in points]),
                    4,
                )
            )
        rows.append(row)
    minimum = [
        round(min(p[1] for p in curves[channel]), 4) for channel in ("R", "G", "B")
    ]
    films[stock] = {
        "source": record["source"],
        "confidence": record["confidence"],
        "first_log_h": grid[0],
        "step_log_h": 0.1,
        "min_density": minimum,
        "densities": rows,
    }
output = {
    "schema_version": 1,
    "note": (
        "Vision3 H-1 sensitometric curves converted from camera stops to relative "
        "log10 exposure (stop 0 = 18% grey anchor) and resampled onto a 0.1 log-H grid. "
        "Used for density indexing and per-channel local slope only."
    ),
    "films": films,
}
(GEN / "vision3_response.json").write_text(
    json.dumps(output, indent=2) + "\n", encoding="utf-8"
)
print("wrote vision3_response.json", {k: len(v["densities"]) for k, v in films.items()})
