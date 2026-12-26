#!/usr/bin/env python3
"""Compare the digitized CineStill Cs2 (ECN-2) reference with Kodak Vision3 500T H-1.

Read-only maintainer check. Both curves use camera-stop exposure where stop 0 is
the gray-card exposure anchor. Net density is compared after a free constant
log-H shift and subtracting the first sampled density of each curve. Prints the
aligned RMSE, bias and central slopes; numpy is not required.
"""

import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOG2 = math.log10(2.0)


def interp(xs, ys, x):
    if x < xs[0] or x > xs[-1]:
        return None
    lo, hi = 0, len(xs) - 1
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if xs[mid] <= x:
            lo = mid
        else:
            hi = mid
    t = (x - xs[lo]) / (xs[lo + 1] - xs[lo])
    return ys[lo] + t * (ys[lo + 1] - ys[lo])


def slope(xs, ys, lo=-0.5, hi=0.5):
    pts = [(x, y) for x, y in zip(xs, ys) if lo - 1e-6 <= x <= hi + 1e-6]
    mx = sum(x for x, _ in pts) / len(pts)
    my = sum(y for _, y in pts) / len(pts)
    return sum((x - mx) * (y - my) for x, y in pts) / sum((x - mx) ** 2 for x, _ in pts)


def main():
    cs2 = json.loads(
        (ROOT / "tools/extracted/cinestill_800t_cs2_curve.json").read_text(
            encoding="utf8"
        )
    )
    manual = json.loads(
        (ROOT / "tools/extracted/manual_curves.json").read_text(encoding="utf8")
    )
    v3 = manual["Kodak Vision3 500T"]["sensitometric_curves"]["curves"]
    grid = [cs2["first_log_h"] + 0.1 * i for i in range(len(cs2["rgb"]))]
    ours = [[row[c] for row in cs2["rgb"]] for c in range(3)]
    ours_net = [[val - ours[c][0] for val in ours[c]] for c in range(3)]
    v3_x = []
    v3_y = []
    for ch in "RGB":
        pts = v3[ch]
        v3_x.append([p[0] * LOG2 for p in pts])
        v3_y.append([p[1] for p in pts])

    best: tuple[float, float, list[float]] = (float("inf"), 0.0, [])
    for step in range(-500, 501):
        s = step * 0.002
        diffs = []
        ok = True
        for c in range(3):
            base = interp(v3_x[c], v3_y[c], grid[0] + s)
            if base is None:
                ok = False
                break
            for i, x in enumerate(grid):
                value = interp(v3_x[c], v3_y[c], x + s)
                if value is None:
                    ok = False
                    break
                diffs.append((value - base) - ours_net[c][i])
            if not ok:
                break
        if ok:
            rmse = math.sqrt(sum(d * d for d in diffs) / len(diffs))
            if rmse < best[0]:
                best = (rmse, s, diffs)
    rmse, shift, diffs = best
    per_channel = [
        [diffs[c * len(grid) + i] for i in range(len(grid))] for c in range(3)
    ]
    bias = [sum(vals) / len(vals) for vals in per_channel]
    rmse_ch = [math.sqrt(sum(v * v for v in vals) / len(vals)) for vals in per_channel]
    print(f"best shift logH={shift:+.3f} ({shift / LOG2:+.2f} stops)")
    print(f"RMSE={rmse:.4f} D, max={max(abs(d) for d in diffs):.4f} D")
    print("bias RGB=" + " ".join(f"{v:+.4f}" for v in bias))
    print("RMSE RGB=" + " ".join(f"{v:.4f}" for v in rmse_ch))
    cs2_slopes = [slope(grid, ours[c]) for c in range(3)]
    v3_slopes = []
    for c in range(3):
        xs = [x + shift for x in grid]
        ys = [interp(v3_x[c], v3_y[c], x) for x in xs]
        v3_slopes.append(slope(xs, ys))
    print("central slope Cs2  R/G/B:", " ".join(f"{v:.3f}" for v in cs2_slopes))
    print("central slope V3   R/G/B:", " ".join(f"{v:.3f}" for v in v3_slopes))
    print(
        "D at stop 0 Cs2  R/G/B:",
        " ".join(f"{interp(grid, ours[c], 0.0):.3f}" for c in range(3)),
    )
    print(
        "D at stop 0 V3   R/G/B:",
        " ".join(f"{interp(v3_x[c], v3_y[c], 0.0):.3f}" for c in range(3)),
    )


if __name__ == "__main__":
    main()
