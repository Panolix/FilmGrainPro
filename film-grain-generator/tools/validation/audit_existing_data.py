#!/usr/bin/env python3
"""Build the long-form existing-data audit required by the validation plan.

One row per stock x condition x property x candidate source. The status rules
mirror the selection logic in src-tauri/src/simulation.rs (render_proof,
provenance, rms_reference, layers::Model::new) for the current working tree.
Read-only: writes CSV/JSON artifacts under docs/research/validation/.

Usage (from film-grain-generator/):
    python tools/validation/audit_existing_data.py
"""

from __future__ import annotations

import csv
import json
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
GEN = HERE.parents[1]  # film-grain-generator
REPO = GEN.parent
OUT = REPO / "docs" / "research" / "validation"

HP5 = "Ilford HP5 Plus"
BWXX = "CineStill BwXX"
E100 = "Kodak Ektachrome E100"
PORTRA800 = "Kodak Portra 800"
CINESTILL800T = "CineStill 800T"
TRIX = "Kodak Tri-X 400"

H1_MAP = {
    "Kodak Vision3 50D": "Kodak Vision3 50D",
    "Kodak Vision3 250D": "Kodak Vision3 250D",
    "Kodak Vision3 500T": "Kodak Vision3 500T",
    "CineStill 50D": "Kodak Vision3 50D",
    "CineStill 400D": "Kodak Vision3 250D",
    "CineStill 800T": "Kodak Vision3 500T",
}


def read_json(name: str):
    return json.loads((GEN / name).read_text(encoding="utf-8"))


class Data:
    def __init__(self):
        self.grain = read_json("tools/grain_data.json")
        self.films = self.grain["films"]
        self.sources = self.grain["sources"]
        self.fixed = read_json("fixed.json")
        self.color = read_json("color.json")
        self.more = read_json("more.json")
        self.variation = read_json("variation.json")
        self.imagecolors = read_json("imagecolors.json")
        self.c41 = read_json("c41_response.json")
        self.developer = read_json("developer_rms.json")
        self.profiles = read_json("measured_profiles.json")
        self.scan_profiles = self.profiles["scan_profiles"]
        self.reference_profiles = self.profiles["reference_scan_profiles"]
        self.h1_curves = self.profiles["datasheet_granularity_curves"]
        self.extra = read_json("tools/extracted/reversal_bw_curves.json")
        self.extra_films = self.extra["films"]
        self.manual = read_json("tools/extracted/manual_curves.json")
        self.portra_push = read_json("tools/extracted/kodak_portra800_push_curves.json")
        self.sibling = read_json("tools/extracted/kodak_5294_granularity_curves.json")
        self.dye = read_json("dye_response.json")
        self.kernels = read_json("scan_kernels.json")
        self.pass_uncertainty = read_json("tools/scan_pass_uncertainty.json")

    # ---- selection helpers mirroring simulation.rs -------------------------
    def profile_at(self, name: str, push: float):
        if name == HP5 and push == 2.0:
            return "hp5-plus-ei1600-1pass"
        if name == BWXX:
            if push == 0.0:
                return "bwxx-1pass"
            if push == 2.0:
                return "bwxx-push2"
            if 0.0 < push < 2.0:
                return "bwxx-interpolated"
        return None

    def is_study_default(self, name: str) -> bool:
        f = self.films[name]
        g = f["graininess"]
        return (
            f["type"] == "bw_neg"
            and g.get("confidence") == "estimated"
            and name in self.developer["films"]
        )

    def has_rms_target(self, name: str) -> bool:
        """model_rms_density() is Some (before profile/H1 short-circuits)."""
        f = self.films[name]
        g = f["graininess"]
        if name in H1_MAP:
            return False
        ok = (
            g.get("metric") == "rms_diffuse"
            and g.get("aperture_um") == 48.0
            and g.get("at_density") == 1.0
            and g.get("density_basis") in ("net", "gross")
        )
        if not ok:
            return False
        return g.get("confidence") == "datasheet" or (
            name == BWXX and g.get("confidence") == "derived"
        )

    def profile_available(self, name: str) -> bool:
        return name in (HP5, BWXX)


def condition_label(c) -> str:
    parts = [c["kind"], "rms" if c["rms"] else "relative"]
    if c["developer"]:
        parts.append(f"dev:{c['developer']}")
    parts.append("push0" if c["push"] == 0 else f"push{c['push']:+g}")
    return "/".join(parts)


def conditions_for(d: Data, name: str):
    base = [
        {"kind": "layered", "rms": True, "push": 0.0, "developer": None},
        {"kind": "layered", "rms": True, "push": 2.0, "developer": None},
        {"kind": "layered", "rms": False, "push": 0.0, "developer": None},
        {"kind": "classic", "rms": True, "push": 0.0, "developer": None},
    ]
    if name == BWXX:
        base.append({"kind": "layered", "rms": True, "push": 0.5, "developer": None})
        base.append({"kind": "layered", "rms": True, "push": -1.0, "developer": None})
    if name == HP5:
        base.append({"kind": "layered", "rms": True, "push": 0.5, "developer": None})
    if name in d.developer["films"]:
        for dev in d.developer["films"][name]:
            base.append({"kind": "layered", "rms": True, "push": 0.0, "developer": dev})
    return base


def make_row(**kw):
    fields = [
        "stock",
        "film_class",
        "iso",
        "condition",
        "property",
        "candidate",
        "candidate_source_id",
        "evidence_type",
        "source_conditions",
        "process",
        "developer",
        "ei",
        "density",
        "density_basis",
        "aperture_um",
        "units",
        "pitch_um",
        "scan_passes",
        "uncertainty",
        "raw_value",
        "transformation",
        "generated_field",
        "runtime_function",
        "activation_condition",
        "overriding_source",
        "status",
        "active_label",
        "proposed_use",
        "next_verification",
    ]
    row = {k: kw.get(k, "") for k in fields}
    for k, v in row.items():
        if v is None:
            row[k] = ""
    return row


def grain_fields(g):
    return {
        "density": g.get("at_density", ""),
        "density_basis": g.get("density_basis") or "",
        "aperture_um": g.get("aperture_um", ""),
        "units": "RMS diffuse (48 um)"
        if g.get("metric") == "rms_diffuse"
        else "Print Grain Index",
        "source_conditions": g.get("conditions", ""),
    }


