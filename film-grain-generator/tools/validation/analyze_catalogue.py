#!/usr/bin/env python3
"""Aggregate the Rust catalogue_comparison dataset into distance matrices.

Reads docs/research/validation/catalogue/comparison-metrics.csv (written by the
ignored `catalogue_comparison` test), screens features against repeat noise,
standardizes them robustly within film class, compares between-stock distances
to within-stock repeat variation across seeds, and writes matrices + pair
tables + a summary.

Usage (from film-grain-generator/):
    python tools/validation/analyze_catalogue.py
"""

from __future__ import annotations

import csv
import json
import math
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
GEN = HERE.parents[1]
REPO = GEN.parent
OUT = REPO / "docs" / "research" / "validation" / "catalogue"
METRICS = OUT / "comparison-metrics.csv"

TONES = ["31", "115", "204"]
ALL_CLASSES = ("bw_neg", "color_neg", "color_rev")
COLOUR_CLASSES = ("color_neg", "color_rev")
GROUPS = ["amplitude", "tone_shape", "texture", "colour"]


def load_rows():
    with METRICS.open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    if len(rows) != 57 * 3 * 3:
        raise SystemExit(f"expected 513 metric rows, found {len(rows)}")
    return rows


def fnum(row, key):
    try:
        return float(row[key])
    except (TypeError, ValueError):
        return float("nan")


def feature_sets():
    amp = [f"log_sd_luma_{t}" for t in TONES]
    shape = ["log_sd_31_over_115", "log_sd_204_over_115"]
    tex = []
    for t in TONES:
        for k in [f"b{i}" for i in range(8)] + [
            "f50",
            "f90",
            "corr_x_g",
            "corr_y_g",
            "skew_g",
            "excess_kurt_g",
        ]:
            tex.append(f"{k}_{t}")
    col = []
    for t in TONES:
        for k in ["corr_rg", "corr_rb", "corr_gb", "ratio_rg", "ratio_bg"]:
            col.append(f"{k}_{t}")
    return {
        "amplitude": (amp, ALL_CLASSES),
        "tone_shape": (shape, ALL_CLASSES),
        "texture": (tex, ALL_CLASSES),
        "colour": (col, COLOUR_CLASSES),
    }


def metric_keys():
    keys = [
        "sd_luma",
        "sd_r",
        "sd_g",
        "sd_b",
        "sd_lin_y",
        "sd_density_g",
        "corr_rg",
        "corr_rb",
        "corr_gb",
        "corr_x_g",
        "corr_y_g",
        "skew_g",
        "excess_kurt_g",
        "f50",
        "f90",
        "mean_abs_shift",
        "clip_lo",
        "clip_hi",
    ] + [f"b{i}" for i in range(8)]
    return keys


def stock_feature_vector(seed_avg_by_tone, stock):
    """Assemble group-independent feature dict for one stock from tone-averaged metrics."""
    d = {}
    for t in TONES:
        m = seed_avg_by_tone[(stock, t)]
        for k in [
            "corr_rg",
            "corr_rb",
            "corr_gb",
            "corr_x_g",
            "corr_y_g",
            "skew_g",
            "excess_kurt_g",
            "f50",
            "f90",
        ] + [f"b{i}" for i in range(8)]:
            d[f"{k}_{t}"] = m[k]
        d[f"log_sd_luma_{t}"] = math.log(max(m["sd_luma"], 1e-12))
        d[f"ratio_rg_{t}"] = m["sd_r"] / m["sd_g"] if m["sd_g"] else float("nan")
        d[f"ratio_bg_{t}"] = m["sd_b"] / m["sd_g"] if m["sd_g"] else float("nan")
    d["log_sd_31_over_115"] = d["log_sd_luma_31"] - d["log_sd_luma_115"]
    d["log_sd_204_over_115"] = d["log_sd_luma_204"] - d["log_sd_luma_115"]
    return d


