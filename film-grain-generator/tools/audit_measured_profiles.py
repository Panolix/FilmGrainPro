#!/usr/bin/env python3
"""Print audit metrics for the three bundled grainifier scan profiles.

Read-only maintainer check. It compares scan_kernels.json with the condensed
source bins in measured_profiles.json, measures the 7x7 kernel approximation to
the source lag-1 autocorrelation, reports scanner-noise share by density and
summarises the per-roll/pass uncertainty in tools/scan_pass_uncertainty.json.
"""
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load(name):
    return json.loads((ROOT / name).read_text(encoding="utf-8"))


def kernel_lag1(taps):
    side = 7
    norm = sum(t * t for t in taps)
    x = sum(taps[r * side + c] * taps[r * side + c + 1] for r in range(side) for c in range(side - 1))
    y = sum(taps[r * side + c] * taps[(r + 1) * side + c] for r in range(side - 1) for c in range(side))
    return x / norm, y / norm, norm


def spatial_width(kernels):
    widths = []
    for bin_ in kernels:
        if not 0.25 <= bin_["d"] <= 2.25:
            continue
        x, y, norm = kernel_lag1(bin_["taps"])
        corr = (x + y) / 2
        if 0 < corr < 1:
            widths.append(1 / (2 * math.sqrt(-math.log(corr))))
    widths.sort()
    mid = len(widths) // 2
    median = (widths[mid - 1] + widths[mid]) / 2 if len(widths) % 2 == 0 else widths[mid]
    return median, widths


def main():
    profiles = load("measured_profiles.json")["scan_profiles"]
    kernels = load("scan_kernels.json")
    uncertainty = load("tools/scan_pass_uncertainty.json")

    for profile in profiles.values():
        pid = profile["id"]
        bins = {b["d_mid"]: b for b in profile["density_bins"]}
        kbins = kernels[pid]
        sigma_err = max(abs(b["sigma"] - bins[b["d"]]["sigma_grain_common"]) for b in kbins)
        lag_x = [abs(kernel_lag1(b["taps"])[0] - b["x"]) for b in kbins]
        lag_y = [abs(kernel_lag1(b["taps"])[1] - b["y"]) for b in kbins]
        interior = [b for b in kbins if 0.75 <= b["d"] <= 1.95]
        interior_err = max(
            max(abs(kernel_lag1(b["taps"])[0] - b["x"]), abs(kernel_lag1(b["taps"])[1] - b["y"]))
            for b in interior
        )
        norm_err = max(abs(kernel_lag1(b["taps"])[2] - 1) for b in kbins)
        width, widths = spatial_width(kbins)
        print(f"=== {pid} ({profile['stock']} EI {profile['exposure_index']})")
        print(f"frames={profile['n_frames']} bins={len(kbins)}/{len(bins)}")
        print(f"sigma max error (kernel vs measured_profiles)={sigma_err:.3g}")
        print(f"kernel norm^2 max error={norm_err:.3g}")
        print(
            "lag-1 correlation (kernel vs stored full-spectrum x/y): "
            f"max x={max(lag_x):.4f} max y={max(lag_y):.4f}; "
            f"interior 0.75-1.95 max={interior_err:.4f}"
        )
        print(
            f"effective spatial-width prior (D 0.25-2.25): median={width:.4f} cells "
            f"({len(widths)} bins), range={min(widths):.4f}-{max(widths):.4f}"
        )
        high = []
        for b in profile["density_bins"]:
            total = b["sigma_d"]
            scanner = b["sigma_scanner_g"]
            share = scanner / total if total else float("nan")
            if share > 0.5:
                high.append((b["d_mid"], share, b["sigma_grain_common"], total))
        if high:
            first = high[0]
            print(
                f"bins with scanner share >50%: {len(high)}/{len(profile['density_bins'])}, "
                f"starting D={first[0]:.2f} (share {first[1]:.1%}, common {first[2]:.5f}, total {first[3]:.5f}); "
                f"at last bin D={high[-1][0]:.2f} share={high[-1][1]:.1%}, common={high[-1][2]:.5f}"
            )
        else:
            print("bins with scanner share >50%: none")
        for d in (1.0, 1.05, 1.55, 2.25, 2.4, 2.55):
            if d not in bins and pid == "hp5-plus-ei1600-1pass" and d == 1.0:
                b0, b1 = bins[0.95], bins[1.05]
                common = (b0["sigma_grain_common"] + b1["sigma_grain_common"]) / 2
                print(f"  HP5 interpolated common at D=1.0: {common:.6f}")
            elif d in bins:
                b = bins[d]
                print(
                    f"  D={d:.2f}: total={b['sigma_d']:.5f} common={b['sigma_grain_common']:.5f} "
                    f"scanner={b['sigma_scanner_g']:.5f} scanner/total={b['sigma_scanner_g']/b['sigma_d']:.1%}"
                )

    print("\n=== Per-roll / pass uncertainty")
    for key, cmp in uncertainty["comparisons"].items():
        print(
            f"{key}: clean at D~1={cmp['single_pass_sigma_at_1_0']:.6f}, "
            f"mixed={cmp['mixed_pass_sigma_at_1_0']:.6f}, "
            f"per-pixel ratio={cmp['mixed_over_single_per_pixel_sigma']:.3f}, "
            f"aperture-invariant median ratio={cmp['mixed_over_single_aperture_invariant_median']:.4f}"
        )
        clean = cmp["single_pass_roll_sigma_d_at_1_0"]
        print(
            f"  clean roll sigma range={clean['min']:.4f}-{clean['max']:.4f} "
            f"median={clean['median']:.4f}; clean profile lies "
            f"{(cmp['single_pass_sigma_at_1_0'] / clean['median'] - 1) * 100:+.2f}% vs roll median"
        )
    blur = uncertainty["three_pass_registration_blur_um"]
    print(f"3-pass registration blur: x={blur['x']} um, y={blur['y']} um")


if __name__ == "__main__":
    main()