def build_rows(d: Data):
    rows = []
    for name in sorted(d.films):
        f = d.films[name]
        cls = f["type"]
        iso = f["iso"]
        g = f["graininess"]
        fixed = d.fixed[name]
        conditions = conditions_for(d, name)

        is_bw = cls == "bw_neg"
        is_neg = cls in ("bw_neg", "color_neg")
        is_rev = cls == "color_rev"
        h1 = H1_MAP.get(name)
        has_c41 = name in d.c41
        has_extra = name in d.extra_films
        has_manual = name in d.manual
        is_study = name in d.developer["films"]
        study_dflt = d.is_study_default(name)
        rms_target = d.has_rms_target(name)
        has_profile = d.profile_available(name)
        has_dev_series = f.get("development_series") is not None
        sci = fixed["density_distribution"].get("clustering")
        contrast_runtime = fixed["visual_properties"].get("contrast")

        g_rms = grain_fields(g)
        g_source = g["source"]
        g_src = d.sources.get(g_source, {})
        g_value = g.get("value")
        derived_bwxx = name == BWXX and g.get("confidence") == "derived"
        target_density = (
            (g.get("at_density") + (0.03 if g.get("density_basis") == "net" else 0.0))
            if g.get("at_density") is not None
            else ""
        )

        for c in conditions:
            cond = condition_label(c)
            layered = c["kind"] == "layered"
            classic = not layered
            rms = c["rms"]
            push = c["push"]
            dev = c["developer"]
            prof = d.profile_at(name, push)
            profile_active = prof is not None

            # ---------- profile (strength / spatial) ------------------------
            if has_profile:
                if profile_active:
                    measured = prof != "bwxx-interpolated"
                    if prof == "hp5-plus-ei1600-1pass":
                        label = "Measured · HP5 Plus EI 1600 (+2)"
                        pdesc = "hp5-plus-ei1600-1pass: 114 frames, 1-pass Nikon Coolscan V ED 4000 dpi, lab push +2"
                        passes = "1"
                        pval = "29 density bins: sigma_grain_common 0.0076-0.127 (peak 0.132)"
                    elif prof == "bwxx-1pass":
                        label = "Measured · Double-X EI 250"
                        pdesc = "bwxx-1pass: 124 frames, 1-pass, 4000 dpi"
                        passes = "1"
                        pval = "30 density bins; median sigma_grain_d 0.0977"
                    elif prof == "bwxx-push2":
                        label = "Measured · Double-X EI 1000 (+2)"
                        pdesc = "bwxx-push2: 37 frames, 3-pass, 4000 dpi (push + softness confounded)"
                        passes = "3"
                        pval = "30 density bins; median sigma_grain_d 0.1013"
                    else:
                        label = "Interpolated · Double-X EI 250–1000 blended"
                        pdesc = "interpolated_bwxx_profile: linear blend in push fraction (t = push/2); not separately scanned"
                        passes = "1+3 blend"
                        pval = "linear blend of sigma, moments and normalized taps"
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="strength",
                            candidate="scan_profile",
                            candidate_source_id=(
                                f"grainifier:{prof}"
                                if prof != "bwxx-interpolated"
                                else "derived:bwxx-interpolated"
                            ),
                            evidence_type="measured" if measured else "interpolated",
                            source_conditions=pdesc,
                            process="B&W negative, developed for push"
                            if prof != "bwxx-1pass"
                            else "B&W negative",
                            developer="unspecified (lab)",
                            ei="1600"
                            if name == HP5
                            else ("1000" if prof == "bwxx-push2" else "250"),
                            units="density sigma_D per 48 um bin (1000 sigma_D units)",
                            pitch_um="6.35 (4000 dpi)",
                            scan_passes=passes,
                            uncertainty="per-roll spread recorded in measured_profiles.pass_uncertainty; HP5 scanner share >50% from D=2.45",
                            raw_value=pval,
                            transformation="empirical density bins; sigma_D scaled by optics/integration and tone slope",
                            generated_field="scan_kernels.json + measured_profiles.json.scan_profiles",
                            runtime_function="profile_id / interpolated_bwxx_profile -> empirical() in render_proof",
                            activation_condition=f"{name} at push {push:+g}",
                            overriding_source="none (highest priority; bypasses layers/chart/extra curves)",
                            status="active",
                            active_label=label,
                            proposed_use="Reference strength and texture for this exact setting",
                            next_verification="Matched push/pull series to separate push from scanner/3-pass softness",
                        )
                    )
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="spatial",
                            candidate="scan_profile_kernels",
                            candidate_source_id=f"grainifier:{prof}",
                            evidence_type="measured" if measured else "interpolated",
                            source_conditions=pdesc,
                            process="B&W negative",
                            developer="unspecified (lab)",
                            ei="1600"
                            if name == HP5
                            else ("1000" if prof == "bwxx-push2" else "250"),
                            units="unit-energy 7x7 spatial kernel from sqrt(NPS)",
                            pitch_um="6.35 (4000 dpi)",
                            scan_passes=passes,
                            uncertainty="7x7 retains 99.57% of kernel variance; NPS normalized L2 error 0.095-0.128 (spectral_validation.json)",
                            raw_value="29-30 density bins"
                            if prof != "bwxx-interpolated"
                            else "30 blended bins",
                            transformation="empirical() interpolates taps vs density; optics softness + step integration applied",
                            generated_field="scan_kernels.json",
                            runtime_function="profile -> empirical(); 7x7 taps in Bin.taps",
                            activation_condition=f"{name} push {push:+g}",
                            overriding_source="none",
                            status="active",
                            active_label="Fitted to measured scan spectra"
                            if measured
                            else "Interpolated from measured scan spectra",
                            proposed_use="Spatial texture anchor at measured setting",
                            next_verification="Full-spectrum round-trip already checked (spectral_validation.json); independent colour-stock spectra absent",
                        )
                    )
                else:
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="strength",
                            candidate="scan_profile",
                            candidate_source_id=f"grainifier:{name}",
                            evidence_type="measured",
                            source_conditions="Measured only at "
                            + (
                                "EI 1600 (+2)"
                                if name == HP5
                                else "EI 250 (0) and EI 1000 (+2)"
                            ),
                            process="B&W negative",
                            pitch_um="6.35 (4000 dpi)",
                            raw_value="",
                            transformation="not selected at this setting",
                            generated_field="scan_kernels.json",
                            runtime_function="profile_id / interpolated_bwxx_profile",
                            activation_condition="activates at "
                            + (
                                "push +2"
                                if name == HP5
                                else "push 0, 0<push<2 (blend), push +2"
                            ),
                            overriding_source="not applicable here",
                            status="conditional",
                            active_label="",
                            proposed_use="Reserved for the measured setting",
                            next_verification="Do not extrapolate without matched measurements",
                        )
                    )
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="spatial",
                            candidate="scan_profile_kernels",
                            candidate_source_id=f"grainifier:{name}",
                            evidence_type="measured",
                            source_conditions="Measured only at the profile settings",
                            pitch_um="6.35 (4000 dpi)",
                            generated_field="scan_kernels.json",
                            runtime_function="profile_id / interpolated_bwxx_profile",
                            activation_condition="activates at measured push settings only",
                            status="conditional",
                            proposed_use="Spatial reference at measured setting",
                            next_verification="Matched measurements at other settings",
                        )
                    )

            # ---------- H1 curves + dye response ----------------------------
            if h1:
                h_profile = d.profiles["datasheet_granularity_curves"][h1]
                proxy = h1 != name
                if rms:
                    h1_trans = (
                        "dye_profile(name)->h1_stock -> dye_mix(points, d - 0.03): 3x3 RGB response per log-exposure row; "
                        "amplitude = 0.001 / aperture_gain(fallback, reference_pitch)"
                    )
                    dye_status = "active"
                else:
                    h1_trans = (
                        "relative_amplitude(): channel_curve_rms(ch, d)/green(d=1.0) ratios x class scale; "
                        "dye table bypassed"
                    )
                    dye_status = "overridden"
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="strength",
                        candidate="h1_granularity_curve",
                        candidate_source_id=f"h1:{h1}",
                        evidence_type="derived_proxy" if proxy else "measured_curve",
                        source_conditions=f"Kodak H-1 curves ({h_profile['process']}); D-min+1.0 green anchor; {h_profile.get('source')}",
                        process=h_profile["process"],
                        developer="standard process",
                        density="1.0 above D-min (anchor)",
                        density_basis="net",
                        aperture_um=48,
                        units="RMS density x1000 (RGB channels) vs log exposure",
                        raw_value=f"{len(h_profile['channels']['green']['points'])} green points",
                        transformation=h1_trans,
                        generated_field="measured_profiles.json.datasheet_granularity_curves -> dye_response.json",
                        runtime_function="resolve_h1_curve / h1_stock / dye_profile / dye_mix / reference_gain",
                        activation_condition="resolve_h1_curve(name).is_some(); RMS mode uses dye table, relative uses curve ratios",
                        overriding_source="none for H1 stocks (scalar graininess value derived from the green curve)",
                        status="active",
                        active_label=(
                            f"48 µm RGB RMS curves ({h1} ECN-2 proxy)"
                            if proxy and rms
                            else (
                                "Relative RGB curve ratios"
                                if not rms
                                else "48 µm RGB RMS curves"
                            )
                        ),
                        proposed_use="Per-channel strength and density trend",
                        next_verification="Independent colour-negative covariance / C-41 comparison (unavailable publicly)",
                    )
                )
                if h1 in d.dye:
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="colour",
                            candidate="dye_response",
                            candidate_source_id=f"dye:{h1}",
                            evidence_type="calculated",
                            source_conditions=f"dye_response.json[{h1}] ({len(d.dye[h1])} rows); dye_spectra.json 10 nm approximate readings + Status M weights",
                            process=h_profile["process"],
                            developer="standard process",
                            units="RGB density response matrix per shared/dye fluctuation",
                            raw_value=f"{len(d.dye[h1])} rows",
                            transformation="first-order dye-density transmission + Status M spectral products (build_dye_response.py)",
                            generated_field="dye_response.json",
                            runtime_function="dye_mix(points, d - negative_density(0)) in render_proof",
                            activation_condition="scan.rms_reference && resolve_h1_curve(name).is_some()",
                            overriding_source="none in RMS mode; replaced by COMMON/INDEPENDENT fallback in relative mode"
                            if not rms
                            else "none",
                            status=dye_status,
                            active_label="Calculated dye overlap"
                            if rms
                            else "Assumed RGB correlation (0.64)",
                            proposed_use="Calculated channel covariance prediction (not independently validated)",
                            next_verification="Compare VISION3 50D/250D/500T cross-holdout; CineStill 800T branch question",
                        )
                    )

            # ---------- developer study / study default ---------------------
            if is_study:
                devs = d.developer["films"][name]
                if rms and push == 0.0 and dev:
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="strength",
                            candidate="developer_study",
                            candidate_source_id="schmidt_granularity",
                            evidence_type="measured_study",
                            source_conditions=d.developer["method"],
                            process="B&W negative",
                            developer=dev,
                            ei="",
                            density=d.developer["optical_density"],
                            density_basis="assumed gross (author does not state base subtraction)",
                            aperture_um=d.developer["aperture_um"],
                            units="equivalent 48 um RMS at optical D=1",
                            uncertainty="digitization +/-0.08 RMS vs stored D-76/XTOL/Rodinal bars; one observation per cell",
                            raw_value=devs[dev],
                            transformation="target.rms = value; reference_gain calibrates 48 um aperture at D=1.0",
                            generated_field="developer_rms.json",
                            runtime_function="rms_reference() explicit developer branch -> reference_gain()",
                            activation_condition="scan.rms_reference && push == 0 && scan.developer == Some(dev)",
                            overriding_source="none (beats catalogue RMS target at push 0)",
                            status="active",
                            active_label=f"{dev} · 48 µm equivalent RMS {devs[dev]:.1f}",
                            proposed_use="Measured developer-specific strength at D=1",
                            next_verification="Condition match (dilution/time/contrast) and cross-film transfer only as estimate",
                        )
                    )
                else:
                    reason = (
                        "relative mode ignores developer study"
                        if not rms
                        else (
                            "no explicit developer selected"
                            if not dev
                            else "explicit developer applies only at push 0"
                        )
                    )
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="strength",
                            candidate="developer_study",
                            candidate_source_id="schmidt_granularity",
                            evidence_type="measured_study",
                            source_conditions=d.developer["method"],
                            process="B&W negative",
                            developer=dev or "any of 6",
                            density=d.developer["optical_density"],
                            density_basis="assumed gross",
                            aperture_um=d.developer["aperture_um"],
                            units="equivalent 48 um RMS at optical D=1",
                            raw_value=f"D-76 {devs['D-76']}, XTOL {devs['XTOL']}, Rodinal {devs['Rodinal']}, FX-39 II {devs['FX-39 II']}, Wehner/Jobo Alpha {devs['Wehner/Jobo Alpha']}, SPUR SD2525 {devs['SPUR SD2525']}",
                            transformation="48 µm equivalent RMS target at D=1.0 (assumed gross)",
                            generated_field="developer_rms.json",
                            runtime_function="developer_study() / rms_reference()",
                            activation_condition="scan.rms_reference && push == 0 && scan.developer == Some(dev)",
                            overriding_source="profile / study default / catalogue RMS",
                            status="conditional",
                            active_label="",
                            proposed_use="Optional measured developer reference",
                            next_verification="Cross-validate 6x6 grid (held-out transfer) before widening",
                        )
                    )
            if study_dflt:
                uses_default = layered and rms and (dev is None or push != 0.0)
                overridden_by_dev = layered and rms and dev is not None and push == 0.0
                if uses_default:
                    status = "active"
                    label = f"D-76 study baseline · 48 µm equivalent RMS {d.developer['films'][name]['D-76']:.1f}"
                elif overridden_by_dev:
                    status = "overridden"
                    label = ""
                else:
                    status = "conditional"
                    label = ""
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="strength",
                        candidate="study_default",
                        candidate_source_id="schmidt_granularity:D-76",
                        evidence_type="measured_study",
                        source_conditions=d.developer["method"],
                        process="B&W negative",
                        developer="D-76",
                        density=d.developer["optical_density"],
                        density_basis="assumed gross",
                        aperture_um=48,
                        units="equivalent 48 um RMS at optical D=1",
                        raw_value=d.developer["films"][name]["D-76"],
                        transformation="replaces the estimated Film Simulation RMS anchor in Layered RMS mode; push/pull remains modelled",
                        generated_field="developer_rms.json",
                        runtime_function="study_default() -> rms_reference()",
                        activation_condition="scan.layered && scan.rms_reference && graininess.confidence == estimated && push != 0 or no explicit developer",
                        overriding_source="explicit developer at push 0"
                        if overridden_by_dev
                        else (
                            "profile (none for this stock)"
                            if not layered or not rms
                            else "none"
                        ),
                        status=status,
                        active_label=label,
                        proposed_use="Measured D-76 anchor instead of estimated catalogue value",
                        next_verification="Check sensitivity to the D-76 digitization; other developers remain optional",
                    )
                )

            # ---------- RMS 48 target ---------------------------------------
            if rms_target:
                if profile_active:
                    status = "overridden"
                elif rms:
                    overridden = dev is not None and push == 0.0 and is_study
                    status = "overridden" if overridden else "active"
                else:
                    status = "conditional"
                source_label = (
                    "Derived from Double-X in D-96"
                    if derived_bwxx
                    else "Manufacturer datasheet"
                )
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="strength",
                        candidate="rms48_target",
                        candidate_source_id=g_source,
                        evidence_type=g["confidence"],
                        source_conditions=g.get("conditions", g_src.get("title", "")),
                        process="C-41/ECN-2"
                        if cls == "color_neg"
                        else ("E-6" if is_rev else "B&W"),
                        developer="datasheet reference",
                        ei="",
                        density=target_density,
                        density_basis=g.get("density_basis"),
                        aperture_um=g.get("aperture_um"),
                        units="RMS diffuse x1000 (48 um aperture)",
                        raw_value=g_value,
                        transformation=(
                            "reference_gain(): target = rms/1000, calibrated at D="
                            f"{target_density} via aperture_gain() and luma/RGB sigma"
                        ),
                        generated_field="tools/grain_data.json.graininess -> grain_model.json.graininess",
                        runtime_function="rms_reference() -> reference_gain() / aperture_gain()",
                        activation_condition=(
                            "scan.rms_reference && no scan profile && not H1 "
                            "&& (layered study default absent)"
                        ),
                        overriding_source=(
                            "scan profile at this setting"
                            if profile_active
                            else (
                                "explicit developer at push 0"
                                if status == "overridden"
                                else (
                                    "relative mode"
                                    if status == "conditional"
                                    else "none"
                                )
                            )
                        ),
                        status=status,
                        active_label=(
                            f"48 µm RMS {g_value:g} · {source_label} · {g.get('density_basis')} D=1.0"
                            if status == "active"
                            else ""
                        ),
                        proposed_use="Primary strength calibration",
                        next_verification="Confirm density basis/aperture; readback tests cover 4% tolerance",
                    )
                )
            # ---------- relative scale fallback -----------------------------
            relative_used = False
            if profile_active or h1:
                relative_used = False
            elif rms:
                if study_dflt and layered and (dev is None or push != 0.0):
                    relative_used = False
                elif rms_target and not (dev is not None and push == 0.0 and is_study):
                    relative_used = False
                else:
                    relative_used = True
            else:
                relative_used = True
            if not profile_active:
                pgi = g.get("metric") == "pgi"
                label = (
                    "Relative · Print Grain Index" if pgi else "Relative stock scale"
                )
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="strength",
                        candidate="relative_scale",
                        candidate_source_id=g_source if not pgi else g_source,
                        evidence_type=g["confidence"]
                        if not pgi
                        else "datasheet (relative index)",
                        source_conditions=g.get("conditions", ""),
                        process="C-41/ECN-2"
                        if cls == "color_neg"
                        else ("E-6" if is_rev else "B&W"),
                        units="relative grain index"
                        if pgi
                        else "RMS value mapped to 0..1 class range",
                        raw_value=g_value,
                        transformation="grain_index(): normalised within measurement family -> (0.044 + 0.073*level) * class_weight * contrast * visibility",
                        generated_field="tools/grain_data.json.graininess + fixed.json visual_properties.contrast",
                        runtime_function="relative_amplitude() / grain_index() / class_weight()",
                        activation_condition="no measured target selected for this mode (relative mode, PGI, or no scalar anchor)",
                        overriding_source="none"
                        if relative_used
                        else "profile / H1 / RMS target / study default",
                        status="active" if relative_used else "overridden",
                        active_label=label if relative_used else "",
                        proposed_use="Fallback relative ordering only; not a physical amplitude",
                        next_verification="Never rank PGI against RMS numerically; preserve family scale",
                    )
                )

            # ---------- user controls (strength) ----------------------------
            rows.append(
                make_row(
                    stock=name,
                    film_class=cls,
                    iso=iso,
                    condition=cond,
                    property="strength",
                    candidate="user_controls",
                    candidate_source_id="ui:contrast+grain_density",
                    evidence_type="user_creative",
                    source_conditions="default contrast 100, grain_density 1000",
                    units="gain multiplier",
                    raw_value="contrast/100 * sqrt(grain_density/1000)",
                    transformation="multiplies all amplitudes after calibration (gain = contrast/100 * sqrt(density/1000) * push_gain * age.grain_boost)",
                    generated_field="GrainParams.contrast, GrainParams.grain_density",
                    runtime_function="render_proof(): let gain = ...",
                    activation_condition="always",
                    status="indirectly used",
                    proposed_use="Creative strength adjustment",
                    next_verification="Test whether one strength control reproduces existing outputs (recommended-controls table)",
                )
            )

            # ---------- spatial width prior / layers -------------------------
            if not profile_active:
                prior = None
                if name == HP5:
                    prior = 0.5477
                elif name == BWXX:
                    prior = 0.5515
                if prior is not None:
                    prior_active = layered
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="spatial",
                            candidate="measured_spatial_width_prior",
                            candidate_source_id=f"grainifier:{'hp5-plus-ei1600-1pass' if name == HP5 else 'bwxx-1pass'}",
                            evidence_type="derived_from_profile",
                            source_conditions="effective Gaussian-equivalent width from lag-1 correlation (median of interior bins D 0.25-2.25)",
                            process="B&W negative",
                            units="cells (6.35 um at 4000 dpi)",
                            raw_value=prior,
                            transformation="layers::Model uses width as Gaussian/cloud width instead of cluster_width; amplitude stays from relative/study target",
                            generated_field="scan_kernels.json -> measured_spatial_width() median",
                            runtime_function="spatial_prior_width() -> ModelOptions.spatial_width -> layers::Model::new",
                            activation_condition="scan.layered && profile none at this push",
                            overriding_source="scan profile at measured settings"
                            if profile_active
                            else "none in layered; not applied in Classic",
                            status="active" if prior_active else "conditional",
                            active_label="",
                            proposed_use="Provisional spatial prior outside measured settings",
                            next_verification="Task 6: normalized shape transfer HP5<->BwXX; do not extrapolate amplitude",
                        )
                    )
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="spatial",
                        candidate="layers_populations",
                        candidate_source_id="model:layers",
                        evidence_type="estimated",
                        source_conditions="three independent populations: widths from morphology spread x (cluster width or spatial prior)",
                        process="common",
                        units="Gaussian/cloud kernel, unit energy each layer",
                        raw_value="fine/medium/coarse scales = exp(+spread), 1, exp(-spread)",
                        transformation="Model::new builds Gaussian (or dye_cloud_kernel) taps; aperture-calibrated per layer when reference_pitch present",
                        generated_field="computed in src-tauri/src/simulation/layers.rs",
                        runtime_function="layers::Model::new / Fields::sample",
                        activation_condition="scan.layered && profile none",
                        overriding_source="measured scan profile at profile settings",
                        status="active" if layered else "conditional",
                        active_label="Modelled fine, medium and coarse silver grain"
                        if layered and is_bw
                        else (
                            "Modelled layers · dye clouds and clusters"
                            if layered and cls == "color_neg"
                            else (
                                "Modelled layers · one scale per layer"
                                if layered
                                else ""
                            )
                        ),
                        proposed_use="Spatial texture for non-profile layered renders",
                        next_verification="Test populations/clustering/multi-aperture on highest-priority pairs",
                    )
                )
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="spatial",
                        candidate="cluster_width",
                        candidate_source_id="app_baseline:fixed.json.density_distribution.clustering",
                        evidence_type="unverified",
                        source_conditions=f"fixed.json clustering = {sci!r}",
                        raw_value={"heavy": 0.84, "moderate": 0.72, "light": 0.64}.get(
                            sci, 0.56
                        ),
                        transformation="cluster_width(): heavy 0.84, moderate 0.72, light 0.64, none/other 0.56 (cells)",
                        generated_field="fixed.json density_distribution.clustering -> FilmStock.grain_structure.clustering",
                        runtime_function="cluster_width(stock) in simulation.rs",
                        activation_condition="scan.layered && profile none && no measured spatial prior",
                        overriding_source="measured spatial prior (HP5/BwXX outside profiles)"
                        if prior is not None
                        else "none",
                        status=(
                            "overridden"
                            if prior is not None
                            else ("active" if layered else "conditional")
                        ),
                        active_label="",
                        proposed_use="Grain-size class width knob (app baseline, unmeasured)",
                        next_verification="Needs per-stock measured spectra; do not import unverified clustering fields",
                    )
                )
                if cls == "color_neg":
                    rows.append(
                        make_row(
                            stock=name,
                            film_class=cls,
                            iso=iso,
                            condition=cond,
                            property="spatial",
                            candidate="cloud_spectrum",
                            candidate_source_id="stephenson_saunders",
                            evidence_type="estimated",
                            source_conditions="two-scale dye-cloud/cluster spectrum, 6.5 um / 15 um average",
                            units="kernel taps over cluster width",
                            raw_value="dye_cloud_kernel(width/0.72 * scale)",
                            transformation="clouds flag = scan.dye_clouds && color_neg; replaces Gaussian with cloud spectrum",
                            generated_field="computed in simulation.rs dye_cloud_kernel/cloud_spectrum",
                            runtime_function="layers::Model::new (clouds=true) / estimated()",
                            activation_condition="scan.layered && profile none && color_neg && scan.dye_clouds (default true)",
                            status="active" if layered else "conditional",
                            active_label="Modelled layers · dye clouds and clusters",
                            proposed_use="Default colour-negative cloud texture (model estimate)",
                            next_verification="Independent colour cloud measurements absent",
                        )
                    )
                if rms and (rms_target or h1) and layered:
                    ap_status = "active"
                elif not layered or not rms:
                    ap_status = "conditional"
                else:
                    ap_status = "conditional"
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="spatial",
                        candidate="reference_pitch_aperture_calibration",
                        candidate_source_id="model:aperture_gain",
                        evidence_type="derived",
                        source_conditions="reference pitch = 6.35 um * sqrt(grain mean/0.85)",
                        pitch_um=round(
                            6.35 * (f["grain_size_um"]["mean"] / 0.85) ** 0.5, 2
                        )
                        if f.get("grain_size_um")
                        else "",
                        units="ratio of 48 um aperture gains",
                        raw_value="",
                        transformation="gains[i] *= aperture_gain(base, reference_pitch) / aperture_gain(layer i, reference_pitch)",
                        generated_field="computed in layers::Model::new",
                        runtime_function="layers::Model::new -> aperture_gain()",
                        activation_condition="scan.layered && profile none && (rms target or dye table present)",
                        overriding_source="none",
                        status=ap_status,
                        proposed_use="Keeps 48 um RMS calibration after changing layer widths",
                        next_verification="Multi-aperture readbacks at 10/20/48/100 um",
                    )
                )

            # ---------- tone: C-41 chart ------------------------------------
            if has_c41:
                chart = d.c41[name]
                chart_src = chart.get("source", "")
                chart_label = chart_src
                if name == PORTRA800 and push > 0:
                    extra_note = "chart_for(): E-4040 Push 1/2 curves selected (linear interpolation at half stops)"
                    chart_value = (
                        "Push 1 @ +1, Push 2 @ +2"
                        if push in (1.0, 2.0)
                        else f"Push curves at push {push:+g}"
                    )
                    status = "active" if layered else "conditional"
                    raw = chart_value
                    src_id = "kodak_e4040:push_curves"
                else:
                    extra_note = "chart_for(): normal c41_response chart"
                    status = "active" if layered else "conditional"
                    raw = f"first_log_h {chart.get('first_log_h')}, gray range {chart.get('red_gray_range')}"
                    src_id = chart_src
                if name == CINESTILL800T:
                    # dyes bypass gamma ratio; fill still feeds Model::new layer weights
                    status = (
                        "indirectly used"
                        if (layered and rms)
                        else ("active" if layered else "conditional")
                    )
                    tone_note = (
                        "Cs41 chart reaches Model::new fill (per-channel mix weights) in RMS mode; gamma_ratio_at "
                        "amplitude multiplier is skipped because dye_table is Some. In relative mode gamma ratio is applied."
                    )
                else:
                    tone_note = (
                        "Fill -> Model::new mix weights (per channel); gamma_ratio_at(tone, anchor) blended as "
                        "sqrt((1+q^2)/2) on amplitude. Anchor = RMS density tone if 48um target else srgb(0.18)."
                    )
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="tone",
                        candidate="c41_chart",
                        candidate_source_id=src_id,
                        evidence_type="digitized_mean_density",
                        source_conditions=chart.get("conditions", extra_note),
                        process="C-41" if name != "Kodak Vision3 500T" else "ECN-2",
                        density_basis="net",
                        units="status density vs log exposure (0.1 decade grid)",
                        raw_value=raw,
                        transformation=tone_note,
                        generated_field="c41_response.json"
                        + (
                            " + tools/extracted/kodak_portra800_push_curves.json"
                            if name == PORTRA800
                            else ""
                        ),
                        runtime_function="layers::chart_for() / Chart::fill / Chart::gamma_ratio_at",
                        activation_condition="scan.layered && profile none && chart present"
                        + (
                            " && push > 0 selects push chart"
                            if name == PORTRA800
                            else ""
                        ),
                        overriding_source="measured scan profile (none here); dye table bypasses gamma ratio for 800T (RMS)",
                        status=status,
                        active_label="Digitized C-41 curves available for layered texture. Grain response estimated."
                        if not rms
                        else "",
                        proposed_use="Tone-dependent variance shape (mean density proxy)",
                        next_verification="Mean density only; cannot settle noise covariance; verify edition/alignment",
                    )
                )

            # ---------- tone: extra B&W / reversal chart --------------------
            if has_extra:
                ex = d.extra_films[name]
                if profile_active:
                    ex_status = "overridden"
                elif layered:
                    ex_status = "active"
                else:
                    ex_status = "conditional"
                if is_rev:
                    rule = (
                        "q = clamp(gamma(tone)/gamma(anchor), 0.15, 1.5); amplitude *= q directly after "
                        "finite-dye variance + E100 5294 factor; anchor = slide reference density tone"
                    )
                else:
                    rule = (
                        "q = clamp(gamma(tone)/gamma(anchor), 0.15, 1.5); amplitude *= sqrt((1+q^2)/2); "
                        "anchor = stock RMS/class reference density tone"
                    )
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="tone",
                        candidate="extra_curve",
                        candidate_source_id=ex.get("source", ""),
                        evidence_type=f"{ex.get('method', '?')}-traced mean density ({ex.get('process', '')})",
                        source_conditions=ex.get("conditions", ""),
                        process=ex.get("process", ""),
                        developer="as printed on datasheet",
                        density_basis="relative to anchor assumption",
                        units="density vs relative log H (0.1 decade grid)",
                        raw_value=f"{len(ex.get('rgb') or ex.get('density') or [])} samples; {ex.get('label', '')}",
                        transformation=rule,
                        generated_field="tools/extracted/reversal_bw_curves.json",
                        runtime_function="layers::extra_chart() -> Chart::gamma_ratio_at",
                        activation_condition="use_extra_curves && scan.layered && layers.is_some() (profile none)",
                        overriding_source="measured scan profile at this setting"
                        if profile_active
                        else "none",
                        status=ex_status,
                        active_label="",
                        proposed_use="Local H&D slope guide in Layered only",
                        next_verification="Independent check of raster readings; compare rule vs bypass on real scans",
                    )
                )

            # ---------- tone: reversal finite-dye + 5294 --------------------
            if is_rev and layered and not profile_active:
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="tone",
                        candidate="reversal_finite_dye",
                        candidate_source_id="model:reversal",
                        evidence_type="estimated",
                        units="variance factor relative to slide anchor",
                        raw_value="variance(x)=x*(1-0.7*(x/2.57)^2)",
                        transformation="sqrt(variance(net D)/variance(anchor net D)); slide anchor = target.density - 0.03",
                        generated_field="computed in simulation.rs",
                        runtime_function="render_proof() reversal branch",
                        activation_condition="color_rev && scan.layered && profile none && no C-41 chart",
                        status="active",
                        active_label="",
                        proposed_use="Finite-dye turnover: fine highlights, coarser shadows",
                        next_verification="Compare with historical reversal measurements",
                    )
                )
            if is_rev and layered and not profile_active and name == E100 and push == 0:
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="tone",
                        candidate="sibling_5294_proxy",
                        candidate_source_id="kodak_5294_granularity",
                        evidence_type="sibling_proxy",
                        source_conditions="Ektachrome 5294/7294 approximate granularity curves (H-1-5294 p.3), D~1.4-3.4",
                        process="E-6",
                        density=">1.4",
                        units="RGB granularity ratio to D=1.4",
                        raw_value="R/G/B curves",
                        transformation="D>1.4: amplitude *= 5294_curve(D)/5294_curve(1.4), clamped; identity at/below 1.4",
                        generated_field="tools/extracted/kodak_5294_granularity_curves.json",
                        runtime_function="ek100d_5294_factor()",
                        activation_condition="film == Ektachrome E100 && layered && D > 1.4",
                        status="conditional",
                        proposed_use="High-density E100 texture shape only (labelled proxy)",
                        next_verification="Continuity at D=1.4 and independent E100 granularity-vs-density data",
                    )
                )
            # ---------- tone: class fallback ---------------------------------
            extra_active = has_extra and layered and not profile_active
            chart_active = has_c41 and layered and not profile_active
            class_active = (
                (is_neg)
                and layered
                and not profile_active
                and not h1
                and not chart_active
                and not extra_active
            )
            if is_neg and not h1:
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="tone",
                        candidate="class_hd_fallback",
                        candidate_source_id="class_model",
                        evidence_type="estimated",
                        source_conditions="logistic y(1-y) shape: B&W range 2.6, colour-negative range 3.4; fitted to published curves",
                        units="slope ratio q (clamped 0.15-1.5)",
                        raw_value="range 2.6" if is_bw else "range 3.4",
                        transformation="amplitude *= sqrt((1+q^2)/2) normalised at class anchor (RMS density or 18% gray)",
                        generated_field="computed in simulation.rs class_hd_ratio()",
                        runtime_function="class_hd_ratio() / render_proof() else-if branch",
                        activation_condition="layered && negative && no profile && no dye && no chart && no extra curve",
                        overriding_source="chart / extra curve / dye / profile"
                        if not class_active
                        else "none",
                        status="active" if class_active else "conditional",
                        proposed_use="Bounded toe/shoulder tone fallback (class estimate)",
                        next_verification="Does not validate stock-specific noise; keep labelled",
                    )
                )

            # ---------- colour fallback -------------------------------------
            if not is_bw:
                dye_active = h1 is not None and rms
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="colour",
                        candidate="rgb_common_independent",
                        candidate_source_id="model:COMMON0.8+INDEPENDENT0.6",
                        evidence_type="estimated",
                        units="nominal equal-tone correlation 0.64",
                        raw_value="COMMON=0.8, INDEPENDENT=0.6",
                        transformation="R=0.8S+0.6R0 etc. per channel; row[0]=COMMON, row[ch+1]=INDEPENDENT",
                        generated_field="computed constants in simulation.rs",
                        runtime_function="render_proof() colour row assignment; reference_gain()",
                        activation_condition="non-dye colour path (and relative mode for H1 stocks)",
                        overriding_source="dye_response table in RMS mode for H1 stocks"
                        if dye_active
                        else "none",
                        status="overridden"
                        if dye_active
                        else ("active" if layered else "conditional"),
                        active_label="Assumed RGB correlation (0.64)"
                        if not dye_active and layered
                        else "",
                        proposed_use="Fallback channel coupling estimate",
                        next_verification="Independent colour-negative covariance needed",
                    )
                )
            # ---------- morphology / size -----------------------------------
            sz = f.get("grain_size_um", {})
            spread = (
                1.10
                * (sz.get("sigma", 0.35) or 0.35)
                * {
                    "cubic": 1.15,
                    "core_shell": 1.0,
                    "tabular": 0.90,
                    "sigma": 0.80,
                }.get(f["morphology"].get("family"), 1.0)
            )
            if layered and not profile_active:
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="morphology",
                        candidate="morphology_family",
                        candidate_source_id=f["morphology"].get("source", ""),
                        evidence_type="class_estimate",
                        source_conditions=f"family={f['morphology'].get('family')}, sigma={sz.get('sigma')}",
                        raw_value=f"spread {spread:.3f}, scales {spread**0.5:.0f}"
                        if False
                        else f"spread={spread:.3f}",
                        transformation="spread = 1.10*sigma*family_factor; scales [e^spread, 1, e^-spread]; skew damping by family",
                        generated_field="grain_model.json (morphology.family, grain_size_um.sigma)",
                        runtime_function="layers::morphology_profile()",
                        activation_condition="scan.layered && profile none",
                        status="active",
                        proposed_use="Broaden/narrow layer size spread by crystal habit",
                        next_verification="No per-film size distribution; test T-Max vs Delta ordering",
                    )
                )
            rows.append(
                make_row(
                    stock=name,
                    film_class=cls,
                    iso=iso,
                    condition=cond,
                    property="grain_size",
                    candidate="grain_size_class_model",
                    candidate_source_id=sz.get("source", "class"),
                    evidence_type="class_estimate",
                    source_conditions=sz.get("basis", ""),
                    units="um (equivalent spherical/mean)",
                    raw_value=f"mean={sz.get('mean')} sigma={sz.get('sigma')} range={sz.get('min')}-{sz.get('max')}",
                    transformation="relative_size = sqrt(mean/0.85); reference_pitch = 6.35 um * relative_size; spread via sigma",
                    generated_field="grain_model.json grain_size_um",
                    runtime_function="render_proof() relative_size / reference_pitch; layers::morphology_profile",
                    activation_condition="profile none (simulation); discarded for measured profile settings",
                    overriding_source="scan profile (no relative_size)"
                    if profile_active
                    else "none",
                    status="active" if not profile_active else "overridden",
                    proposed_use="Class prior for pitch and spread; not a measurement",
                    next_verification="Selwyn constraint shows 48 um RMS is not grain diameter; keep estimated",
                )
            )
            rows.append(
                make_row(
                    stock=name,
                    film_class=cls,
                    iso=iso,
                    condition=cond,
                    property="grain_size",
                    candidate="fixed_size_metrics",
                    candidate_source_id="app_baseline:fixed.json.grain_characteristics.size_um",
                    evidence_type="legacy_unverified",
                    source_conditions="legacy app baseline (same numbers as class model, synced)",
                    raw_value=f"avg={fixed['grain_characteristics']['size_um'].get('average')}",
                    transformation="used by overlay stochastic_grain path only; Film Simulation reads model.grain_size_um",
                    generated_field="fixed.json grain_characteristics.size_um -> SizeMetrics",
                    runtime_function="generate_grains_advanced... (overlay only); not render_proof",
                    activation_condition="Grain Overlay workflow only",
                    overriding_source="grain_model.json grain_size_um in Film Simulation",
                    status="legacy",
                    proposed_use="Keep for overlay compatibility",
                    next_verification="n/a",
                )
            )

            # ---------- development ------------------------------------------
            if profile_active:
                dev_status = "overridden"
                dev_note = (
                    "profile path fixes push_size=1 and push_gain=1 (measured setting)"
                )
                dev_label = ""
            elif has_dev_series and push > 0:
                dev_status = "active"
                dev_note = "measured_development_gain(): RMS ratio interpolated between measured points; size fixed"
                dev_label = "Push scales from the measured extended-development series."
            else:
                dev_status = "active"
                dev_note = "push_response(): size *= 1+0.06*eff, amp *= 1+0.22*eff; beyond latitude 35%; pull size 1-0.05*pull, amp 1-0.12*pull"
                dev_label = ""
            if push != 0 or dev_status != "overridden":
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="development",
                        candidate="measured_development_series"
                        if has_dev_series
                        else (
                            "push_response_generic"
                            if not profile_active
                            else "scan_profile_fixed_setting"
                        ),
                        candidate_source_id=(
                            (f.get("development_series") or {}).get(
                                "source", "model:push_response"
                            )
                            if has_dev_series
                            else (
                                "grainifier:profile"
                                if profile_active
                                else "model:push_response"
                            )
                        ),
                        evidence_type="measured"
                        if (has_dev_series and push > 0)
                        else ("measured_setting" if profile_active else "modelled"),
                        source_conditions=(
                            "Aerocolor IV AS-2652 measured series"
                            if has_dev_series
                            else (
                                "profile covers one exact pushed setting"
                                if profile_active
                                else "generic response, not measured"
                            )
                        ),
                        process="C-41"
                        if cls == "color_neg"
                        else ("E-6" if is_rev else "B&W"),
                        developer="standard process (series)"
                        if has_dev_series
                        else "unspecified",
                        ei="",
                        raw_value=(
                            str(f["development_series"]["points"])
                            if has_dev_series
                            else ""
                        ),
                        transformation=dev_note,
                        generated_field=(
                            "grain_model.json development_series"
                            if has_dev_series
                            else "computed in main.rs push_response()"
                        ),
                        runtime_function=(
                            "measured_development_gain()"
                            if has_dev_series and push > 0
                            else "push_response() in main.rs"
                        ),
                        activation_condition=(
                            "development > 0 with measured series"
                            if has_dev_series
                            else "any non-profile setting"
                        ),
                        overriding_source="scan profile" if profile_active else "none",
                        status=dev_status,
                        active_label=dev_label,
                        proposed_use=(
                            "Measured push response (RMS only)"
                            if has_dev_series
                            else "Estimated push/pull response"
                        ),
                        next_verification=(
                            "Fixed size on push is an assumption"
                            if has_dev_series
                            else "Validate generic rule against independent measurements"
                        ),
                    )
                )
            if name in (HP5, BWXX):
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="development",
                        candidate="push_latitude_reference",
                        candidate_source_id=(f.get("push") or {}).get("src")
                        or ((f.get("ei_range") or {}).get("source") or ""),
                        evidence_type=(f.get("push") or {}).get("confidence")
                        or (f.get("ei_range") or {}).get("confidence")
                        or "estimated",
                        source_conditions=str(
                            f.get("push") or f.get("ei_range") or "class default"
                        ),
                        raw_value=f"push={f.get('push')} ei_range={f.get('ei_range')}",
                        transformation="push_latitude_stops(): push.stops, else log2(ei_range.max/iso), else class default",
                        generated_field="grain_model.json push / ei_range",
                        runtime_function="push_latitude_stops() in main.rs",
                        activation_condition="generic push_response",
                        status="indirectly used",
                        proposed_use="Stops before generic response damps to 35%",
                        next_verification="No matched push series for pictorial stocks",
                    )
                )

            # ---------- halation ---------------------------------------------
            hal = f.get("halation") or {}
            rows.append(
                make_row(
                    stock=name,
                    film_class=cls,
                    iso=iso,
                    condition=cond,
                    property="halation",
                    candidate="halation_model"
                    if hal.get("enabled")
                    else "anti_halation_assumed",
                    candidate_source_id=hal.get("source") or "",
                    evidence_type="derived" if hal.get("enabled") else "assumed",
                    source_conditions=f"enabled={hal.get('enabled')} intensity={hal.get('intensity')} radius_um={hal.get('radius_um')}",
                    units="radius um / gain",
                    raw_value=hal.get("radius_um", 0),
                    transformation=(
                        "Reflection (layered): two Gaussian blurs sigma*0.42/1.6, red-weighted return; Glow (classic)"
                        if hal.get("enabled")
                        else "none (assumed anti-halation suppression)"
                    ),
                    generated_field="grain_model.json halation",
                    runtime_function="halation::Reflection::new / Glow::new",
                    activation_condition="halation.enabled && scan.halo > 0",
                    status=(
                        "active"
                        if hal.get("enabled") and c["kind"] == "layered"
                        else ("conditional" if hal.get("enabled") else "not_used")
                    ),
                    proposed_use="Colour-dependent scatter for CineStill stocks only",
                    next_verification="No measured PSF; compare radial mixtures on edge profiles",
                )
            )

            # ---------- aging ------------------------------------------------
            rows.append(
                make_row(
                    stock=name,
                    film_class=cls,
                    iso=iso,
                    condition=cond,
                    property="aging",
                    candidate="aging_model",
                    candidate_source_id="model:compute_aging_effects",
                    evidence_type="creative_estimate",
                    source_conditions="age 0-10 yr, storage -18..25 C; rate doubles per +10 C",
                    raw_value="fog_max 0.45 colour / 0.35 B&W; tau 12/25 yr",
                    transformation="grain_boost=1+0.25*fog_frac; warm_shift colour; fog veil",
                    generated_field="computed in main.rs",
                    runtime_function="compute_aging_effects()",
                    activation_condition="film_age_years > 0",
                    status="conditional",
                    proposed_use="Optional creative aging; keep visibly creative",
                    next_verification="Do not infer processing history from images",
                )
            )

            # ---------- unused / reference-only sources ----------------------
            if has_manual:
                m = d.manual[name]
                mtype = next(iter(m))
                rows.append(
                    make_row(
                        stock=name,
                        film_class=cls,
                        iso=iso,
                        condition=cond,
                        property="tone",
                        candidate="manual_curves",
                        candidate_source_id=(m[mtype] or {}).get("source", ""),
                        evidence_type=(m[mtype] or {}).get("confidence", ""),
                        source_conditions=(m[mtype] or {}).get("notes", ""),
                        raw_value=mtype,
                        transformation="stored in grain_data.json films[name].curves; not read by the Rust renderer",
                        generated_field="tools/extracted/manual_curves.json -> tools/grain_data.json",
                        runtime_function="none",
                        activation_condition="never at runtime",
                        overriding_source="H1 measured_profiles curves"
                        if h1
                        else "reversal_bw_curves vector trace",
                        status="reference only",
                        proposed_use="Historical reference / cross-check only",
                        next_verification="Confirm no caller depends on it",
                    )
                )

        # per-stock once rows
        rows.append(
            make_row(
                stock=name,
                film_class=cls,
                iso=iso,
                condition="all",
                property="colour",
                candidate="legacy_app_baseline_payload",
                candidate_source_id="app_baseline",
                evidence_type="unverified",
                source_conditions="fixed.json/color.json/variation.json/more.json/imagecolors.json snapshot",
                raw_value="grain_color, variation, opacity, crossover, exposure_response",
                transformation="overlay (Grain Overlay) only; Film Simulation uses dye table / COMMON-INDEPENDENT fallback",
                generated_field="tools/grain_data.json.films[].app_baseline",
                runtime_function="grain_color()/apply_color_crossover()/generate_grains_advanced (overlay only)",
                activation_condition="Grain Overlay workflow",
                status="legacy",
                proposed_use="Keep for overlay; do not import into Film Simulation without evidence",
                next_verification="Verify Overlay-only fields before touching simulation",
            )
        )
        rows.append(
            make_row(
                stock=name,
                film_class=cls,
                iso=iso,
                condition="all",
                property="tone",
                candidate="imagecolors_legacy",
                candidate_source_id="app_baseline:imagecolors.json",
                evidence_type="unverified",
                source_conditions="luminance/color/contrast/exposure response tables",
                transformation="not read by any runtime code path",
                generated_field="imagecolors.json",
                runtime_function="none",
                activation_condition="never",
                status="reference only",
                proposed_use="Archive only",
                next_verification="Candidate for future cleanup; not used",
            )
        )
    return rows


def main():
    d = Data()
    rows = build_rows(d)
    OUT.mkdir(parents=True, exist_ok=True)
    fields = list(rows[0].keys())
    csv_path = OUT / "existing-data-audit.csv"
    with csv_path.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=fields)
        w.writeheader()
        w.writerows(rows)
    n_stocks = len({r["stock"] for r in rows})
    print(f"wrote {csv_path} ({len(rows)} rows, {n_stocks} stocks)")
    print("status counts:")
    for k, v in Counter(r["status"] for r in rows).most_common():
        print(f"  {k}: {v}")
    print("property counts:")
    for k, v in Counter(r["property"] for r in rows).most_common():
        print(f"  {k}: {v}")


if __name__ == "__main__":
    main()