def main():
    rows = load_rows()
    grain = json.loads((GEN / "tools" / "grain_data.json").read_text(encoding="utf-8"))[
        "films"
    ]
    stocks = sorted({r["stock"] for r in rows})
    classes = {s: grain[s]["type"] for s in stocks}
    refs = {}
    for r in rows:
        refs[r["stock"]] = r["reference"]

    # tone -> seed rows
    cell = {}
    for r in rows:
        cell[(r["stock"], r["tone"], r["seed"])] = r
    seeds = sorted({r["seed"] for r in rows})

    # Seed-averaged metrics per stock/tone
    avg = {}
    for s in stocks:
        for t in TONES:
            mean = {}
            for k in metric_keys():
                vals = [fnum(cell[(s, t, sd)], k) for sd in seeds]
                vals = [v for v in vals if math.isfinite(v)]
                mean[k] = statistics.fmean(vals) if vals else float("nan")
            avg[(s, t)] = mean
    feats = {s: stock_feature_vector(avg, s) for s in stocks}

    # Per-seed feature vectors for repeat variation
    seed_feats = defaultdict(dict)
    for s in stocks:
        for sd in seeds:
            d = {}
            for t in TONES:
                r = cell[(s, t, sd)]
                for k in [
                    "corr_rg",
                    "corr_rb",
                    "corr_gb",
                    "corr_x_g",
                    "corr_y_g",
                    "skew_g",
                    "excess_kurt_g",
                    "f50",
                    "f90",
                ] + [f"b{i}" for i in range(8)]:
                    d[f"{k}_{t}"] = fnum(r, k)
                d[f"log_sd_luma_{t}"] = math.log(max(fnum(r, "sd_luma"), 1e-12))
                g = max(fnum(r, "sd_g"), 1e-12)
                d[f"ratio_rg_{t}"] = fnum(r, "sd_r") / g
                d[f"ratio_bg_{t}"] = fnum(r, "sd_b") / g
            d["log_sd_31_over_115"] = d["log_sd_luma_31"] - d["log_sd_luma_115"]
            d["log_sd_204_over_115"] = d["log_sd_luma_204"] - d["log_sd_luma_115"]
            seed_feats[s][sd] = d

    sets = feature_sets()
    views = {}
    dropped = {}
    for view, (fnames, applicable) in sets.items():
        keep, medians, scales, drop = [], {}, {}, []
        for f in fnames:
            # within-stock seed-to-seed standard deviation, median over stocks
            per_stock_sd = []
            for s in stocks:
                if classes[s] not in applicable:
                    continue
                vals = [seed_feats[s][sd][f] for sd in seeds]
                if all(math.isfinite(v) for v in vals):
                    per_stock_sd.append(
                        statistics.stdev(vals) if len(vals) > 1 else 0.0
                    )
            repeat_sd = (
                statistics.median(per_stock_sd) if per_stock_sd else float("nan")
            )
            ok = math.isfinite(repeat_sd)
            med_by, scale_by = {}, {}
            for cls in applicable:
                vals = [feats[s][f] for s in stocks if classes[s] == cls]
                vals = [v for v in vals if math.isfinite(v)]
                if len(vals) < 3:
                    ok = False
                    break
                med = statistics.median(vals)
                mad = statistics.median(abs(v - med) for v in vals)
                scale = 1.4826 * mad
                if scale <= 1e-12:
                    scale = statistics.pstdev(vals)
                if scale <= 1e-12 or scale <= 1.5 * repeat_sd:
                    ok = False
                    break
                med_by[cls] = med
                scale_by[cls] = scale
            if ok:
                keep.append(f)
                medians[f] = med_by
                scales[f] = scale_by
            else:
                drop.append((f, repeat_sd, scale_by))
        views[view] = {
            "keep": keep,
            "medians": medians,
            "scales": scales,
            "applicable": applicable,
        }
        dropped[view] = drop

    def apply_view(view, a, b, fa, fb):
        """Distance between two feature dicts (fa=fb=feats for stocks)."""
        v = views[view]
        applicable = v["applicable"]
        if classes[a] not in applicable or classes[b] not in applicable:
            return float("nan")
        total, n = 0.0, 0
        for f in v["keep"]:
            za = (fa[f] - v["medians"][f][classes[a]]) / v["scales"][f][classes[a]]
            zb = (fb[f] - v["medians"][f][classes[b]]) / v["scales"][f][classes[b]]
            if not (math.isfinite(za) and math.isfinite(zb)):
                continue
            total += (za - zb) ** 2
            n += 1
        return math.sqrt(total / n) if n else float("nan")

    group_dist = {}
    for view in GROUPS:
        mat = {a: {} for a in stocks}
        for i, a in enumerate(stocks):
            mat[a][a] = 0.0
            for b in stocks[i + 1 :]:
                d = apply_view(view, a, b, feats[a], feats[b])
                mat[a][b] = mat[b][a] = d
        group_dist[view] = mat

    combined = {a: {} for a in stocks}
    for i, a in enumerate(stocks):
        combined[a][a] = 0.0
        for b in stocks[i + 1 :]:
            vals = [
                group_dist[v][a][b] ** 2
                for v in GROUPS
                if math.isfinite(group_dist[v][a][b])
            ]
            d = math.sqrt(statistics.fmean(vals)) if vals else float("nan")
            combined[a][b] = combined[b][a] = d
    group_dist["combined"] = combined

    # Within-stock repeat variation across seeds
    repeat = {}
    for view in GROUPS:
        per_stock = []
        for s in stocks:
            v = views[view]
            if classes[s] not in v["applicable"]:
                continue
            dists = []
            for i, sa in enumerate(seeds):
                for sb in seeds[i + 1 :]:
                    d = apply_view(view, s, s, seed_feats[s][sa], seed_feats[s][sb])
                    if math.isfinite(d):
                        dists.append(d)
            if dists:
                per_stock.append(statistics.median(dists))
        repeat[view] = per_stock
    per_stock_combined = []
    for s in stocks:
        vals = []
        for i, sa in enumerate(seeds):
            for sb in seeds[i + 1 :]:
                gs = [
                    apply_view(v, s, s, seed_feats[s][sa], seed_feats[s][sb])
                    for v in GROUPS
                ]
                gs = [g * g for g in gs if math.isfinite(g)]
                if gs:
                    vals.append(math.sqrt(statistics.fmean(gs)))
        if vals:
            per_stock_combined.append(statistics.median(vals))
    repeat["combined"] = per_stock_combined

    summary_repeat = {
        v: {
            "median": statistics.median(x),
            "p90": sorted(x)[int(0.9 * (len(x) - 1))],
            "min": min(x),
            "max": max(x),
            "n": len(x),
        }
        for v, x in repeat.items()
    }

    # Pair table
    pair_rows = []
    for i, a in enumerate(stocks):
        for b in stocks[i + 1 :]:
            pair_rows.append(
                {
                    "a": a,
                    "b": b,
                    "class_a": classes[a],
                    "class_b": classes[b],
                    "same_class": classes[a] == classes[b],
                    "reference_a": refs[a],
                    "reference_b": refs[b],
                    "same_reference": refs[a] == refs[b],
                    **{
                        f"{v}_distance": group_dist[v][a][b]
                        for v in GROUPS + ["combined"]
                    },
                }
            )

    def write_matrix(name, mat):
        with (OUT / f"matrix-{name}.csv").open("w", encoding="utf-8", newline="") as fh:
            w = csv.writer(fh)
            w.writerow(["stock"] + stocks)
            for a in stocks:
                w.writerow(
                    [a]
                    + [
                        ("" if not math.isfinite(mat[a][b]) else f"{mat[a][b]:.6f}")
                        for b in stocks
                    ]
                )

    for name, mat in group_dist.items():
        write_matrix(name, mat)
    with (OUT / "pair-distances.csv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(pair_rows[0].keys()))
        w.writeheader()
        for row in pair_rows:
            w.writerow(
                {
                    k: (
                        ""
                        if isinstance(v, float) and not math.isfinite(v)
                        else (f"{v:.6f}" if isinstance(v, float) else v)
                    )
                    for k, v in row.items()
                }
            )

    lines = []
    lines.append(
        "# Catalogue comparison (generated by tools/validation/analyze_catalogue.py)"
    )
    lines.append("")
    lines.append(
        "57 stocks, 3 flat tones (sRGB 31/115/204), 3 seeds (35/1776/9001), 6000×720 px "
        "(6 µm pitch), Layered, RMS reference, dye clouds, halo=1, softness=0, 4000 dpi. "
        "Residuals are out − base in encoded 16-bit display code. Features are robustly "
        "standardized (median / 1.4826×MAD) within film class; features whose class scale is "
        "not above 1.5× the median within-stock seed standard deviation are flagged and "
        "dropped. Distances "
        "are RMS over z-scores within each group; combined = equal-weight RMS of the defined "
        "groups (colour only for pairs of colour stocks). This is a provisional 3-seed pass."
    )
    lines.append("")
    lines.append("## Feature groups")
    for view in GROUPS:
        v = views[view]
        n_total = len(sets[view][0])
        lines.append(
            f"- {view} ({', '.join(v['applicable'])}): kept {len(v['keep'])}/{n_total}"
        )
        if dropped[view]:
            lines.append(
                "  - flagged (class scale <= 1.5× median seed SD): "
                + ", ".join(f"{f} (seed SD {r:.4g})" for f, r, _ in dropped[view])
            )
    lines.append("")
    lines.append(
        "## Within-stock repeat variation across seeds (median / p90 of per-stock median pair distance, z units)"
    )
    lines.append("")
    lines.append("| View | median | p90 | min | max | stocks |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for v, s in summary_repeat.items():
        lines.append(
            f"| {v} | {s['median']:.4f} | {s['p90']:.4f} | {s['min']:.4f} | {s['max']:.4f} | {s['n']} |"
        )
    lines.append("")

    def fmt(r, view):
        d = r[f"{view}_distance"]
        if not math.isfinite(d):
            return f"{r['a']} ↔ {r['b']} — {view} n/a"
        noise = summary_repeat[view]["median"]
        return (
            f"{r['a']} ↔ {r['b']} — {view} {d:.3f} ({d / noise:.1f}× repeat median); "
            f"refs: `{r['reference_a']}` / `{r['reference_b']}`"
        )

    for view in ["combined"] + GROUPS:
        same = [
            r
            for r in pair_rows
            if r["same_class"] and math.isfinite(r[f"{view}_distance"])
        ]
        same.sort(key=lambda r: r[f"{view}_distance"])
        lines.append(f"## Nearest pairs within class — {view}")
        for r in same[:10]:
            lines.append(
                f"- {fmt(r, view)}" + ("" if view == "colour" else f" [{r['class_a']}]")
            )
        lines.append("")
        lines.append(f"## Most distant pairs within class — {view}")
        for r in same[-5:][::-1]:
            lines.append(
                f"- {fmt(r, view)}" + ("" if view == "colour" else f" [{r['class_a']}]")
            )
        lines.append("")

    cross = [
        r
        for r in pair_rows
        if (not r["same_class"]) and math.isfinite(r["texture_distance"])
    ]
    cross.sort(key=lambda r: r["texture_distance"])
    lines.append("## Nearest cross-class pairs — texture (B&W vs colour)")
    for r in cross[:6]:
        lines.append(f"- {fmt(r, 'texture')} ({r['class_a']} vs {r['class_b']})")
    lines.append("")

    thr = summary_repeat["combined"]["median"] * 2.0
    lines.append(
        f"## Flag: different active reference but similar combined texture "
        f"(combined distance < 2× repeat median = {thr:.3f})"
    )
    flagged = [
        r
        for r in sorted(pair_rows, key=lambda r: r["combined_distance"] or 1e9)
        if math.isfinite(r["combined_distance"])
        and not r["same_reference"]
        and r["combined_distance"] < thr
    ]
    for r in flagged[:25]:
        lines.append(f"- {fmt(r, 'combined')} [{r['class_a']} / {r['class_b']}]")
    if not flagged:
        lines.append("- none")
    lines.append("")
    lines.append(
        "## Flag: same active reference but large combined distance (top 12, same class)"
    )
    same_ref = [
        r
        for r in pair_rows
        if r["same_reference"]
        and r["same_class"]
        and math.isfinite(r["combined_distance"])
    ]
    for r in sorted(same_ref, key=lambda r: -r["combined_distance"])[:12]:
        lines.append(f"- {fmt(r, 'combined')} [{r['class_a']}]")
    lines.append("")
    lines.append("## Amplitude/reference grouping (Layered RMS, normal development)")
    by_ref = defaultdict(list)
    for s in stocks:
        by_ref[refs[s]].append(s)
    for ref, names in sorted(by_ref.items(), key=lambda kv: (-len(kv[1]), kv[0])):
        lines.append(f"- {ref}: {len(names)} — {', '.join(sorted(names))}")
    lines.append("")
    (OUT / "catalogue-comparison.md").write_text(
        "\n".join(lines) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT / 'catalogue-comparison.md'}")
    print(f"wrote pair-distances.csv and {len(group_dist)} matrices")


if __name__ == "__main__":
    main()
