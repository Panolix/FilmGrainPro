#!/usr/bin/env python3
"""Analyse the captured baseline artifacts in docs/research/validation/baseline/.

Reads the development sweep CSV, the all-stock diagnostic matrix and the
reference fingerprints, and writes concise machine-readable summaries plus a
human-readable report fragment. Read-only with respect to renderer data.

Usage (from film-grain-generator/):
    python tools/validation/analyze_baseline.py
"""

from __future__ import annotations

import csv
import math
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = REPO / "docs" / "research" / "validation" / "baseline"

STOCKS = ["CineStill BwXX", "Ilford HP5 Plus", "Kodak Tri-X 400", "Kodak Vision3 500T"]


def read_sweep():
    path = BASE / "development_sweep.csv"
    with path.open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    expected = 4 * 2 * 3 * 3 * 9
    if len(rows) != expected:
        raise SystemExit(f"expected {expected} sweep rows, found {len(rows)}")
    return rows


def sweep_transitions(rows):
    """Return per-replicate adjacent-stop transitions with ratios and reference switches."""
    groups = defaultdict(list)
    for r in rows:
        groups[(r["stock"], r["width"], r["gray8"], r["seed"])].append(r)
    out = []
    for key, rs in groups.items():
        rs.sort(key=lambda r: float(r["stops"]))
        for a, b in zip(rs, rs[1:]):
            sa, sb = float(a["sd16"]), float(b["sd16"])
            ratio = sb / sa if sa > 0 and sb > 0 else float("nan")
            out.append(
                {
                    "stock": key[0],
                    "width": int(key[1]),
                    "tone": int(key[2]),
                    "seed": int(key[3]),
                    "stops_from": float(a["stops"]),
                    "stops_to": float(b["stops"]),
                    "sd16_from": sa,
                    "sd16_to": sb,
                    "sd_ratio": ratio,
                    "log_sd_ratio": math.log(ratio) if ratio > 0 else float("nan"),
                    "rms48_from": float(a["virtual_rms48"]),
                    "rms48_to": float(b["virtual_rms48"]),
                    "rho_x_from": float(a["rho_x"]),
                    "rho_y_from": float(a["rho_y"]),
                    "reference_from": a["reference"],
                    "reference_to": b["reference"],
                    "reference_changed": a["reference"] != b["reference"],
                }
            )
    return out


def aggregate_transitions(transitions):
    """Collapse seeds: one row per stock x width x tone x transition."""
    groups = defaultdict(list)
    for t in transitions:
        groups[
            (t["stock"], t["width"], t["tone"], t["stops_from"], t["stops_to"])
        ].append(t)
    agg = []
    for key, ts in sorted(groups.items()):
        ratios = [t["sd_ratio"] for t in ts]
        agg.append(
            {
                "stock": key[0],
                "width": key[1],
                "tone": key[2],
                "stops_from": key[3],
                "stops_to": key[4],
                "n_seeds": len(ts),
                "ratio_mean": statistics.fmean(ratios),
                "ratio_min": min(ratios),
                "ratio_max": max(ratios),
                "rms48_from_mean": statistics.fmean(t["rms48_from"] for t in ts),
                "rms48_to_mean": statistics.fmean(t["rms48_to"] for t in ts),
                "reference_from": ts[0]["reference_from"],
                "reference_to": ts[0]["reference_to"],
                "reference_changed": any(t["reference_changed"] for t in ts),
            }
        )
    return agg


