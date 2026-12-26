#!/usr/bin/env python3
"""Quantify what 48 um diffuse RMS can and cannot say about grain size.

Read-only maintainer calculation over tools/grain_data.json, pure standard
library. For every numeric diffuse-RMS catalogue value it computes

    S = sigma_D * sqrt(A)          (Kodak-style aperture-scaled granularity)
    G = sigma_D * sqrt(2A)         (Selwyn granularity, length units)
    A = pi * (24 um)^2             (48 um circular aperture)

and compares G with the catalogue's *estimated* mean grain diameter d. The
ratio G/d is not a measurement of a single grain: it bundles coverage, optical
contrast, shape and density definition into one unknown factor. The point of
the script is to make that missing factor and the weak size correlation
explicit, so RMS values are not mistaken for grain-size measurements.
"""
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
APERTURE_UM = 48.0
APERTURE_AREA = math.pi * (APERTURE_UM / 2) ** 2


def ranks(values):
    order = sorted(range(len(values)), key=values.__getitem__)
    rank = [0.0] * len(values)
    for pos, idx in enumerate(order):
        rank[idx] = pos
    return rank


def pearson(xs, ys):
    n = len(xs)
    mx, my = sum(xs) / n, sum(ys) / n
    num = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    den = math.sqrt(sum((x - mx) ** 2 for x in xs) * sum((y - my) ** 2 for y in ys))
    return num / den


def main():
    data = json.loads((ROOT / "tools/grain_data.json").read_text(encoding="utf-8"))
    rows = []
    for name, film in sorted(data["films"].items()):
        grain = film["graininess"]
        if grain.get("metric") != "rms_diffuse" or grain.get("value") is None:
            continue
        rms = float(grain["value"])
        sigma_d = rms / 1000.0
        s_um = sigma_d * math.sqrt(APERTURE_AREA)
        g_um = sigma_d * math.sqrt(2 * APERTURE_AREA)
        diameter = float(film["grain_size_um"]["mean"])
        rows.append(
            {
                "name": name,
                "rms": rms,
                "S_um": s_um,
                "G_um": g_um,
                "d_um": diameter,
                "G_over_d": g_um / diameter,
                "grains_per_aperture": (APERTURE_UM / diameter) ** 2,
                "direct_48um": grain.get("confidence") == "datasheet"
                and grain.get("aperture_um") == 48
                and grain.get("at_density") == 1.0,
                "confidence": grain["confidence"],
                "type": film["type"],
            }
        )

    gs = [r["G_um"] for r in rows]
    ds = [r["d_um"] for r in rows]
    ratios = [r["G_over_d"] for r in rows]
    print(f"stocks with numeric diffuse RMS: {len(rows)}")
    print(f"direct datasheet 48 um / D=1.0 entries among them: {sum(r['direct_48um'] for r in rows)}")
    print(f"aperture area: {APERTURE_AREA:.2f} um^2")
    print(f"S = sigma_D*sqrt(A): {min(r['S_um'] for r in rows):.3f}-{max(r['S_um'] for r in rows):.3f} um")
    print(f"Selwyn G = sigma_D*sqrt(2A): {min(gs):.3f}-{max(gs):.3f} um")
    print(f"catalogue estimated mean diameter: {min(ds):.2f}-{max(ds):.2f} um")
    print(f"G/d ratio: min={min(ratios):.3f}, median={sorted(ratios)[len(ratios)//2]:.3f}, max={max(ratios):.3f}")
    print(
        "Pearson r(G, d) = "
        f"{pearson(gs, ds):.3f}; Spearman rho = {pearson(ranks(gs), ranks(ds)):.3f}"
    )
    print(
        "implied grains per 48 um aperture if d were true: "
        f"{min(r['grains_per_aperture'] for r in rows):.0f}-"
        f"{max(r['grains_per_aperture'] for r in rows):.0f}"
    )
    print("\nMarkdown table:")
    print("| Stock | RMS | S (um) | G (um) | est. mean d (um) | G/d |")
    print("|---|---:|---:|---:|---:|---:|")
    for r in rows:
        print(
            f"| {r['name']} | {r['rms']:g} | {r['S_um']:.3f} | {r['G_um']:.3f} | "
            f"{r['d_um']:.2f} | {r['G_over_d']:.2f} |"
        )


if __name__ == "__main__":
    main()
