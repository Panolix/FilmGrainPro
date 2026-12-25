#!/usr/bin/env python3
"""Validate the bundled 7x7 grain kernels against full 32x32 measured NPS and
propagate measurement uncertainties with Monte Carlo / Sobol sensitivity.

Maintainer-only analysis (not run by the app). Requires the pinned grainifier
profiles from
    https://github.com/grainifier/grainifier/tree/671c52f5c674bd7bfe19473f1dfe1f1f37292e91/grainifier/profiles
(Zenodo dataset DOI 10.5281/zenodo.22170495, CC BY 4.0). Pass --profiles-dir.

Outputs an inspectable JSON report (default tools/spectral_validation.json) and
prints a compact summary. No application data files are modified.
"""

from __future__ import annotations

import argparse
import json
import math
import os

import numpy as np
from scipy.optimize import minimize
from scipy.stats import norm, qmc

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
DEFAULT_OUTPUT = os.path.join(HERE, "spectral_validation.json")
PINNED_COMMIT = "671c52f5c674bd7bfe19473f1dfe1f1f37292e91"
PROFILES = (
    "hp5-plus-ei1600-1pass",
    "bwxx-1pass",
    "bwxx-push2",
    "hp5-plus-ei1600",
    "bwxx",
)
BUNDLED = ("hp5-plus-ei1600-1pass", "bwxx-1pass", "bwxx-push2")
N = 32
PITCH_UM = 6.35
APERTURE_DIAMETER_UM = 48.0
APERTURE_RADIUS_PX = (APERTURE_DIAMETER_UM / 2.0) / PITCH_UM
SIZES = (5, 7, 9, 11, 13, 15, 21, 31)
BANDS = ((0.5, 4.0), (4.0, 8.0), (8.0, 12.0), (12.0, 16.0))