def write_transition_csvs(raw, agg):
    with (BASE / "sweep_transitions.csv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(raw[0].keys()))
        w.writeheader()
        w.writerows(raw)
    with (BASE / "sweep_transition_summary.csv").open(
        "w", encoding="utf-8", newline=""
    ) as fh:
        w = csv.DictWriter(fh, fieldnames=list(agg[0].keys()))
        w.writeheader()
        w.writerows(agg)


def transition_report(agg):
    lines = []
    lines.append(
        "### Adjacent-stop transitions ranked by mean |log SD16 ratio| (across seeds)"
    )
    lines.append("")
    lines.append(
        "| Stock | Width | Tone | Stops | SD16 ratio (mean, range over 3 seeds) | virtual 48 um RMS | Reference switch |"
    )
    lines.append("|---|---:|---:|---|---|---|---|")
    ranked = sorted(agg, key=lambda r: -abs(math.log(max(r["ratio_mean"], 1e-12))))
    for r in ranked[:30]:
        switch = (
            f"{r['reference_from']} -> {r['reference_to']}"
            if r["reference_changed"]
            else ""
        )
        lines.append(
            f"| {r['stock']} | {r['width']} | {r['tone']} | {r['stops_from']:g} -> {r['stops_to']:g} "
            f"| {r['ratio_mean']:.3f} ({r['ratio_min']:.3f}-{r['ratio_max']:.3f}) "
            f"| {r['rms48_from_mean']:.2f} -> {r['rms48_to_mean']:.2f} | {switch} |"
        )
    lines.append("")
    lines.append("### Reference changes in the sweep")
    changes = [r for r in agg if r["reference_changed"]]
    for r in changes:
        lines.append(
            f"- {r['stock']} {r['stops_from']:g} -> {r['stops_to']:g} (width {r['width']}, tone {r['tone']}): "
            f"`{r['reference_from']}` -> `{r['reference_to']}`"
        )
    if not changes:
        lines.append("- none")
    lines.append("")
    return "\n".join(lines)


def trace_report(rows):
    """Full sd16 traces per stock x tone at capture width 5669 (3000 is in the CSV)."""
    lines = []
    lines.append(
        "### Full SD16 traces (mean +/- half-range over 3 seeds) at width 5669"
    )
    lines.append("")
    lines.append("| Stock | Tone | -2 | -1.5 | -1 | -0.5 | 0 | +0.5 | +1 | +1.5 | +2 |")
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    stops = [-2, -1.5, -1, -0.5, 0, 0.5, 1, 1.5, 2]
    for stock in STOCKS:
        for tone in (64, 119, 192):
            cells = []
            for s in stops:
                vals = [
                    float(r["sd16"])
                    for r in rows
                    if r["stock"] == stock
                    and r["width"] == "5669"
                    and r["gray8"] == str(tone)
                    and abs(float(r["stops"]) - s) < 1e-6
                ]
                m = statistics.fmean(vals)
                half = (max(vals) - min(vals)) / 2
                cells.append(f"{m:.0f}+/-{half:.0f}" if half > 0.5 else f"{m:.0f}")
            lines.append(f"| {stock} | {tone} | " + " | ".join(cells) + " |")
    lines.append("")
    return lines


def matrix_report():
    with (BASE / "matrix.csv").open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    if len(rows) != 171:
        raise SystemExit(f"expected 171 matrix rows, found {len(rows)}")
    lines = []
    lines.append(
        f"### Diagnostic matrix: {len(rows)} rows, {len(rows) // 3} stocks x 3 tones"
    )
    lines.append("")
    for tone in ("31", "115", "204"):
        sub = [r for r in rows if r["tone"] == tone]
        sd = [float(r["sd8_green"]) for r in sub]
        cx = [float(r["corr_x"]) for r in sub]
        cy = [float(r["corr_y"]) for r in sub]
        sk = [float(r["skew"]) for r in sub]
        zero = [r["stock"] for r in sub if float(r["sd8_green"]) <= 0]
        lines.append(
            f"- tone {tone}: sd8_green range {min(sd):.4f}-{max(sd):.4f}; "
            f"corr_x range {min(cx):.4f}-{max(cx):.4f}; corr_y {min(cy):.4f}-{max(cy):.4f}; "
            f"skew {min(sk):.4f}-{max(sk):.4f}; zero-SD stocks: {', '.join(zero) or 'none'}"
        )
    lines.append("")
    lines.append(
        "Largest and smallest midtone (tone 115) SD and neighbour correlations:"
    )
    mid = sorted(
        (r for r in rows if r["tone"] == "115"), key=lambda r: -float(r["sd8_green"])
    )
    for r in mid[:6] + mid[-6:]:
        lines.append(
            f"- {r['stock']}: sd8={float(r['sd8_green']):.3f}, corr_x={float(r['corr_x']):.3f}, "
            f"corr_y={float(r['corr_y']):.3f}, skew={float(r['skew']):.3f} ({r['type']}, {r['morphology']})"
        )
    lines.append("")
    for tone in ("31", "115", "204"):
        sub = [r for r in rows if r["tone"] == tone]
        seen = defaultdict(list)
        for r in sub:
            key = (r["sd8_green"], r["corr_x"], r["corr_y"], r["skew"])
            seen[key].append(r["stock"])
        dupes = [v for v in seen.values() if len(v) > 1]
        if dupes:
            lines.append(
                f"- tone {tone}: identical statistic tuples: "
                + "; ".join(", ".join(d) for d in dupes)
            )
    lines.append("")
    return "\n".join(lines)


def fingerprints_report():
    lines = (
        (BASE / "reference_fingerprints.txt").read_text(encoding="utf-8").splitlines()
    )
    entries = []
    for line in lines:
        if not line.startswith("reference "):
            continue
        rest = line[len("reference ") :]
        name, push, digest = rest.rsplit(" ", 2)
        entries.append((name, push, digest))
    stocks = sorted({e[0] for e in entries})
    lines_out = [
        f"### Reference fingerprints: {len(entries)} hashes ({len(stocks)} stocks x development 0/+2, Classic)",
        "",
        "First five and last five (full list in `baseline/reference_fingerprints.txt`):",
        "",
    ]
    for name, push, h in entries[:5] + entries[-5:]:
        lines_out.append(f"- {name} @ {push}: `{h}`")
    return "\n".join(lines_out)


def main():
    rows = read_sweep()
    raw = sweep_transitions(rows)
    agg = aggregate_transitions(raw)
    write_transition_csvs(raw, agg)
    report = "\n".join(
        [
            "# Baseline analysis (generated by tools/validation/analyze_baseline.py)",
            "",
            transition_report(agg),
            "\n".join(trace_report(rows)),
            "",
            matrix_report(),
            fingerprints_report(),
            "",
        ]
    )
    (BASE / "analysis.md").write_text(report, encoding="utf-8")
    print(f"wrote {BASE / 'analysis.md'}")
    print(f"wrote {BASE / 'sweep_transitions.csv'} ({len(raw)} rows)")
    print(f"wrote {BASE / 'sweep_transition_summary.csv'} ({len(agg)} rows)")


if __name__ == "__main__":
    main()