# ---------------------------------------------------------------------------
# Spectrum and kernel helpers
# ---------------------------------------------------------------------------
def half_to_full(half):
    """rfft2 half spectrum -> full 32x32 spectrum.

    rfft2 keeps all ky rows but only kx >= 0. Hermitian symmetry requires
    F(ky, -kx) = conj(F(-ky, kx)); for a real (power) half spectrum this is
    F_full[ky, N-kx] = half[(-ky) % N, kx], not half[ky, kx].
    """
    h = np.asarray(half, dtype=float)
    full = np.zeros((N, N))
    full[:, : N // 2 + 1] = h
    for y in range(N):
        for x in range(1, N // 2):
            full[y, N - x] = h[(-y) % N, x]
    return full


def normalized_full_kernel(psd):
    c = np.fft.ifft2(np.sqrt(psd)).real
    return c / np.sqrt(np.sum(c * c))


def truncate_kernel(full_kernel, n):
    """Central n x n truncation of the zero-phase correlation kernel."""
    c = np.fft.fftshift(full_kernel)
    m = N // 2
    r = n // 2
    crop = c[m - r : m + r + 1, m - r : m + r + 1]
    energy = float(np.sum(crop * crop))
    k = np.zeros((N, N))
    k[m - r : m + r + 1, m - r : m + r + 1] = (
        crop / math.sqrt(energy) if energy > 0 else 0.0
    )
    return k, energy


def psd_shape(kernel):
    f = np.fft.fft2(kernel)
    s = f.real * f.real + f.imag * f.imag
    return s / s.mean()


def autocorr_lag1_from_shape(shape):
    ac = np.fft.ifft2(shape).real
    ac /= ac[0, 0]
    return float(ac[0, 1]), float(ac[1, 0])


def radial_bands(shape):
    k = np.fft.fftfreq(N) * N
    r = np.sqrt(k[:, None] ** 2 + k[None, :] ** 2)
    total = shape.sum()
    return [float(shape[(r >= a) & (r < b)].sum() / total) for a, b in BANDS]


def shape_metrics(model_shape, target_shape):
    diff = model_shape - target_shape
    rel_l2 = float(np.linalg.norm(diff) / np.linalg.norm(target_shape))
    mask = np.ones((N, N), dtype=bool)
    mask[0, 0] = False
    ratio = np.maximum(model_shape[mask], 1e-12) / target_shape[mask]
    log_rms = float(
        np.sqrt(
            np.sum(target_shape[mask] * np.log(ratio) ** 2) / np.sum(target_shape[mask])
        )
    )
    lx, ly = autocorr_lag1_from_shape(model_shape)
    tx, ty = autocorr_lag1_from_shape(target_shape)
    fb_s = radial_bands(model_shape)
    fb_t = radial_bands(target_shape)
    return {
        "rel_l2": rel_l2,
        "weighted_log_rms": log_rms,
        "lag1_x": lx,
        "lag1_y": ly,
        "target_lag1_x": tx,
        "target_lag1_y": ty,
        "anisotropy_y_over_x": ly / lx if abs(lx) > 1e-9 else float("nan"),
        "target_anisotropy_y_over_x": ty / tx if abs(tx) > 1e-9 else float("nan"),
        "band_fractions": fb_s,
        "target_band_fractions": fb_t,
        "band_abs_error": [abs(a - b) for a, b in zip(fb_s, fb_t)],
    }


def median(values):
    return float(np.median(values)) if len(values) else float("nan")


def pct(values, q):
    return float(np.percentile(values, q)) if len(values) else float("nan")


# ---------------------------------------------------------------------------
# Aperture gain (same definition as simulation.rs aperture_gain)
# ---------------------------------------------------------------------------
def aperture_hits():
    radius = APERTURE_RADIUS_PX
    quad = 16
    reach = int(math.ceil(radius))
    hits = {}
    area = 0
    for y in range(-reach, reach + 1):
        for x in range(-reach, reach + 1):
            n = 0
            for sy in range(quad):
                v = y + (sy + 0.5) / quad - 0.5
                for sx in range(quad):
                    u = x + (sx + 0.5) / quad - 0.5
                    if u * u + v * v <= radius * radius:
                        n += 1
            if n:
                hits[(y, x)] = n
                area += n
    return hits, area


HITS, HIT_AREA = aperture_hits()


def aperture_gain(kernel, center):
    """RMS gain of a unit-energy discrete kernel through a 48 um circular aperture."""
    n = kernel.shape[0]
    m = center
    reach = int(math.ceil(APERTURE_RADIUS_PX))
    offset = n // 2 + reach
    size = 2 * offset + 1
    comb = np.zeros((size, size))
    for i in range(n):
        for j in range(n):
            a = kernel[i, j]
            if a == 0.0:
                continue
            dy, dx = i - m, j - m
            for (hy, hx), h in HITS.items():
                comb[offset + dy - hy, offset + dx - hx] += a * h
    return float(math.sqrt(float(np.sum(comb * comb))) / HIT_AREA)


GAUSS_GAIN_CACHE = {}


def gauss_kernel_gain(rho_x, rho_y, half=20):
    key = (round(float(rho_x), 6), round(float(rho_y), 6), half)
    if key in GAUSS_GAIN_CACHE:
        return GAUSS_GAIN_CACHE[key]
    sx = 1.0 / math.sqrt(-2.0 * math.log(min(max(rho_x, 1e-4), 0.999)))
    sy = 1.0 / math.sqrt(-2.0 * math.log(min(max(rho_y, 1e-4), 0.999)))
    off = np.arange(-half, half + 1)
    k = np.exp(
        -(off[:, None] ** 2) / (2.0 * sy * sy) - (off[None, :] ** 2) / (2.0 * sx * sx)
    )
    k /= math.sqrt(float(np.sum(k * k)))
    g = aperture_gain(k, half)
    GAUSS_GAIN_CACHE[key] = (g, sx, sy)
    return g, sx, sy


# ---------------------------------------------------------------------------
# Parametric PSD models
# ---------------------------------------------------------------------------
FREQ = np.fft.fftfreq(N)
FX = FREQ[None, :]
FY = FREQ[:, None]
F2 = FX * FX + FY * FY


def gaussian_shape(params):
    sx, sy = math.exp(params[0]), math.exp(params[1])
    s = np.exp(-2.0 * math.pi**2 * (sx * sx * FX * FX + sy * sy * FY * FY))
    return s / s.mean()


def ar1_shape(params):
    rx = 1.0 / (1.0 + math.exp(-params[0]))
    ry = 1.0 / (1.0 + math.exp(-params[1]))
    wx = 2.0 * math.pi * FX
    wy = 2.0 * math.pi * FY
    sx = (1.0 - rx * rx) / (1.0 - 2.0 * rx * np.cos(wx) + rx * rx)
    sy = (1.0 - ry * ry) / (1.0 - 2.0 * ry * np.cos(wy) + ry * ry)
    s = sx * sy
    return s / s.mean()


def fit_parametric(target, kind):
    tx, ty = autocorr_lag1_from_shape(target)
    sx0 = 1.0 / math.sqrt(max(-2.0 * math.log(min(max(tx, 0.05), 0.95)), 0.05))
    sy0 = 1.0 / math.sqrt(max(-2.0 * math.log(min(max(ty, 0.05), 0.95)), 0.05))
    if kind == "gaussian":
        f = gaussian_shape
        x0 = [math.log(sx0), math.log(sy0)]
        bounds = [(-2.0, 2.5), (-2.0, 2.5)]
    else:
        f = ar1_shape
        lx = math.log(min(max(tx, 0.02), 0.98) / (1.0 - min(max(tx, 0.02), 0.98)))
        ly = math.log(min(max(ty, 0.02), 0.98) / (1.0 - min(max(ty, 0.02), 0.98)))
        x0 = [lx, ly]
        bounds = [(-6.0, 6.0), (-6.0, 6.0)]

    def obj(p):
        s = f(p)
        return float(np.sum((s - target) ** 2) / np.sum(target**2))

    r = minimize(
        obj,
        x0,
        method="L-BFGS-B",
        bounds=bounds,
        options={"maxiter": 120, "ftol": 1e-10},
    )
    rel = math.sqrt(max(float(r.fun), 0.0))
    return rel, [float(v) for v in r.x]


# ---------------------------------------------------------------------------
# Per-profile spectral validation
# ---------------------------------------------------------------------------
def bins_meta(profile):
    out = []
    for idx, spec in zip(
        profile["nps_green"]["bins_with_data"], profile["nps_green"]["spectra"]
    ):
        b = profile["per_bin"][idx]
        if b["n_sel"] < 20 or not b.get("sigma_grain_common"):
            continue
        out.append((idx, b, spec))
    return out


def validate_profile(name, profile, bundled_kernels):
    items = bins_meta(profile)
    rows = []
    for idx, b, spec in items:
        psd = half_to_full(spec)
        target = psd / psd.mean()
        full = normalized_full_kernel(psd)
        row = {
            "d": float(b["d_mid"]),
            "n_sel": int(b["n_sel"]),
            "sigma_common": float(b["sigma_grain_common"]),
        }
        for n in SIZES:
            k, energy = truncate_kernel(full, n)
            shape = psd_shape(k)
            m = shape_metrics(shape, target)
            m["energy_capture"] = energy
            m["taps"] = n * n
            row[n] = m
        # Reference full 32x32 (exact measured spectrum).
        row["full"] = shape_metrics(target, target)
        # Parametric fits.
        row["gaussian_rel_l2"], row["gaussian_params"] = fit_parametric(
            target, "gaussian"
        )
        row["ar1_rel_l2"], row["ar1_params"] = fit_parametric(target, "ar1")
        # Keep targets/kernels only in memory for holdout calculations.
        row["_target"] = target
        row["_kernels"] = {n: truncate_kernel(full, n)[0] for n in (7, 9, 11)}
        rows.append(row)

    interior = [r for r in rows if 0.25 <= r["d"] <= 2.25]

    def agg(subset, n):
        rel = [r[n]["rel_l2"] for r in subset]
        logr = [r[n]["weighted_log_rms"] for r in subset]
        energy = [r[n]["energy_capture"] for r in subset]
        lag_err = [
            math.hypot(
                r[n]["lag1_x"] - r[n]["target_lag1_x"],
                r[n]["lag1_y"] - r[n]["target_lag1_y"],
            )
            for r in subset
        ]
        band_err = [max(r[n]["band_abs_error"]) for r in subset]
        return {
            "bins": len(subset),
            "rel_l2_median": median(rel),
            "rel_l2_mean": float(np.mean(rel)),
            "rel_l2_p95": pct(rel, 95),
            "rel_l2_max": float(np.max(rel)),
            "log_rms_median": median(logr),
            "energy_capture_median": median(energy),
            "energy_capture_min": float(np.min(energy)),
            "lag1_error_median": median(lag_err),
            "lag1_error_max": float(np.max(lag_err)),
            "band_max_abs_error_median": median(band_err),
        }

    summary = {
        "profile": name,
        "stock": profile["stock"],
        "exposure_index": profile["exposure_index"],
        "n_frames": profile["n_frames"],
        "n_bins_usable": len(rows),
        "d_range": [rows[0]["d"], rows[-1]["d"]],
        "sizes_all_bins": {str(n): agg(rows, n) for n in SIZES},
        "sizes_interior_d_0.25_2.25": {str(n): agg(interior, n) for n in SIZES},
        "parametric_all_bins": {
            "gaussian_rel_l2_median": median([r["gaussian_rel_l2"] for r in rows]),
            "gaussian_rel_l2_interior_median": median(
                [r["gaussian_rel_l2"] for r in interior]
            ),
            "ar1_rel_l2_median": median([r["ar1_rel_l2"] for r in rows]),
            "ar1_rel_l2_interior_median": median([r["ar1_rel_l2"] for r in interior]),
        },
    }

    # Density-holdout validation of 7x7/9x9/11x11 kernel shapes:
    # held-out bin predicted from nearest other density bin, or linear blend of
    # the bracketing density bins (as the renderer does when interpolating taps).
    dense = sorted(rows, key=lambda r: r["d"])
    loo = {str(n): {"nearest": [], "linear": [], "same": []} for n in (7, 9, 11)}
    for i, r in enumerate(dense):
        if not (0.25 <= r["d"] <= 2.25):
            continue
        # bracketing held-out bins
        left = dense[i - 1] if i > 0 else None
        right = dense[i + 1] if i + 1 < len(dense) else None
        neighbors = [x for x in (left, right) if x is not None]
        nearest = min(neighbors, key=lambda x: abs(x["d"] - r["d"]))
        for n in (7, 9, 11):
            same = r[n]["rel_l2"]
            km = psd_shape(nearest["_kernels"][n])
            em = shape_metrics(km, r["_target"])
            lin_err = same
            if left is not None and right is not None:
                t = (r["d"] - left["d"]) / (right["d"] - left["d"])
                k_interp = (1.0 - t) * left["_kernels"][n] + t * right["_kernels"][n]
                k_interp /= math.sqrt(float(np.sum(k_interp * k_interp)))
                lin_err = shape_metrics(psd_shape(k_interp), r["_target"])["rel_l2"]
            loo[str(n)]["same"].append(same)
            loo[str(n)]["nearest"].append(em["rel_l2"])
            loo[str(n)]["linear"].append(lin_err)
    summary["density_holdout_interior"] = {
        n: {
            "same_bin_median": median(v["same"]),
            "nearest_other_density_median": median(v["nearest"]),
            "linear_between_adjacent_median": median(v["linear"]),
        }
        for n, v in loo.items()
    }

    # Per-roll check at D ~ 1.0 using the lightweight profile's per-roll summaries.
    anchor_idx = min(range(len(items)), key=lambda i: abs(items[i][1]["d_mid"] - 1.0))
    _, anchor_b, anchor_spec = items[anchor_idx]
    psd = half_to_full(anchor_spec)
    target = psd / psd.mean()
    full = normalized_full_kernel(psd)
    k7, _ = truncate_kernel(full, 7)
    roll_data = profile.get("per_roll", {})
    obs_x, obs_y, obs_sigma = [], [], []
    for roll in roll_data.values():
        lag = roll.get("autocorr_lag1_xy@1.0")
        if lag and len(lag) == 2:
            obs_x.append(float(lag[0]))
            obs_y.append(float(lag[1]))
        if "sigma_d@1.0" in roll:
            obs_sigma.append(float(roll["sigma_d@1.0"]))
    if obs_x:
        xt, yt = autocorr_lag1_from_shape(target)
        x7, y7 = autocorr_lag1_from_shape(psd_shape(k7))
        rmse_x = float(np.sqrt(np.mean((np.array(obs_x) - xt) ** 2)))
        rmse_y = float(np.sqrt(np.mean((np.array(obs_y) - yt) ** 2)))
        rmse7_x = float(np.sqrt(np.mean((np.array(obs_x) - x7) ** 2)))
        rmse7_y = float(np.sqrt(np.mean((np.array(obs_y) - y7) ** 2)))
        summary["roll_check_at_D1"] = {
            "anchor_bin_d": float(anchor_b["d_mid"]),
            "n_rolls": len(obs_x),
            "per_roll_lag1_x": obs_x,
            "per_roll_lag1_y": obs_y,
            "full_psd_lag1_x": xt,
            "full_psd_lag1_y": yt,
            "kernel7_lag1_x": x7,
            "kernel7_lag1_y": y7,
            "rmse_to_per_roll_full_x": rmse_x,
            "rmse_to_per_roll_full_y": rmse_y,
            "rmse_to_per_roll_7x7_x": rmse7_x,
            "rmse_to_per_roll_7x7_y": rmse7_y,
            "per_roll_sigma_d_at_1": obs_sigma,
            "sigma_log_sd": float(np.std(np.log(obs_sigma), ddof=1))
            if len(obs_sigma) > 1
            else None,
            "sigma_cv": float(np.std(obs_sigma, ddof=1) / np.mean(obs_sigma))
            if len(obs_sigma) > 1
            else None,
        }
    else:
        summary["roll_check_at_D1"] = {"n_rolls": 0}

    # Bundled kernel match check.
    if name in bundled_kernels:
        bundled = bundled_kernels[name]
        match_rows = []
        for row, item in zip(rows, items):
            _, b, _spec = item
            # build_scan_kernels keeps every usable bin in density order.
            cand = [
                x for x in bundled if abs(x["d"] - round(float(b["d_mid"]), 3)) < 1e-6
            ]
            if not cand:
                continue
            k7 = row["_kernels"][7]
            kt = np.array(cand[0]["taps"]).reshape(7, 7)
            # truncate_kernel stores its n x n crop at the shifted central
            # position (N/2 is the zero-lag tap); compare that crop directly.
            center = k7[N // 2 - 3 : N // 2 + 4, N // 2 - 3 : N // 2 + 4]
            match_rows.append(float(np.max(np.abs(center - kt))))
        summary["bundled_taps_max_abs_diff"] = max(match_rows) if match_rows else None
        summary["bundled_bins_matched"] = len(match_rows)

    return summary, rows


# ---------------------------------------------------------------------------
# Monte Carlo and Sobol uncertainty propagation
# ---------------------------------------------------------------------------
FACTOR_NAMES = [
    "per_roll_amplitude",
    "per_roll_width_x",
    "per_roll_width_y",
    "scanner_noise_fraction",
    "anchor_density_position",
    "kernel_tail_7x7_to_32x32",
]


def sobol_indices(evaluate, k, n=8192, seed=20261225):
    sampler = qmc.Sobol(d=2 * k, scramble=True, seed=seed)
    base = sampler.random(n)
    a = base[:, :k]
    b = base[:, k:]
    f_a = evaluate(a)
    f_b = evaluate(b)
    mean = float(np.mean(np.concatenate([f_a, f_b])))
    total = np.concatenate([f_a, f_b])
    var = float(np.var(total))
    s1, st = [], []
    for i in range(k):
        ab = a.copy()
        ab[:, i] = b[:, i]
        f_ab = evaluate(ab)
        s1.append(float(np.mean(f_b * (f_ab - f_a)) / var) if var > 0 else 0.0)
        st.append(float(0.5 * np.mean((f_a - f_ab) ** 2) / var) if var > 0 else 0.0)
    return {
        "n_base": n,
        "mean": mean,
        "sd": math.sqrt(var),
        "first_order": dict(zip(FACTOR_NAMES[:k], s1)),
        "total_order": dict(zip(FACTOR_NAMES[:k], st)),
        "first_order_sum": float(sum(s1)),
    }


def monte_carlo_profile(name, profile, roll_prior_profile=None):
    items = bins_meta(profile)
    anchors = [
        (idx, b, spec)
        for idx, b, spec in items
        if 0.85 - 1e-6 <= b["d_mid"] <= 1.15 + 1e-6
    ]
    if len(anchors) < 2:
        raise RuntimeError(f"{name}: not enough anchor density bins")
    d_b = np.array([b["d_mid"] for _, b, _ in anchors])
    sig_d_b = np.array([b["sigma_d"] for _, b, _ in anchors])
    sig_common_b = np.array([b["sigma_grain_common"] for _, b, _ in anchors])
    scanner_b = np.array([b.get("sigma_scanner_g") or 0.0 for _, b, _ in anchors])
    rho_x_b = np.array([b["autocorr_x"][1] for _, b, _ in anchors])
    rho_y_b = np.array([b["autocorr_y"][1] for _, b, _ in anchors])
    g7_b, gfull_b = [], []
    for _, b, spec in anchors:
        psd = half_to_full(spec)
        full = normalized_full_kernel(psd)
        k7, _ = truncate_kernel(full, 7)
        g7_b.append(aperture_gain(k7, N // 2))
        gfull_b.append(aperture_gain(np.fft.fftshift(full), N // 2))
    g7_b = np.array(g7_b)
    gfull_b = np.array(gfull_b)

    # Roll spread from per_roll summaries at D=1.0.
    rolls = profile.get("per_roll", {})
    sig_rolls, lagx_rolls, lagy_rolls = [], [], []
    for roll in rolls.values():
        if "sigma_d@1.0" in roll:
            sig_rolls.append(float(roll["sigma_d@1.0"]))
        lag = roll.get("autocorr_lag1_xy@1.0")
        if lag and len(lag) == 2:
            lagx_rolls.append(float(lag[0]))
            lagy_rolls.append(float(lag[1]))
    prior_note = None

    def log_width_sd(lag_values):
        if len(lag_values) < 2:
            return None
        vals = []
        for r in lag_values:
            r = min(max(r, 0.05), 0.95)
            vals.append(-0.5 * math.log(-2.0 * math.log(r)))
        return float(np.std(vals, ddof=1))

    sigma_log_sd = (
        float(np.std(np.log(sig_rolls), ddof=1)) if len(sig_rolls) > 1 else None
    )
    width_x_sd = log_width_sd(lagx_rolls)
    width_y_sd = log_width_sd(lagy_rolls)
    if roll_prior_profile is not None:
        prior = roll_prior_profile.get("per_roll", {})
        p_sig, p_lx, p_ly = [], [], []
        for roll in prior.values():
            if "sigma_d@1.0" in roll:
                p_sig.append(float(roll["sigma_d@1.0"]))
            lag = roll.get("autocorr_lag1_xy@1.0")
            if lag and len(lag) == 2:
                p_lx.append(float(lag[0]))
                p_ly.append(float(lag[1]))
        if sigma_log_sd is None and len(p_sig) > 1:
            sigma_log_sd = float(np.std(np.log(p_sig), ddof=1))
            prior_note = (
                "roll spread prior from bwxx-1pass (profile has one measured roll)"
            )
        if width_x_sd is None and len(p_lx) > 1:
            width_x_sd = log_width_sd(p_lx)
            prior_note = (
                "roll spread prior from bwxx-1pass (profile has one measured roll)"
            )
        if width_y_sd is None and len(p_ly) > 1:
            width_y_sd = log_width_sd(p_ly)
            prior_note = (
                "roll spread prior from bwxx-1pass (profile has one measured roll)"
            )
    sigma_log_sd = sigma_log_sd or 0.0
    width_x_sd = width_x_sd or 0.0
    width_y_sd = width_y_sd or 0.0

    # Mean lag-1 at D~1.0 from per-roll observations (fallback to profile bins).
    rho_x0 = float(np.mean(lagx_rolls)) if lagx_rolls else float(np.mean(rho_x_b))
    rho_y0 = float(np.mean(lagy_rolls)) if lagy_rolls else float(np.mean(rho_y_b))
    _, sx0, sy0 = gauss_kernel_gain(rho_x0, rho_y0)
    # Linearised log sensitivities of aperture gain to log width (Gaussian proxy).
    dlog = 0.05

    # Scale correlation lengths directly: rho' = exp(-1/(2*(sig*(1+d))^2)).
    def gauss_at(sx, sy):
        off = np.arange(-20, 21)
        k = np.exp(
            -(off[:, None] ** 2) / (2.0 * sy * sy)
            - (off[None, :] ** 2) / (2.0 * sx * sx)
        )
        k /= math.sqrt(float(np.sum(k * k)))
        return aperture_gain(k, 20)

    gx_p = gauss_at(sx0 * (1 + dlog), sy0)
    gx_m = gauss_at(sx0 * (1 - dlog), sy0)
    gy_p = gauss_at(sx0, sy0 * (1 + dlog))
    gy_m = gauss_at(sx0, sy0 * (1 - dlog))
    a_x = (math.log(gx_p) - math.log(gx_m)) / (2 * dlog)
    a_y = (math.log(gy_p) - math.log(gy_m)) / (2 * dlog)

    def evaluate(u):
        u = np.atleast_2d(u)
        m = u.shape[0]
        z = norm.ppf(np.clip(u, 1e-6, 1 - 1e-6))
        roll_amp = np.exp(sigma_log_sd * z[:, 0])
        width_x = np.exp(width_x_sd * z[:, 1])
        width_y = np.exp(width_y_sd * z[:, 2])
        f_sc = 0.5 + 1.0 * u[:, 3]
        d_anchor = 0.85 + 0.3 * u[:, 4]
        tail = u[:, 5]
        sig_total = np.interp(d_anchor, d_b, sig_d_b)
        scanner = np.interp(d_anchor, d_b, scanner_b)
        sig_grain = np.sqrt(
            np.maximum(sig_total * sig_total - (f_sc * scanner) ** 2, 1e-12)
        )
        g7 = np.interp(d_anchor, d_b, g7_b)
        gfull = np.interp(d_anchor, d_b, gfull_b)
        g_meas = g7 + tail * (gfull - g7)
        # Gaussian surrogate width sensitivity; normalised at base widths.
        g_width = np.exp(a_x * np.log(width_x) + a_y * np.log(width_y))
        return 1000.0 * sig_grain * roll_amp * g_meas * g_width

    nominal = {
        "anchor_density": 1.0,
        "sigma_common_at_1": float(np.interp(1.0, d_b, sig_common_b)),
        "sigma_total_at_1": float(np.interp(1.0, d_b, sig_d_b)),
        "scanner_at_1": float(np.interp(1.0, d_b, scanner_b)),
        "g_7x7_at_1": float(np.interp(1.0, d_b, g7_b)),
        "g_full_at_1": float(np.interp(1.0, d_b, gfull_b)),
        "rms48_7x7": float(
            1000.0 * np.interp(1.0, d_b, sig_common_b) * np.interp(1.0, d_b, g7_b)
        ),
        "rms48_full": float(
            1000.0 * np.interp(1.0, d_b, sig_common_b) * np.interp(1.0, d_b, gfull_b)
        ),
        "truncation_bias_percent": float(
            100.0 * (np.interp(1.0, d_b, g7_b) / np.interp(1.0, d_b, gfull_b) - 1.0)
        ),
    }

    sobol = sobol_indices(evaluate, len(FACTOR_NAMES), n=8192)
    # Independent MC sample for quantiles (Saltelli base already supplies 2*8192).
    rng = np.random.default_rng(20261225)
    mc_u = rng.random((32768, len(FACTOR_NAMES)))
    mc_y = evaluate(mc_u)
    k = len(FACTOR_NAMES)
    return {
        "profile": name,
        "nominal": nominal,
        "factors": {
            "per_roll_amplitude_log_sd": sigma_log_sd,
            "per_roll_width_x_log_sd": width_x_sd,
            "per_roll_width_y_log_sd": width_y_sd,
            "scanner_noise_fraction_range": [0.5, 1.5],
            "anchor_density_range": [0.85, 1.15],
            "kernel_tail_range": [0.0, 1.0],
            "lag1_x_at_1": rho_x0,
            "lag1_y_at_1": rho_y0,
            "width_sensitivity_dlnG_dlnsx": float(a_x),
            "width_sensitivity_dlnG_dlnsy": float(a_y),
            "roll_spread_prior_note": prior_note,
        },
        "uncertainty": {
            "mean_rms48": float(np.mean(mc_y)),
            "sd_rms48": float(np.std(mc_y, ddof=1)),
            "p05_rms48": float(np.percentile(mc_y, 5)),
            "p50_rms48": float(np.percentile(mc_y, 50)),
            "p95_rms48": float(np.percentile(mc_y, 95)),
            "relative_sd_percent": float(100.0 * np.std(mc_y, ddof=1) / np.mean(mc_y)),
            "mc_samples": int(len(mc_y)),
        },
        "sobol": sobol,
    }


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--profiles-dir",
        required=True,
        help="directory with pinned grainifier profile JSON files",
    )
    ap.add_argument("--output", default=DEFAULT_OUTPUT)
    args = ap.parse_args(argv)

    profiles = {}
    for name in PROFILES:
        path = os.path.join(args.profiles_dir, name + ".json")
        with open(path, encoding="utf-8") as fh:
            profiles[name] = json.load(fh)

    bundled_path = os.path.join(ROOT, "scan_kernels.json")
    with open(bundled_path, encoding="utf-8") as fh:
        bundled = json.load(fh)

    report = {
        "schema_version": 1,
        "source": {
            "repository": "https://github.com/grainifier/grainifier",
            "commit": PINNED_COMMIT,
            "dataset_doi": "10.5281/zenodo.22170495",
            "license": "CC BY 4.0",
            "profiles": list(PROFILES),
        },
        "definitions": {
            "kernel": "unit-energy zero-phase spatial filter from IDFT(sqrt(P)) or an n x n truncation of it",
            "rel_l2": "||S_model - S_target||_2 / ||S_target||_2 on normalized 32x32 PSD shapes (mean 1)",
            "weighted_log_rms": "target-power-weighted RMS of ln(S_model/S_target)",
            "aperture": "48 um diameter circular aperture on 6.35 um scan pixels (same as simulation.rs)",
            "sobol": "Saltelli/Jansen first-order and total-order indices over the six listed uncertainty factors",
        },
        "spectral": {},
        "uncertainty": {},
    }

    all_rows = {}
    for name in BUNDLED:
        summary, rows = validate_profile(name, profiles[name], bundled)
        report["spectral"][name] = summary
        all_rows[name] = rows

    # Also summarise the mixed 1/3-pass profiles for context (not bundled).
    for name in ("hp5-plus-ei1600", "bwxx"):
        summary, _ = validate_profile(name, profiles[name], bundled)
        report["spectral"][name] = summary

    # Cross-profile summary of truncation sizes on interior bins.
    size_summary = {}
    for n in SIZES:
        vals_l2, vals_e, vals_lag = [], [], []
        for name in BUNDLED:
            for r in all_rows[name]:
                if 0.25 <= r["d"] <= 2.25:
                    vals_l2.append(r[n]["rel_l2"])
                    vals_e.append(r[n]["energy_capture"])
                    vals_lag.append(
                        math.hypot(
                            r[n]["lag1_x"] - r[n]["target_lag1_x"],
                            r[n]["lag1_y"] - r[n]["target_lag1_y"],
                        )
                    )
        size_summary[str(n)] = {
            "rel_l2_median": median(vals_l2),
            "rel_l2_p95": pct(vals_l2, 95),
            "rel_l2_max": float(np.max(vals_l2)),
            "energy_capture_median": median(vals_e),
            "energy_capture_min": float(np.min(vals_e)),
            "lag1_error_median": median(vals_lag),
        }
    report["spectral"]["combined_bundled_interior_by_size"] = size_summary

    # Monte Carlo / Sobol.
    report["uncertainty"]["model"] = (
        "48 um aperture RMS granularity (x1000 D) from the anchor density bins at D~1.0 "
        "(0.85..1.15), with Sobol-sampled factors: per-roll amplitude (log-sd of sigma_d@1.0), "
        "per-roll x/y width (log-sd of Gaussian-equivalent widths from per-roll lag-1), "
        "scanner-noise subtraction fraction 0.5..1.5, anchor density 0.85..1.15, and a uniform "
        "blend between the 7x7 and full 32x32 kernel aperture gain (unresolved tail). "
        "Width sensitivity uses a Gaussian proxy calibrated to the measured kernel gain."
    )
    for name in BUNDLED:
        prior = profiles["bwxx-1pass"] if name == "bwxx-push2" else None
        report["uncertainty"][name] = monte_carlo_profile(name, profiles[name], prior)

    with open(args.output, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2, ensure_ascii=False)
        fh.write("\n")

    # Console summary.
    print(f"Wrote {args.output}")
    print("\nCombined bundled interior bins (D 0.25..2.25), by kernel size:")
    for n in (5, 7, 9, 11, 13, 15, 21, 31):
        s = size_summary[str(n)]
        print(
            f"  {n:2d}x{n:<2d}: energy {s['energy_capture_median']:.4f} "
            f"(min {s['energy_capture_min']:.4f})  relL2 med {s['rel_l2_median']:.4f} "
            f"p95 {s['rel_l2_p95']:.4f}  lag1err med {s['lag1_error_median']:.4f}"
        )
    print("\nPer-profile 7x7 interior metrics and bundles:")
    for name in BUNDLED:
        s = report["spectral"][name]["sizes_interior_d_0.25_2.25"]["7"]
        p = report["spectral"][name]["parametric_all_bins"]
        print(
            f"  {name:<24} bins={s['bins']:2d} energy={s['energy_capture_median']:.4f} "
            f"relL2={s['rel_l2_median']:.4f} logRMS={s['log_rms_median']:.4f} "
            f"lag1err={s['lag1_error_median']:.4f} gauss={p['gaussian_rel_l2_median']:.3f} "
            f"ar1={p['ar1_rel_l2_median']:.3f} tapsDiff={report['spectral'][name].get('bundled_taps_max_abs_diff')}"
        )
        dh = report["spectral"][name]["density_holdout_interior"]
        print(
            f"    density CV 7x7: same {dh['7']['same_bin_median']:.4f} "
            f"nearest {dh['7']['nearest_other_density_median']:.4f} "
            f"linear {dh['7']['linear_between_adjacent_median']:.4f}"
        )
        rc = report["spectral"][name].get("roll_check_at_D1", {})
        if rc.get("n_rolls"):
            print(
                f"    roll check n={rc['n_rolls']} lag1 x/y obs mean "
                f"{np.mean(rc['per_roll_lag1_x']):.3f}/{np.mean(rc['per_roll_lag1_y']):.3f} "
                f"7x7 {rc['kernel7_lag1_x']:.3f}/{rc['kernel7_lag1_y']:.3f} "
                f"rmse {rc['rmse_to_per_roll_7x7_x']:.3f}/{rc['rmse_to_per_roll_7x7_y']:.3f} "
                f"sigmaCV {rc.get('sigma_cv')}"
            )
    print("\nMonte Carlo / Sobol (48 um RMS granularity x1000 D):")
    for name in BUNDLED:
        u = report["uncertainty"][name]
        nom = u["nominal"]
        unc = u["uncertainty"]
        so = u["sobol"]
        print(
            f"  {name:<24} 7x7 {nom['rms48_7x7']:.2f} full {nom['rms48_full']:.2f} "
            f"({nom['truncation_bias_percent']:+.2f}%)  MC mean {unc['mean_rms48']:.2f} "
            f"sd {unc['sd_rms48']:.2f} p05-p95 {unc['p05_rms48']:.2f}..{unc['p95_rms48']:.2f} "
            f"({unc['relative_sd_percent']:.2f}%)"
        )
        for k, v in so["first_order"].items():
            print(f"      {k:<28} S1 {v:+.3f}  ST {so['total_order'][k]:.3f}")


if __name__ == "__main__":
    main()
