//! Grain for finished sRGB positives. All lengths refer to the film plane.
//! A seed identifies a random field, independent of tile order and thread count.
use super::data::{film_stocks, grain_models, FilmStock, GrainModel, HalationModel};
use super::stochastic_grain::{cell_seed, channel_curve_rms, h1_stock, resolve_h1_curve};
use super::{class_weight, compute_aging_effects, grain_index, push_response, GrainParams};
use image::{ImageBuffer, Luma, Rgba};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

mod gpu;
mod halation;
mod layers;

pub(super) type Photo = ImageBuffer<Rgba<u16>, Vec<u16>>;
type Mask = ImageBuffer<Luma<f32>, Vec<f32>>;
const FRAME_UM: f32 = 36_000.;
const PITCH: f32 = 6.35; // 4000 dpi
const SIDE: usize = 7;
const N: usize = SIDE * SIDE;
const COMMON: f32 = 0.8;
const INDEPENDENT: f32 = 0.6;
const VISUAL: [f32; 3] = [0.2126, 0.7152, 0.0722];

// Largest crop of the given aspect that fits a 24 × 36 mm gate, in either
// orientation. A square uses 24 × 24 mm and a panorama keeps the full 36 mm.
fn pixel_pitch(w: u32, h: u32) -> f32 {
    (FRAME_UM / w.max(h) as f32).min(24_000. / w.min(h) as f32)
}

#[derive(Clone, Deserialize)]
pub(super) struct Scan {
    #[serde(default)]
    pub layered: bool,
    pub rms_reference: bool,
    pub dye_clouds: bool,
    pub developer: Option<String>,
    pub exposure: f32,
    pub softness: f32,
    pub halo: f32,
    pub dpi: u32,
}

impl Scan {
    pub fn validate(&self) -> Result<(), String> {
        if !(-2.0..=2.0).contains(&self.exposure)
            || !(0.0..=8.0).contains(&self.softness)
            || !(0.0..=2.0).contains(&self.halo)
            || !matches!(self.dpi, 2000 | 4000)
            || !matches!(
                self.developer.as_deref(),
                None | Some(
                    "D-76" | "XTOL" | "Rodinal" | "FX-39 II" | "Wehner/Jobo Alpha" | "SPUR SD2525"
                )
            )
        {
            return Err("Invalid scan settings".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Bin {
    d: f32,
    sigma: f32,
    skew: f32,
    kurtosis: f32,
    taps: Vec<f32>,
}

fn profiles() -> &'static HashMap<String, Vec<Bin>> {
    static DATA: OnceLock<HashMap<String, Vec<Bin>>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../scan_kernels.json"))
            .expect("compiled scan kernel data")
    })
}

fn profile_id(p: &GrainParams) -> Option<&'static str> {
    match (p.film_stock.as_str(), p.exposure_compensation) {
        ("Ilford HP5 Plus", 2.0) => Some("hp5-plus-ei1600-1pass"),
        ("CineStill BwXX", 0.0) => Some("bwxx-1pass"),
        ("CineStill BwXX", 2.0) => Some("bwxx-push2"),
        _ => None,
    }
}

// Intermediate BwXX pushes blend the two measured scan profiles linearly in
// push fraction. Only the endpoints (EI 250 and EI 1000) were scanned; this
// removes the earlier discontinuity where 0 < push < 2 fell back to the
// parent Double-X estimate. The intermediate kernels remain an interpolation.
fn interpolated_bwxx_profile(p: &GrainParams) -> Option<Vec<Bin>> {
    if p.film_stock != "CineStill BwXX"
        || p.exposure_compensation <= 0.
        || p.exposure_compensation >= 2.
    {
        return None;
    }
    let a = profiles().get("bwxx-1pass")?;
    let b = profiles().get("bwxx-push2")?;
    if a.len() != b.len() {
        return None;
    }
    let t = p.exposure_compensation / 2.;
    let mut result = Vec::with_capacity(a.len());
    for (lo, hi) in a.iter().zip(b) {
        if (lo.d - hi.d).abs() > 1e-6 || lo.taps.len() != 49 || hi.taps.len() != 49 {
            return None;
        }
        let mut taps = [0f32; 49];
        for (i, tap) in taps.iter_mut().enumerate() {
            *tap = lo.taps[i] + (hi.taps[i] - lo.taps[i]) * t;
        }
        normalize_vec(&mut taps);
        result.push(Bin {
            d: lo.d,
            sigma: lo.sigma + (hi.sigma - lo.sigma) * t,
            skew: lo.skew + (hi.skew - lo.skew) * t,
            kurtosis: lo.kurtosis + (hi.kurtosis - lo.kurtosis) * t,
            taps: taps.to_vec(),
        });
    }
    Some(result)
}

fn has_scan_profile(p: &GrainParams) -> bool {
    profile_id(p).is_some()
        || (p.film_stock == "CineStill BwXX"
            && p.exposure_compensation > 0.
            && p.exposure_compensation < 2.)
}

// Catalogue coverage, including conditions that are inactive in this proof.
pub(super) fn coverage(name: &str, model: &GrainModel) -> Vec<(&'static str, &'static str)> {
    let bw = model.film_type.as_deref() == Some("bw_neg");
    let dye = dye_profile(name).is_some();
    let spatial = match name {
        "Ilford HP5 Plus" => {
            "Measured scan spectra at EI 1600 only. Other settings use a tone-dependent normalized-kernel shape prior with estimated amplitude."
        }
        "CineStill BwXX" => {
            "Measured Double-X spectra at EI 250 and 1000; intermediate pushes blend those measured profiles. Negative pulls use a normalized-kernel shape prior with estimated amplitude."
        }
        _ => "Estimated size and clustering. No stock-specific scan spectrum.",
    };
    let tone = if name == "CineStill 800T" {
        "CineStill Cs41 characteristic curve plus VISION3 500T ECN-2 granularity proxy; Cs41 drives density indexing and local slopes."
    } else if name == "Kodak Portra 800" {
        "Digitized E-4040 curves for EI 800, Push 1 and Push 2 guide layer balance and H&D slope; PGI sets relative strength. Push 1/2 are linearly interpolated at half stops."
    } else if layers::chart(name).is_some() {
        if model.graininess.as_ref().and_then(|g| g.metric.as_deref()) == Some("pgi") {
            "Digitized C-41 curves guide layer balance and estimated H&D slope; PGI sets relative strength."
        } else {
            "Digitized C-41 curves guide layer balance and H&D slope; 48 µm RMS sets strength."
        }
    } else if dye && h1_stock(name) != name {
        "VISION3 ECN-2 proxy. C-41 response unmeasured."
    } else if dye {
        "Digitized ECN-2 RGB granularity and H-1 sensitometric curves."
    } else if bw && layers::extra_chart(name).is_some() {
        "Digitized B&W characteristic curve guides H&D slope; grain size, push response and scan-level texture remain estimated unless a measured scan profile applies."
    } else if bw && matches!(name, "Ilford HP5 Plus" | "CineStill BwXX") {
        "Density bins at the measured scan settings. Otherwise modelled."
    } else if model.film_type.as_deref() == Some("color_rev") {
        let extra = layers::extra_chart(name).is_some();
        if name == "Kodak Ektachrome E100" {
            "Digitized Ektachrome E100 E-6 characteristic curves guide H&D slope with the finite-dye reversal model; high-density texture above D≈1.4 follows Ektachrome 5294 sibling granularity (a labelled estimate, not an E100 measurement)."
        } else if extra {
            "Digitized E-6 characteristic curves guide H&D slope with the estimated finite-dye reversal model; grain size and RGB differences remain estimated."
        } else {
            "Modelled reversal: fine highlights, coarser shadows and reduced variation near maximum density."
        }
    } else {
        "Class H&D slope fallback for a negative without digitized curve; estimated tone response."
    };
    let mut rows = vec![("Tone", tone), ("Texture", spatial)];
    if !bw {
        rows.push((
            "RGB",
            if dye {
                "Calculated dye overlap. Scan covariance unverified."
            } else {
                "Estimated channel mixing and spatial differences."
            },
        ));
        rows.push((
            "Halation",
            if model.halation.as_ref().is_some_and(|h| h.enabled) {
                "Modelled red scatter. No measured halo profile."
            } else {
                "Suppression assumed. Residual scatter unmeasured."
            },
        ));
    }
    rows.push((
        "Development",
        if model.development_series.is_some() {
            "Measured C-41 push series for 48 µm RMS at fixed density; spatial change with push unmeasured."
        } else if study_default(name, model).is_some() {
            "D-76 microscope fit anchors default Film Simulation RMS. Push and pull are estimated."
        } else if developer_study().films.contains_key(name) {
            "Optional microscope RMS fits at one density. Push response modelled."
        } else if model.push.is_some() || model.ei_range.is_some() {
            "Documented exposure range. Grain change outside scan profiles modelled."
        } else {
            "Estimated from film class."
        },
    ));
    rows
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct EvidenceItem {
    /// Property the evidence drives: Film, Strength, Texture, Tone, Colour, Development, Halation, Size, Uncertainty.
    pub(super) property: &'static str,
    /// Concise active source, e.g. "48 µm diffuse RMS" or "Measured scan profile".
    pub(super) source: String,
    /// Evidence class: measured, interpolated, datasheet, derived, calculated, estimated, modelled, assumed, digitized, proxy, relative, reference.
    pub(super) evidence: &'static str,
    /// Why this source is active, including units and limits.
    pub(super) detail: String,
}

#[derive(Clone, Serialize)]
pub(super) struct Provenance {
    strength: String,
    texture: &'static str,
    colour: &'static str,
    conditions: String,
    /// Structured, per-property explanation of the active model. Built from the
    /// same selection values that drive the render (see ActiveModel).
    evidence: Vec<EvidenceItem>,
}

/// Resolved model flags computed once per render and shared by both the
/// summary `Provenance` strings and the structured `EvidenceItem` rows so the
/// two descriptions can never drift apart.
struct ActiveModel<'a> {
    p: &'a GrainParams,
    model: &'a GrainModel,
    stock: &'a FilmStock,
    scan: &'a Scan,
    profile: Option<&'a str>,
    target: Option<&'a RmsReference>,
    dye_table: Option<&'a [DyePoint]>,
    layered: bool,
    render_extra_label: Option<&'a str>,
    color: bool,
    is_bw: bool,
    reversal: bool,
    clouds: bool,
    has_c41_chart: bool,
    has_push_chart: bool,
    extra_chart: Option<&'static layers::Chart>,
    has_h1: bool,
    h1_parent: &'a str,
    has_vision3_curve: bool,
    shape_prior: bool,
    shape_prior_active: bool,
    is_pgi: bool,
    has_halo: bool,
}

impl<'a> ActiveModel<'a> {
    #[allow(clippy::too_many_arguments)]
    fn resolve(
        p: &'a GrainParams,
        model: &'a GrainModel,
        stock: &'a FilmStock,
        scan: &'a Scan,
        profile: Option<&'a str>,
        target: Option<&'a RmsReference>,
        dye_table: Option<&'a [DyePoint]>,
        layered: bool,
        clouds: bool,
        shape_prior_active: bool,
        render_extra_label: Option<&'a str>,
    ) -> Self {
        let name = p.film_stock.as_str();
        let is_bw = model.film_type.as_deref() == Some("bw_neg");
        Self {
            p,
            model,
            stock,
            scan,
            profile,
            target,
            dye_table,
            layered,
            render_extra_label,
            color: !is_bw,
            is_bw,
            reversal: model.film_type.as_deref() == Some("color_rev"),
            clouds,
            has_c41_chart: layers::chart(name).is_some(),
            has_push_chart: layers::chart_for(name, p.exposure_compensation).is_some(),
            extra_chart: layers::extra_chart(name),
            has_h1: resolve_h1_curve(name).is_some(),
            h1_parent: h1_stock(name),
            has_vision3_curve: vision3_curve(name).is_some(),
            shape_prior: shape_prior_profile(name, profile.is_some()).is_some(),
            shape_prior_active,
            is_pgi: model.graininess.as_ref().and_then(|g| g.metric.as_deref()) == Some("pgi"),
            has_halo: model
                .halation
                .as_ref()
                .is_some_and(|h| h.enabled && scan.halo > 0.),
        }
    }

    fn build_provenance(&self) -> Provenance {
        let mut info = provenance(self);
        info.evidence = resolve_evidence(self);
        info
    }
}

// Describe the inputs actually selected for this proof, separately from the
// stock catalogue (which can include measurements at other settings).
fn provenance(active: &ActiveModel<'_>) -> Provenance {
    let p = active.p;
    let model = active.model;
    if let Some(id) = active.profile {
        let (source, scan) = match id {
            "hp5-plus-ei1600-1pass" => ("HP5 Plus EI 1600 (+2)", "114 frames, single pass"),
            "bwxx-1pass" => ("Double-X EI 250", "124 frames, single pass"),
            "bwxx-push2" => (
                "Double-X EI 1000 (+2)",
                "37 frames, three passes. Push and scanner softness cannot be separated",
            ),
            "bwxx-interpolated" => (
                "Double-X EI 250–1000 blended",
                "linear interpolation of the measured EI 250 and EI 1000 scan profiles; intermediate pushes were not separately scanned",
            ),
            _ => unreachable!("unknown compiled scan profile"),
        };
        let measured = id != "bwxx-interpolated";
        return Provenance {
            strength: format!(
                "{} · {source}",
                if measured { "Measured" } else { "Interpolated" }
            ),
            texture: if measured {
                "Fitted to measured scan spectra"
            } else {
                "Interpolated from measured scan spectra"
            },
            colour: "Neutral grain",
            conditions: format!("4000 dpi · {scan}. Developer unspecified."),
            evidence: Vec::new(),
        };
    }

    let name = p.film_stock.as_str();
    let grain = model.graininess.as_ref();
    let (strength, mut conditions) = if active.has_h1 {
        let parent = active.h1_parent;
        let reference = if parent == name {
            "ECN-2 · digitized Kodak curves.".into()
        } else if name == "CineStill 800T" {
            "CineStill C-41 characteristic curves digitized; Cs41 sets density indexing and local slopes; grain strength from Kodak Vision3 500T ECN-2 proxy."
                .into()
        } else {
            format!("{parent} ECN-2 proxy. C-41 results may differ.")
        };
        let basis = if active.dye_table.is_some() {
            "48 µm RGB RMS curves"
        } else {
            "Relative RGB curve ratios"
        };
        (basis.into(), reference)
    } else if let Some(r) = active.target {
        if let Some(developer) = r.developer {
            let label = if r.default_study {
                format!(
                    "{developer} study baseline · 48 µm equivalent RMS {:.1}",
                    r.rms
                )
            } else {
                format!("{developer} · 48 µm equivalent RMS {:.1}", r.rms)
            };
            let conditions = if r.default_study {
                "Schmidt microscope fit · D=1 assumed gross. Stock default replaces the estimated Film Simulation RMS anchor; push/pull and tone response remain modelled."
            } else {
                "Schmidt microscope fit · D=1 assumed gross. Modelled tone response."
            };
            (label, conditions.into())
        } else {
            let source = if name == "CineStill BwXX" {
                "Derived from Double-X in D-96"
            } else {
                "Manufacturer datasheet"
            };
            let basis = grain
                .and_then(|g| g.density_basis.as_deref())
                .unwrap_or_default();
            (
                format!("48 µm RMS {} · {basis} D=1.0", r.rms),
                format!("{source}. Modelled tone response."),
            )
        }
    } else {
        let scale = if active.is_pgi {
            "Relative · Print Grain Index"
        } else {
            "Relative stock scale"
        };
        let response = if active.has_c41_chart {
            "Digitized C-41 curves available for layered texture. Grain response estimated."
        } else if active.extra_chart.is_some() {
            "Digitized H&D characteristic curve available for layered texture. Grain response estimated."
        } else {
            "Modelled tone response."
        };
        (scale.into(), response.into())
    };
    if active.has_vision3_curve && active.dye_table.is_some() {
        if name == "CineStill 800T" {
            conditions.push_str(
                " Digitized Cs41 sensitometric curve sets relative-log-H density indexing and local inverse slopes; VISION3 500T H-1 dye/granularity table proxy.",
            );
        } else {
            conditions.push_str(
                " Digitized H-1 sensitometric curves set relative-log-H density indexing and local inverse slopes.",
            );
        }
    }
    if p.exposure_compensation != 0. {
        conditions.push_str(&format!(
            " Modelled development: {:+} stops.",
            p.exposure_compensation
        ));
        if p.exposure_compensation > 0. && model.development_series.is_some() {
            conditions.push_str(" Push scales from the measured extended-development series.");
        }
    }
    // Only HP5 Plus and BwXX carry measured scan profiles, and only at the
    // settings handled above. Every other setting uses an estimate; say so
    // where the reference switches.
    if matches!(name, "Ilford HP5 Plus" | "CineStill BwXX") {
        conditions.push_str(" No scan profile at this setting; estimated response.");
        if active.layered && active.shape_prior {
            conditions.push_str(
                " Normalized shape prior from measured 7×7 scan kernels (tone-dependent); amplitude and development estimated.",
            );
        }
    }
    if matches!(model.film_type.as_deref(), Some("bw_neg" | "color_neg"))
        && !active.has_c41_chart
        && active.extra_chart.is_none()
        && !active.has_h1
    {
        conditions.push_str(" No digitized H&D curve; class-level tone slope estimated.");
    }
    let texture = if active.layered {
        if active.shape_prior_active {
            "Modelled envelope · measured normalized scan-kernel shape prior"
        } else if active.clouds {
            "Modelled layers · dye clouds and clusters"
        } else if active.color {
            "Modelled layers · one scale per layer"
        } else {
            "Modelled fine, medium and coarse silver grain"
        }
    } else if active.clouds {
        "Modelled dye clouds and clusters"
    } else {
        "Modelled single scale"
    };
    let colour = if active.dye_table.is_some() {
        "Calculated dye overlap"
    } else if active.is_bw {
        "Neutral grain"
    } else if active.layered {
        "Estimated RGB mixing and channel textures"
    } else {
        "Assumed RGB correlation (0.64)"
    };
    if active.layered {
        if active.has_halo {
            conditions.push_str(" Estimated color-dependent halation.");
        }
        if name == "Kodak Ektachrome E100" {
            conditions.push_str(
                " High-density texture above D≈1.4 uses Ektachrome 5294 sibling granularity as a labelled proxy (not an E100 measurement).",
            );
        }
        if name == "Kodak Portra 800" && p.exposure_compensation > 0. {
            conditions.push_str(
                " Push tone modulation uses E-4040 Push 1/2 characteristic curves (linearly interpolated at half stops).",
            );
        }
        if let Some(label) = active.render_extra_label {
            conditions.push_str(&format!(
                " Tone slope follows digitized {label} (local H&D slope, normalized at the RMS reference density)."
            ));
        }
    }
    Provenance {
        strength,
        texture,
        colour,
        conditions,
        evidence: Vec::new(),
    }
}

fn evidence_item(
    property: &'static str,
    source: impl Into<String>,
    evidence: &'static str,
    detail: impl Into<String>,
) -> EvidenceItem {
    EvidenceItem {
        property,
        source: source.into(),
        evidence,
        detail: detail.into(),
    }
}

fn fmt_num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

fn film_class_label(t: Option<&str>) -> &'static str {
    match t {
        Some("bw_neg") => "B&W negative",
        Some("color_neg") => "Colour negative (C-41/ECN-2)",
        Some("color_rev") => "Colour reversal (E-6)",
        _ => "Film",
    }
}

fn family_description(family: Option<&str>) -> &'static str {
    match family {
        Some("tabular") => "tabular T-grain emulsion",
        Some("core_shell") => "core-shell tabular emulsion",
        Some("sigma") => "sigma / super-fine emulsion",
        Some("cubic") => "cubic-grain emulsion",
        _ => "emulsion of unrecorded morphology",
    }
}

fn catalogue_graininess_text(model: &GrainModel) -> String {
    let Some(g) = model.graininess.as_ref() else {
        return "not recorded".into();
    };
    let value = g.value.unwrap_or_default();
    if g.metric.as_deref() == Some("pgi") {
        return format!(
            "Print Grain Index {} (35 mm 4×6 in at 14 in; print metric, not RMS)",
            fmt_num(value)
        );
    }
    let mut s = format!("RMS {} diffuse", fmt_num(value));
    if let Some(aperture) = g.aperture_um {
        s.push_str(&format!(" · {aperture:.0} µm aperture"));
    }
    if let Some(density) = g.at_density {
        let basis = match g.density_basis.as_deref() {
            Some("gross") => "gross",
            _ => "net",
        };
        s.push_str(&format!(" · {basis} D={density}"));
    }
    if let Some(confidence) = g.confidence.as_deref() {
        s.push_str(&format!(" · {confidence}"));
    }
    s
}

/// Build the per-property explanation of the active model. It mirrors the
/// selection already made in `render_proof_with_extra`: the same profile,
/// target, dye table, chart and layer state decide every row, so the UI never
/// describes a source the renderer did not use.
fn resolve_evidence(active: &ActiveModel<'_>) -> Vec<EvidenceItem> {
    let p = active.p;
    let model = active.model;
    let stock = active.stock;
    let scan = active.scan;
    let profile = active.profile;
    let target = active.target;
    let dye_table = active.dye_table;
    let layered = active.layered;
    let name = p.film_stock.as_str();
    let push = p.exposure_compensation;
    let reversal = active.reversal;
    let is_bw = active.is_bw;
    let clouds = active.clouds;
    let family = model.morphology.as_ref().and_then(|m| m.family.as_deref());
    let mut rows = Vec::new();

    rows.push(evidence_item(
        "Film",
        format!(
            "{} · ISO {}",
            film_class_label(model.film_type.as_deref()),
            model.iso.unwrap_or(0)
        ),
        "catalogue",
        format!(
            "{} · catalogue graininess: {}.",
            family_description(family),
            catalogue_graininess_text(model)
        ),
    ));

    // ----- strength -----
    if let Some(id) = profile {
        let measured = id != "bwxx-interpolated";
        let (source, detail) = match id {
            "hp5-plus-ei1600-1pass" => (
                "Measured scan profile · HP5 Plus EI 1600 (+2)",
                "114 frames, single pass, 4000 dpi; 29 density bins with sigma, moments and 7×7 spectral kernels. This setting only.",
            ),
            "bwxx-1pass" => (
                "Measured scan profile · Double-X EI 250",
                "124 frames, single pass, 4000 dpi; 30 density bins. This setting only.",
            ),
            "bwxx-push2" => (
                "Measured scan profile · Double-X EI 1000 (+2)",
                "37 frames, three passes, 4000 dpi; 30 density bins. Push and scanner softness cannot be separated.",
            ),
            _ => (
                "Interpolated scan profile · Double-X EI 250–1000",
                "Linear blend of the measured EI 250 and EI 1000 profiles in push fraction; intermediate pushes were not separately scanned.",
            ),
        };
        rows.push(evidence_item(
            "Strength",
            source,
            if measured { "measured" } else { "interpolated" },
            detail,
        ));
    } else if active.has_h1 {
        let parent = active.h1_parent;
        let proxy = parent != name;
        let rgb = rgb_reference(name)
            .map(|[r, g, b]| format!("{r:.2} / {g:.2} / {b:.2}"))
            .unwrap_or_else(|| "n/a".into());
        if dye_table.is_some() {
            rows.push(evidence_item(
                "Strength",
                if proxy {
                    format!("VISION3 H-1 curves + dye table · {parent} ECN-2 proxy")
                } else {
                    "VISION3 H-1 RGB granularity curves".into()
                },
                if proxy { "proxy" } else { "measured" },
                format!(
                    "RGB RMS at green D-min+1.0: {rgb}. 48 µm per-channel curves drive the dye table{}.",
                    if proxy {
                        "; C-41 stock using an ECN-2 proxy, results may differ"
                    } else {
                        ""
                    }
                ),
            ));
        } else {
            rows.push(evidence_item(
                "Strength",
                if proxy {
                    format!("VISION3 H-1 relative RGB ratios · {parent} ECN-2 proxy")
                } else {
                    "VISION3 H-1 relative RGB ratios".into()
                },
                if proxy { "proxy" } else { "measured" },
                "Relative mode: per-density curve ratios scaled by family index; dye table bypassed.",
            ));
        }
    } else if let Some(t) = target {
        if let Some(developer) = t.developer {
            if t.default_study {
                rows.push(evidence_item(
                    "Strength",
                    format!("D-76 study baseline · 48 µm equivalent RMS {:.1}", t.rms),
                    "measured",
                    "Schmidt microscope fit at optical D≈1.0 (assumed gross). Replaces the estimated Layered RMS anchor; push/pull and tone remain modelled.",
                ));
            } else {
                rows.push(evidence_item(
                    "Strength",
                    format!("Developer study · {developer}"),
                    "measured",
                    format!(
                        "48 µm equivalent RMS {:.1} at optical D≈1.0 (assumed gross); explicit override at normal development only.",
                        t.rms
                    ),
                ));
            }
        } else if name == "CineStill BwXX" {
            rows.push(evidence_item(
                "Strength",
                "Double-X 5222 datasheet RMS 14 · derived",
                "derived",
                "48 µm, net D=1.0 (target D=1.03), D-96 at 21 °C. Used only where no measured scan profile applies (push outside 0–2).",
            ));
        } else {
            let basis = model
                .graininess
                .as_ref()
                .and_then(|g| g.density_basis.as_deref())
                .unwrap_or("recorded");
            rows.push(evidence_item(
                "Strength",
                format!("48 µm diffuse RMS · {}", fmt_num(f64::from(t.rms))),
                "datasheet",
                format!(
                    "Aperture-calibrated against the published RMS at {basis} D≈{:.1} (target density {:.2}); no per-stock spectrum, so texture remains modelled.",
                    model
                        .graininess
                        .as_ref()
                        .and_then(|g| g.at_density)
                        .unwrap_or(1.0),
                    t.density
                ),
            ));
        }
    } else if active.is_pgi {
        rows.push(evidence_item(
            "Strength",
            "Print Grain Index · relative scale",
            "datasheet",
            "No 48 µm diffuse RMS is published; PGI stays on its own print-based relative scale and is never ranked against RMS.",
        ));
    } else {
        rows.push(evidence_item(
            "Strength",
            "Relative stock scale · estimated",
            "estimated",
            "No absolute anchor: class-family grain index × class weight × catalogue contrast. Relative ordering only.",
        ));
    }

    // ----- texture -----
    if let Some(id) = profile {
        let measured = id != "bwxx-interpolated";
        rows.push(evidence_item(
            "Texture",
            if measured {
                "Measured scan spectra · 7×7 kernels per density bin"
            } else {
                "Interpolated measured scan spectra · 7×7 kernels"
            },
            if measured { "measured" } else { "interpolated" },
            "Normalized spatial kernel and density-dependent amplitude from the scan. Bypasses synthetic layers, dye clouds and tone curves.",
        ));
    } else if layered {
        let model_name = if is_bw {
            "silver grains"
        } else if clouds {
            "dye clouds and clusters"
        } else {
            "one scale per layer"
        };
        let shape_prior = active.shape_prior;
        if shape_prior {
            rows.push(evidence_item(
                "Texture",
                "Measured normalized scan-kernel shape prior · 7×7 kernels per density",
                "estimated",
                "Tone-dependent normalized kernel shape and higher moments from the single-pass scan, applied at another development setting; amplitude/envelope and development remain estimated, and the prior 48 µm RMS envelope is preserved.",
            ));
        } else {
            rows.push(evidence_item(
                "Texture",
                format!("Modelled layers · {model_name}"),
                "estimated",
                format!(
                    "Three independent fine/medium/coarse populations, app-baseline cluster width {:.2} cells (unverified); no stock-specific scan spectrum.",
                    cluster_width(stock)
                ),
            ));
        }
    } else {
        rows.push(evidence_item(
            "Texture",
            "Modelled single scale",
            "estimated",
            "Classic reference path: one Gaussian or cloud kernel; no scan profile or layer populations.",
        ));
    }

    // ----- tone -----
    if let Some(id) = profile {
        rows.push(evidence_item(
            "Tone",
            if id == "bwxx-interpolated" {
                "Interpolated density bins"
            } else {
                "Measured density bins"
            },
            if id == "bwxx-interpolated" {
                "interpolated"
            } else {
                "measured"
            },
            "Tone response comes from the scan's per-density-bin amplitude and moments; no characteristic curve is applied.",
        ));
    } else if reversal && layered {
        if let Some(chart) = active.extra_chart {
            let mut detail = "Finite-dye reversal turnover plus a direct local H&D slope ratio (clamped 0.15–1.5), normalised at the RMS reference tone."
                .to_string();
            if name == "Kodak Ektachrome E100" {
                detail.push_str(" High-density texture above D≈1.4 also uses the Ektachrome 5294 sibling granularity proxy (labelled estimate).");
            }
            rows.push(evidence_item(
                "Tone",
                format!(
                    "Digitized {}",
                    chart.label.as_deref().unwrap_or("reversal curve")
                ),
                "digitized",
                detail,
            ));
        } else {
            rows.push(evidence_item(
                "Tone",
                "Modelled reversal turnover",
                "modelled",
                "Fine highlights and coarser shadows with finite-dye variance turnover; no stock-specific curve.",
            ));
        }
    } else if layered && active.has_h1 && dye_table.is_some() {
        if active.has_vision3_curve && name == "CineStill 800T" {
            rows.push(evidence_item(
                "Tone",
                "CineStill Cs41 + VISION3 500T H-1 granularity proxy",
                "proxy",
                "The stock's digitized Cs41 characteristic curve maps positive tone to relative log-H, green net density and per-channel local inverse slopes; the VISION3 500T H-1 granularity/dye table is indexed at that density. Grain strength/channel covariance remain the 500T ECN-2 proxy; highlight residuals are bounded to avoid clipping. Noise tone response only; clean image tone unchanged.",
            ));
        } else if active.has_vision3_curve {
            rows.push(evidence_item(
                "Tone",
                "Digitized VISION3 H-1 sensitometric + granularity curves",
                "measured",
                "H-1 RGB mean-density curves map positive tone to relative log-H and green net density, with per-channel local inverse slopes; the H-1 granularity/dye table is indexed at that density and highlight residuals are bounded to avoid clipping. Noise tone response only; clean image tone unchanged.",
            ));
        } else {
            rows.push(evidence_item(
                "Tone",
                "VISION3 H-1 density-indexed dye table · proxy",
                "proxy",
                "Per-channel density response inside the dye table (interpolated by green net density); generic density indexing and slope in RMS mode; C-41 response unmeasured.",
            ));
        }
    } else if layered && active.has_push_chart {
        let pushed = name == "Kodak Portra 800" && push > 0.;
        let (source, detail) = if name == "CineStill 800T" {
            (
                "CineStill Cs41 characteristic curve · Relative mode".to_string(),
                "Relative mode: dye table bypassed, so Cs41 fill and gamma-ratio slope are both applied alongside H-1 relative ratios.".to_string(),
            )
        } else if pushed {
            (
                "Kodak E-4040 Push 1/2 characteristic curves".to_string(),
                "Push chart selected at positive development (linear interpolation between curves at half stops); fill and variance-preserving H&D slope blend, normalised at 18% grey.".to_string(),
            )
        } else {
            (
                "Digitized C-41 characteristic curve".to_string(),
                "Layer fill plus local H&D slope blended sqrt((1+q²)/2), normalised at 18% grey or the stock's 48 µm reference tone. Mean density only; noise covariance not measured.".to_string(),
            )
        };
        rows.push(evidence_item("Tone", source, "digitized", detail));
    } else if layered && active.extra_chart.is_some() && dye_table.is_none() && !active.has_h1 {
        let chart = active.extra_chart.unwrap();
        rows.push(evidence_item(
            "Tone",
            format!(
                "Digitized {}",
                chart.label.as_deref().unwrap_or("H&D characteristic curve")
            ),
            "digitized",
            "Local H&D slope ratio blended sqrt((1+q²)/2) with the class slope, normalised at the stock reference density. Mean density only.",
        ));
    } else if layered
        && !reversal
        && dye_table.is_none()
        && !active.has_h1
        && active.extra_chart.is_none()
    {
        rows.push(evidence_item(
            "Tone",
            "Class H&D slope fallback",
            "estimated",
            if is_bw {
                "Logistic y(1−y) class shape (B&W range 2.6), variance-blended and normalised at the stock anchor. Fitted to published curves, not this stock's process."
            } else {
                "Logistic y(1−y) class shape (colour-negative range 3.4), variance-blended and normalised at the stock anchor. Fitted to published curves, not this stock's process."
            },
        ));
    } else if layered && active.has_h1 {
        rows.push(evidence_item(
            "Tone",
            "VISION3 H-1 relative curve response",
            if active.h1_parent == name { "measured" } else { "proxy" },
            "Relative mode: per-density H-1 RGB curve ratios drive the tone trend; dye table bypassed.",
        ));
    } else {
        rows.push(evidence_item(
            "Tone",
            "Flat density mapping",
            "modelled",
            "Generic tone slope with headroom taper only; Classic bypasses characteristic curves.",
        ));
    }

    // ----- colour -----
    if dye_table.is_some() {
        let proxy = active.h1_parent != name;
        rows.push(evidence_item(
            "Colour",
            if proxy {
                format!(
                    "Calculated dye overlap · {} ECN-2 proxy",
                    active.h1_parent
                )
            } else {
                "Calculated dye overlap · VISION3 dye table".into()
            },
            "calculated",
            if proxy {
                "First-order dye-density transmission and Status M products from the parent stock; channel correlations are calculated, not scanned."
            } else {
                "First-order dye-density transmission and Status M spectral products; inter-channel correlations are calculated predictions."
            },
        ));
    } else if is_bw {
        rows.push(evidence_item(
            "Colour",
            "Neutral grain",
            "modelled",
            "B&W residual is equal in R/G/B, so the photograph's underlying colour is preserved.",
        ));
    } else {
        rows.push(evidence_item(
            "Colour",
            "Estimated RGB coupling",
            "estimated",
            "0.8 shared + 0.6 independent per-channel noise (nominal correlation 0.64); channel texture is estimated, not measured.",
        ));
    }

    // ----- development -----
    if let Some(id) = profile {
        if id == "bwxx-interpolated" {
            rows.push(evidence_item(
                "Development",
                "Interpolated between measured EI 250 and EI 1000",
                "interpolated",
                "Blend in push fraction; no generic push gain. Endpoints are measured profiles.",
            ));
        } else {
            rows.push(evidence_item(
                "Development",
                "Measured profile fixed at this push",
                "measured",
                "Scan profile applies only at this exact setting; no generic gain is added.",
            ));
        }
    } else if let Some(ratio) = measured_development_gain(model, push) {
        rows.push(evidence_item(
            "Development",
            "Measured extended-development series · Aerocolor IV",
            "measured",
            format!(
                "RMS ratio ×{ratio:.3} interpolated from Kodak AS-2652 at matching density; spatial size is held fixed (unmeasured)."
            ),
        ));
    } else if push != 0. {
        let (size, amplitude) = push_response(Some(model), push);
        rows.push(evidence_item(
            "Development",
            format!("Modelled push/pull · {push:+} stops"),
            "modelled",
            format!(
                "Estimated cell size ×{size:.3} and amplitude ×{amplitude:.3}; documented latitude or class fallback, not a measurement of this stock."
            ),
        ));
    } else {
        rows.push(evidence_item(
            "Development",
            "Normal development · 0 stops",
            "reference",
            "Strength anchors are defined at normal development; changes with push/pull are modelled unless a measured profile or series applies.",
        ));
    }

    // ----- halation -----
    let halation = model.halation.as_ref();
    if halation.is_some_and(|h| h.enabled) {
        if scan.halo > 0. {
            let h = halation.unwrap();
            rows.push(evidence_item(
                "Halation",
                "Estimated colour halation",
                "estimated",
                format!(
                    "Red-weighted highlight scatter · radius {} µm · {} · halo ×{:.2}; no measured PSF ({} path).",
                    h.radius_um.unwrap_or(120.),
                    h.intensity.as_deref().unwrap_or("modelled"),
                    scan.halo,
                    if layered { "layered reflection" } else { "classic glow" }
                ),
            ));
        } else {
            rows.push(evidence_item(
                "Halation",
                "Halation off",
                "reference",
                "Halo slider at 0; no scatter is added.",
            ));
        }
    } else {
        rows.push(evidence_item(
            "Halation",
            "Suppressed · assumed",
            "assumed",
            "Anti-halation layer assumed; residual scatter is unmeasured for this stock.",
        ));
    }

    // ----- size / morphology -----
    if let Some(id) = profile {
        rows.push(evidence_item(
            "Size",
            if id == "bwxx-interpolated" {
                "Interpolated scan kernels"
            } else {
                "Measured scan kernels"
            },
            if id == "bwxx-interpolated" {
                "interpolated"
            } else {
                "measured"
            },
            "Spatial scale comes from the measured frequency content; no synthetic grain-size prior is used at this setting.",
        ));
    } else if let Some(size) = model.grain_size_um.as_ref() {
        let pitch = PITCH * (size.mean / 0.85).sqrt();
        rows.push(evidence_item(
            "Size",
            "Class grain-size prior",
            "estimated",
            format!(
                "{}: mean {:.2} µm, lognormal σ {:.2}; sets reference pitch {:.2} µm and morphology spread. Not a per-stock measurement.",
                family_description(family),
                size.mean,
                size.sigma.unwrap_or(0.35),
                pitch
            ),
        ));
    }

    // ----- uncertainty -----
    let uncertainty = if profile.is_some() {
        if name == "Ilford HP5 Plus" {
            "Measured at one scan setting. Per-roll spread is in film info; scanner noise exceeds 50% of total from D≈2.45, so high-density bins are lower bounds."
        } else {
            "Measured at one/two settings. Per-roll/pass spread is in film info; EI 1000 is a single three-pass roll (push and softness confounded)."
        }
    } else if active.has_h1 {
        "Channel strengths come from digitized curves and a calculated dye table; channel covariance and CineStill C-41 response are unverified."
    } else if active.has_c41_chart {
        "Characteristic curve is mean density only; it constrains tone, not noise covariance or grain size."
    } else if active.extra_chart.is_some() {
        "Characteristic curve is mean density only; the local-slope noise rule is an estimate awaiting real-scan validation."
    } else {
        "Grain size, morphology spread and clustering remain class estimates; no per-stock spatial spectrum or covariance is measured."
    };
    rows.push(evidence_item(
        "Uncertainty",
        "What is not known",
        "reference",
        uncertainty,
    ));

    rows
}

// Inverse of a positive scan curve, NOT -log10(positive brightness).
pub(super) fn negative_density(positive: f32) -> f32 {
    0.03 + 2.57 * positive.clamp(0., 1.).powf(1. / 1.45)
}

fn linear(x: f32) -> f32 {
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn srgb(x: f32) -> f32 {
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    }
}
fn luma(rgb: [f32; 3]) -> f32 {
    VISUAL[0] * rgb[0] + VISUAL[1] * rgb[1] + VISUAL[2] * rgb[2]
}
fn rgb(p: &Rgba<u16>) -> [f32; 3] {
    [p[0], p[1], p[2]].map(|v| v as f32 / 65535.)
}

// Reduce the clean highlight signal before blurring. This bounds memory and
// kernel width even at 100 MP. The source's alpha gates light emission.
struct Glow {
    core: Mask,
    skirt: Mask,
    gain: f32,
}
impl Glow {
    fn new(base: &Photo, h: &HalationModel, scan: &Scan, pixel_pitch: f32) -> Option<Self> {
        if !h.enabled || scan.halo == 0. {
            return None;
        }
        let (w, height) = base.dimensions();
        let edge = w.max(height) as f32;
        let shrink = (edge / 1024.).max(1.);
        let (mw, mh) = (
            (w as f32 / shrink).ceil() as u32,
            (height as f32 / shrink).ceil() as u32,
        );
        let mut mask = Mask::new(mw, mh);
        let strong = h.intensity.as_deref() == Some("strong");
        let knee = if strong { 0.52 } else { 0.68 };
        let gain = scan.exposure.exp2();
        mask.as_mut()
            .par_chunks_mut(mw as usize)
            .enumerate()
            .for_each(|(y, row)| {
                let y = y as u32;
                for (x, m) in row.iter_mut().enumerate() {
                    let x = x as u32;
                    let mut n = 0;
                    for sy in y * height / mh..(y + 1) * height / mh {
                        for sx in x * w / mw..(x + 1) * w / mw {
                            let p = base.get_pixel(sx, sy);
                            let excess =
                                (luma(rgb(p).map(linear)) * gain - knee).clamp(0., 1. - knee);
                            *m += excess * (p[3] as f32 / 65535.);
                            n += 1;
                        }
                    }
                    *m /= n as f32 * (1. - knee);
                }
            });
        if !mask.as_raw().iter().any(|v| *v > 0.) {
            return None;
        }
        let sigma = (h.radius_um.unwrap_or(120.) / (pixel_pitch * shrink)).max(0.4);
        Some(Self {
            core: image::imageops::blur(&mask, sigma),
            skirt: image::imageops::blur(&mask, sigma * 2.8),
            gain: scan.halo * if strong { 0.19 } else { 0.075 },
        })
    }
    fn scatter(&self, x: u32, y: u32, w: u32, h: u32) -> [f32; 3] {
        let u = (x as f32 + 0.5) / w as f32;
        let v = (y as f32 + 0.5) / h as f32;
        let sample = |m: &Mask| {
            image::imageops::sample_bilinear(m, u, v).unwrap_or(Luma([0.]))[0] * self.gain
        };
        let a = sample(&self.core);
        let b = sample(&self.skirt) * 0.36;
        [a + b, a * 0.21 + b * 0.06, a * 0.035]
    }
}

#[derive(Clone)]
struct Response {
    taps: [f32; N],
    adjacent: [f32; 3],
    amplitude: [f32; 3],
    // Unit noise sources are ordered shared, cyan, magenta, yellow.
    colour: [[f32; 4]; 3],
    skew: f32,
    tail: f32,
}

// Variance at fractional lattice positions depends on the four neighboring
// weights and their covariances. Compensate so enlargements don't show a
// repeating pattern of softer and stronger grain at the scan-cell pitch.
fn adjacent(taps: &[f32; N]) -> [f32; 3] {
    let (mut x, mut y, mut diagonal) = (0., 0., 0.);
    for (i, &v) in taps.iter().enumerate() {
        if i % SIDE > 0 {
            x += v * taps[i - 1];
        }
        if i >= SIDE {
            y += v * taps[i - SIDE];
            if i % SIDE > 0 {
                diagonal += v * taps[i - SIDE - 1] + taps[i - 1] * taps[i - SIDE];
            }
        }
    }
    [x, y, diagonal * 0.5]
}

fn normalize(taps: &mut [f32; N]) {
    let norm = taps.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    for t in taps {
        *t /= norm;
    }
}

// Real DFT of a centrosymmetric 7×7 function. The matrix is shared across
// stocks and render sizes.
fn transform(values: &[f32; N]) -> [f32; N] {
    static BASIS: OnceLock<[[f32; N]; N]> = OnceLock::new();
    let basis = BASIS.get_or_init(|| {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let dot = (i % SIDE) * (j % SIDE) + (i / SIDE) * (j / SIDE);
                (std::f32::consts::TAU * (dot % SIDE) as f32 / SIDE as f32).cos()
            })
        })
    });
    std::array::from_fn(|i| basis[i].iter().zip(values).map(|(a, b)| a * b).sum())
}

// Compute the covariance of box-averaged scan cells before sampling a smaller
// image. The overlap of two footprints at offset k is triangular in each axis.
// For integer ratios this is the covariance of explicit n×n area averaging.
// For fractional ratios we interpolate the overlap at scan-cell spacing.
fn integrate(taps: &mut [f32; N], ratio: f32) {
    if ratio <= 1. {
        return;
    }
    const SPAN: usize = SIDE * 2 - 1;
    let mut ac = [[0.; SPAN]; SPAN];
    for (i, &a) in taps.iter().enumerate() {
        for (j, &b) in taps.iter().enumerate() {
            ac[6 + i / SIDE - j / SIDE][6 + i % SIDE - j % SIDE] += a * b;
        }
    }
    let overlap: [[f32; SPAN]; SPAN] = std::array::from_fn(|lag| {
        std::array::from_fn(|k| {
            (ratio - ((lag as f32 - 6.) * ratio - (k as f32 - 6.)).abs()).max(0.) / (ratio * ratio)
        })
    });
    let dot = |a: &[f32; SPAN], b: &[f32; SPAN]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let mut folded = [0.; N];
    for (x, wx) in overlap.iter().enumerate() {
        let horizontal = ac.map(|row| dot(&row, wx));
        for (y, wy) in overlap.iter().enumerate() {
            folded[((y + 1) % SIDE) * SIDE + (x + 1) % SIDE] += dot(&horizontal, wy);
        }
    }
    // Zero-phase spectral factorization. Fold negative lags into the periodic
    // transform and re-center the impulse response at tap (3,3).
    *taps = spectral_factor(&transform(&folded));
}

fn spectral_factor(power: &[f32; N]) -> [f32; N] {
    let root = power.map(|v| v.max(0.).sqrt());
    let spatial = transform(&root);
    std::array::from_fn(|i| {
        spatial[((i / SIDE + 4) % SIDE) * SIDE + (i % SIDE + 4) % SIDE] / N as f32
    })
}

// Stephenson & Saunders (2007): average the two *power spectra*, not the
// spatial kernels. The finite cell aperture contributes a sinc² in each axis.
// The existing stock scale and size control subsequently scale the lattice.
fn dye_cloud_kernel(cluster_scale: f32) -> [f32; N] {
    cloud_spectrum(cluster_scale, 1.)
}

fn cloud_spectrum(cluster_scale: f32, scale: f32) -> [f32; N] {
    let pi = std::f32::consts::PI;
    let coefficient = (2. / (9. * pi)).cbrt();
    let axis = |i: usize| i.min(SIDE - i) as f32 / SIDE as f32;
    let aperture = |f: f32| {
        if f == 0. {
            1.
        } else {
            ((pi * f).sin() / (pi * f)).powi(2)
        }
    };
    let power = std::array::from_fn(|i| {
        let (x, y) = (axis(i % SIDE), axis(i / SIDE));
        let f2 = (x * x + y * y) / (PITCH * PITCH);
        let cloud = |d: f32| (-coefficient * (pi * d).powi(2) * f2).exp();
        (cloud(6.5 * scale) + cloud(15. * cluster_scale * scale)) * 0.5 * aperture(x) * aperture(y)
    });
    let mut taps = spectral_factor(&power);
    normalize(&mut taps);
    taps
}

#[derive(Deserialize)]
struct DyePoint {
    d: f32,
    mix: [[f32; 3]; 3],
}

#[derive(Deserialize)]
struct Vision3ResponseFile {
    films: HashMap<String, Vision3Curve>,
}

#[derive(Deserialize)]
struct Vision3Curve {
    first_log_h: f32,
    step_log_h: f32,
    min_density: [f32; 3],
    densities: Vec<[f32; 3]>,
}

fn vision3_curves() -> &'static HashMap<String, Vision3Curve> {
    static CURVES: OnceLock<HashMap<String, Vision3Curve>> = OnceLock::new();
    CURVES.get_or_init(|| {
        let file: Vision3ResponseFile =
            serde_json::from_str(include_str!("../../vision3_response.json"))
                .expect("compiled Vision3 H-1 sensitometric curves");
        let mut films = file.films;
        // CineStill 800T has its own digitized Cs41 characteristic curve on the
        // same 0.1 log-H grid and relative-log-H anchor. Reuse it for density
        // indexing and local inverse slopes; only the H-1 granularity/dye table
        // and spatial shape remain the labelled VISION3 500T ECN-2 proxy.
        if let Some(cs41) = layers::chart("CineStill 800T") {
            let densities = cs41.rgb();
            let min_density = std::array::from_fn(|ch| {
                densities.iter().map(|row| row[ch]).fold(f32::MAX, f32::min)
            });
            films.insert(
                "CineStill 800T".into(),
                Vision3Curve {
                    first_log_h: cs41.first_log_h(),
                    step_log_h: 0.1,
                    min_density,
                    densities: densities.to_vec(),
                },
            );
        }
        films
    })
}

fn vision3_curve(name: &str) -> Option<&'static Vision3Curve> {
    vision3_curves().get(name)
}

fn chart_log_h(tone: f32) -> f32 {
    (linear(tone) / 0.18).max(1e-6).log10()
}

fn encoded_tone_d_log_h(tone: f32) -> f32 {
    let light = linear(tone);
    if light <= 0. {
        return 0.;
    }
    let dsrgb_dlight = if tone <= 0.04045 {
        1. / 12.92
    } else {
        1.055 / 2.4 * light.powf(1. / 2.4 - 1.)
    };
    std::f32::consts::LN_10 * light * dsrgb_dlight
}

impl Vision3Curve {
    fn density_at(&self, log_h: f32) -> [f32; 3] {
        let last = self.densities.len().saturating_sub(1);
        if last == 0 {
            return self.densities.first().copied().unwrap_or([0.; 3]);
        }
        let u = ((log_h - self.first_log_h) / self.step_log_h).clamp(0., last as f32);
        let i = (u.floor() as usize).min(last);
        let j = (i + 1).min(last);
        let t = u - i as f32;
        std::array::from_fn(|ch| {
            self.densities[i][ch] + (self.densities[j][ch] - self.densities[i][ch]) * t
        })
    }

    fn gamma_at(&self, log_h: f32) -> [f32; 3] {
        let last = self.densities.len().saturating_sub(1);
        if last == 0 {
            return [0.05; 3];
        }
        let u = ((log_h - self.first_log_h) / self.step_log_h).clamp(0., last as f32);
        let i = (u.floor() as usize).min(last);
        let t = u - i as f32;
        let slope = |j: usize, ch: usize| {
            let lo = j.saturating_sub(1);
            let hi = (j + 1).min(last);
            (self.densities[hi][ch] - self.densities[lo][ch]) / ((hi - lo) as f32 * self.step_log_h)
        };
        std::array::from_fn(|ch| {
            let a = slope(i, ch);
            let next = slope((i + 1).min(last), ch);
            (a + t * (next - a)).abs().max(0.05)
        })
    }

    fn green_net_density(&self, log_h: f32) -> f32 {
        self.density_at(log_h)[1] - self.min_density[1]
    }

    fn inverse_slopes(&self, tone: f32) -> [f32; 3] {
        let log_h = chart_log_h(tone);
        let dtone = encoded_tone_d_log_h(tone);
        let gamma = self.gamma_at(log_h);
        std::array::from_fn(|ch| dtone / gamma[ch])
    }
}

fn dye_profile(name: &str) -> Option<&'static [DyePoint]> {
    static TABLE: OnceLock<HashMap<String, Vec<DyePoint>>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../dye_response.json"))
                .expect("compiled dye response")
        })
        .get(h1_stock(name))
        .map(Vec::as_slice)
}

// Each row is the local RGB density response to independent dye fluctuations.
// The table is aligned by log exposure and indexed by net green density. Treat
// each input component as a neutral-equivalent tone through its own row.
fn dye_mix(points: &[DyePoint], d: f32) -> [[f32; 4]; 3] {
    let hi = points.partition_point(|b| b.d < d).min(points.len() - 1);
    let (a, b) = (&points[hi.saturating_sub(1)], &points[hi]);
    let t = ((d - a.d) / (b.d - a.d).max(1e-7)).clamp(0., 1.);
    std::array::from_fn(|i| {
        let mut row = [0.; 4];
        for (j, value) in row[1..].iter_mut().enumerate() {
            *value = a.mix[i][j] + t * (b.mix[i][j] - a.mix[i][j]);
        }
        row
    })
}

#[derive(Deserialize)]
struct SiblingGranularity {
    channels: HashMap<String, Vec<[f32; 2]>>,
}

fn ek100d_5294() -> &'static SiblingGranularity {
    static CURVES: OnceLock<SiblingGranularity> = OnceLock::new();
    CURVES.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../tools/extracted/kodak_5294_granularity_curves.json"
        ))
        .expect("compiled Ektachrome 5294 granularity reference")
    })
}

fn interpolate_density_curve(points: &[[f32; 2]], density: f32) -> f32 {
    let d = density.clamp(points[0][0], points[points.len() - 1][0]);
    let hi = points.partition_point(|p| p[0] < d).min(points.len() - 1);
    if hi == 0 {
        return points[0][1];
    }
    let (a, b) = (points[hi - 1], points[hi]);
    let t = ((d - a[0]) / (b[0] - a[0]).max(1e-7)).clamp(0., 1.);
    a[1] + t * (b[1] - a[1])
}

// Ektachrome 5294/7294 is a close sibling of E100, not declared identical by
// Kodak. E100's scalar RMS 8 at gross D=1.0 stays the strength anchor; above
// D=1.4 this applies the 5294 sibling granularity shape/channel ratio relative
// to its D=1.4 value. At D<=1.4 it is exactly identity, so the existing
// reversal model and all RMS readbacks at D=1.0 are unchanged.
const E100D_SIBLING_MIN_DENSITY: f32 = 1.4;

fn ek100d_5294_factor(density: f32) -> [f32; 3] {
    if density <= E100D_SIBLING_MIN_DENSITY {
        return [1.; 3];
    }
    let curves = ek100d_5294();
    std::array::from_fn(|i| {
        let Some(points) = curves
            .channels
            .get(["red", "green", "blue"][i])
            .filter(|p| p.len() >= 2)
        else {
            return 1.;
        };
        let base = interpolate_density_curve(points, E100D_SIBLING_MIN_DENSITY);
        let value = interpolate_density_curve(points, density);
        if base > 1e-6 {
            (value / base).max(0.25)
        } else {
            1.
        }
    })
}

pub(super) fn rgb_reference(name: &str) -> Option<[f32; 3]> {
    Some(dye_mix(dye_profile(name)?, 1.).map(|row| row.iter().map(|v| v * v).sum::<f32>().sqrt()))
}

// Convolve the texture (never the input photograph) with the scanner PSF.
fn optics(taps: &mut [f32; N], sigma: f32) {
    if sigma < 0.1 {
        return;
    }
    let weights = [-3., -2., -1., 0., 1., 2., 3.].map(|x| (-0.5 * x * x / (sigma * sigma)).exp());
    let sum: f32 = weights.iter().sum();
    for stride in [1, SIDE] {
        let src = *taps;
        for (i, t) in taps.iter_mut().enumerate() {
            let j = i / stride % SIDE;
            // Only the intersection of the two finite supports contributes.
            *t = (j.saturating_sub(3)..(j + 4).min(SIDE))
                .map(|k| src[i - j * stride + k * stride] * weights[3 + k - j])
                .sum::<f32>()
                / sum;
        }
    }
}

fn empirical(bins: &[Bin], d: f32) -> Response {
    let hi = bins.partition_point(|b| b.d < d).min(bins.len() - 1);
    let (a, b) = (&bins[hi.saturating_sub(1)], &bins[hi]);
    let t = ((d - a.d) / (b.d - a.d).max(1e-6)).clamp(0., 1.);
    let mix = |x: f32, y: f32| x + (y - x) * t;
    let mut taps = std::array::from_fn(|i| mix(a.taps[i], b.taps[i]));
    normalize(&mut taps);
    Response {
        taps,
        adjacent: [0.; 3],
        amplitude: [mix(a.sigma, b.sigma); 3],
        colour: [[0.; 4]; 3],
        skew: (mix(a.skew, b.skew) / 6.).clamp(-0.12, 0.12),
        tail: ((mix(a.kurtosis, b.kurtosis) - 3.) / 24.).clamp(-0.025, 0.04),
    }
}

struct RmsReference {
    density: f32,
    rms: f32,
    developer: Option<&'static str>,
    default_study: bool,
}

#[derive(Deserialize)]
struct DeveloperStudy {
    optical_density: f32,
    films: HashMap<String, HashMap<String, f32>>,
}

fn developer_study() -> &'static DeveloperStudy {
    static DATA: OnceLock<DeveloperStudy> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../developer_rms.json"))
            .expect("compiled developer references")
    })
}

// Use a single named process instead of averaging incompatible developers.
// Only replace catalogue estimates; the stock data retains its original status.
fn study_default(name: &str, model: &GrainModel) -> Option<f32> {
    if model.film_type.as_deref() == Some("bw_neg")
        && model.graininess.as_ref()?.confidence.as_deref() == Some("estimated")
    {
        developer_study().films.get(name)?.get("D-76").copied()
    } else {
        None
    }
}

// Expose the study fits and when their D-76 value replaces an estimate in the
// renderer. This does not change the catalogue's own confidence label.
pub(super) fn developer_study_summary(name: &str, model: &GrainModel) -> Option<String> {
    let fits = developer_study().films.get(name)?;
    let values = [
        "D-76",
        "XTOL",
        "Rodinal",
        "FX-39 II",
        "Wehner/Jobo Alpha",
        "SPUR SD2525",
    ]
    .map(|developer| {
        fits.get(developer)
            .map(|rms| format!("{developer} {rms:.1}"))
    })
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let scope = if study_default(name, model).is_some() {
        "D-76 is the default Film Simulation RMS baseline for this estimated stock; push/pull and tone response remain modelled."
    } else {
        "Optional references at development 0 only; the stock default is unchanged."
    };
    Some(format!(
        "48 µm equivalent RMS at D=1 (assumed gross): {values}. {scope}"
    ))
}

// D at the manufacturer/parent reference for stocks that have a directly
// calibrated 48 µm RMS target. This is independent of the RMS/Relative UI
// switch so tone-shape normalization stays stable between those modes.
fn model_rms_density(name: &str, model: &GrainModel) -> Option<f32> {
    let g = model.graininess.as_ref()?;
    let parent = name == "CineStill BwXX" && g.confidence.as_deref() == Some("derived");
    if g.metric.as_deref() != Some("rms_diffuse")
        || g.aperture_um != Some(48.)
        || (!parent && g.confidence.as_deref() != Some("datasheet"))
    {
        return None;
    }
    Some(
        g.at_density?
            + match g.density_basis.as_deref()? {
                "gross" => 0.,
                "net" => negative_density(0.),
                _ => return None,
            },
    )
}

// Class-level H&D slope shape for negatives without digitized curves: the
// logistic gamma is proportional to y(1-y) with y = D / class range. The
// previous flat visibility curve is replaced only in the variance-preserving
// blend below, normalized at the stock's reference density.
fn class_hd_ratio(film_type: &str, density: f32, anchor: f32) -> f32 {
    // Colour-negative range 3.4 is fitted against the digitized C-41
    // curves at their typical D≈1 reference. B&W range 2.6 is fitted across the
    // published Kodak D-76 curves for T-Max 100/400 and Tri-X (normal-ish times).
    let range = if film_type == "bw_neg" { 2.6 } else { 3.4 };
    let shape = |d: f32| {
        let y = (d / range).clamp(0.01, 0.99);
        y * (1. - y)
    };
    (shape(density) / shape(anchor).max(1e-4)).clamp(0.15, 1.5)
}

fn rms_reference(p: &GrainParams, scan: &Scan) -> Option<RmsReference> {
    if !scan.rms_reference || has_scan_profile(p) || resolve_h1_curve(&p.film_stock).is_some() {
        return None;
    }
    // Only the study condition was measured. In a mixed comparison the other
    // film keeps its own reference if the study has no data for it.
    if p.exposure_compensation == 0. {
        if let Some((developer, &rms)) = scan.developer.as_ref().and_then(|key| {
            developer_study()
                .films
                .get(&p.film_stock)?
                .get_key_value(key)
        }) {
            return Some(RmsReference {
                // Optical D=1; the author does not specify a base subtraction.
                density: developer_study().optical_density,
                rms,
                developer: Some(developer),
                default_study: false,
            });
        }
    }
    let model = grain_models().ok()?.get(&p.film_stock)?;
    if scan.layered {
        if let Some(rms) = study_default(&p.film_stock, model) {
            return Some(RmsReference {
                density: developer_study().optical_density,
                rms,
                developer: Some("D-76"),
                default_study: true,
            });
        }
    }
    let g = model.graininess.as_ref()?;
    Some(RmsReference {
        density: model_rms_density(&p.film_stock, model)?,
        rms: g.value? as f32,
        developer: None,
        default_study: false,
    })
}

// Gain of a virtual microdensitometer with a 48 µm diameter circular aperture.
// Approximate boundary pixel coverage by 16 × 16 quadrature. Convolve the
// aperture with the unit-noise kernel *before* measuring the RMS, since adjacent
// cells are correlated. This operates on density fluctuations in the film plane.
fn aperture_gain(taps: &[f32; N], pitch: f32) -> f32 {
    aperture_gain_square(taps, SIDE, pitch)
}

fn aperture_gain_square(taps: &[f32], side_taps: usize, pitch: f32) -> f32 {
    let radius = 24. / pitch;
    let reach = radius.ceil() as i32;
    let side = 2 * reach as usize + side_taps;
    let mut combined = vec![0f32; side * side];
    let mut area = 0.;
    for y in -reach..=reach {
        for x in -reach..=reach {
            let mut hits = 0;
            for sy in 0..16 {
                let v = y as f32 + (sy as f32 - 7.5) / 16.;
                for sx in 0..16 {
                    let u = x as f32 + (sx as f32 - 7.5) / 16.;
                    hits += i32::from(u * u + v * v <= radius * radius);
                }
            }
            if hits == 0 {
                continue;
            }
            let offset = (y + reach) as usize * side + (x + reach) as usize;
            area += hits as f32;
            for (row, chunk) in taps.chunks(side_taps).enumerate() {
                for (col, tap) in chunk.iter().enumerate() {
                    combined[offset + row * side + col] += *tap * hits as f32;
                }
            }
        }
    }
    combined.iter().map(|v| v * v).sum::<f32>().sqrt() / area
}

// 48 µm aperture gain of a kernel as it is actually sampled on the output
// pixel grid: resampled to pixel units when step < 1, otherwise direct. This
// is the calibration target used by the shape-prior envelope and works across
// grain-size, DPI, softness and canvas-width changes.
fn pixel_aperture_gain(taps: &[f32; N], step: f32, pixel_pitch: f32) -> f32 {
    if step < 1. {
        let (radius, kernel) = resample_dense(taps, step);
        aperture_gain_square(&kernel, (2 * radius + 1) as usize, pixel_pitch)
    } else {
        aperture_gain_square(taps, SIDE, pixel_pitch)
    }
}

// Effective spatial width of the measured scan kernels at interior densities.
// This is used only as a spatial-shape prior for the same stock outside its
// measured settings; measured profile amplitudes and development stay separate.
fn measured_spatial_width(id: &str) -> Option<f32> {
    let bins = profiles().get(id)?;
    let mut widths: Vec<f32> = bins
        .iter()
        .filter_map(|bin| {
            if !(0.25..=2.25).contains(&bin.d) {
                return None;
            }
            let (mut x, mut y, mut norm) = (0., 0., 0.);
            for row in 0..SIDE {
                for col in 0..SIDE {
                    let i = row * SIDE + col;
                    let value = bin.taps[i];
                    norm += value * value;
                    if col > 0 {
                        x += value * bin.taps[i - 1];
                    }
                    if row > 0 {
                        y += value * bin.taps[i - SIDE];
                    }
                }
            }
            if norm <= 0. {
                return None;
            }
            let corr = (x + y) / (2. * norm);
            if !(0. < corr && corr < 1.) {
                return None;
            }
            let width = 1. / (2. * (-corr.ln()).sqrt());
            width.is_finite().then_some(width)
        })
        .collect();
    if widths.is_empty() {
        return None;
    }
    widths.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = widths.len() / 2;
    Some(if widths.len().is_multiple_of(2) {
        (widths[mid - 1] + widths[mid]) * 0.5
    } else {
        widths[mid]
    })
}

fn spatial_prior_width(name: &str, profile_present: bool) -> Option<f32> {
    if profile_present {
        return None;
    }
    match name {
        "Ilford HP5 Plus" => measured_spatial_width("hp5-plus-ei1600-1pass"),
        "CineStill BwXX" => measured_spatial_width("bwxx-1pass"),
        _ => None,
    }
}

// Reference single-pass scan profile used as a spatial-shape prior only when
// the active development setting has no measured profile of its own.
fn shape_prior_profile(name: &str, profile_present: bool) -> Option<&'static str> {
    if profile_present {
        return None;
    }
    match name {
        "Ilford HP5 Plus" => Some("hp5-plus-ei1600-1pass"),
        "CineStill BwXX" => Some("bwxx-1pass"),
        _ => None,
    }
}

// Resample a 7x7 kernel's spatial scale by `scale` (new cell size / old cell
// size) using bilinear interpolation, then restore unit L2 energy.
fn rescaled_taps(taps: &[f32; N], scale: f32) -> [f32; N] {
    let mut out = [0.; N];
    let last = (SIDE - 1) as f32;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let sx = (x as f32 - 3.) / scale + 3.;
            let sy = (y as f32 - 3.) / scale + 3.;
            if !(0. ..=last).contains(&sx) || !(0. ..=last).contains(&sy) {
                continue;
            }
            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(SIDE - 1);
            let y1 = (y0 + 1).min(SIDE - 1);
            let tx = sx - x0 as f32;
            let ty = sy - y0 as f32;
            let top = taps[y0 * SIDE + x0] * (1. - tx) + taps[y0 * SIDE + x1] * tx;
            let bottom = taps[y1 * SIDE + x0] * (1. - tx) + taps[y1 * SIDE + x1] * tx;
            out[y * SIDE + x] = top * (1. - ty) + bottom * ty;
        }
    }
    normalize(&mut out);
    out
}

// A scalar diffuse visual reading constrains only one projection of a neutral
// patch. Rec.709 luma is a proxy, not a measured dye covariance or sensor curve.
fn reference_gain(r: &Response, color: bool, pitch: f32, target: &RmsReference) -> f32 {
    let sigma = if color {
        let common = COMMON * luma(r.amplitude);
        let independent = VISUAL
            .iter()
            .zip(r.amplitude)
            .map(|(w, a)| (w * a * INDEPENDENT).powi(2))
            .sum::<f32>();
        (common * common + independent).sqrt()
    } else {
        r.amplitude[1]
    };
    (target.rms / 1000.) / (aperture_gain(&r.taps, pitch) * sigma).max(1e-6)
}

fn cluster_width(stock: &FilmStock) -> f32 {
    match stock.grain_structure.clustering.as_str() {
        "heavy" => 0.84,
        "moderate" => 0.72,
        "light" => 0.64,
        _ => 0.56,
    }
}

fn gaussian(sigma: f32) -> [f32; N] {
    std::array::from_fn(|i| {
        let (x, y) = ((i % SIDE) as f32 - 3., (i / SIDE) as f32 - 3.);
        (-(x * x + y * y) / (2. * sigma * sigma)).exp()
    })
}

fn gaussian_xy(sx: f32, sy: f32) -> [f32; N] {
    std::array::from_fn(|i| {
        let (x, y) = ((i % SIDE) as f32 - 3., (i / SIDE) as f32 - 3.);
        (-x * x / (2. * sx * sx) - y * y / (2. * sy * sy)).exp()
    })
}

fn estimated(model: &GrainModel, stock: &FilmStock, name: &str, d: f32, clouds: bool) -> Response {
    let sigma = cluster_width(stock);
    let mut taps = if clouds {
        dye_cloud_kernel(sigma / 0.72)
    } else {
        gaussian(sigma)
    };
    normalize(&mut taps);
    Response {
        taps,
        adjacent: [0.; 3],
        amplitude: relative_amplitude(model, stock, name, d),
        colour: [[0.; 4]; 3],
        skew: 0.025,
        tail: 0.,
    }
}

fn relative_amplitude(model: &GrainModel, stock: &FilmStock, name: &str, d: f32) -> [f32; 3] {
    // Relative, family-specific calibration. PGI is not a density deviation.
    let level = grain_index(Some(model), model.iso.unwrap_or(400));
    // For stocks without curves, approximate differences in local scan slope
    // using the catalogue's qualitative contrast tags. These are estimates.
    let contrast = match stock.visual_properties.contrast_level.as_str() {
        "very high" => 1.12,
        "high" => 1.06,
        "medium-high" => 1.03,
        "low-medium" => 0.97,
        "low" => 0.94,
        _ => 1.0,
    };
    let scale = (0.044 + 0.073 * level) * class_weight(Some(model));
    if let Some(c) = resolve_h1_curve(name) {
        let mid = channel_curve_rms(&c.channels["green"], 1.).max(1.);
        ["red", "green", "blue"]
            .map(|ch| scale * (channel_curve_rms(&c.channels[ch], d) / mid).clamp(0.35, 2.4))
    } else {
        let visibility = 0.45 + 0.65 * (1. - (-d * 2.5).exp());
        [0.96, 1., 1.13].map(|v| v * scale * visibility * contrast)
    }
}

// Box-Muller: start with normal innovations so the measured higher moments
// aren't biased by the lighter tails of a sum of a few uniform draws.
fn white(x: i32, y: i32, seed: u64) -> f32 {
    let h = cell_seed(x, y, seed ^ 0xa5a5_90c0_b0da_e600);
    let u = ((h as u32) as f32 + 0.5) / 4294967296.;
    let v = (h >> 32) as f32 / 4294967296.;
    (-2. * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
}

struct Tile<const C: usize> {
    noise: Vec<[f32; C]>,
    stride: usize,
    first: usize,
    step: f32,
}
impl<const C: usize> Tile<C> {
    fn new(width: usize, y: usize, rows: usize, step: f32, seed: u32) -> Self {
        let stride = (width as f32 * step).ceil() as usize + 8;
        let first = (y as f32 * step) as usize;
        let height = ((y + rows) as f32 * step).ceil() as usize - first + 8;
        let noise = (0..height * stride)
            .map(|i| {
                std::array::from_fn(|ch| {
                    white(
                        (i % stride) as i32 - 3,
                        (first + i / stride) as i32 - 3,
                        u64::from(seed) + ch as u64 * 0x100000001,
                    )
                })
            })
            .collect();
        Self {
            noise,
            stride,
            first,
            step,
        }
    }
    fn sample(&self, x: usize, y: usize, response: &Response) -> [f32; C] {
        let taps = &response.taps;
        let (u, v) = (x as f32 * self.step, y as f32 * self.step);
        let start = (v as usize - self.first) * self.stride + u as usize;
        let (a, b) = (u.fract(), v.fract());
        let mut out = [0.; C];
        for (dy, row) in taps.as_chunks::<SIDE>().0.iter().enumerate() {
            let offset = start + dy * self.stride;
            for (dx, &weight) in row.iter().enumerate() {
                if weight.abs() < 0.0001 {
                    continue;
                }
                let i = offset + dx;
                for (ch, value) in out.iter_mut().enumerate() {
                    let mut z = self.noise[i][ch];
                    if self.step < 1. {
                        z = (z * (1. - a) + self.noise[i + 1][ch] * a) * (1. - b)
                            + (self.noise[i + self.stride][ch] * (1. - a)
                                + self.noise[i + self.stride + 1][ch] * a)
                                * b;
                    }
                    *value += z * weight;
                }
            }
        }
        if self.step < 1. {
            let [cx, cy, cd] = response.adjacent;
            let (wx, wy) = (2. * a * (1. - a), 2. * b * (1. - b));
            let variance =
                (1. - wx) * (1. - wy) + wx * (1. - wy) * cx + (1. - wx) * wy * cy + wx * wy * cd;
            let gain = variance.max(0.01).sqrt().recip();
            return out.map(|v| v * gain);
        }
        out
    }
}

// Modelled Film Simulation layers are defined on a cell lattice (7 × 7 taps).
// When the output pixel pitch is finer than a cell, the field is synthesized
// directly on the pixel grid from unit white noise and a compact kernel. The
// continuous field implied by the cell lattice is band-limited, so its kernel
// at pixel pitch `step` is the sinc-sampled cell kernel:
//     g[n] = Σ_k taps[k] · sinc(step · n − k).
// Truncating g to ±radius and restoring unit variance makes a stationary
// pixel-grid kernel: variance and neighbour covariance no longer depend on
// the fractional phase between pixels. As step → 1⁻, g reduces to the 7 × 7
// lattice taps, so the oversampled path joins the lattice path continuously.
// (The old path bilinearly blended unfiltered lattice noise; it smoothed each
// phase differently and neighbour correlation jumped when step fell below 1.)
fn resample_radius(step: f32) -> i32 {
    (5.0 / step).ceil() as i32 + 2
}

fn resample_dense(taps: &[f32; N], step: f32) -> (i32, Vec<f32>) {
    let radius = resample_radius(step);
    let side = (2 * radius + 1) as usize;
    let pi = std::f32::consts::PI;
    let sinc = |x: f32| {
        if x == 0. {
            1.
        } else if x == x.trunc() {
            0.
        } else {
            (pi * x).sin() / (pi * x)
        }
    };
    // axis[k · side + (d + radius)] = sinc(step · d − (k − 3)).
    let mut axis = vec![0f32; SIDE * side];
    for (k, row) in axis.chunks_exact_mut(side).enumerate() {
        for (i, value) in row.iter_mut().enumerate() {
            *value = sinc(step * (i as i32 - radius) as f32 - (k as i32 - 3) as f32);
        }
    }
    // g = axis_yᵀ · taps · axis_x.
    let mut inner = vec![0f32; SIDE * side];
    for ky in 0..SIDE {
        for dx in 0..side {
            let mut sum = 0.;
            for kx in 0..SIDE {
                sum += taps[ky * SIDE + kx] * axis[kx * side + dx];
            }
            inner[ky * side + dx] = sum;
        }
    }
    let mut kernel = vec![0f32; side * side];
    for dy in 0..side {
        for dx in 0..side {
            let mut sum = 0.;
            for ky in 0..SIDE {
                sum += axis[ky * side + dy] * inner[ky * side + dx];
            }
            kernel[dy * side + dx] = sum;
        }
    }
    let norm = kernel.iter().map(|v| v * v).sum::<f32>().sqrt();
    for w in &mut kernel {
        *w /= norm;
    }
    (radius, kernel)
}

fn resample_kernel(taps: &[f32; N], step: f32) -> Vec<((i32, i32), f32)> {
    let (radius, kernel) = resample_dense(taps, step);
    let side = (2 * radius + 1) as usize;
    let eps = 1e-5 * kernel.iter().fold(0f32, |m, v| m.max(v.abs()));
    kernel
        .iter()
        .enumerate()
        .filter(|(_, &w)| w.abs() > eps)
        .map(|(i, &w)| {
            let (dy, dx) = (i / side, i % side);
            ((dy as i32 - radius, dx as i32 - radius), w)
        })
        .collect()
}

// A small dense kernel is decomposed into a few exact-ish separable terms
// g[y][x] ≈ Σ vertical_r[y] * horizontal_r[x]. Gaussian emulsions are rank 1;
// dye-cloud kernels need about rank 3 at 5e-5 relative Frobenius residual.
// Applying each term as two 1D passes replaces the O(side²) per-pixel gather
// with O(rank · side), keeping the same convolution and output statistics.
struct RankTerm {
    vertical: Vec<f32>,
    horizontal: Vec<f32>,
}

fn vector_norm(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn normalize_vec(v: &mut [f32]) -> f32 {
    let norm = vector_norm(v);
    if norm > 0. {
        for x in v {
            *x /= norm;
        }
    }
    norm
}

fn factor_kernel(kernel: &[f32], side: usize) -> Vec<RankTerm> {
    const RELATIVE_RESIDUAL: f32 = 5e-5;
    let norm0 = vector_norm(kernel);
    if norm0 == 0. {
        return Vec::new();
    }
    let mut residual = kernel.to_vec();
    let mut terms = Vec::new();
    let mut u = vec![0f32; side];
    let mut w = vec![0f32; side];
    let mut v = vec![0f32; side];
    for _ in 0..side {
        // Deterministic seed with components in both symmetric and antisymmetric
        // directions; power iteration finds the leading singular pair.
        for (i, value) in v.iter_mut().enumerate() {
            *value = (i as f32 * 0.73 + 0.19).sin() + 0.37;
        }
        normalize_vec(&mut v);
        for _ in 0..64 {
            for y in 0..side {
                let row = &residual[y * side..(y + 1) * side];
                u[y] = row.iter().zip(&v).map(|(a, b)| a * b).sum();
            }
            w.fill(0.);
            for y in 0..side {
                let uy = u[y];
                if uy != 0. {
                    let row = &residual[y * side..(y + 1) * side];
                    for x in 0..side {
                        w[x] += row[x] * uy;
                    }
                }
            }
            let wn = vector_norm(&w);
            if wn <= 1e-20 {
                break;
            }
            let mut dot = 0.;
            for x in 0..side {
                let next = w[x] / wn;
                dot += next * v[x];
                v[x] = next;
            }
            if dot.abs() > 1. - 1e-7 {
                break;
            }
        }
        for y in 0..side {
            let row = &residual[y * side..(y + 1) * side];
            u[y] = row.iter().zip(&v).map(|(a, b)| a * b).sum();
        }
        let sigma = vector_norm(&u);
        if sigma <= 1e-12 {
            break;
        }
        let vertical = u.iter().map(|value| value / sigma).collect();
        let horizontal = v.iter().map(|value| value * sigma).collect();
        for y in 0..side {
            let uy = u[y];
            let row = &mut residual[y * side..(y + 1) * side];
            for x in 0..side {
                row[x] -= uy * v[x];
            }
        }
        terms.push(RankTerm {
            vertical,
            horizontal,
        });
        if vector_norm(&residual) <= norm0 * RELATIVE_RESIDUAL {
            break;
        }
    }
    terms
}

// Normal quantile lookup for the pixel-grid samplers. Box-Muller's ln/sqrt/cos
// cost dominated oversampled renders (four channels per layer per reference
// cell). A 4096-entry inverse-CDF table with linear interpolation is a standard
// normal to within 1e-4 and keeps the direct lattice Tile::new path bit-for-bit
// unchanged for Classic fingerprints.
fn normal_table() -> &'static [f32; 4096] {
    static TABLE: OnceLock<[f32; 4096]> = OnceLock::new();
    TABLE.get_or_init(|| {
        // Peter J. Acklam's inverse normal CDF rational approximation (f64).
        fn inverse_normal(p: f64) -> f64 {
            const A: [f64; 6] = [
                -3.969683028665376e1,
                2.209460984245205e2,
                -2.759285104469687e2,
                1.383_577_518_672_69e2,
                -3.066479806614716e1,
                2.506628277459239e0,
            ];
            const B: [f64; 5] = [
                -5.447609879822406e1,
                1.615858368580409e2,
                -1.556989798598866e2,
                6.680131188771972e1,
                -1.328068155288572e1,
            ];
            const C: [f64; 6] = [
                -7.784894002430293e-3,
                -3.223964580411365e-1,
                -2.400758277161838e0,
                -2.549732539343734e0,
                4.374664141464968e0,
                2.938163982698783e0,
            ];
            const D: [f64; 4] = [
                7.784695709041462e-3,
                3.224671290700398e-1,
                2.445134137142996e0,
                3.754408661907416e0,
            ];
            let low = 0.02425;
            if p < low {
                let q = (-2. * p.ln()).sqrt();
                (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
                    / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.)
            } else if p <= 1. - low {
                let q = p - 0.5;
                let r = q * q;
                (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
                    / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.)
            } else {
                let q = (-2. * (1. - p).ln()).sqrt();
                -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
                    / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.)
            }
        }
        std::array::from_fn(|i| inverse_normal((i as f64 + 0.5) / 4096.) as f32)
    })
}

#[inline(always)]
fn lookup_normal(table: &[f32; 4096], pos: f32) -> f32 {
    if pos < 0.5 {
        table[0]
    } else if pos >= 4095.5 {
        table[4095]
    } else {
        let shifted = pos - 0.5;
        let i = shifted as usize;
        let frac = shifted - i as f32;
        table[i] + (table[i + 1] - table[i]) * frac
    }
}

fn pixel_noise<const C: usize>(
    width: usize,
    y: usize,
    rows: usize,
    radius: i32,
    seed: u32,
) -> (Vec<[f32; C]>, usize) {
    let stride = width + 2 * radius as usize;
    let height = rows + 2 * radius as usize;
    // Every white() call uses absolute pixel coordinates, so blocks with
    // different row origins generate identical overlapping margins.
    let mut noise = Vec::with_capacity(height * stride);
    let table = normal_table();
    for ch in 0..C {
        let layer_seed = u64::from(seed) + ch as u64 * 0x100000001;
        let mixed_seed = layer_seed ^ 0xa5a5_90c0_b0da_e600;
        for row in 0..height {
            let py = y as i32 - radius + row as i32;
            for col in 0..stride {
                let px = col as i32 - radius;
                let h = cell_seed(px, py, mixed_seed);
                let pos = ((h >> 32) as u32 as f32) * (4096. / 4294967296.);
                let value = lookup_normal(table, pos);
                if ch == 0 {
                    noise.push([value; C]);
                } else {
                    noise[row * stride + col][ch] = value;
                }
            }
        }
    }
    (noise, stride)
}

#[derive(Default)]
struct FieldScratch {
    noise: Vec<f32>,
    horizontal: Vec<f32>,
}

thread_local! {
    // Per-worker reusable scratch for the temporary noise/horizontal planes
    // (the large allocations that dominated CPU field-setup time).
    static FIELD_SCRATCH: RefCell<FieldScratch> = const {
        RefCell::new(FieldScratch {
            noise: Vec::new(),
            horizontal: Vec::new(),
        })
    };
    // Per-worker pool for completed layer fields; three buffers cover the
    // layers live together while a block is sampled.
    static FIELD_POOL: RefCell<Vec<Vec<f32>>> = const { RefCell::new(Vec::new()) };
}

fn fill_noise_planar<const C: usize>(
    noise: &mut [f32],
    width: usize,
    y: usize,
    rows: usize,
    radius: i32,
    seed: u32,
) -> usize {
    let stride = width + 2 * radius as usize;
    let height = rows + 2 * radius as usize;
    debug_assert_eq!(noise.len(), C * height * stride);
    let table = normal_table();
    for ch in 0..C {
        let layer_seed = u64::from(seed) + ch as u64 * 0x100000001;
        let mixed_seed = layer_seed ^ 0xa5a5_90c0_b0da_e600;
        let plane = ch * height * stride;
        for row in 0..height {
            let py = y as i32 - radius + row as i32;
            let offset = plane + row * stride;
            for col in 0..stride {
                let px = col as i32 - radius;
                let h = cell_seed(px, py, mixed_seed);
                let pos = ((h >> 32) as u32 as f32) * (4096. / 4294967296.);
                noise[offset + col] = lookup_normal(table, pos);
            }
        }
    }
    stride
}

// Separable field convolution kernels. The horizontal pass convolves one
// noise row into the shared horizontal scratch; the vertical pass convolves
// one column-row stack into an output field row. On Apple Silicon (and any
// AArch64 target) the vector loops use NEON FMA directly: the inner tap loop
// accumulates in registers and stores each output element once instead of
// reloading it for every tap. The scalar fallback keeps the original loop
// order and arithmetic on other architectures.
#[cfg(target_arch = "aarch64")]
#[inline]
fn horizontal_row(src: &[f32], dst: &mut [f32], weights: &[f32]) {
    use std::arch::aarch64::*;
    let n = dst.len();
    debug_assert!(src.len() + 1 >= n + weights.len());
    let mut x = 0usize;
    unsafe {
        while x + 16 <= n {
            let mut a0 = vdupq_n_f32(0.);
            let mut a1 = vdupq_n_f32(0.);
            let mut a2 = vdupq_n_f32(0.);
            let mut a3 = vdupq_n_f32(0.);
            for (k, &weight) in weights.iter().enumerate() {
                let w = vdupq_n_f32(weight);
                let p = src.as_ptr().add(x + k);
                a0 = vfmaq_f32(a0, vld1q_f32(p), w);
                a1 = vfmaq_f32(a1, vld1q_f32(p.add(4)), w);
                a2 = vfmaq_f32(a2, vld1q_f32(p.add(8)), w);
                a3 = vfmaq_f32(a3, vld1q_f32(p.add(12)), w);
            }
            let d = dst.as_mut_ptr().add(x);
            vst1q_f32(d, a0);
            vst1q_f32(d.add(4), a1);
            vst1q_f32(d.add(8), a2);
            vst1q_f32(d.add(12), a3);
            x += 16;
        }
        while x < n {
            let mut sum = 0f32;
            for (k, &weight) in weights.iter().enumerate() {
                sum = (*src.get_unchecked(x + k)).mul_add(weight, sum);
            }
            *dst.get_unchecked_mut(x) = sum;
            x += 1;
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[inline]
fn vertical_row(rows: &[f32], dst: &mut [f32], weights: &[f32], add: bool) {
    use std::arch::aarch64::*;
    let width = dst.len();
    debug_assert!(rows.len() >= width * weights.len());
    let mut x = 0usize;
    unsafe {
        while x + 16 <= width {
            let mut a0 = vdupq_n_f32(0.);
            let mut a1 = vdupq_n_f32(0.);
            let mut a2 = vdupq_n_f32(0.);
            let mut a3 = vdupq_n_f32(0.);
            for (k, &weight) in weights.iter().enumerate() {
                let w = vdupq_n_f32(weight);
                let p = rows.as_ptr().add(k * width + x);
                a0 = vfmaq_f32(a0, vld1q_f32(p), w);
                a1 = vfmaq_f32(a1, vld1q_f32(p.add(4)), w);
                a2 = vfmaq_f32(a2, vld1q_f32(p.add(8)), w);
                a3 = vfmaq_f32(a3, vld1q_f32(p.add(12)), w);
            }
            let d = dst.as_mut_ptr().add(x);
            if add {
                vst1q_f32(d, vaddq_f32(vld1q_f32(d), a0));
                vst1q_f32(d.add(4), vaddq_f32(vld1q_f32(d.add(4)), a1));
                vst1q_f32(d.add(8), vaddq_f32(vld1q_f32(d.add(8)), a2));
                vst1q_f32(d.add(12), vaddq_f32(vld1q_f32(d.add(12)), a3));
            } else {
                vst1q_f32(d, a0);
                vst1q_f32(d.add(4), a1);
                vst1q_f32(d.add(8), a2);
                vst1q_f32(d.add(12), a3);
            }
            x += 16;
        }
        while x < width {
            let mut sum = 0f32;
            for (k, &weight) in weights.iter().enumerate() {
                sum = (*rows.get_unchecked(k * width + x)).mul_add(weight, sum);
            }
            let out = dst.get_unchecked_mut(x);
            if add {
                *out += sum;
            } else {
                *out = sum;
            }
            x += 1;
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[inline]
fn horizontal_taps(src: &[f32], dst: &mut [f32], weights: &[f32]) {
    horizontal_row(src, dst, weights);
}

#[cfg(target_arch = "aarch64")]
#[inline]
fn vertical_taps(rows: &[f32], dst: &mut [f32], weights: &[f32], add: bool) {
    vertical_row(rows, dst, weights, add);
}

#[cfg(not(target_arch = "aarch64"))]
fn horizontal_taps(src: &[f32], dst: &mut [f32], weights: &[f32]) {
    let width = dst.len();
    let mut taps = weights.iter().enumerate();
    if let Some((k0, &weight0)) = taps.next() {
        let values = &src[k0..k0 + width];
        for (out, value) in dst.iter_mut().zip(values) {
            *out = value * weight0;
        }
    }
    for (k, &weight) in taps {
        let values = &src[k..k + width];
        for (out, value) in dst.iter_mut().zip(values) {
            *out += value * weight;
        }
    }
}

#[cfg(not(target_arch = "aarch64"))]
fn vertical_taps(rows: &[f32], dst: &mut [f32], weights: &[f32], add: bool) {
    let width = dst.len();
    if !add {
        let mut taps = weights.iter().enumerate();
        if let Some((k0, &weight0)) = taps.next() {
            let values = &rows[k0 * width..(k0 + 1) * width];
            for (out, value) in dst.iter_mut().zip(values) {
                *out = value * weight0;
            }
        }
        for (k, &weight) in taps {
            let values = &rows[k * width..(k + 1) * width];
            for (out, value) in dst.iter_mut().zip(values) {
                *out += value * weight;
            }
        }
    } else {
        for (k, &weight) in weights.iter().enumerate() {
            let values = &rows[k * width..(k + 1) * width];
            for (out, value) in dst.iter_mut().zip(values) {
                *out += value * weight;
            }
        }
    }
}

struct Resampled<const C: usize> {
    field: Vec<f32>,
    width: usize,
    rows: usize,
    y0: usize,
}

impl<const C: usize> Resampled<C> {
    fn new(width: usize, y: usize, rows: usize, step: f32, seed: u32, taps: &[f32; N]) -> Self {
        let (radius, kernel) = resample_dense(taps, step);
        let terms = factor_kernel(&kernel, (2 * radius + 1) as usize);
        let r = radius as usize;
        let height = rows + 2 * r;
        let stride = width + 2 * r;
        let plane = width * rows;
        let noise_len = C * height * stride;
        let horizontal_len = C * height * width;
        let field_len = C * plane;
        let mut field = FIELD_POOL
            .with(|pool| pool.borrow_mut().pop())
            .unwrap_or_default();
        field.resize(field_len, 0.);
        if terms.is_empty() {
            field.fill(0.);
        }
        FIELD_SCRATCH.with(|scratch| {
            let scratch = &mut *scratch.borrow_mut();
            scratch.noise.resize(noise_len, 0.);
            scratch.horizontal.resize(horizontal_len, 0.);
            let stride = fill_noise_planar::<C>(&mut scratch.noise, width, y, rows, radius, seed);
            let FieldScratch {
                noise, horizontal, ..
            } = scratch;
            for (term_index, term) in terms.iter().enumerate() {
                for ch in 0..C {
                    let input_plane = ch * height * stride;
                    let horizontal_plane = ch * height * width;
                    for iy in 0..height {
                        let src =
                            &noise[input_plane + iy * stride..input_plane + (iy + 1) * stride];
                        let dst = &mut horizontal
                            [horizontal_plane + iy * width..horizontal_plane + (iy + 1) * width];
                        horizontal_taps(src, dst, &term.horizontal);
                    }
                }
                for ch in 0..C {
                    let horizontal_plane = ch * height * width;
                    let output_plane = ch * plane;
                    for oy in 0..rows {
                        let dst =
                            &mut field[output_plane + oy * width..output_plane + (oy + 1) * width];
                        let rows = &horizontal[horizontal_plane + oy * width
                            ..horizontal_plane + (oy + term.vertical.len()) * width];
                        vertical_taps(rows, dst, &term.vertical, term_index > 0);
                    }
                }
            }
        });
        Self {
            field,
            width,
            rows,
            y0: y,
        }
    }

    #[inline]
    fn sample(&self, x: usize, y: usize) -> [f32; C] {
        let index = (y - self.y0) * self.width + x;
        let plane = self.width * self.rows;
        std::array::from_fn(|ch| self.field[ch * plane + index])
    }
}

impl<const C: usize> Drop for Resampled<C> {
    fn drop(&mut self) {
        let field = std::mem::take(&mut self.field);
        FIELD_POOL.with(|pool| {
            let mut pool = pool.borrow_mut();
            if pool.len() < 3 {
                pool.push(field);
            }
        });
    }
}

// Measured scan profiles (HP5 Plus EI 1600, BwXX EI 250 / EI 1000) change
// their 7 × 7 spectrum with density, so their oversampled path needs one
// pixel-grid kernel per tone. The kernels are built once per render from the
// same tone table the lattice sampler reads, then shared by every row block.
struct ProfileKernels {
    width: usize,
    radius: i32,
    kernels: Vec<Vec<(i32, f32)>>,
}

impl ProfileKernels {
    fn new(table: &[Response], step: f32, width: usize) -> Self {
        let radius = resample_radius(step);
        let stride = width + 2 * radius as usize;
        let kernels = table
            .iter()
            .map(|r| {
                resample_kernel(&r.taps, step)
                    .into_iter()
                    .map(|((dy, dx), w)| ((dy + radius) * stride as i32 + dx + radius, w))
                    .collect()
            })
            .collect();
        Self {
            width,
            radius,
            kernels,
        }
    }
}

#[derive(Clone, Copy)]
enum FieldSource<'a> {
    Model(&'a layers::Model),
    Profiles(&'a ProfileKernels),
    Classic(&'a Response),
}

struct ToneField<const C: usize> {
    noise: Vec<[f32; C]>,
    stride: usize,
    y0: usize,
}

impl<const C: usize> ToneField<C> {
    fn new(width: usize, y: usize, rows: usize, radius: i32, seed: u32) -> Self {
        assert!(radius >= 0, "ToneField radius must be non-negative");
        let r = radius as usize;
        let (noise, stride) = pixel_noise(width, y, rows, radius, seed);
        assert_eq!(stride, width + 2 * r, "ToneField stride mismatch");
        assert_eq!(
            noise.len(),
            stride * (rows + 2 * r),
            "ToneField noise plane length mismatch"
        );
        Self {
            noise,
            stride,
            y0: y,
        }
    }

    #[inline]
    fn sample(&self, x: usize, y: usize, tone: usize, kernels: &ProfileKernels) -> [f32; C] {
        let base = ((y - self.y0) * self.stride + x) as isize;
        let taps = &kernels.kernels[tone];
        if C == 1 {
            // Mono measured profiles are the hot path. Eight independent
            // accumulators hide FMA latency over the dense scan kernel; the
            // unchecked pointer loads avoid a bounds check per kernel tap.
            let mut out = [0f32; C];
            let mut a0 = 0f32;
            let mut a1 = 0f32;
            let mut a2 = 0f32;
            let mut a3 = 0f32;
            let mut a4 = 0f32;
            let mut a5 = 0f32;
            let mut a6 = 0f32;
            let mut a7 = 0f32;
            let mut i = 0usize;
            // SAFETY: ProfileKernels offsets are built from the same radius
            // and stride as this block's noise plane, so every base + offset
            // for x < width and y within rows addresses an element in noise.
            unsafe {
                while i + 8 <= taps.len() {
                    let (o0, w0) = *taps.get_unchecked(i);
                    let (o1, w1) = *taps.get_unchecked(i + 1);
                    let (o2, w2) = *taps.get_unchecked(i + 2);
                    let (o3, w3) = *taps.get_unchecked(i + 3);
                    let (o4, w4) = *taps.get_unchecked(i + 4);
                    let (o5, w5) = *taps.get_unchecked(i + 5);
                    let (o6, w6) = *taps.get_unchecked(i + 6);
                    let (o7, w7) = *taps.get_unchecked(i + 7);
                    a0 += (*self.noise.get_unchecked((base + o0 as isize) as usize))[0] * w0;
                    a1 += (*self.noise.get_unchecked((base + o1 as isize) as usize))[0] * w1;
                    a2 += (*self.noise.get_unchecked((base + o2 as isize) as usize))[0] * w2;
                    a3 += (*self.noise.get_unchecked((base + o3 as isize) as usize))[0] * w3;
                    a4 += (*self.noise.get_unchecked((base + o4 as isize) as usize))[0] * w4;
                    a5 += (*self.noise.get_unchecked((base + o5 as isize) as usize))[0] * w5;
                    a6 += (*self.noise.get_unchecked((base + o6 as isize) as usize))[0] * w6;
                    a7 += (*self.noise.get_unchecked((base + o7 as isize) as usize))[0] * w7;
                    i += 8;
                }
                while i < taps.len() {
                    let (offset, weight) = *taps.get_unchecked(i);
                    a0 +=
                        (*self.noise.get_unchecked((base + offset as isize) as usize))[0] * weight;
                    i += 1;
                }
            }
            out[0] = ((a0 + a1) + (a2 + a3)) + ((a4 + a5) + (a6 + a7));
            return out;
        }
        let mut out = [0f32; C];
        for &(offset, weight) in taps {
            let cell = self.noise[(base + offset as isize) as usize];
            for ch in 0..C {
                out[ch] += cell[ch] * weight;
            }
        }
        out
    }
}

// Measured extended-development series, when a stock has one. Ratios to the
// normal-development RMS scale the density deviation directly because the
// measurement is at fixed aperture, density and process. Between points the
// ratio is linear in stops; beyond the last point it continues at 0.35× the
// last segment's slope (the same saturation damping as the generic model).
// Pulls and stocks without a measured series keep the generic response.
fn measured_development_gain(model: &GrainModel, stops: f32) -> Option<f32> {
    let points = &model.development_series.as_ref()?.points;
    let base = points.first()?.rms;
    if stops <= 0. || base <= 0. || points.len() < 2 {
        return None;
    }
    let ratio = |rms: f32| rms / base;
    let first = &points[0];
    let last = &points[points.len() - 1];
    if stops >= last.stops {
        let previous = &points[points.len() - 2];
        let slope =
            (ratio(last.rms) - ratio(previous.rms)) / (last.stops - previous.stops).max(1e-6);
        return Some(ratio(last.rms) + 0.35 * slope * (stops - last.stops));
    }
    for pair in points.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if stops <= b.stops {
            let t = ((stops - a.stops) / (b.stops - a.stops).max(1e-6)).clamp(0., 1.);
            return Some(ratio(a.rms) + t * (ratio(b.rms) - ratio(a.rms)));
        }
    }
    let _ = first;
    None
}

#[derive(Clone, Copy)]
struct RenderOverride {
    spatial_axes: Option<[f32; 2]>,
    single_scale: bool,
    shape_prior: bool,
    vision3_chart: bool,
    vision3_bound: bool,
    pitch_override: Option<f32>,
}

impl Default for RenderOverride {
    fn default() -> Self {
        Self {
            spatial_axes: None,
            single_scale: false,
            shape_prior: true,
            vision3_chart: true,
            vision3_bound: true,
            pitch_override: None,
        }
    }
}

#[cfg(test)]
fn render_proof_without_vision3_chart(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        true,
        1.0,
        RenderOverride {
            vision3_chart: false,
            ..RenderOverride::default()
        },
    )
}

#[cfg(test)]
pub(super) fn render_proof(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
) -> Result<(Photo, Provenance), String> {
    render_impl(base, p, scan, cancel, true, 1.0, RenderOverride::default())
}

/// Render with an extra linear gain on all grain residuals. Used only by the
/// matched-strength comparison view; calibrated rendering calls render_proof.
pub(super) fn render_proof_scaled(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
    strength_scale: f32,
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        true,
        strength_scale,
        RenderOverride::default(),
    )
}

#[cfg(test)]
fn render_proof_with_extra(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
    use_extra_curves: bool,
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        use_extra_curves,
        1.0,
        RenderOverride::default(),
    )
}

#[cfg(test)]
fn render_proof_with_shape_prior(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        true,
        1.0,
        RenderOverride {
            shape_prior: true,
            ..RenderOverride::default()
        },
    )
}

#[cfg(test)]
fn render_proof_with_vision3_chart(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        true,
        1.0,
        RenderOverride {
            vision3_chart: true,
            vision3_bound: true,
            ..RenderOverride::default()
        },
    )
}

#[cfg(test)]
fn render_proof_with_vision3_chart_unbounded(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        true,
        1.0,
        RenderOverride {
            vision3_chart: true,
            vision3_bound: false,
            ..RenderOverride::default()
        },
    )
}

#[cfg(test)]
fn render_proof_with_spatial_axes(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
    spatial_axes: Option<[f32; 2]>,
    single_scale: bool,
) -> Result<(Photo, Provenance), String> {
    render_impl(
        base,
        p,
        scan,
        cancel,
        true,
        1.0,
        RenderOverride {
            spatial_axes,
            single_scale,
            shape_prior: false,
            vision3_chart: false,
            vision3_bound: true,
            pitch_override: None,
        },
    )
}

// VISION3 H-1 residuals are calibrated in 48 um density and are largest in
// bright highlights, where the existing linear headroom taper alone still lets
// hard clipping and a negative mean shift occur near white. Leave the residual
// untouched through the linear core (90% of the distance to the nearest display
// boundary) and compress both sides smoothly beyond it. The bound keeps half
// an 8-bit code of margin so rounding cannot reach 0 or 255; because the map
// is odd, symmetric noise keeps its mean. This is intentionally per-channel
// and applies only to the VISION3 chart path.
fn vision3_bounded_delta(base: f32, delta: f32) -> f32 {
    const LINEAR: f32 = 0.9;
    const CODE_MARGIN: f32 = 0.5 / 255.;
    let limit = base.min(1. - base) - CODE_MARGIN;
    if limit <= 0. || delta == 0. {
        return 0.;
    }
    let magnitude = delta.abs();
    if magnitude <= LINEAR * limit {
        return delta;
    }
    let compressed = LINEAR + (1. - LINEAR) * ((magnitude / limit - LINEAR) / (1. - LINEAR)).tanh();
    compressed.copysign(delta) * limit
}

fn render_impl(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
    use_extra_curves: bool,
    strength_scale: f32,
    spatial: RenderOverride,
) -> Result<(Photo, Provenance), String> {
    p.validate()?;
    scan.validate()?;
    let stock = film_stocks()?
        .get(&p.film_stock)
        .ok_or("Unknown film stock")?;
    let model = grain_models()?
        .get(&p.film_stock)
        .ok_or("Missing grain model")?;
    let color = model.film_type.as_deref() != Some("bw_neg");
    let reversal = model.film_type.as_deref() == Some("color_rev");
    let profile_id = profile_id(p);
    let blended_profile = if profile_id.is_none() {
        interpolated_bwxx_profile(p)
    } else {
        None
    };
    let profile_label =
        profile_id.or_else(|| blended_profile.is_some().then_some("bwxx-interpolated"));
    let profile: Option<&[Bin]> = profile_id
        .map(|id| profiles()[id].as_slice())
        .or(blended_profile.as_deref());
    let (push_size, push_gain) = if profile.is_some() {
        (1., 1.)
    } else if let Some(gain) = measured_development_gain(model, p.exposure_compensation) {
        // The measured series constrains 48 µm RMS at fixed density and gives
        // no spatial-size measurement; keep the modelled cell size fixed.
        (1., gain)
    } else {
        push_response(Some(model), p.exposure_compensation)
    };
    let age = compute_aging_effects(
        p.film_age_years.unwrap_or_default(),
        p.storage_temp.unwrap_or(20.),
        &stock.basic_info.film_type,
    );
    let (w, h) = base.dimensions();
    let pixel_pitch = spatial.pitch_override.unwrap_or_else(|| pixel_pitch(w, h));
    let relative_size = if profile.is_some() {
        1.
    } else {
        model
            .grain_size_um
            .as_ref()
            .map_or(1., |s| (s.mean / 0.85).sqrt())
    };
    let reference_pitch = PITCH * relative_size;
    let pitch = reference_pitch * push_size * p.size_multiplier;
    let scan_pitch = 25400. / scan.dpi as f32;
    let cell = if scan.dpi == 2000 {
        pitch.max(scan_pitch)
    } else {
        pitch
    };
    let step = (pixel_pitch / cell).min(1.);
    let reduction = (pitch / pixel_pitch.max(cell)).min(1.);
    let softness = scan.softness.hypot((scan_pitch - PITCH).max(0.) * 0.45) / pitch;
    let gain = p.contrast / 100.
        * (p.grain_density as f32 / 1000.).sqrt()
        * push_gain
        * age.grain_boost
        * strength_scale.clamp(0.01, 100.);
    // Each measured bin has its own spectrum. Transform once per bin, then
    // interpolate *normalized* shape and gain separately in the tone table.
    let prepare = |r: &mut Response| {
        optics(&mut r.taps, softness);
        integrate(&mut r.taps, 1. / reduction);
        let norm = r.taps.iter().map(|v| v * v).sum::<f32>().sqrt();
        normalize(&mut r.taps);
        norm
    };
    let bins = profile.map(|input| {
        input
            .iter()
            .map(|b| {
                let mut r = empirical(input, b.d);
                let gain = prepare(&mut r);
                Bin {
                    d: b.d,
                    sigma: b.sigma * gain,
                    skew: b.skew,
                    kurtosis: b.kurtosis,
                    taps: r.taps.to_vec(),
                }
            })
            .collect::<Vec<_>>()
    });
    let shape_prior_id = shape_prior_profile(&p.film_stock, profile.is_some());
    let shape_bins =
        (spatial.shape_prior && scan.layered && profile.is_none() && shape_prior_id.is_some())
            .then(|| {
                let donor = profiles().get(shape_prior_id.unwrap())?;
                // Table taps are consumed in model cell units when resampled
                // (step < 1) and directly in output pixels at step == 1. Scale
                // the measured 6.35 µm kernels to that unit and apply push-size
                // changes; the measured kernel already includes scan pixel area.
                let unit = if step < 1. { cell } else { pixel_pitch };
                let scale = PITCH * push_size / unit;
                let shape_softness = softness * pitch / unit;
                Some(
                    donor
                        .iter()
                        .map(|b| {
                            let mut r = empirical(donor, b.d);
                            r.taps = rescaled_taps(&r.taps, scale);
                            optics(&mut r.taps, shape_softness);
                            normalize(&mut r.taps);
                            Bin {
                                d: b.d,
                                sigma: 1.,
                                skew: b.skew,
                                kurtosis: b.kurtosis,
                                taps: r.taps.to_vec(),
                            }
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .flatten();
    // Calibrate the unmodified emulsion once. Do not divide away the user's
    // changes to softness, grain size, strength, or development.
    let target = rms_reference(p, scan);
    let dye_table = if scan.rms_reference {
        dye_profile(&p.film_stock)
    } else {
        None
    };
    let clouds = scan.dye_clouds && model.film_type.as_deref() == Some("color_neg");
    let mut fallback = estimated(
        model,
        stock,
        &p.film_stock,
        target.as_ref().map_or(1., |t| t.density),
        clouds,
    );
    let calibration = if dye_table.is_some() {
        // Kodak H-1 gives three separate deviations in units of 1000 sigma_D.
        0.001 / aperture_gain(&fallback.taps, reference_pitch)
    } else {
        target
            .as_ref()
            .map_or(1., |t| reference_gain(&fallback, color, reference_pitch, t))
    };
    // The measured spectra already vary with density and contain higher
    // moments. Never apply the synthetic layer model to those profiles.
    let mut layers = (scan.layered && profile.is_none()).then(|| {
        layers::Model::new(
            &fallback,
            stock,
            &p.film_stock,
            layers::ModelOptions {
                clouds,
                reversal,
                push: p.exposure_compensation,
                family: model.morphology.as_ref().and_then(|m| m.family.as_deref()),
                size_sigma: model.grain_size_um.as_ref().and_then(|s| s.sigma),
                spatial_width: spatial_prior_width(&p.film_stock, profile.is_some()),
                spatial_axes: spatial.spatial_axes,
                single_scale: spatial.single_scale,
                reference_pitch: (target.is_some() || dye_table.is_some())
                    .then_some(reference_pitch),
            },
            prepare,
        )
    });
    // When the normalized-kernel shape prior is active, keep the old synthetic
    // model only as an amplitude envelope so 48 µm RMS vs tone stays unchanged.
    let envelope_model = if shape_bins.is_some() {
        layers.take()
    } else {
        None
    };
    let envelope_filter_gains = envelope_model.as_ref().map(|m| {
        let filters = m.filters();
        std::array::from_fn(|i| pixel_aperture_gain(&filters[i].taps, step, pixel_pitch))
    });
    let synth_present = layers.is_some() || shape_bins.is_some();
    let fallback_gain = if synth_present {
        calibration
    } else {
        calibration * prepare(&mut fallback)
    };
    let chart = synth_present
        .then(|| layers::chart_for(&p.film_stock, p.exposure_compensation))
        .flatten();
    // PGI stocks have no scalar RMS target and keep the 18% gray anchor.
    // A scalar 48 um RMS anchor (Fuji C-41 stocks) is defined at its own
    // reference density, so normalise chart slope modulation there instead.
    let chart_anchor_tone = target
        .as_ref()
        .map(|t| ((t.density - 0.03) / 2.57).max(0.).powf(1.45))
        .unwrap_or_else(|| srgb(0.18));
    let slide_anchor = target.as_ref().map_or(1., |r| r.density) - negative_density(0.);
    let class_anchor = target
        .as_ref()
        .map(|r| r.density)
        .or_else(|| study_default(&p.film_stock, model).map(|_| developer_study().optical_density))
        .or_else(|| model_rms_density(&p.film_stock, model))
        .unwrap_or_else(|| negative_density(srgb(0.18)));
    // Reversal and B&W characteristic curves modulate only the local H&D slope.
    // Reversal evaluates the curve at the output tone (scene exposure) and
    // normalizes at the RMS slide reference density; B&W negatives use the same
    // density-to-tone anchor as the existing class and C-41 slope paths.
    let extra_chart = (use_extra_curves && synth_present)
        .then(|| layers::extra_chart(&p.film_stock))
        .flatten();
    let extra_anchor_tone = if reversal {
        let anchor_density = slide_anchor + negative_density(0.);
        (1. - ((anchor_density - 0.03) / 2.57).max(0.).powf(1.45)).clamp(0., 1.)
    } else {
        ((class_anchor - 0.03) / 2.57)
            .max(0.)
            .powf(1.45)
            .clamp(0., 1.)
    };
    let measured_bins = bins.is_some();
    let vision3_chart = (spatial.vision3_chart && dye_table.is_some())
        .then(|| vision3_curve(&p.film_stock))
        .flatten();
    let vision3_bound = vision3_chart.is_some() && spatial.vision3_bound;
    let table: Vec<_> = (0..=1024)
        .map(|i| {
            let tone = i as f32 / 1024.;
            let t = if reversal { 1. - tone } else { tone };
            let (d, dye_d) = if let Some(v3) = vision3_chart {
                let d = v3.green_net_density(chart_log_h(tone));
                (d, d)
            } else {
                let d = negative_density(t);
                (d, d - negative_density(0.))
            };
            let mut response = if let Some(bins) = &shape_bins {
                empirical(bins, d)
            } else if let Some(bins) = &bins {
                empirical(bins, d)
            } else {
                fallback.clone()
            };
            if !measured_bins {
                if let Some(points) = dye_table {
                    response.colour = dye_mix(points, dye_d);
                    response.amplitude = [fallback_gain; 3];
                } else {
                    response.amplitude = relative_amplitude(model, stock, &p.film_stock, d)
                        .map(|v| v * fallback_gain);
                    if let Some(chart) = chart.as_ref() {
                        // Mean H&D slope is only a proxy. Blend equal variances
                        // with the baseline and scale the whole output row.
                        for (a, ratio) in response
                            .amplitude
                            .iter_mut()
                            .zip(chart.gamma_ratio_at(tone, chart_anchor_tone))
                        {
                            *a *= ((1. + ratio * ratio) * 0.5).sqrt();
                        }
                    } else if reversal && synth_present {
                        // Estimated finite dye supply. Replace generic visibility,
                        // retaining the stock's gross/net reference point.
                        let net = d - negative_density(0.);
                        let variance = |x: f32| x * (1. - 0.7 * (x / 2.57).powi(2));
                        let factor = (variance(net) / variance(slide_anchor)).sqrt();
                        let mut amplitude = fallback.amplitude.map(|a| a * fallback_gain * factor);
                        // E100 and 5294/7294 share strong sibling evidence but
                        // Kodak does not declare them identical. Above D=1.4 the
                        // 5294 sibling shape is applied to E100 as a labelled
                        // continuous proxy; below 1.4 the existing model is unchanged.
                        if p.film_stock == "Kodak Ektachrome E100" {
                            let proxy = ek100d_5294_factor(d);
                            for (a, k) in amplitude.iter_mut().zip(proxy) {
                                *a *= k;
                            }
                        }
                        if let Some(extra) = extra_chart {
                            let ratio = extra.gamma_ratio_at(tone, extra_anchor_tone);
                            for (a, q) in amplitude.iter_mut().zip(ratio) {
                                *a *= q;
                            }
                        }
                        response.amplitude = amplitude;
                    } else if synth_present
                        && dye_table.is_none()
                        && resolve_h1_curve(&p.film_stock).is_none()
                    {
                        // No digitized curve for this negative: use the class
                        // H&D slope estimate, equal-variance blended and
                        // normalized at the stock reference density. Where a
                        // digitized B&W curve exists, use its local slope ratio
                        // instead (same variance-preserving blend).
                        let ratio = match extra_chart {
                            Some(extra) => extra.gamma_ratio_at(tone, extra_anchor_tone),
                            None => {
                                let r = class_hd_ratio(
                                    model.film_type.as_deref().unwrap_or(""),
                                    d,
                                    class_anchor,
                                );
                                [r; 3]
                            }
                        };
                        for (a, ratio) in response.amplitude.iter_mut().zip(ratio) {
                            *a *= ((1. + ratio * ratio) * 0.5).sqrt();
                        }
                    }
                    for (ch, row) in response.colour.iter_mut().enumerate() {
                        row[0] = COMMON;
                        row[ch + 1] = INDEPENDENT;
                    }
                }
            }
            if let (Some(envelope), Some(filter_gains)) = (&envelope_model, &envelope_filter_gains)
            {
                let old_gain = envelope.aperture_gain_at(i, 0, filter_gains);
                let new_gain = pixel_aperture_gain(&response.taps, step, pixel_pitch);
                let scale = old_gain / new_gain.max(1e-6);
                for a in &mut response.amplitude {
                    *a *= scale;
                }
            }
            // First-order density residual -> positive. The derivative preserves
            // the original mean away from clipping; ease off at both endpoints.
            let headroom = (tone.min(1. - tone) * 12.).clamp(0., 1.);
            if let Some(v3) = vision3_chart {
                let slopes = v3.inverse_slopes(tone);
                for (ch, a) in response.amplitude.iter_mut().enumerate() {
                    *a *= gain * slopes[ch] * headroom * if reversal { -1. } else { 1. };
                }
            } else {
                let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                for a in &mut response.amplitude {
                    *a *= gain * slope * headroom * if reversal { -1. } else { 1. };
                }
            }
            response.skew *= reduction;
            response.tail *= reduction * reduction;
            if step < 1. {
                response.adjacent = adjacent(&response.taps);
            }
            response
        })
        .collect();
    let halo = model
        .halation
        .as_ref()
        .filter(|h| h.enabled && scan.halo > 0.);
    let glow = halo
        .filter(|_| !scan.layered)
        .and_then(|h| Glow::new(base, h, scan, pixel_pitch));
    let reflection = halo
        .filter(|_| scan.layered)
        .and_then(|h| halation::Reflection::new(base, h, scan, pixel_pitch, cancel));
    if cancel() {
        return Err("Generation superseded".into());
    }
    let mut result = Photo::new(w, h);
    let width = w as usize;
    // Measured scan profiles have density-dependent spectra: when the output
    // is finer than the 4000 dpi cell, synthesize each tone with its own
    // stationary pixel-grid kernel instead of bilinearly blending lattice noise.
    let profile_kernels =
        (layers.is_none() && (profile.is_some() || shape_bins.is_some()) && step < 1.)
            .then(|| ProfileKernels::new(&table, step, width));
    // Non-profile Classic keeps one constant 7 × 7 kernel per tone, so it can
    // use the same stationary pixel-grid sampler without a tone table.
    let classic_kernel =
        (layers.is_none() && profile.is_none() && shape_bins.is_none() && step < 1.)
            .then(|| table[0].clone());
    // Large Layered renders can offload the three convolved fields to the
    // platform compute backend (DX12/Vulkan/Metal). Any failure leaves the
    // precomputed option empty and uses the exact CPU low-rank path. On Apple
    // Silicon the CPU path is selected automatically; FGP_GPU=1 opts into GPU.
    let gpu_eligible = gpu::auto_enabled()
        && scan.layered
        && layers.is_some()
        && profile.is_none()
        && step < 1.
        && (gpu::MIN_PIXELS..=gpu::MAX_PIXELS).contains(&width.saturating_mul(h as usize));
    let gpu_mono = (gpu_eligible && !color)
        .then(|| {
            layers.as_ref().and_then(|m| {
                gpu::render_fields::<1>(m.filters(), step, width, h as usize, p.seed, cancel)
            })
        })
        .flatten();
    let gpu_color = (gpu_eligible && color)
        .then(|| {
            layers.as_ref().and_then(|m| {
                gpu::render_fields::<4>(m.filters(), step, width, h as usize, p.seed, cancel)
            })
        })
        .flatten();
    if cancel() {
        return Err("Generation superseded".into());
    }
    const ROWS: usize = 64;
    result
        .as_mut()
        .par_chunks_mut(4 * width * ROWS)
        .enumerate()
        .try_for_each(|(block, buf)| {
            let y0 = block * ROWS;
            let rows = buf.len() / (4 * width);
            if cancel() {
                return Err("Generation superseded".to_owned());
            }
            let source = if let Some(m) = layers.as_ref() {
                Some(FieldSource::Model(m))
            } else if let Some(k) = profile_kernels.as_ref() {
                Some(FieldSource::Profiles(k))
            } else {
                classic_kernel.as_ref().map(FieldSource::Classic)
            };
            let mono = (!color).then(|| {
                layers::Fields::<1>::new(width, y0, rows, step, p.seed, source, gpu_mono.as_ref())
            });
            let dyes = color.then(|| {
                layers::Fields::<4>::new(width, y0, rows, step, p.seed, source, gpu_color.as_ref())
            });
            for (idx, out) in buf.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (idx % width, y0 + idx / width);
                let src = base.get_pixel(x as u32, y as u32);
                if src[3] == 0 {
                    out.copy_from_slice(&src.0);
                    continue;
                }
                let mut positive = rgb(src);
                if scan.exposure != 0. || glow.is_some() || reflection.is_some() {
                    let scatter = if let Some(reflection) = &reflection {
                        reflection.scatter(x as u32, y as u32, src)
                    } else {
                        glow.as_ref()
                            .map_or([0.; 3], |g| g.scatter(x as u32, y as u32, w, h))
                    };
                    for ch in 0..3 {
                        positive[ch] = srgb(
                            (linear(positive[ch]) * scan.exposure.exp2() + scatter[ch]).min(1.),
                        );
                    }
                }
                let index = |v: f32| (v.clamp(0., 1.) * 1024.).round() as usize;
                let tone = index(luma(positive));
                let r = &table[tone];
                let delta = if let Some(tile) = &mono {
                    let z = tile.sample(x, y, r, [tone])[0];
                    let z = if layers.is_some() {
                        z
                    } else {
                        z + r.skew * (z * z - 1.) + r.tail * z * (z * z - 3.)
                    };
                    [z * r.amplitude[1]; 3]
                } else {
                    let channels = positive.map(index);
                    let [red, green, blue] = channels;
                    let z = dyes
                        .as_ref()
                        .unwrap()
                        .sample(x, y, r, [tone, red, green, blue]);
                    std::array::from_fn(|ch| {
                        let record = &table[channels[ch]];
                        let row = record.colour[ch];
                        (row[0] * z[0] + row[1] * z[1] + row[2] * z[2] + row[3] * z[3])
                            * record.amplitude[ch]
                    })
                };
                let bounded = vision3_bound;
                for ch in 0..3 {
                    let veil = 1. - age.warm_shift * [0.1, 0.22, 0.4][ch];
                    let base = positive[ch] + (veil - positive[ch]) * age.fog_density * 0.6;
                    let grain = if bounded {
                        vision3_bounded_delta(base, delta[ch])
                    } else {
                        delta[ch]
                    };
                    out[ch] = ((base + grain).clamp(0., 1.) * 65535.).round() as u16;
                }
                out[3] = src[3];
            }
            Ok(())
        })?;
    let info = ActiveModel::resolve(
        p,
        model,
        stock,
        scan,
        profile_label,
        target.as_ref(),
        dye_table,
        synth_present,
        clouds,
        shape_bins.is_some(),
        extra_chart.and_then(|chart| chart.label.as_deref()),
    )
    .build_provenance();
    Ok((result, info))
}

/// Reference tone for matched-strength comparisons: Zone V / 18% gray is
/// sRGB 118 (#767676), the same neutral value as the built-in 18% Gray view.
pub(super) const STRENGTH_TONE_SRGB: u8 = 118;

pub(super) struct NeutralStrength {
    /// Luminance residual standard deviation in 8-bit code units.
    pub(super) sigma: f32,
    /// Opponent-chroma residual RMS in 8-bit code units.
    pub(super) chroma: f32,
    /// Fraction of pixels with any channel clipped at 0 or 65535.
    pub(super) clipped: f32,
}

/// Render a uniform 18% gray field on a fixed small patch at the pixel pitch of
/// the requested output dimensions and measure the residual against the clean
/// baseline. One factor per stock is derived from it for the matched-strength
/// view; no calibrated rendering path calls this.
pub(super) fn measure_neutral_strength(
    width: u32,
    height: u32,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
) -> Result<NeutralStrength, String> {
    // The 18% gray field is spatially stationary: its residual statistics only
    // depend on the pixel pitch of the requested output, not on its area. Render
    // a small fixed patch at that exact pitch instead of two full-resolution
    // buffers (which cost ~1.6 GB and two extra full renders on 100 MP photos).
    const PATCH: u32 = 512;
    let mid = u16::from(STRENGTH_TONE_SRGB) * 257;
    let pitch = pixel_pitch(width, height);
    let base = Photo::from_pixel(PATCH, PATCH, Rgba([mid, mid, mid, 65535]));
    let (out, _) = render_impl(
        &base,
        p,
        scan,
        cancel,
        true,
        1.0,
        RenderOverride {
            pitch_override: Some(pitch),
            ..RenderOverride::default()
        },
    )?;
    let n = (f64::from(PATCH) * f64::from(PATCH)).max(1.0);
    let (mut sum_y, mut sq_y) = (0f64, 0f64);
    let (mut sum_a, mut sq_a, mut sum_b, mut sq_b) = (0f64, 0f64, 0f64, 0f64);
    let mut clipped = 0usize;
    for px in out.pixels() {
        let r = f64::from(px[0]) - 257.0 * f64::from(STRENGTH_TONE_SRGB);
        let g = f64::from(px[1]) - 257.0 * f64::from(STRENGTH_TONE_SRGB);
        let b = f64::from(px[2]) - 257.0 * f64::from(STRENGTH_TONE_SRGB);
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        sum_y += y;
        sq_y += y * y;
        let a = r - g;
        let c = b - g;
        sum_a += a;
        sq_a += a * a;
        sum_b += c;
        sq_b += c * c;
        if px[0] == 0
            || px[1] == 0
            || px[2] == 0
            || px[0] == 65535
            || px[1] == 65535
            || px[2] == 65535
        {
            clipped += 1;
        }
    }
    let var_y = (sq_y / n - (sum_y / n).powi(2)).max(0.);
    let var_a = (sq_a / n - (sum_a / n).powi(2)).max(0.);
    let var_b = (sq_b / n - (sum_b / n).powi(2)).max(0.);
    Ok(NeutralStrength {
        sigma: (var_y.sqrt() / 257.) as f32,
        chroma: (((var_a + var_b) * 0.5).sqrt() / 257.) as f32,
        clipped: (clipped as f64 / n) as f32,
    })
}

pub(super) fn warm_gpu() {
    gpu::warm();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn render(
        base: &Photo,
        p: &GrainParams,
        scan: &Scan,
        cancel: &(impl Fn() -> bool + Sync),
    ) -> Result<Photo, String> {
        render_proof(base, p, scan, cancel).map(|(photo, _)| photo)
    }
    fn recipe(name: &str, push: f32) -> (GrainParams, Scan) {
        (
            GrainParams {
                film_stock: name.into(),
                seed: 1776,
                exposure_compensation: push,
                size_multiplier: 1.,
                contrast: 100.,
                grain_density: 1000,
                width: 512,
                height: 512,
                film_age_years: None,
                storage_temp: None,
            },
            Scan {
                layered: false,
                rms_reference: true,
                dye_clouds: true,
                developer: None,
                exposure: 0.,
                softness: 0.,
                halo: 1.,
                dpi: 4000,
            },
        )
    }
    fn gray(w: u32, h: u32) -> Photo {
        Photo::from_pixel(w, h, Rgba([32768, 32768, 32768, 65535]))
    }
    fn stats(img: &Photo, ch: usize) -> (f64, f64) {
        let n = (img.width() * img.height()) as f64;
        let mean = img.pixels().map(|p| p[ch] as f64).sum::<f64>() / n;
        let sd = (img
            .pixels()
            .map(|p| (p[ch] as f64 - mean).powi(2))
            .sum::<f64>()
            / n)
            .sqrt();
        (mean, sd)
    }
    fn corr(img: &Photo, dx: u32, dy: u32, ch: usize) -> f64 {
        channel_corr(img, dx, dy, 0, ch)
    }
    fn gray_moments(img: &Photo) -> (f64, f64) {
        let n = (img.width() * img.height()) as f64;
        let mean = img.pixels().map(|p| f64::from(p[1])).sum::<f64>() / n;
        let var = img
            .pixels()
            .map(|p| (f64::from(p[1]) - mean).powi(2))
            .sum::<f64>()
            / n;
        let sd = var.sqrt();
        let skew = if sd > 0. {
            img.pixels()
                .map(|p| ((f64::from(p[1]) - mean) / sd).powi(3))
                .sum::<f64>()
                / n
        } else {
            0.
        };
        let kurt = if sd > 0. {
            img.pixels()
                .map(|p| ((f64::from(p[1]) - mean) / sd).powi(4))
                .sum::<f64>()
                / n
                - 3.
        } else {
            0.
        };
        (skew, kurt)
    }
    fn channel_corr(img: &Photo, dx: u32, dy: u32, first: usize, ch: usize) -> f64 {
        let (m, s) = stats(img, first);
        let (m1, s1) = stats(img, ch);
        let mut sum = 0.;
        let mut count = 0;
        for y in dy..img.height() {
            for x in dx..img.width() {
                sum += (img.get_pixel(x - dx, y - dy)[first] as f64 - m)
                    * (img.get_pixel(x, y)[ch] as f64 - m1);
                count += 1;
            }
        }
        sum / (s * s1 * count as f64)
    }

    #[test]
    fn developer_strength_reads_back_at_optical_density_one() {
        let tone = ((1.0f64 - 0.03) / 2.57).powf(1.45);
        let mid = (tone * 65535.).round() as u16;
        let slope = 1.45 / 2.57 * tone.powf(0.45 / 1.45);
        let mut count = 0;
        for layered in [false, true] {
            for (name, choices) in &developer_study().films {
                let size = grain_models().unwrap()[name]
                    .grain_size_um
                    .as_ref()
                    .unwrap()
                    .mean;
                let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
                let base = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let (p, mut scan) = recipe(name, 0.);
                scan.layered = layered;
                for (developer, &expected) in choices {
                    scan.developer = Some(developer.clone());
                    let (out, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
                    assert!(info.strength.starts_with(developer));
                    assert!(!info.strength.contains("study baseline"));
                    assert!(info.conditions.contains("assumed gross"));
                    let rms = read_granularity(&out, mid, slope, |v| v[1] as f64);
                    println!(
                        "{name} · layered={layered} · {developer} RMS {rms:.3}, target {expected}"
                    );
                    assert!(
                        (rms / expected as f64 - 1.).abs() < 0.04,
                        "{name} {developer}"
                    );
                    count += 1;
                }
            }
        }
        assert_eq!(count, 72);
    }

    #[test]
    fn layered_bw_estimates_use_d76_study_defaults_and_keep_explicit_choices() {
        let mut count = 0;
        for (name, expected) in [
            ("Ilford Delta 100", 8.7),
            ("Ilford Delta 400", 9.9),
            ("Ilford Pan F Plus 50", 8.8),
        ] {
            let model = &grain_models().unwrap()[name];
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            let target = rms_reference(&p, &scan).expect("estimated stock default");
            assert!(target.default_study);
            assert_eq!(target.developer, Some("D-76"));
            assert!((target.rms - expected).abs() < 1e-5);

            let info = render_proof(&gray(640, 32), &p, &scan, &|| false)
                .unwrap()
                .1;
            assert!(info.strength.contains("D-76 study baseline"), "{name}");
            assert!(
                info.conditions
                    .contains("Stock default replaces the estimated"),
                "{name}"
            );
            assert!(
                info.conditions
                    .contains("push/pull and tone response remain modelled"),
                "{name}"
            );

            let tone = ((1.0f64 - 0.03) / 2.57).powf(1.45);
            let mid = (tone * 65535.).round() as u16;
            let slope = 1.45 / 2.57 * tone.powf(0.45 / 1.45);
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let base = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
            let (out, _) = render_proof(&base, &p, &scan, &|| false).unwrap();
            let rms = read_granularity(&out, mid, slope, |v| v[1] as f64);
            println!("{name} · default D-76 virtual 48 µm RMS {rms:.3}, target {expected}");
            assert!(
                (rms / expected as f64 - 1.).abs() < 0.04,
                "{name}: {rms} vs {expected}"
            );
            scan.rms_reference = false;
            let relative = render(&base, &p, &scan, &|| false).unwrap();
            let relative_rms = read_granularity(&relative, mid, slope, |v| v[1] as f64);
            println!("{name} · prior relative fallback virtual 48 µm RMS {relative_rms:.3}");
            assert_ne!(out, relative, "{name} default should change the render");
            scan.rms_reference = true;

            let summary = developer_study_summary(name, model).unwrap();
            assert!(
                summary.contains("D-76 9.9")
                    || summary.contains("D-76 8.7")
                    || summary.contains("D-76 8.8")
            );
            assert!(summary.contains("default Film Simulation RMS baseline"));
            assert!(!summary.contains("Optional references"));

            // An explicit normal-development developer still takes priority.
            scan.developer = Some("Rodinal".into());
            let explicit = rms_reference(&p, &scan).unwrap();
            assert!(!explicit.default_study);
            assert_eq!(explicit.developer, Some("Rodinal"));
            let explicit_info = render_proof(&gray(640, 32), &p, &scan, &|| false)
                .unwrap()
                .1;
            assert!(explicit_info.strength.starts_with("Rodinal"));

            // Relative mode and Classic keep their previous fallback path.
            scan.developer = None;
            scan.rms_reference = false;
            assert!(rms_reference(&p, &scan).is_none());
            scan.rms_reference = true;
            scan.layered = false;
            assert!(rms_reference(&p, &scan).is_none());

            // Push/pull is modelled from the normal-development anchor.
            let (pushed, mut pushed_scan) = recipe(name, 2.);
            pushed_scan.layered = true;
            let pushed_target = rms_reference(&pushed, &pushed_scan).unwrap();
            assert!(pushed_target.default_study);
            assert!((pushed_target.rms - expected).abs() < 1e-5);
            let pushed_info = render_proof(&gray(640, 32), &pushed, &pushed_scan, &|| false)
                .unwrap()
                .1;
            assert!(pushed_info
                .conditions
                .contains("Modelled development: +2 stops"));
            count += 1;
        }
        assert_eq!(count, 3);

        // Datasheet-anchored B&W and stocks outside the study do not switch.
        let (p, mut scan) = recipe("Kodak Tri-X 400", 0.);
        scan.layered = true;
        let tri_x = rms_reference(&p, &scan).unwrap();
        assert!(!tri_x.default_study && tri_x.developer.is_none());
        let summary = developer_study_summary(
            "Kodak Tri-X 400",
            &grain_models().unwrap()["Kodak Tri-X 400"],
        )
        .unwrap();
        assert!(summary.contains("Optional references"));
        assert!(!summary.contains("default Film Simulation RMS baseline"));
        assert!(developer_study_summary(
            "Fuji Neopan 400",
            &grain_models().unwrap()["Fuji Neopan 400"]
        )
        .is_none());
        scan.rms_reference = false;
        assert!(rms_reference(&p, &scan).is_none());
    }

    #[test]
    fn developer_comparisons_leave_other_conditions_unchanged() {
        let base = gray(640, 32);
        for (name, push, rms) in [
            ("Ilford Delta 400", 0., false),
            ("Ilford Delta 400", 0.5, true),
            ("Kodak T-Max 100", -1., true),
            ("CineStill BwXX", 2., true),
            ("Fuji Natura 1600", 0., true),
            ("Kodak Vision3 500T", 0., true),
        ] {
            let (p, mut scan) = recipe(name, push);
            scan.rms_reference = rms;
            let original = render(&base, &p, &scan, &|| false).unwrap();
            scan.developer = Some("Rodinal".into());
            let (other, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(original, other);
            assert!(!info.strength.contains("Rodinal"));
            if name == "CineStill BwXX" {
                assert!(info.strength.contains("EI 1000"));
                assert!(info.conditions.contains("three passes"));
                assert!(info.conditions.contains("scanner softness"));
            }
            scan.developer = Some("unlisted".into());
            assert!(scan.validate().is_err());
        }
    }

    #[test]
    fn simulated_aperture_reads_back_manufacturer_granularity() {
        for layered in [false, true] {
            check_manufacturer_references(layered);
        }
    }

    fn check_manufacturer_references(layered: bool) {
        // Independent check on actual output: scan a uniform field with a
        // circular mask at pixel pitch, then undo the local positive slope.
        // This intentionally does not call aperture_gain or reference_gain.
        let mut checked = 0;
        for (name, model) in grain_models().unwrap() {
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = layered;
            let Some(target) = rms_reference(&p, &scan) else {
                continue;
            };
            if target.developer.is_some() {
                continue; // Independent study defaults have their own readback test.
            }
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let t = ((target.density as f64 - 0.03) / 2.57).powf(1.45);
            let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
            let positive = if model.film_type.as_deref() == Some("color_rev") {
                1. - t
            } else {
                t
            };
            let mid = (positive * 65535.).round() as u16;
            let base = Photo::from_pixel(width, 80, Rgba([mid, mid, mid, 65535]));
            let out = render(&base, &p, &scan, &|| false).unwrap();
            let rms = read_granularity(&out, mid, slope, |sample| {
                0.2126 * sample[0] as f64 + 0.7152 * sample[1] as f64 + 0.0722 * sample[2] as f64
            });
            let expected = model.graininess.as_ref().unwrap().value.unwrap();
            println!("{name} · layered={layered} · virtual 48 µm RMS {rms:.3}, target {expected}");
            assert!(
                (rms / expected - 1.).abs() < 0.04,
                "{name}: {rms} vs {expected}"
            );
            checked += 1;
        }
        assert_eq!(checked, 34);
    }

    fn read_granularity(
        out: &Photo,
        mid: u16,
        slope: f64,
        channel: impl Fn(&Rgba<u16>) -> f64,
    ) -> f64 {
        let width = out.width();
        let pitch = 36000. / width as f64;
        let mut disc = Vec::new();
        for y in -8..=8 {
            for x in -8..=8 {
                let mut covered = 0;
                for j in -10..=10 {
                    for i in -10..=10 {
                        let dx = x as f64 + i as f64 / 21.;
                        let dy = y as f64 + j as f64 / 21.;
                        if dx.hypot(dy) * pitch < 24. {
                            covered += 1;
                        }
                    }
                }
                if covered > 0 {
                    disc.push((x, y, covered as f64));
                }
            }
        }
        let area: f64 = disc.iter().map(|(_, _, weight)| weight).sum();
        let (mut sum, mut energy, mut count) = (0., 0., 0.);
        for y in (8..out.height() as i32 - 8).step_by(4) {
            for x in (8..width as i32 - 8).step_by(4) {
                let reading = disc
                    .iter()
                    .map(|&(dx, dy, weight)| {
                        let sample = out.get_pixel((x + dx) as u32, (y + dy) as u32);
                        (channel(sample) - mid as f64) * weight
                    })
                    .sum::<f64>()
                    / (area * 65535. * slope);
                count += 1.;
                sum += reading;
                energy += reading * reading;
            }
        }
        1000. * (energy / count - (sum / count).powi(2)).sqrt()
    }

    fn vision3_density_one_patch(name: &str) -> (u16, [f32; 3], [f32; 3]) {
        let curve = vision3_curve(name).unwrap();
        let mut lo = curve.first_log_h;
        let mut hi = curve.first_log_h + curve.step_log_h * (curve.densities.len() - 1) as f32;
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if curve.green_net_density(mid) < 1. {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let log_h = 0.5 * (lo + hi);
        let tone = srgb(0.18 * 10f32.powf(log_h));
        let mid = (65535. * tone).round() as u16;
        let slopes = curve.inverse_slopes(mid as f32 / 65535.);
        let matrix = dye_mix(dye_profile(name).unwrap(), 1.);
        let target =
            std::array::from_fn(|ch| matrix[ch][1..].iter().map(|v| v * v).sum::<f32>().sqrt());
        (mid, slopes, target)
    }

    #[test]
    fn layered_vision3_retains_aperture_strength_and_distinguishes_colour_texture() {
        for name in [
            "Kodak Vision3 50D",
            "Kodak Vision3 250D",
            "Kodak Vision3 500T",
        ] {
            let (mid, slopes, expected) = vision3_density_one_patch(name);
            let (p, mut s) = recipe(name, 0.);
            s.layered = true;
            let size = grain_models().unwrap()[name]
                .grain_size_um
                .as_ref()
                .unwrap()
                .mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let patch = Photo::from_pixel(width, 128, Rgba([mid, mid, mid, 65535]));
            let out = render(&patch, &p, &s, &|| false).unwrap();
            let rms: [f64; 3] = std::array::from_fn(|ch| {
                read_granularity(&out, mid, f64::from(slopes[ch]), |v| v[ch] as f64)
            });
            let spatial = [0, 1, 2].map(|ch| channel_corr(&out, 1, 0, ch, ch));
            println!(
                "{name} layered · RMS {rms:.3?} / expected {expected:.3?}; adjacent RGB {spatial:.3?}"
            );
            for (a, b) in rms.into_iter().zip(expected) {
                assert!((a / f64::from(b) - 1.).abs() < 0.05, "{name}");
            }
            assert!(spatial[2] > spatial[0] + 0.01, "{name}");
        }
    }

    #[test]
    fn slide_shadows_are_coarser_than_highlights_across_catalogue() {
        let mut count = 0;
        for (name, model) in grain_models().unwrap() {
            if model.film_type.as_deref() != Some("color_rev") {
                continue;
            }
            let (p, mut s) = recipe(name, 0.);
            s.layered = true;
            let [(dark, shadow_sd), (bright, highlight_sd)] = [0.2, 0.85].map(|t| {
                let v = (65535. * t) as u16;
                let patch = Photo::from_pixel(5669, 48, Rgba([v, v, v, 65535]));
                let out = render(&patch, &p, &s, &|| false).unwrap();
                (channel_corr(&out, 1, 0, 1, 1), stats(&out, 1).1)
            });
            println!(
                "{name}: adjacent {dark:.3}/{bright:.3}, SD ratio {:.3}",
                shadow_sd / highlight_sd
            );
            assert!(
                dark > bright + 0.02 && shadow_sd > highlight_sd && highlight_sd > 0.,
                "{name}"
            );
            count += 1;
        }
        assert_eq!(count, 12);
    }

    #[test]
    fn layered_tone_controls_spatial_scale_and_non_gaussian_shape() {
        for name in [
            "Kodak Vision3 500T",
            "Kodak Portra 400",
            "Kodak Tri-X 400",
            "Fuji Velvia 50",
        ] {
            let (p, mut s) = recipe(name, 0.);
            s.layered = true;
            let samples = [0.17, 0.78].map(|t| {
                let v = (65535. * t) as u16;
                let patch = Photo::from_pixel(5669, 76, Rgba([v, v, v, 65535]));
                let out = render(&patch, &p, &s, &|| false).unwrap();
                let (m, sd) = stats(&out, 1);
                assert!((m - v as f64).abs() < 0.023 * sd, "{name}: mean shift");
                let skew = out
                    .pixels()
                    .map(|p| ((p[1] as f64 - m) / sd).powi(3))
                    .sum::<f64>()
                    / out.pixels().len() as f64;
                (channel_corr(&out, 1, 0, 1, 1), skew)
            });
            let [(dark, low), (bright, high)] = samples;
            println!("{name} · adjacent ρ / skew for dark and bright patches {samples:.3?}");
            assert!(dark > bright + 0.02, "{name}: {samples:?}");
            assert!(low > 0.02 && high < -0.02, "{name} skew {low}, {high}");
        }
    }

    #[test]
    fn layered_grain_respects_profiles_seed_and_transparency_for_all_stocks() {
        let base = Photo::from_fn(420, 68, |x, y| {
            Rgba([
                (x * 150) as u16,
                30000,
                42000,
                if y == 0 { 0 } else { 65535 },
            ])
        });
        for name in grain_models().unwrap().keys() {
            let (mut p, mut s) = recipe(name, 0.);
            let classic = render(&base, &p, &s, &|| false).unwrap();
            s.layered = true;
            let out = render(&base, &p, &s, &|| false).unwrap();
            assert_eq!(classic == out, profile_id(&p).is_some(), "{name}");
            assert_eq!(out, render(&base, &p, &s, &|| false).unwrap());
            assert!(out
                .pixels()
                .zip(base.pixels())
                .all(|(a, b)| a[3] == b[3] && (b[3] != 0 || a == b)));
            p.seed += 1;
            assert_ne!(out, render(&base, &p, &s, &|| false).unwrap());
        }
        for name in ["CineStill BwXX", "Ilford HP5 Plus"] {
            let (p, mut s) = recipe(name, 2.);
            let measured = render(&base, &p, &s, &|| false).unwrap();
            s.layered = true;
            assert_eq!(measured, render(&base, &p, &s, &|| false).unwrap());
        }
    }

    #[test]
    fn vision3_readback_at_common_log_exposure() {
        // Each target set is evaluated at the exposure where GREEN reaches
        // net D=1; the H-1 sensitometric curve supplies that tone and per-channel
        // inverse local slopes. Other channels need not reach D=1 there.
        for name in [
            "Kodak Vision3 50D",
            "Kodak Vision3 250D",
            "Kodak Vision3 500T",
        ] {
            let (mid, slopes, target) = vision3_density_one_patch(name);
            let (p, s) = recipe(name, 0.);
            let size = grain_models().unwrap()[name]
                .grain_size_um
                .as_ref()
                .unwrap()
                .mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let patch = Photo::from_pixel(width, 128, Rgba([mid, mid, mid, 65535]));
            let result = render(&patch, &p, &s, &|| false).unwrap();
            let observed = std::array::from_fn::<_, 3, _>(|ch| {
                read_granularity(&result, mid, f64::from(slopes[ch]), |pixel| {
                    pixel[ch] as f64
                })
            });
            // Predicted from the digitized dye curves at green net D=1. This
            // checks the renderer, not agreement with physical scans.
            let predicted = match name {
                "Kodak Vision3 50D" => [0.248, 0.201, 0.108],
                "Kodak Vision3 250D" => [0.229, 0.223, 0.031],
                _ => [0.216, 0.378, 0.015],
            };
            let correlations =
                [(0, 1), (1, 2), (0, 2)].map(|(a, b)| channel_corr(&result, 0, 0, a, b));
            println!(
                "{name} RGB RMS: {observed:.3?}, target {target:.3?}, RG/GB/RB={correlations:.3?}"
            );
            for (actual, expected) in correlations.into_iter().zip(predicted) {
                assert!(
                    (actual - expected).abs() < 0.015,
                    "{name}: {actual} vs {expected}"
                );
            }
            for (ch, v) in observed.iter().enumerate() {
                assert!((v / f64::from(target[ch]) - 1.).abs() < 0.05);
                assert!((stats(&result, ch).0 - mid as f64).abs() < 22.);
            }
        }
    }

    #[test]
    fn vision3_sensitometric_curves_drive_tone_dependent_granularity() {
        for name in [
            "Kodak Vision3 50D",
            "Kodak Vision3 250D",
            "Kodak Vision3 500T",
            "CineStill 800T",
        ] {
            let curve = vision3_curve(name).unwrap();
            let size = grain_models().unwrap()[name]
                .grain_size_um
                .as_ref()
                .unwrap()
                .mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let (p, mut s) = recipe(name, 0.);
            s.layered = true;
            // Tones up to 192 are outside the bounded highlight transition; 204
            // is checked by the clipping/unbiasedness test below.
            for tone in [31u8, 115, 192] {
                let mid = u16::from(tone) * 257;
                let t = f32::from(tone) / 255.;
                let green_net = curve.green_net_density(chart_log_h(t));
                let matrix = dye_mix(dye_profile(name).unwrap(), green_net);
                let target = std::array::from_fn::<_, 3, _>(|ch| {
                    matrix[ch][1..].iter().map(|v| v * v).sum::<f32>().sqrt()
                });
                let slopes = curve.inverse_slopes(t);
                let patch = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let out = render(&patch, &p, &s, &|| false).unwrap();
                let observed = std::array::from_fn::<_, 3, _>(|ch| {
                    read_granularity(&out, mid, f64::from(slopes[ch]), |v| v[ch] as f64)
                });
                for ch in 0..3 {
                    assert!(
                        (observed[ch] / f64::from(target[ch]) - 1.).abs() < 0.06,
                        "{name} tone {tone} ch {ch}: {} vs {}",
                        observed[ch],
                        target[ch]
                    );
                }
            }
        }
    }

    #[test]
    fn vision3_bounded_delta_keeps_linear_core_bounds_and_is_odd() {
        let base = 0.5f32;
        let limit = base.min(1. - base) - 0.5 / 255.;
        assert_eq!(vision3_bounded_delta(base, 0.1), 0.1);
        for delta in [-10., -1., -0.49, -0.2, 0.2, 0.49, 1., 10.] {
            let bounded = vision3_bounded_delta(base, delta);
            assert!(bounded.abs() <= limit, "{delta}: {bounded} vs {limit}");
            assert_eq!(bounded.signum(), delta.signum(), "{delta}");
            assert!(
                (bounded + vision3_bounded_delta(base, -delta)).abs() < 1e-6,
                "oddness at {delta}"
            );
        }
        assert_eq!(vision3_bounded_delta(0., 0.1), 0.);
        assert_eq!(vision3_bounded_delta(1., -0.1), 0.);
    }

    #[test]
    fn vision3_and_cinestill_800t_highlights_stay_unclipped_and_unbiased() {
        for name in [
            "Kodak Vision3 50D",
            "Kodak Vision3 250D",
            "Kodak Vision3 500T",
            "CineStill 800T",
        ] {
            let size = grain_models().unwrap()[name]
                .grain_size_um
                .as_ref()
                .unwrap()
                .mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let (p, mut s) = recipe(name, 0.);
            s.layered = true;
            for tone in [204u8, 224, 236, 244, 250, 254] {
                let mid = u16::from(tone) * 257;
                let patch = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let out = render(&patch, &p, &s, &|| false).unwrap();
                for ch in 0..3 {
                    let mut sum = 0.;
                    let mut lo = 0u64;
                    let mut hi = 0u64;
                    for px in out.pixels() {
                        sum += (f64::from(px[ch]) - f64::from(mid)) / 257.;
                        lo += u64::from(px[ch] == 0);
                        hi += u64::from(px[ch] == 65535);
                    }
                    assert_eq!((lo, hi), (0, 0), "{name} tone {tone} ch {ch} clipped");
                    let mean = sum / (out.width() * out.height()) as f64;
                    assert!(
                        mean.abs() < 1.0,
                        "{name} tone {tone} ch {ch} mean shift {mean}"
                    );
                }
            }
            // Exact black and white are left untouched by the bounded path.
            for value in [0u16, 65535] {
                let patch = Photo::from_pixel(256, 64, Rgba([value, value, value, 65535]));
                let out = render(&patch, &p, &s, &|| false).unwrap();
                assert!(out
                    .pixels()
                    .all(|px| px[0] == value && px[1] == value && px[2] == value));
            }
        }
    }

    #[test]
    fn colours_keep_their_own_tone_and_dye_response() {
        for (stock, proxy) in [
            ("Kodak Vision3 50D", "CineStill 50D"),
            ("Kodak Vision3 250D", "CineStill 400D"),
            ("Kodak Vision3 500T", "CineStill 800T"),
        ] {
            let curve = dye_profile(stock).unwrap();
            assert!(std::ptr::eq(curve, dye_profile(proxy).unwrap()));
            assert_ne!(dye_mix(curve, 0.6), dye_mix(curve, 1.6));
            let (p, scan) = recipe(stock, 0.);
            let mut patch = gray(1600, 64);
            for x in 0..1600 {
                for y in 0..32 {
                    patch.put_pixel(x, y, Rgba([65535, 32768, 0, 65535]));
                }
            }
            let result = render(&patch, &p, &scan, &|| false).unwrap();
            let neutral = render(&gray(1600, 64), &p, &scan, &|| false).unwrap();
            assert!(result
                .pixels()
                .zip(neutral.pixels())
                .take(1600 * 32)
                .all(|(c, n)| c[0] == 65535 && c[2] == 0 && c[1] == n[1]));
        }
    }

    #[test]
    fn colour_controls_are_repeatable_and_report_the_active_reference() {
        let base = gray(1650, 48);
        for (name, parent) in [
            ("CineStill 50D", "Kodak Vision3 50D"),
            ("CineStill 400D", "Kodak Vision3 250D"),
            ("CineStill 800T", "Kodak Vision3 500T"),
        ] {
            for stock in [name, parent] {
                let (p, mut s) = recipe(stock, 0.);
                for rms in [true, false] {
                    s.rms_reference = rms;
                    let mut previous = None;
                    for clouds in [true, false] {
                        s.dye_clouds = clouds;
                        let (img, info) = render_proof(&base, &p, &s, &|| false).unwrap();
                        assert_eq!(info.texture.contains("clouds"), clouds);
                        assert_eq!(info.colour.contains("dye overlap"), rms);
                        assert_eq!(info.conditions.contains("C-41"), stock == name);
                        if stock == name {
                            assert!(info.conditions.contains(parent));
                        }
                        let rg = corr(&img, 0, 0, 1);
                        if rms {
                            assert!(rg < 0.45);
                        } else {
                            assert!((rg - 0.64).abs() < 0.025);
                        }
                        assert_eq!(img, render(&base, &p, &s, &|| false).unwrap());
                        assert_ne!(previous.as_ref(), Some(&img));
                        previous = Some(img);
                    }
                }
            }
        }
    }

    #[test]
    fn colour_negative_texture_is_optional_and_format_specific() {
        let base = gray(1600, 64);
        for (name, changes) in [
            ("Kodak Portra 400", true),
            ("CineStill 800T", true),
            ("Fuji Velvia 50", false),
            ("Ilford HP5 Plus", false),
        ] {
            let (p, mut scan) = recipe(name, 0.);
            let a = render(&base, &p, &scan, &|| false).unwrap();
            scan.dye_clouds = false;
            let b = render(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(a != b, changes);
        }
        // At a moderate cluster scale the two spectra are averaged at equal
        // power. Verify the response directly at two nonzero DFT bins.
        let taps = dye_cloud_kernel(1.);
        for k in [1, 3] {
            let pi = std::f32::consts::PI;
            let f = k as f32 / 7.;
            let magnitude = taps
                .iter()
                .enumerate()
                .map(|(i, t)| t * (2. * pi * f * ((i % 7) as f32 - 3.)).cos())
                .sum::<f32>();
            let power = (magnitude / taps.iter().sum::<f32>()).powi(2);
            let ideal = |diameter: f32| {
                (-(2. / (9. * pi)).cbrt() * (pi * f * diameter / 6.35).powi(2)).exp()
            };
            let expected = 0.5 * (ideal(6.5) + ideal(15.)) * ((pi * f).sin() / (pi * f)).powi(2);
            assert!((power - expected).abs() < 1e-5);
        }
    }

    #[test]
    fn rms_mode_is_selective_and_reversible() {
        let base = gray(384, 44);
        for (name, push, applies) in [
            ("Kodak Tri-X 400", 0., true),
            ("Fuji Pro 400H", 0., true),
            ("Kodak Portra 400", 0., false),
            ("Ilford HP5 Plus", 2., false),
            ("Ilford HP5 Plus", 0., false),
            ("Kodak Vision3 500T", 0., true),
            ("CineStill BwXX", 0., false),
            ("CineStill BwXX", 1., false),
            ("CineStill BwXX", 2., false),
            ("Ilford Delta 400", 0., false),
        ] {
            let (p, mut scan) = recipe(name, push);
            let (a, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(info.strength.contains("48 µm"), applies);
            scan.rms_reference = false;
            let b = render(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(a != b, applies, "{name}, {push}");
        }
    }

    #[test]
    fn measured_flat_fields_match_density_sigma_and_spatial_correlation() {
        let reference: serde_json::Value =
            serde_json::from_str(include_str!("../../scan_kernels.json")).unwrap();
        for (name, push) in [
            ("Ilford HP5 Plus", 2.),
            ("CineStill BwXX", 0.),
            ("CineStill BwXX", 2.),
        ] {
            let (p, s) = recipe(name, push);
            let key = profile_id(&p).unwrap();
            for density in [0.75f32, 1.55, 1.95] {
                let tone = ((density - 0.03) / 2.57).powf(1.45);
                let v = (tone * 65535.).round() as u16;
                let base = Photo::from_pixel(5669, 48, Rgba([v, v, v, 65535]));
                let img = render(&base, &p, &s, &|| false).unwrap();
                let (mean, sd) = stats(&img, 0);
                let sigma = sd / 65535. / (1.45 / 2.57 * (tone as f64).powf(0.45 / 1.45));
                let x = corr(&img, 1, 0, 0);
                let y = corr(&img, 0, 1, 0);
                let b = &reference[key][(density * 10.) as usize];
                let target = |k: &str| b[k].as_f64().unwrap();
                println!(
                    "{key} D={density} σ={sigma:.4} target={:.4} ρx={x:.3} ρy={y:.3}",
                    target("sigma")
                );
                assert!((mean - v as f64).abs() < 55.);
                assert!((sigma / target("sigma") - 1.).abs() < 0.055);
                assert!((x - target("x")).abs() < 0.055 && (y - target("y")).abs() < 0.055);
                assert!(img.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
            }
        }
    }

    #[test]
    fn all_stocks_render_and_profiles_are_process_specific() {
        let base = gray(192, 46);
        for name in grain_models().unwrap().keys() {
            let (p, s) = recipe(name, 0.);
            let result = render(&base, &p, &s, &|| false).unwrap();
            assert_eq!(result.dimensions(), base.dimensions());
            assert!(stats(&result, 1).1 > 0., "{name}");
            assert_eq!(profile_id(&p).is_some(), name == "CineStill BwXX");
        }
        assert!(negative_density(0.1) < negative_density(0.9));
        // Intermediate BwXX pushes now use the interpolated measured profile;
        // exact endpoint IDs stay static, and HP5 Plus still has only EI 1600.
        assert!(profile_id(&recipe("CineStill BwXX", 1.).0).is_none());
        let (blend, _) = recipe("CineStill BwXX", 1.);
        assert!(interpolated_bwxx_profile(&blend).is_some());
        assert!(profile_id(&recipe("Ilford HP5 Plus", 1.5).0).is_none());
        assert!(interpolated_bwxx_profile(&recipe("Ilford HP5 Plus", 1.5).0).is_none());
    }

    #[test]
    fn deterministic_controls_resolution_and_correlated_colour() {
        let (mut p, mut s) = recipe("Kodak Portra 400", 0.);
        let base = gray(1024, 96);
        let run = |p: &GrainParams, s: &Scan| render(&base, p, s, &|| false).unwrap();
        let img = run(&p, &s);
        assert_eq!(img, run(&p, &s));
        assert!((0.58..0.7).contains(&corr(&img, 0, 0, 1)));
        let sd = stats(&img, 1).1;
        p.contrast = 50.;
        assert!((stats(&run(&p, &s), 1).1 / sd - 0.5).abs() < 0.005);
        p.contrast = 100.;
        p.grain_density = 2000;
        assert!(stats(&run(&p, &s), 1).1 > sd * 1.35);
        p.grain_density = 1000;
        p.size_multiplier = 3.;
        assert!(corr(&run(&p, &s), 1, 0, 0) > corr(&img, 1, 0, 0));
        p.size_multiplier = 1.;
        p.seed += 1;
        assert_ne!(img, run(&p, &s));
        p.seed -= 1;
        p.exposure_compensation = 1.;
        assert!(stats(&run(&p, &s), 1).1 > sd);
        p.exposure_compensation = 0.;
        s.softness = 4.;
        assert!(stats(&run(&p, &s), 1).1 < sd);
        s.softness = 0.;
        s.dpi = 2000;
        assert_ne!(img, run(&p, &s));
        s.dpi = 4000;
        s.exposure = 1.;
        assert!(stats(&run(&p, &s), 1).0 > 42000.);
        s.exposure = 0.;
        p.film_age_years = Some(8.);
        let warm = run(&p, &s);
        p.storage_temp = Some(4.);
        assert!(stats(&warm, 0).0 > stats(&run(&p, &s), 0).0);
        assert!(render(&base, &p, &s, &|| true).is_err());
        let (p, s) = recipe("CineStill BwXX", 0.);
        let render_width = |w| render(&gray(w, 32), &p, &s, &|| false).unwrap();
        assert!(stats(&render_width(1536), 0).1 < stats(&render_width(4096), 0).1);
        assert!(corr(&render_width(10000), 1, 0, 0) > corr(&render_width(5669), 1, 0, 0));
    }

    #[test]
    fn smaller_scans_match_area_averaged_reference_spectrum() {
        assert!((pixel_pitch(2400, 2400) - 10.).abs() < 0.001);
        assert_eq!(pixel_pitch(3600, 2400), pixel_pitch(2400, 3600));
        assert_eq!(pixel_pitch(3600, 1000), 10.);
        // Mean periodogram of non-overlapping 16-pixel strips, paired bins
        // from low through high frequency. Compare two independent textures.
        fn bands(img: &Photo) -> [f64; 4] {
            let mut energy = [0.; 4];
            let w = img.width() as usize;
            let mut strips = 0;
            for row in img.as_raw().chunks_exact(w * 4) {
                for chunk in row.as_chunks::<64>().0 {
                    for k in 1..=8 {
                        let (mut a, mut b) = (0., 0.);
                        for j in 0..16 {
                            let (sin, cos) =
                                (std::f64::consts::TAU * (j * k) as f64 / 16.).sin_cos();
                            let v = chunk[4 * j] as f64 - 32768.;
                            a += v * cos;
                            b += v * sin;
                        }
                        energy[(k - 1) / 2] += a * a + b * b;
                    }
                    strips += 1;
                }
            }
            energy.map(|e| e / strips as f64)
        }
        let (mut p, s) = recipe("Ilford HP5 Plus", 2.);
        let original = render(&gray(5668, 256), &p, &s, &|| false).unwrap();
        p.seed += 1;
        for n in [2, 4] {
            let size = (5668 / n, 256 / n);
            let reference = image::imageops::thumbnail(&original, size.0, size.1);
            let small = render(&gray(size.0, size.1), &p, &s, &|| false).unwrap();
            let ratio = stats(&small, 0).1 / stats(&reference, 0).1;
            let target = bands(&reference);
            let energy = bands(&small);
            println!(
                "{n}× reduction, SD ratio: {ratio:.3}; band ratios: {:?}",
                std::array::from_fn::<_, 4, _>(|i| energy[i] / target[i])
            );
            assert!((ratio - 1.).abs() < 0.05);
            for (a, b) in energy.into_iter().zip(target) {
                assert!((a / b - 1.).abs() < 0.12);
            }
        }
    }

    #[test]
    fn spatial_samples_do_not_depend_on_tile_boundaries() {
        let mut response = empirical(&profiles()["bwxx-1pass"], 0.85);
        response.adjacent = adjacent(&response.taps);
        for step in [1., 0.47] {
            let full = Tile::<1>::new(50, 0, 65, step, 42);
            let block = Tile::<1>::new(50, 32, 32, step, 42);
            for y in 32..64 {
                assert_eq!(
                    full.sample(29, y, &response),
                    block.sample(29, y, &response)
                );
            }
        }
    }

    fn model_at_default(name: &str) -> layers::Model {
        let (p, scan) = recipe(name, 0.);
        let stock = &film_stocks().unwrap()[name];
        let model = &grain_models().unwrap()[name];
        let reversal = model.film_type.as_deref() == Some("color_rev");
        let clouds = scan.dye_clouds && model.film_type.as_deref() == Some("color_neg");
        let target = rms_reference(&p, &scan);
        let dye = if scan.rms_reference {
            dye_profile(name)
        } else {
            None
        };
        let size = model
            .grain_size_um
            .as_ref()
            .map_or(1., |s| (s.mean / 0.85).sqrt());
        let reference_pitch = PITCH * size;
        let fallback = estimated(
            model,
            stock,
            name,
            target.as_ref().map_or(1., |t| t.density),
            clouds,
        );
        let prepare = |r: &mut Response| {
            let norm = r.taps.iter().map(|v| v * v).sum::<f32>().sqrt();
            normalize(&mut r.taps);
            norm
        };
        layers::Model::new(
            &fallback,
            stock,
            name,
            layers::ModelOptions {
                clouds,
                reversal,
                push: p.exposure_compensation,
                family: model.morphology.as_ref().and_then(|m| m.family.as_deref()),
                size_sigma: model.grain_size_um.as_ref().and_then(|s| s.sigma),
                spatial_width: spatial_prior_width(name, profile_id(&p).is_some()),
                spatial_axes: None,
                single_scale: false,
                reference_pitch: (target.is_some() || dye.is_some()).then_some(reference_pitch),
            },
            prepare,
        )
    }

    #[test]
    fn layered_fields_do_not_depend_on_block_origin() {
        let response = estimated(
            &grain_models().unwrap()["Kodak Vision3 500T"],
            &film_stocks().unwrap()["Kodak Vision3 500T"],
            "Kodak Vision3 500T",
            1.,
            true,
        );
        for (name, steps) in [
            ("Kodak Vision3 500T", &[1., 0.9998, 0.75, 0.47][..]),
            ("Ilford Delta 3200", &[1., 0.9, 0.6][..]),
        ] {
            let model = model_at_default(name);
            for &step in steps {
                let (width, y0, rows) = (173, 37, 32);
                let full = layers::Fields::<4>::new(
                    width,
                    0,
                    y0 + rows,
                    step,
                    9001,
                    Some(FieldSource::Model(&model)),
                    None,
                );
                let block = layers::Fields::<4>::new(
                    width,
                    y0,
                    rows,
                    step,
                    9001,
                    Some(FieldSource::Model(&model)),
                    None,
                );
                for y in y0..y0 + rows {
                    for x in [0, 1, 7, 64, width - 1] {
                        let tones = [x * 31 % 1025, 200, 512, y * 17 % 1025];
                        assert_eq!(
                            full.sample(x, y, &response, tones),
                            block.sample(x, y, &response, tones),
                            "{name} step {step} at ({x}, {y})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn measured_profile_fields_do_not_depend_on_block_origin() {
        let mut responses = Vec::new();
        for d in [0.75f32, 1.55] {
            let mut r = empirical(&profiles()["bwxx-1pass"], d);
            r.adjacent = adjacent(&r.taps);
            responses.push(r);
        }
        // One response per tone index used below (0..=1024): alternate two
        // density-bin spectra so the per-tone kernel table is exercised.
        let table: Vec<Response> = (0..=1024)
            .map(|i| responses[i % responses.len()].clone())
            .collect();
        let (width, y0, rows, step) = (163usize, 37, 32, 0.73f32);
        let kernels = ProfileKernels::new(&table, step, width);
        let full = layers::Fields::<1>::new(
            width,
            0,
            y0 + rows,
            step,
            4242,
            Some(FieldSource::Profiles(&kernels)),
            None,
        );
        let block = layers::Fields::<1>::new(
            width,
            y0,
            rows,
            step,
            4242,
            Some(FieldSource::Profiles(&kernels)),
            None,
        );
        for y in y0..y0 + rows {
            for x in [0, 1, 9, 71, width - 1] {
                for tone in [0usize, 1, 517, 1024] {
                    let response = &table[tone];
                    assert_eq!(
                        full.sample(x, y, response, [tone]),
                        block.sample(x, y, response, [tone]),
                        "step {step} tone {tone} at ({x}, {y})"
                    );
                }
            }
        }
    }

    fn band_energies(img: &Photo, mean: f64) -> [f64; 4] {
        let width = img.width() as usize;
        let mut energy = [0.; 4];
        let mut strips = 0.;
        for row in img.as_raw().chunks_exact(width * 4) {
            for chunk in row.as_chunks::<64>().0 {
                for k in 1..=8 {
                    let (mut a, mut b) = (0., 0.);
                    for j in 0..16 {
                        let v = chunk[4 * j + 1] as f64 - mean;
                        let (sin, cos) = (std::f64::consts::TAU * (j * k) as f64 / 16.).sin_cos();
                        a += v * cos;
                        b += v * sin;
                    }
                    energy[(k - 1) / 2] += a * a + b * b;
                }
                strips += 1.;
            }
        }
        energy.map(|e| e / strips)
    }

    #[test]
    fn layered_native_pitch_is_continuous() {
        // Engineering tolerances for the join between the cell-lattice sampler
        // (step = 1) and the band-limited pixel-grid sampler (step < 1). These
        // are sampling checks, not measured film specifications.
        const CORRELATION: f64 = 0.025;
        const APERTURE: f64 = 0.035;
        const DEVIATION: f64 = 0.02;
        const BANDS: f64 = 0.08;
        let mid = 119 * 257;
        let slope = 1.45 / 2.57 * (119f64 / 255.).powf(0.45 / 1.45);
        for name in ["Kodak Vision3 500T", "Kodak Tri-X 400"] {
            let size = grain_models().unwrap()[name]
                .grain_size_um
                .as_ref()
                .unwrap()
                .mean;
            let native = (FRAME_UM / (PITCH * (size / 0.85).sqrt())) as u32;
            for seed in [35, 1776, 9001] {
                let (mut p, mut scan) = recipe(name, 0.);
                p.seed = seed;
                scan.layered = true;
                let measure = |width: u32| {
                    let patch = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                    let out = render(&patch, &p, &scan, &|| false).unwrap();
                    (
                        channel_corr(&out, 1, 0, 1, 1),
                        channel_corr(&out, 0, 1, 1, 1),
                        read_granularity(&out, mid, slope, |v| f64::from(v[1])),
                        stats(&out, 1).1 / 257.,
                        band_energies(&out, f64::from(mid)),
                    )
                };
                let (rx, ry, rrms, rsd, rbands) = measure(native);
                assert!(rx.is_finite() && ry.is_finite() && rrms > 0. && rsd > 0.);
                for width in [native - 1, native + 1, native + 2, native + 24] {
                    let (x, y, rms, sd, bands) = measure(width);
                    println!(
                        "{name} seed {seed} {width} px: x={x:.4} y={y:.4} aperture={rms:.3} sd={sd:.3} bands={:?}",
                        std::array::from_fn::<_, 4, _>(|i| (bands[i] / rbands[i] - 1.).abs())
                    );
                    assert!(
                        (x - rx).abs() < CORRELATION,
                        "{name} seed {seed} width {width}: ρx {x:.4} vs {rx:.4}"
                    );
                    assert!(
                        (y - ry).abs() < CORRELATION,
                        "{name} seed {seed} width {width}: ρy {y:.4} vs {ry:.4}"
                    );
                    assert!(
                        (rms / rrms - 1.).abs() < APERTURE,
                        "{name} seed {seed} width {width}: aperture {rms:.3} vs {rrms:.3}"
                    );
                    assert!(
                        (sd / rsd - 1.).abs() < DEVIATION,
                        "{name} seed {seed} width {width}: deviation {sd:.3} vs {rsd:.3}"
                    );
                    for (a, b) in bands.into_iter().zip(rbands) {
                        assert!(
                            (a / b - 1.).abs() < BANDS,
                            "{name} seed {seed} width {width}: band {a:.2} vs {b:.2}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn classic_sampler_matches_native_pitch_statistics() {
        // Classic is an internal reference path, but its oversampled branch
        // now uses the same stationary kernel instead of bilinear blending.
        const CORRELATION: f64 = 0.025;
        const APERTURE: f64 = 0.035;
        const DEVIATION: f64 = 0.02;
        let mid = 119 * 257;
        let slope = 1.45 / 2.57 * (119f64 / 255.).powf(0.45 / 1.45);
        for name in ["Kodak Vision3 500T", "Kodak Tri-X 400"] {
            let size = grain_models().unwrap()[name]
                .grain_size_um
                .as_ref()
                .unwrap()
                .mean;
            let native = (FRAME_UM / (PITCH * (size / 0.85).sqrt())) as u32;
            let (p, scan) = recipe(name, 0.);
            let measure = |width: u32| {
                let patch = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let out = render(&patch, &p, &scan, &|| false).unwrap();
                (
                    channel_corr(&out, 1, 0, 1, 1),
                    channel_corr(&out, 0, 1, 1, 1),
                    read_granularity(&out, mid, slope, |v| f64::from(v[1])),
                    stats(&out, 1).1 / 257.,
                )
            };
            let (rx, ry, rrms, rsd) = measure(native);
            for width in [native + 1, native + 2, native + 24] {
                let (x, y, rms, sd) = measure(width);
                println!(
                    "Classic {name} {width} px: x={x:.4} y={y:.4} aperture={rms:.3} sd={sd:.3}"
                );
                assert!((x - rx).abs() < CORRELATION && (y - ry).abs() < CORRELATION);
                assert!((rms / rrms - 1.).abs() < APERTURE);
                assert!((sd / rsd - 1.).abs() < DEVIATION);
            }
        }
    }

    #[test]
    fn measured_profile_native_pitch_is_continuous() {
        // The three measured scan profiles (4000 dpi, 6.35 µm cell) had the
        // same native-pitch discontinuity as the modelled layers. When the
        // output is finer than the scan pitch, synthesize each tone from one
        // pixel-grid kernel table instead of bilinearly blending lattice noise.
        const CORRELATION: f64 = 0.025;
        const APERTURE: f64 = 0.035;
        const DEVIATION: f64 = 0.02;
        let mid = 119 * 257;
        let slope = 1.45 / 2.57 * (119f64 / 255.).powf(0.45 / 1.45);
        let native = (FRAME_UM / PITCH) as u32;
        for (name, push) in [
            ("Ilford HP5 Plus", 2.),
            ("CineStill BwXX", 0.),
            ("CineStill BwXX", 2.),
        ] {
            for seed in [35, 1776] {
                let (mut p, mut scan) = recipe(name, push);
                p.seed = seed;
                scan.layered = true;
                let measure = |width: u32| {
                    let patch = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                    let out = render(&patch, &p, &scan, &|| false).unwrap();
                    (
                        channel_corr(&out, 1, 0, 1, 1),
                        channel_corr(&out, 0, 1, 1, 1),
                        read_granularity(&out, mid, slope, |v| f64::from(v[1])),
                        stats(&out, 1).1 / 257.,
                    )
                };
                let (rx, ry, rrms, rsd) = measure(native);
                assert!(rx.is_finite() && ry.is_finite() && rrms > 0. && rsd > 0.);
                for width in [native - 1, native + 1, native + 2, native + 24] {
                    let (x, y, rms, sd) = measure(width);
                    println!(
                        "{name} {push:+.1} seed {seed} {width} px: x={x:.4} y={y:.4} aperture={rms:.3} sd={sd:.3}"
                    );
                    assert!(
                        (x - rx).abs() < CORRELATION,
                        "{name} {push} seed {seed} width {width}: ρx {x:.4} vs {rx:.4}"
                    );
                    assert!(
                        (y - ry).abs() < CORRELATION,
                        "{name} {push} seed {seed} width {width}: ρy {y:.4} vs {ry:.4}"
                    );
                    assert!(
                        (rms / rrms - 1.).abs() < APERTURE,
                        "{name} {push} seed {seed} width {width}: aperture {rms:.3} vs {rrms:.3}"
                    );
                    assert!(
                        (sd / rsd - 1.).abs() < DEVIATION,
                        "{name} {push} seed {seed} width {width}: deviation {sd:.3} vs {rsd:.3}"
                    );
                }
            }
        }
    }

    fn taps_covariance(taps: &[f32; N], dx: i32, dy: i32) -> f64 {
        let mut sum = 0.;
        for y in 0..SIDE as i32 {
            let y2 = y + dy;
            if !(0..SIDE as i32).contains(&y2) {
                continue;
            }
            for x in 0..SIDE as i32 {
                let x2 = x + dx;
                if !(0..SIDE as i32).contains(&x2) {
                    continue;
                }
                sum += f64::from(taps[(y * SIDE as i32 + x) as usize])
                    * f64::from(taps[(y2 * SIDE as i32 + x2) as usize]);
            }
        }
        sum
    }

    fn sparse_covariance(kernel: &[((i32, i32), f32)], lags: &[(i32, i32)]) -> Vec<f64> {
        let mut out = vec![0.; lags.len()];
        for &((x1, y1), w1) in kernel {
            for &((x2, y2), w2) in kernel {
                if let Some(i) = lags.iter().position(|&l| l == (x2 - x1, y2 - y1)) {
                    out[i] += f64::from(w1) * f64::from(w2);
                }
            }
        }
        out
    }

    #[test]
    fn resampled_layers_match_band_limited_covariance() {
        // The pixel-grid kernel must reproduce the covariance of the
        // band-limited continuous field, Σ_k C(k) · sinc(step·d − k), and
        // collapse to the lattice taps as step → 1. 0.02 is the approximation
        // budget for one layer; the extreme narrow Gaussian is worst.
        let pi = std::f64::consts::PI;
        let sinc = |x: f64| {
            if x == 0. {
                1.
            } else if x == x.trunc() {
                0.
            } else {
                (pi * x).sin() / (pi * x)
            }
        };
        let lags = [
            (0, 0),
            (1, 0),
            (0, 1),
            (1, 1),
            (2, 0),
            (0, 2),
            (2, 1),
            (3, 0),
        ];
        for (name, taps) in [
            ("dye clouds", cloud_spectrum(0.72 / 0.72, 1.)),
            ("dye clouds fine", cloud_spectrum(0.56 / 0.72, 0.68)),
            ("silver grain", gaussian(0.72)),
            ("fine silver grain", gaussian(0.56 * 0.68)),
        ] {
            let mut taps = taps;
            normalize(&mut taps);
            for step in [0.9998f32, 0.95, 0.8, 0.7, 0.5] {
                let kernel = resample_kernel(&taps, step);
                let cov = sparse_covariance(&kernel, &lags);
                assert!(
                    (cov[0] - 1.).abs() < 1e-4,
                    "{name} step {step}: variance {}",
                    cov[0]
                );
                for (i, &(dx, dy)) in lags.iter().enumerate().skip(1) {
                    let mut ideal = 0.;
                    for ky in -6i32..=6 {
                        for kx in -6i32..=6 {
                            ideal += taps_covariance(&taps, kx, ky)
                                * sinc(f64::from(step) * f64::from(dx) - f64::from(kx))
                                * sinc(f64::from(step) * f64::from(dy) - f64::from(ky));
                        }
                    }
                    let observed = cov[i] / cov[0];
                    assert!(
                        (observed - ideal).abs() < 0.02,
                        "{name} step {step} lag ({dx},{dy}): {observed:.4} vs {ideal:.4}"
                    );
                }
            }
            // Continuity: at 0.9998 the kernel is within 0.002 of the taps.
            let kernel = resample_kernel(&taps, 0.9998);
            let cov = sparse_covariance(&kernel, &lags);
            for (i, &(dx, dy)) in lags.iter().enumerate().skip(1) {
                let direct = taps_covariance(&taps, dx, dy);
                assert!(
                    (cov[i] / cov[0] - direct).abs() < 0.002,
                    "{name} lag ({dx},{dy}): {:.4} vs {direct:.4}",
                    cov[i] / cov[0]
                );
            }
        }
    }

    #[test]
    fn class_hd_slope_is_normalized_bounded_and_nonmonotonic_at_extremes() {
        for (kind, anchor) in [("bw_neg", 1.03f32), ("color_neg", 1.0)] {
            assert!((class_hd_ratio(kind, anchor, anchor) - 1.).abs() < 1e-5);
            assert!(class_hd_ratio(kind, 0.15, anchor) < 0.8);
            assert!(class_hd_ratio(kind, anchor, anchor) > class_hd_ratio(kind, 0.15, anchor));
            assert!(class_hd_ratio(kind, 2.6, anchor) < 0.95);
            assert!((0.15..=1.5).contains(&class_hd_ratio(kind, 0., anchor)));
            assert!((0.15..=1.5).contains(&class_hd_ratio(kind, 3., anchor)));
        }
    }

    fn neutral_wedge(width: u32, height: u32) -> Photo {
        ImageBuffer::from_fn(width, height, |x, _| {
            let v = ((x as u64 * 65535) / (width as u64 - 1)) as u16;
            Rgba([v, v, v, 65535])
        })
    }

    #[test]
    fn extra_curves_modulate_layered_tone_without_shifting_means_or_leaking() {
        let base = neutral_wedge(192, 24);
        let render = |name: &str, push: f32, layered: bool, extra: bool| {
            let (p, mut scan) = recipe(name, push);
            scan.layered = layered;
            render_proof_with_extra(&base, &p, &scan, &|| false, extra)
                .unwrap()
                .0
        };
        let metrics = |a: &Photo, b: &Photo| {
            // Column means (the wedge is constant down each column) isolate
            // grain from the ramp. Report mean absolute column-mean shift and
            // per-quartile RMS ratio of within-column deviations (with/without).
            let width = a.width() as usize;
            let height = a.height() as usize;
            let bands = 4usize;
            let mut means = vec![0f64; bands]; // |mean_with - mean_without| per band
            let mut counts = vec![0usize; bands];
            let mut sq = vec![(0f64, 0f64); bands]; // within-column variance sums for with, without
            for x in 0..width {
                let band = (x * bands / width).min(bands - 1);
                let mut ma = [0f64; 3];
                let mut mb = [0f64; 3];
                for y in 0..height {
                    let (pa, pb) = (
                        a.get_pixel(x as u32, y as u32),
                        b.get_pixel(x as u32, y as u32),
                    );
                    for ch in 0..3 {
                        ma[ch] += pa[ch] as f64;
                        mb[ch] += pb[ch] as f64;
                    }
                }
                for ch in 0..3 {
                    ma[ch] /= height as f64;
                    mb[ch] /= height as f64;
                    means[band] += (ma[ch] - mb[ch]).abs();
                    counts[band] += 1;
                }
                for y in 0..height {
                    let (pa, pb) = (
                        a.get_pixel(x as u32, y as u32),
                        b.get_pixel(x as u32, y as u32),
                    );
                    for ch in 0..3 {
                        let da = pa[ch] as f64 - ma[ch];
                        let db = pb[ch] as f64 - mb[ch];
                        sq[band].0 += da * da;
                        sq[band].1 += db * db;
                    }
                }
            }
            let shift = means
                .iter()
                .zip(&counts)
                .map(|(m, c)| m / *c as f64)
                .sum::<f64>()
                / bands as f64
                / 65535.;
            let mut ratio = [0f64; 4];
            for i in 0..bands {
                ratio[i] = (sq[i].0 / sq[i].1.max(1e-9)).sqrt();
            }
            (shift, ratio)
        };

        let cases = [
            ("Kodak Ektachrome E100", 0.),
            ("Fuji Velvia 50", 0.),
            ("Agfa CT Precisa 100", 0.),
            ("Kodak Tri-X 400", 0.),
            ("Ilford HP5 Plus", 0.),
            ("Kodak T-Max 400", 0.),
        ];
        for (name, push) in cases {
            let with = render(name, push, true, true);
            let without = render(name, push, true, false);
            assert_ne!(
                with, without,
                "{name}: extra curve did not change Layered output"
            );
            let (shift, ratio) = metrics(&with, &without);
            println!(
                "extra-curve wedge {name}: column-mean shift {:.3}/65535, grain RMS ratios {ratio:.4?}",
                shift * 65535.
            );
            assert!(shift < 0.002, "{name}: mean shift {shift}");
            assert!(
                ratio.iter().any(|r| (*r - 1.).abs() > 0.015),
                "{name}: no tone-band RMS change {ratio:?}"
            );
            assert!(
                ratio.iter().all(|r| *r > 0.4 && *r < 2.5),
                "{name}: implausible band RMS ratio {ratio:?}"
            );
        }
        // Unrelated paths must be byte-identical with the test-only bypass:
        // C-41 curve stock, ECN-2/H1 stock, measured scan profiles, Classic.
        for (name, push) in [
            ("Kodak Portra 400", 0.),
            ("Kodak Vision3 500T", 0.),
            ("Ilford HP5 Plus", 2.),
            ("CineStill BwXX", 0.),
            ("CineStill BwXX", 1.),
        ] {
            let with = render(name, push, true, true);
            let without = render(name, push, true, false);
            assert_eq!(
                with, without,
                "{name} at {push}: bypass leaked into an unrelated path"
            );
        }
        let classic_with = render("Kodak Ektachrome E100", 0., false, true);
        let classic_without = render("Kodak Ektachrome E100", 0., false, false);
        assert_eq!(
            classic_with, classic_without,
            "Classic path must ignore extra curves"
        );
    }

    #[test]
    fn morphology_and_class_tone_provenance_are_visible() {
        let base = gray(5669, 64);
        let render_info = |name: &str| {
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            let (out, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            (out, info)
        };
        let (tmax, tmax_info) = render_info("Kodak T-Max 400");
        let (delta, delta_info) = render_info("Ilford Delta 400");
        let tmax_corr = channel_corr(&tmax, 1, 0, 1, 1);
        let delta_corr = channel_corr(&delta, 1, 0, 1, 1);
        println!(
            "morphology neighbour correlation: T-Max {tmax_corr:.4}, Delta 400 {delta_corr:.4}"
        );
        assert!(tmax_corr > 0. && delta_corr > 0.);
        assert_ne!(tmax, delta);
        assert!(
            delta_corr > tmax_corr + 0.005,
            "core-shell spread should exceed tabular: {delta_corr} vs {tmax_corr}"
        );
        assert!(
            tmax_info.conditions.contains(
                "Tone slope follows digitized Kodak T-Max 400 D-76 8-minute characteristic curve"
            ),
            "{}",
            tmax_info.conditions
        );
        assert!(
            delta_info.conditions.contains(
                "Tone slope follows digitized Ilford Delta 400 ID-11 characteristic curve"
            ),
            "{}",
            delta_info.conditions
        );
        for name in [
            "Kodak Portra 400",
            "Kodak Vision3 500T",
            "Kodak Ektachrome E100",
        ] {
            let (_, info) = render_info(name);
            assert!(
                !info
                    .conditions
                    .contains("No digitized H&D curve; class-level tone slope estimated."),
                "{name}"
            );
        }
    }

    #[test]
    fn ek100d_sibling_5294_proxy_is_flat_below_1_4_and_visible() {
        for d in [0., 0.5, 1.0, 1.399, 1.4] {
            assert_eq!(ek100d_5294_factor(d), [1.; 3], "d={d}");
        }
        let near = ek100d_5294_factor(1.401);
        assert!(near.iter().all(|f| (*f - 1.).abs() < 0.02), "{near:?}");
        let high = ek100d_5294_factor(2.0);
        assert!(
            high[0] > 1.2 && high[1] > 1.4 && high[2] > 2.5,
            "D=2.0 factors {high:?}"
        );
        assert!(high[2] > high[1] && high[1] > high[0]);
        let beyond = ek100d_5294_factor(2.6);
        assert!(beyond.iter().all(|v| v.is_finite() && *v >= high[0]));

        let model = &grain_models().unwrap()["Kodak Ektachrome E100"];
        let tone_fields: HashMap<_, _> = coverage("Kodak Ektachrome E100", model)
            .into_iter()
            .collect();
        assert!(
            tone_fields["Tone"].contains("5294 sibling granularity"),
            "{:?}",
            tone_fields["Tone"]
        );
        assert!(
            !tone_fields["Tone"].contains("proxy"),
            "coverage check reserves that word for CineStill"
        );

        let (p, mut scan) = recipe("Kodak Ektachrome E100", 0.);
        scan.layered = true;
        let (_, info) = render_proof(&gray(64, 32), &p, &scan, &|| false).unwrap();
        assert!(
            info.conditions
                .contains("Ektachrome 5294 sibling granularity as a labelled proxy"),
            "{}",
            info.conditions
        );

        let (p, mut scan) = recipe("Kodak Portra 800", 1.5);
        scan.layered = true;
        let (_, info) = render_proof(&gray(64, 32), &p, &scan, &|| false).unwrap();
        assert!(
            info.conditions.contains("E-4040 Push 1/2"),
            "{}",
            info.conditions
        );
        assert!(info.conditions.contains("interpolated at half stops"));
        let (p0, mut scan0) = recipe("Kodak Portra 800", 0.);
        scan0.layered = true;
        let (_, info0) = render_proof(&gray(64, 32), &p0, &scan0, &|| false).unwrap();
        assert!(!info0.conditions.contains("E-4040 Push 1/2"));
        let portra_fields: HashMap<_, _> = coverage(
            "Kodak Portra 800",
            &grain_models().unwrap()["Kodak Portra 800"],
        )
        .into_iter()
        .collect();
        assert!(portra_fields["Tone"].contains("Push 1 and Push 2"));
    }

    #[test]
    fn separable_fields_match_direct_resampled_kernel() {
        for (name, mut taps) in [
            ("dye clouds", cloud_spectrum(1., 1.)),
            ("dye clouds fine", cloud_spectrum(0.56 / 0.72, 0.68)),
            ("silver grain", gaussian(0.72)),
            ("fine silver grain", gaussian(0.56 * 0.68)),
        ] {
            normalize(&mut taps);
            for step in [0.9998f32, 0.95, 0.8, 0.5] {
                let (radius, dense) = resample_dense(&taps, step);
                let side = (2 * radius + 1) as usize;
                let terms = factor_kernel(&dense, side);
                if name == "silver grain" || name == "fine silver grain" {
                    assert_eq!(terms.len(), 1, "{name} step {step}");
                }
                let reconstructed: Vec<f32> = (0..side * side)
                    .map(|i| {
                        let (y, x) = (i / side, i % side);
                        terms.iter().map(|t| t.vertical[y] * t.horizontal[x]).sum()
                    })
                    .collect();
                let err = dense
                    .iter()
                    .zip(&reconstructed)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>()
                    .sqrt();
                assert!(err < 5e-5, "{name} step {step}: kernel residual {err}");

                let (width, rows, y0, seed) = (48usize, 24usize, 12usize, 91u32);
                let field = Resampled::<1>::new(width, y0, rows, step, seed, &taps);
                let (noise, stride) = pixel_noise::<1>(width, y0, rows, radius, seed);
                let kernel = resample_kernel(&taps, step);
                let (mut max_error, mut squares, mut count) = (0f32, 0f32, 0usize);
                for y in 0..rows {
                    for x in 0..width {
                        let base = y * stride + x;
                        let direct: f32 = kernel
                            .iter()
                            .map(|&((dy, dx), w)| {
                                noise[(base as isize
                                    + ((dy + radius) as isize * stride as isize
                                        + (dx + radius) as isize))
                                    as usize][0]
                                    * w
                            })
                            .sum();
                        let error = (field.sample(x, y0 + y)[0] - direct).abs();
                        max_error = max_error.max(error);
                        squares += error * error;
                        count += 1;
                    }
                }
                let rms = (squares / count as f32).sqrt();
                assert!(
                    max_error < 2e-4 && rms < 5e-5,
                    "{name} step {step}: max {max_error:.6} rms {rms:.6}"
                );
            }
        }
    }

    #[test]
    fn gpu_fields_match_cpu_low_rank() {
        let mut taps = cloud_spectrum(1., 1.);
        normalize(&mut taps);
        let filters: [Response; 3] = std::array::from_fn(|i| {
            let mut t = taps;
            if i != 1 {
                t = cloud_spectrum(0.72 / 0.72, [1.5, 1., 0.68][i]);
                normalize(&mut t);
            }
            Response {
                taps: t,
                adjacent: adjacent(&t),
                amplitude: [0.; 3],
                colour: [[0.; 4]; 3],
                skew: 0.,
                tail: 0.,
            }
        });
        let (width, height, step, seed) = (48usize, 24usize, 0.95f32, 91u32);
        let Some(fields) = gpu::render_fields::<1>(&filters, step, width, height, seed, &|| false)
        else {
            eprintln!("GPU unavailable; skipping optional GPU comparison");
            return;
        };
        let seeds = [seed ^ 0x9e37_79b9, seed, seed ^ 0x85eb_ca6b];
        let (mut max_error, mut squares, mut count) = (0f32, 0f32, 0usize);
        for layer in 0..3 {
            let cpu =
                Resampled::<1>::new(width, 0, height, step, seeds[layer], &filters[layer].taps);
            for y in 0..height {
                for x in 0..width {
                    let gpu_value = fields.layers[layer][y * width + x];
                    let cpu_value = cpu.sample(x, y)[0];
                    let error = (gpu_value - cpu_value).abs();
                    max_error = max_error.max(error);
                    squares += error * error;
                    count += 1;
                }
            }
        }
        let rms = (squares / count as f32).sqrt();
        println!("GPU vs CPU low-rank fields: max {max_error:.6}, rms {rms:.6}");
        assert!(max_error < 5e-4, "GPU field max error {max_error}");
        assert!(rms < 1e-4, "GPU field rms error {rms}");

        let (w4, h4) = (20usize, 14usize);
        let Some(color_fields) = gpu::render_fields::<4>(&filters, step, w4, h4, seed, &|| false)
        else {
            eprintln!("GPU unavailable for four-channel comparison");
            return;
        };
        let mut color_max = 0f32;
        for layer in 0..3 {
            let cpu = Resampled::<4>::new(w4, 0, h4, step, seeds[layer], &filters[layer].taps);
            for y in 0..h4 {
                for x in 0..w4 {
                    let cpu_value = cpu.sample(x, y);
                    for (ch, &expected) in cpu_value.iter().enumerate() {
                        let gpu_value = color_fields.layers[layer][ch * w4 * h4 + y * w4 + x];
                        color_max = color_max.max((gpu_value - expected).abs());
                    }
                }
            }
        }
        assert!(color_max < 5e-4, "GPU colour field max error {color_max}");
    }

    #[test]
    fn resampled_layers_are_stationary_across_phases() {
        // Pixel-grid synthesis must give the same variance and neighbour
        // covariance at every fractional cell phase, unlike bilinear blending
        // of lattice noise whose smoothing changed with phase.
        let (width, height) = (768usize, 512usize);
        for (mut taps, step) in [
            (gaussian(0.56 * 0.68), 0.95f32),
            (gaussian(0.56 * 0.68), 0.53),
            (cloud_spectrum(0.72 / 0.72, 1.), 0.75),
        ] {
            normalize(&mut taps);
            let field = Resampled::<1>::new(width, 0, height, step, 91, &taps);
            let mut sum = [[0f64; 4]; 4];
            let mut squares = [[0f64; 4]; 4];
            let mut product_x = [[0f64; 4]; 4];
            let mut product_y = [[0f64; 4]; 4];
            let mut count_x = [[0f64; 4]; 4];
            let mut count_y = [[0f64; 4]; 4];
            for y in 0..height {
                for x in 0..width {
                    let v = f64::from(field.sample(x, y)[0]);
                    let (u, w) = (x as f32 * step, y as f32 * step);
                    let (a, b) = ((u.fract() * 4.) as usize, (w.fract() * 4.) as usize);
                    sum[a][b] += v;
                    squares[a][b] += v * v;
                    if x + 1 < width {
                        let next = f64::from(field.sample(x + 1, y)[0]);
                        product_x[a][b] += v * next;
                        count_x[a][b] += 1.;
                    }
                    if y + 1 < height {
                        let next = f64::from(field.sample(x, y + 1)[0]);
                        product_y[a][b] += v * next;
                        count_y[a][b] += 1.;
                    }
                }
            }
            let mut corr_x = Vec::new();
            let mut corr_y = Vec::new();
            for a in 0..4 {
                for b in 0..4 {
                    let n = (width * height) as f64;
                    let mean = sum[a][b] * 16. / n;
                    let var = squares[a][b] * 16. / n - mean * mean;
                    assert!(
                        (var - 1.).abs() < 0.08,
                        "step {step} phase ({a},{b}): variance {var:.4}"
                    );
                    corr_x.push(product_x[a][b] / count_x[a][b]);
                    corr_y.push(product_y[a][b] / count_y[a][b]);
                }
            }
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let (mx, my) = (mean(&corr_x), mean(&corr_y));
            for (i, (&x, &y)) in corr_x.iter().zip(&corr_y).enumerate() {
                assert!(
                    (x - mx).abs() < 0.035 && (y - my).abs() < 0.035,
                    "step {step} bin {i}: ρx {x:.4} (mean {mx:.4}), ρy {y:.4} (mean {my:.4})"
                );
            }
            println!("step {step}: mean ρx={mx:.4} ρy={my:.4}");
        }
    }

    #[test]
    fn layered_oversampled_render_is_repeatable_and_seamless() {
        // 5700 px is just above 500T's 5669 px lattice, so every row block
        // uses the pixel-grid sampler. A fixed seed repeats exactly, and tile
        // boundaries (rows 31/32, 63/64, ...) do not add row-to-row variation.
        let (p, mut scan) = recipe("Kodak Vision3 500T", 0.);
        scan.layered = true;
        let (width, height) = (5700u32, 130u32);
        let mid = 119 * 257;
        let flat = Photo::from_pixel(width, height, Rgba([mid, mid, mid, 65535]));
        let out = render(&flat, &p, &scan, &|| false).unwrap();
        assert_eq!(out, render(&flat, &p, &scan, &|| false).unwrap());
        let difference = |y: u32| -> f64 {
            let sum = (0..width)
                .map(|x| {
                    let d = out.get_pixel(x, y + 1)[1] as f64 - out.get_pixel(x, y)[1] as f64;
                    d * d
                })
                .sum::<f64>();
            (sum / f64::from(width)).sqrt()
        };
        let mut interior: Vec<f64> = (0..height - 1)
            .filter(|y| (y + 1) % 32 != 0)
            .map(difference)
            .collect();
        interior.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = interior[interior.len() / 2];
        for boundary in (31..height - 1).step_by(32) {
            let d = difference(boundary);
            assert!(
                (d / median - 1.).abs() < 0.1,
                "block boundary after row {boundary}: {d:.2} vs median {median:.2}"
            );
        }
        // A tone ramp and step wedge with the same locked seed also repeat.
        let chart = Photo::from_fn(width, height, |x, y| {
            let tone = if y < 64 {
                (x * 65535 / (width - 1)) as u16
            } else {
                [0, 8192, 16384, 24576, 30583, 36864, 45056, 53248, 65535][(x * 9 / width) as usize]
            };
            Rgba([tone, tone, tone, 65535])
        });
        let first = render(&chart, &p, &scan, &|| false).unwrap();
        assert_eq!(first, render(&chart, &p, &scan, &|| false).unwrap());
        assert!(stats(&first, 1).1 > 100.);
    }

    #[test]
    fn normalized_kernel_shape_prior_preserves_anchor_and_measured_paths() {
        for (name, push) in [("Ilford HP5 Plus", 0.), ("CineStill BwXX", -1.)] {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let density = 1.03f64;
            let t = ((density - 0.03) / 2.57).powf(1.45);
            let mid = (t * 65535.).round() as u16;
            let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
            let base = Photo::from_pixel(width, 128, Rgba([mid, mid, mid, 65535]));
            for (softness, dpi, size_mul) in [(0., 4000, 1.), (4., 2000, 1.), (0., 4000, 2.)] {
                let (mut p, mut scan) = recipe(name, push);
                scan.layered = true;
                scan.softness = softness;
                scan.dpi = dpi;
                p.size_multiplier = size_mul;
                let old = render_proof_with_spatial_axes(&base, &p, &scan, &|| false, None, false)
                    .unwrap()
                    .0;
                let new = render(&base, &p, &scan, &|| false).unwrap();
                let r_old = read_granularity(&old, mid, slope, |v| f64::from(v[1]));
                let r_new = read_granularity(&new, mid, slope, |v| f64::from(v[1]));
                assert!(
                    (r_new / r_old - 1.).abs() < 0.02,
                    "{name} push={push} softness={softness} dpi={dpi} size={size_mul}: \
                     shape prior anchor {r_new} vs old {r_old}"
                );
                if name == "Ilford HP5 Plus" && softness == 0. && dpi == 4000 && size_mul == 1. {
                    let (cx, cy) = (corr(&new, 1, 0, 1), corr(&new, 0, 1, 1));
                    assert!(
                        cx > cy + 0.12
                            && (0.45..=0.66).contains(&cx)
                            && (0.18..=0.40).contains(&cy),
                        "HP5 shape prior lag anisotropy x={cx} y={cy}"
                    );
                }
            }
        }
        // Measured endpoints, Classic and every other stock keep their paths.
        for (name, push, layered) in [
            ("Ilford HP5 Plus", 2., true),
            ("Ilford HP5 Plus", 0., false),
            ("CineStill BwXX", 0., true),
            ("CineStill BwXX", 2., true),
            ("CineStill BwXX", -1., false),
            ("Kodak Tri-X 400", 0., true),
            ("Kodak Portra 400", 0., true),
        ] {
            let (p, mut scan) = recipe(name, push);
            scan.layered = layered;
            let base = gray(640, 48);
            let old = render_proof_with_spatial_axes(&base, &p, &scan, &|| false, None, false)
                .unwrap()
                .0;
            let new = render(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(old, new, "{name} push={push} layered={layered}");
        }
    }

    #[test]
    fn measured_spatial_prior_is_within_measured_profile_range() {
        let hp5 = measured_spatial_width("hp5-plus-ei1600-1pass").unwrap();
        let bwxx = measured_spatial_width("bwxx-1pass").unwrap();
        let bwxx_push = measured_spatial_width("bwxx-push2").unwrap();
        assert!((0.45..=0.65).contains(&hp5), "HP5 width {hp5}");
        assert!((0.45..=0.65).contains(&bwxx), "BwXX width {bwxx}");
        assert!(
            (0.50..=0.75).contains(&bwxx_push),
            "BwXX push width {bwxx_push}"
        );
        assert!(spatial_prior_width("Ilford HP5 Plus", false).is_some());
        assert!(spatial_prior_width("CineStill BwXX", false).is_some());
        assert!(spatial_prior_width("Ilford HP5 Plus", true).is_none());
        assert!(spatial_prior_width("Kodak Tri-X 400", false).is_none());
    }

    #[test]
    fn scan_profile_reference_switches_are_explained() {
        let base = gray(64, 32);
        for (name, push, label, detail) in [
            ("CineStill BwXX", 0., "Measured", "Double-X EI 250"),
            ("CineStill BwXX", 2., "Measured", "Double-X EI 1000 (+2)"),
            ("Ilford HP5 Plus", 2., "Measured", "HP5 Plus EI 1600 (+2)"),
            (
                "CineStill BwXX",
                0.5,
                "Interpolated",
                "linear interpolation",
            ),
            (
                "CineStill BwXX",
                1.5,
                "Interpolated",
                "linear interpolation",
            ),
            (
                "Ilford HP5 Plus",
                0.,
                "Relative stock scale",
                "Relative stock scale",
            ),
            (
                "Ilford HP5 Plus",
                1.5,
                "Relative stock scale",
                "Modelled development: +1.5 stops",
            ),
        ] {
            let (p, mut scan) = recipe(name, push);
            scan.layered = true;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert!(
                info.strength.contains(label),
                "{name} {push}: {}",
                info.strength
            );
            if label == "Interpolated" {
                assert!(!info.strength.contains("Measured"), "{name} {push}");
            }
            assert!(
                info.strength.contains(detail) || info.conditions.contains(detail),
                "{name} {push}: {detail} not in {:?} / {:?}",
                info.strength,
                info.conditions
            );
            if label == "Measured" {
                assert!(info.texture.contains("Fitted to measured scan spectra"));
                assert!(!info.conditions.contains("No scan profile"));
            } else if label == "Interpolated" {
                assert!(info
                    .texture
                    .contains("Interpolated from measured scan spectra"));
                assert!(info
                    .conditions
                    .contains("intermediate pushes were not separately scanned"));
                assert!(!info.conditions.contains("No scan profile"));
            } else {
                assert!(info
                    .texture
                    .contains("measured normalized scan-kernel shape prior"));
                assert!(info
                    .conditions
                    .contains("No scan profile at this setting; estimated response."));
                assert!(info.conditions.contains(
                    "Normalized shape prior from measured 7×7 scan kernels (tone-dependent); amplitude and development estimated."
                ));
            }
        }
        // The normalized-kernel shape prior is only used by Layered fallback renders.
        for (name, push) in [("Ilford HP5 Plus", 0.), ("CineStill BwXX", -1.)] {
            let (p, mut scan) = recipe(name, push);
            scan.layered = false;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert!(info
                .conditions
                .contains("No scan profile at this setting; estimated response."));
            assert!(
                !info.conditions.contains("Normalized shape prior"),
                "{name} {push} classic: {}",
                info.conditions
            );
            scan.layered = true;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert!(
                info.conditions.contains("Normalized shape prior"),
                "{name} {push} layered: {}",
                info.conditions
            );
        }
    }

    #[test]
    fn aerocolor_extended_development_follows_the_measured_series() {
        // Kodak AS-2652: 8.5 normal, 13.0 at +0.322 stops and 15.5 at +0.644
        // stops. The app slider uses half stops: +0.5 interpolates to 1.692×
        // and +2 extrapolates beyond the series with damped slope to 2.257×.
        let (mut p, mut scan) = recipe("Kodak Aerocolor IV 2460", 0.);
        scan.layered = true;
        let size = grain_models().unwrap()[&p.film_stock]
            .grain_size_um
            .as_ref()
            .unwrap()
            .mean;
        let native = (FRAME_UM / (PITCH * (size / 0.85).sqrt())) as u32;
        let tone = ((1.0f64 - 0.03) / 2.57).powf(1.45);
        let mid = (tone * 65535.).round() as u16;
        let slope = 1.45 / 2.57 * tone.powf(0.45 / 1.45);
        let base = Photo::from_pixel(native, 96, Rgba([mid, mid, mid, 65535]));
        let read = |p: &GrainParams| {
            let (out, info) = render_proof(&base, p, &scan, &|| false).unwrap();
            let rms = read_granularity(&out, mid, slope, |v| {
                0.2126 * f64::from(v[0]) + 0.7152 * f64::from(v[1]) + 0.0722 * f64::from(v[2])
            });
            (rms, info)
        };
        let (normal, _) = read(&p);
        assert!(
            (normal / 8.5 - 1.).abs() < 0.04,
            "normal readback {normal:.3}"
        );
        for (stops, expected) in [(0.5f32, 1.692), (2.0, 2.257)] {
            p.exposure_compensation = stops;
            let (rms, info) = read(&p);
            let ratio = rms / normal;
            println!(
                "Aerocolor {stops:+.1}: virtual 48 µm ratio {ratio:.3}, expected {expected:.3}"
            );
            assert!(
                (ratio / expected - 1.).abs() < 0.04,
                "{stops} stops: {ratio:.3} vs {expected:.3}"
            );
            assert!(info
                .conditions
                .contains("Push scales from the measured extended-development series."));
        }
        p.exposure_compensation = 0.;
        let (zero, zero_info) = read(&p);
        assert!((zero - normal).abs() < 1e-9);
        assert!(!zero_info
            .conditions
            .contains("measured extended-development"));
    }

    #[test]
    fn oversampled_grain_is_stationary() {
        let mut r = empirical(&profiles()["bwxx-1pass"], 1.55);
        r.adjacent = adjacent(&r.taps);
        let tile = Tile::<1>::new(768, 256, 256, 0.5, 77);
        let mut squares = [0.; 4];
        for y in 256..512 {
            for x in 0..768 {
                squares[x % 2 + 2 * (y % 2)] += tile.sample(x, y, &r)[0].powi(2);
            }
        }
        for sum in squares {
            assert!((sum / (384. * 128.) - 1.).abs() < 0.04);
        }
    }

    #[test]
    fn layered_reflection_is_colour_selective_and_preserves_flat_fields() {
        let (p, mut scan) = recipe("CineStill 800T", 0.);
        scan.layered = true;
        let film = grain_models().unwrap()[&p.film_stock]
            .halation
            .as_ref()
            .unwrap();
        let black = Rgba([0, 0, 0, 65535]);
        let spot = |color| {
            let base = Photo::from_fn(1600, 96, |x, y| {
                if (760..800).contains(&x) && (28..68).contains(&y) {
                    color
                } else {
                    black
                }
            });
            let pitch = pixel_pitch(base.width(), base.height());
            halation::Reflection::new(&base, film, &scan, pitch, &|| false)
        };
        let white = spot(Rgba([65535; 4])).unwrap();
        let near = white.scatter(801, 48, &black);
        let far = white.scatter(809, 48, &black);
        assert!(near[0] > near[1] && near[1] > near[2] && far[0] < near[0]);
        assert!(far[0] / near[0] > far[1] / near[1] && far[1] / near[1] > far[2] / near[2]);
        let blue = spot(Rgba([0, 0, 65535, 65535]))
            .unwrap()
            .scatter(801, 48, &black);
        let red = spot(Rgba([65535, 0, 0, 65535]))
            .unwrap()
            .scatter(801, 48, &black);
        assert!(red[0] > blue[0] && red[2] < blue[2]);
        assert!(spot(Rgba([65535, 65535, 65535, 0])).is_none());
        let flat = Photo::from_pixel(640, 96, Rgba([59000, 58000, 60000, 65535]));
        let original = render(&flat, &p, &scan, &|| false).unwrap();
        scan.halo = 0.;
        assert_eq!(original, render(&flat, &p, &scan, &|| false).unwrap());
        assert!(render(&flat, &p, &scan, &|| true).is_err());
    }

    #[test]
    fn highlights_emit_red_scatter_before_grain_and_ignore_hidden_light() {
        let (p, mut s) = recipe("CineStill 800T", 0.);
        let mut img = Photo::from_pixel(512, 128, Rgba([0, 0, 0, 65535]));
        for y in 60..70 {
            for x in 60..70 {
                img.put_pixel(x, y, Rgba([65535; 4]));
                img.put_pixel(x + 200, y, Rgba([65535, 65535, 65535, 0]));
            }
        }
        let out = render(&img, &p, &s, &|| false).unwrap();
        let a = out.get_pixel(70, 65);
        assert!(a[0] > a[1] && a[1] > a[2]);
        assert_eq!(out.get_pixel(270, 65)[0], 0);
        assert_eq!(out.get_pixel(260, 65), img.get_pixel(260, 65));
        s.halo = 0.;
        assert_eq!(
            render(&img, &p, &s, &|| false).unwrap().get_pixel(70, 65)[0],
            0
        );
    }

    #[test]
    #[ignore = "development sweep: compare references and sampling pitches, without fitting a curve"]
    fn development_sweep() {
        // Read the same finished positive at every stop. The aperture number
        // is a model-domain diagnostic, not a diffuse calibration of a scan.
        println!("sweep,stock,width,height,gray8,seed,stops,reference,mean8,sd8,sd16,rho_x,rho_y,virtual_rms48");
        for name in [
            "CineStill BwXX",
            "Ilford HP5 Plus",
            "Kodak Tri-X 400",
            "Kodak Vision3 500T",
        ] {
            for width in [5669, 3000] {
                for gray in [64u16, 119, 192] {
                    let mid = gray * 257;
                    let t = f64::from(gray) / 255.;
                    let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                    let height = if gray == 119 && width == 5669 {
                        320
                    } else {
                        96
                    };
                    let base = Photo::from_pixel(width, height, Rgba([mid, mid, mid, 65535]));
                    for seed in [35, 1776, 9001] {
                        for half_stops in -4..=4 {
                            let stops = half_stops as f32 * 0.5;
                            let (mut p, mut scan) = recipe(name, stops);
                            p.seed = seed;
                            scan.layered = true;
                            let (out, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
                            let reference = profile_id(&p).unwrap_or(&info.strength);
                            // Green for 500T; the B&W residual is neutral. Round
                            // to 8-bit exactly as studio::to_preview does.
                            let (mean, sd16) = stats(&out, 1);
                            let mut sum = 0.;
                            let mut squares = 0.;
                            for pixel in out.pixels() {
                                let v = f64::from((u32::from(pixel[1]) + 128) / 257);
                                sum += v;
                                squares += v * v;
                            }
                            let n = f64::from(width * height);
                            let sd8 = (squares / n - (sum / n).powi(2)).sqrt();
                            let x = channel_corr(&out, 1, 0, 1, 1);
                            let y = channel_corr(&out, 0, 1, 1, 1);
                            let rms = read_granularity(&out, mid, slope, |v| f64::from(v[1]));
                            assert!(
                                sd8 > 0. && sd16 > 0. && rms > 0. && x.is_finite() && y.is_finite()
                            );
                            println!(
                                "sweep,{name},{width},{height},{gray},{seed},{stops},{reference},{:.4},{sd8:.4},{sd16:.4},{x:.4},{y:.4},{rms:.4}",
                                mean / 257.
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "compare deterministic 16-bit output on the same toolchain before/after edits"]
    fn reference_fingerprints() {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut stocks: Vec<_> = grain_models().unwrap().keys().collect();
        stocks.sort();
        let ramp = Photo::from_fn(1536, 35, |x, y| {
            let t = (x * 65535 / 1535) as u16;
            Rgba([
                t,
                if y < 16 { t } else { 65535 - t },
                t / 2,
                if y == 4 { 0 } else { 65535 },
            ])
        });
        for name in stocks {
            for push in [0., 2.] {
                let (p, s) = recipe(name, push);
                let mut hash = DefaultHasher::new();
                render(&ramp, &p, &s, &|| false)
                    .unwrap()
                    .as_raw()
                    .hash(&mut hash);
                println!("reference {name} {push} {:016x}", hash.finish());
            }
        }
    }

    #[test]
    #[ignore = "manual full-catalogue diagnostic matrix"]
    fn diagnostic_matrix_all_stocks() {
        let dir = std::env::temp_dir().join("filmgrain-diagnostic");
        std::fs::create_dir_all(&dir).unwrap();
        let mut names: Vec<String> = grain_models()
            .unwrap()
            .iter()
            .filter(|(_, m)| m.film_type.is_some())
            .map(|(n, _)| n.clone())
            .collect();
        names.sort();
        let (width, height) = (6000u32, 720u32);
        let tones = [31u16, 115, 204]; // sRGB ~0.12, 0.45, 0.80
        let rows = names.len().div_ceil(5) as u32;
        let mut csv = String::from(
            "stock,type,morphology,iso,tone,mean_green,sd8_green,corr_x,corr_y,skew\n",
        );
        for (tone_index, v8) in tones.into_iter().enumerate() {
            let v16 = v8 * 257;
            let base = Photo::from_pixel(width, height, Rgba([v16, v16, v16, 65535]));
            let sheet_w: u32 = 5 * 512;
            let sheet_h: u32 = rows * 128;
            let mut sheet = vec![0u8; (sheet_w * sheet_h * 4) as usize];
            for (stock_index, name) in names.iter().enumerate() {
                let (p, mut scan) = recipe(name, 0.);
                scan.layered = true;
                scan.rms_reference = true;
                scan.dye_clouds = true;
                let out = render(&base, &p, &scan, &|| false).unwrap();
                let (mean, sd) = stats(&out, 1);
                let corr_x = channel_corr(&out, 1, 0, 1, 1);
                let corr_y = channel_corr(&out, 0, 1, 1, 1);
                let skew = out
                    .pixels()
                    .map(|p| ((p[1] as f64 - mean) / sd).powi(3))
                    .sum::<f64>()
                    / out.pixels().len() as f64;
                let model = &grain_models().unwrap()[name];
                csv.push_str(&format!(
                    "{name},{},{},{},{},{:.3},{:.4},{:.4},{:.4},{:.4}\n",
                    model.film_type.as_deref().unwrap_or(""),
                    model
                        .morphology
                        .as_ref()
                        .and_then(|m| m.family.as_deref())
                        .unwrap_or(""),
                    model.iso.unwrap_or(0),
                    v8,
                    mean / 257.,
                    sd / 257.,
                    corr_x,
                    corr_y,
                    skew
                ));
                // A 1:1 centre crop for visual inspection of the native grain.
                let (cx0, cy0) = (width / 2 - 256, height / 2 - 64);
                let (col, row) = (stock_index % 5, stock_index / 5);
                for cy in 0..128 {
                    for cx in 0..512 {
                        let px = out.get_pixel(cx0 + cx, cy0 + cy);
                        let o = ((((row as u32 * 128) + cy) * sheet_w + (col as u32 * 512) + cx)
                            * 4) as usize;
                        sheet[o] = (px[0] >> 8) as u8;
                        sheet[o + 1] = (px[1] >> 8) as u8;
                        sheet[o + 2] = (px[2] >> 8) as u8;
                        sheet[o + 3] = 255;
                    }
                }
            }
            image::save_buffer(
                dir.join(format!("tone-{tone_index}.png")),
                &sheet,
                sheet_w,
                sheet_h,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        std::fs::write(dir.join("matrix.csv"), csv).unwrap();
        println!(
            "wrote {}-stock diagnostic matrix to {}",
            names.len(),
            dir.display()
        );
    }

    #[test]
    #[ignore = "manual performance benchmark"]
    fn benchmark_35mm() {
        gpu::warm();
        let base = gray(6000, 4000);
        for (stock, push, layered) in [
            ("Ilford HP5 Plus", 2., false),
            ("Kodak Portra 400", 0., false),
            ("Kodak Portra 400", 0., true),
            ("CineStill 800T", 0., false),
            ("CineStill 800T", 0., true),
            ("Kodak Tri-X 400", 0., true),
        ] {
            let (p, mut s) = recipe(stock, push);
            s.layered = layered;
            let start = std::time::Instant::now();
            let out = render(&base, &p, &s, &|| false).unwrap();
            println!(
                "{stock} · layered={layered} · 24 MP midgray · {:?}",
                start.elapsed()
            );
            assert_eq!(out.dimensions(), base.dimensions());
        }
    }

    // ---- Validation diagnostics (read-only reports used by docs/research/validation) ----

    #[test]
    #[ignore = "manual provenance/coverage report for the validation audit"]
    fn property_provenance_report() {
        let mut names: Vec<String> = grain_models().unwrap().keys().cloned().collect();
        names.sort();
        let base = Photo::from_pixel(64, 16, Rgba([32768, 32768, 32768, 65535]));
        let cases: [(&str, f32, bool, bool); 4] = [
            ("layered_rms_push0", 0., true, true),
            ("layered_rms_push+2", 2., true, true),
            ("layered_relative_push0", 0., true, false),
            ("classic_rms_push0", 0., false, true),
        ];
        println!("prov\tcondition\tstock\tstrength\ttexture\tcolour\tconditions");
        for name in &names {
            for (label, push, layered, rms) in cases {
                let (p, mut scan) = recipe(name, push);
                scan.layered = layered;
                scan.rms_reference = rms;
                let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
                println!(
                    "prov\t{label}\t{name}\t{}\t{}\t{}\t{}",
                    info.strength, info.texture, info.colour, info.conditions
                );
            }
        }
        let mut dev_films: Vec<&String> = developer_study().films.keys().collect();
        dev_films.sort();
        for name in dev_films {
            let mut devs: Vec<&String> = developer_study().films[name].keys().collect();
            devs.sort();
            for dev in devs {
                for (label, push, layered, rms) in [
                    ("layered_rms_dev_push0", 0., true, true),
                    ("layered_rms_dev_push+2", 2., true, true),
                    ("layered_relative_dev_push0", 0., true, false),
                    ("classic_rms_dev_push0", 0., false, true),
                ] {
                    let (p, mut scan) = recipe(name, push);
                    scan.layered = layered;
                    scan.rms_reference = rms;
                    scan.developer = Some(dev.clone());
                    let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
                    println!(
                        "provdev\t{label}\t{name}\t{dev}\t{}\t{}\t{}\t{}",
                        info.strength, info.texture, info.colour, info.conditions
                    );
                }
            }
        }
        for (label, name, push) in [
            ("layered_rms_push+0.5", "CineStill BwXX", 0.5),
            ("layered_rms_push+1", "CineStill BwXX", 1.),
            ("layered_rms_push-1", "CineStill BwXX", -1.),
            ("layered_rms_push+0.5", "Ilford HP5 Plus", 0.5),
            ("layered_rms_push+1.5", "Ilford HP5 Plus", 1.5),
            ("layered_rms_push+2", "Kodak Portra 800", 2.),
            ("layered_rms_push+1", "Kodak Portra 800", 1.),
        ] {
            let (p, mut scan) = recipe(name, push);
            scan.layered = true;
            scan.rms_reference = true;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            println!(
                "prov\t{label}\t{name}\t{}\t{}\t{}\t{}",
                info.strength, info.texture, info.colour, info.conditions
            );
        }
        println!("coverage\tstock\trow\ttext");
        for name in &names {
            let model = &grain_models().unwrap()[name];
            for (row, text) in coverage(name, model) {
                println!("coverage\t{name}\t{row}\t{text}");
            }
        }
    }

    #[test]
    #[ignore = "manual extra-curve neutral-wedge verification report"]
    fn extra_curve_wedge_report() {
        let (width, height) = (1024u32, 24u32);
        let base = neutral_wedge(width, height);
        let mut names: Vec<String> = grain_models().unwrap().keys().cloned().collect();
        names.sort();
        println!("curve\tstock\tlabel\tanchor_tone\tchanged_frac");
        println!("wedge\tstock\tband\ttone\tdensity\tq_r\tq_g\tq_b\tpred_r\tpred_g\tpred_b\tpred_rel_g\tq_class\tobs_r\tobs_g\tobs_b\tshift_r\tshift_g\tshift_b\tsd_with_g\tsd_without_g");
        for name in &names {
            let Some(chart) = layers::extra_chart(name) else {
                continue;
            };
            let model = &grain_models().unwrap()[name];
            let reversal = model.film_type.as_deref() == Some("color_rev");
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            scan.rms_reference = true;
            let target = rms_reference(&p, &scan);
            let slide_anchor = target.as_ref().map_or(1., |r| r.density) - negative_density(0.);
            let class_anchor = target
                .as_ref()
                .map(|r| r.density)
                .or_else(|| study_default(name, model).map(|_| developer_study().optical_density))
                .or_else(|| model_rms_density(name, model))
                .unwrap_or_else(|| negative_density(srgb(0.18)));
            let anchor_tone = if reversal {
                let anchor_density = slide_anchor + negative_density(0.);
                (1. - ((anchor_density - 0.03) / 2.57).max(0.).powf(1.45)).clamp(0., 1.)
            } else {
                ((class_anchor - 0.03) / 2.57)
                    .max(0.)
                    .powf(1.45)
                    .clamp(0., 1.)
            };
            let (with, _) = render_proof_with_extra(&base, &p, &scan, &|| false, true).unwrap();
            let (without, _) = render_proof_with_extra(&base, &p, &scan, &|| false, false).unwrap();
            let mut changed = 0usize;
            for (a, b) in with.pixels().zip(without.pixels()) {
                if a.0 != b.0 {
                    changed += 1;
                }
            }
            println!(
                "curve\t{name}\t{}\t{anchor_tone:.5}\t{:.5}",
                chart.label.as_deref().unwrap_or(""),
                changed as f64 / f64::from(width * height)
            );
            let bands = 8usize;
            let band_w = width as usize / bands;
            for band in 0..bands {
                let x0 = band * band_w;
                let x1 = x0 + band_w;
                let tone = ((x0 + x1) as f32 / 2.0 - 0.5) / (width - 1) as f32;
                let q = chart.gamma_ratio_at(tone, anchor_tone);
                let pred: [f32; 3] = if reversal {
                    q
                } else {
                    std::array::from_fn(|i| ((1. + q[i] * q[i]) * 0.5).sqrt())
                };
                let d = negative_density(if reversal { 1. - tone } else { tone });
                let q_class =
                    class_hd_ratio(model.film_type.as_deref().unwrap_or(""), d, class_anchor);
                let pred_rel = if reversal {
                    pred[1]
                } else {
                    let fallback = ((1. + q_class * q_class) * 0.5).sqrt();
                    pred[1] / fallback
                };
                let count = (band_w * height as usize) as f64;
                let mut sums_with = [0f64; 3];
                let mut sums_without = [0f64; 3];
                for y in 0..height as usize {
                    for x in x0..x1 {
                        let b = base.get_pixel(x as u32, y as u32);
                        let w = with.get_pixel(x as u32, y as u32);
                        let o = without.get_pixel(x as u32, y as u32);
                        for ch in 0..3 {
                            sums_with[ch] += f64::from(w[ch]) - f64::from(b[ch]);
                            sums_without[ch] += f64::from(o[ch]) - f64::from(b[ch]);
                        }
                    }
                }
                for ch in 0..3 {
                    sums_with[ch] /= count;
                    sums_without[ch] /= count;
                }
                let mut sq_with = [0f64; 3];
                let mut sq_without = [0f64; 3];
                for y in 0..height as usize {
                    for x in x0..x1 {
                        let b = base.get_pixel(x as u32, y as u32);
                        let w = with.get_pixel(x as u32, y as u32);
                        let o = without.get_pixel(x as u32, y as u32);
                        for ch in 0..3 {
                            let dw = f64::from(w[ch]) - f64::from(b[ch]) - sums_with[ch];
                            let dwo = f64::from(o[ch]) - f64::from(b[ch]) - sums_without[ch];
                            sq_with[ch] += dw * dw;
                            sq_without[ch] += dwo * dwo;
                        }
                    }
                }
                let sd_with = sq_with.map(|s| (s / count).sqrt());
                let sd_without = sq_without.map(|s| (s / count).sqrt());
                let obs: [f64; 3] = std::array::from_fn(|ch| {
                    if sd_without[ch] > 0. {
                        sd_with[ch] / sd_without[ch]
                    } else {
                        f64::NAN
                    }
                });
                println!(
                    "wedge\t{name}\t{band}\t{tone:.4}\t{d:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                    q[0], q[1], q[2], pred[0], pred[1], pred[2], pred_rel, q_class, obs[0], obs[1], obs[2],
                    sums_with[0], sums_with[1], sums_with[2], sd_with[1], sd_without[1]
                );
            }
        }
    }

    fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
        let n = re.len();
        debug_assert!(n.is_power_of_two());
        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let angle = -std::f64::consts::TAU / len as f64;
            let (wr, wi) = (angle.cos(), angle.sin());
            for start in (0..n).step_by(len) {
                let (mut cr, mut ci) = (1.0, 0.0);
                for k in 0..len / 2 {
                    let (ur, ui) = (re[start + k], im[start + k]);
                    let xr = re[start + k + len / 2];
                    let xi = im[start + k + len / 2];
                    let vr = xr * cr - xi * ci;
                    let vi = xr * ci + xi * cr;
                    re[start + k] = ur + vr;
                    im[start + k] = ui + vi;
                    re[start + k + len / 2] = ur - vr;
                    im[start + k + len / 2] = ui - vi;
                    let ncr = cr * wr - ci * wi;
                    ci = cr * wi + ci * wr;
                    cr = ncr;
                }
            }
            len <<= 1;
        }
    }

    fn residual_spectrum(
        res: &[f64],
        width: usize,
        height: usize,
        pitch_um: f64,
    ) -> ([f64; 8], f64, f64) {
        const N: usize = 64;
        let p_mm = pitch_um / 1000.;
        let window: Vec<f64> = (0..N)
            .map(|i| 0.5 * (1. - (std::f64::consts::TAU * i as f64 / (N - 1) as f64).cos()))
            .collect();
        let mut power = vec![0f64; N * N];
        let mut row_re = vec![0f64; N];
        let mut row_im = vec![0f64; N];
        for row in 0..4usize {
            for col in 0..4usize {
                let x0 = ((col + 1) * width / 5).saturating_sub(N / 2);
                let y0 = ((row + 1) * height / 5).saturating_sub(N / 2);
                if x0 + N > width || y0 + N > height {
                    continue;
                }
                let mut mean = 0.;
                for y in 0..N {
                    for x in 0..N {
                        mean += res[(y0 + y) * width + x0 + x];
                    }
                }
                mean /= (N * N) as f64;
                let mut re = vec![0f64; N * N];
                let mut im = vec![0f64; N * N];
                for y in 0..N {
                    for x in 0..N {
                        re[y * N + x] =
                            window[y] * window[x] * (res[(y0 + y) * width + x0 + x] - mean);
                    }
                }
                for y in 0..N {
                    row_re.copy_from_slice(&re[y * N..(y + 1) * N]);
                    row_im.fill(0.);
                    fft_radix2(&mut row_re, &mut row_im);
                    re[y * N..(y + 1) * N].copy_from_slice(&row_re);
                    im[y * N..(y + 1) * N].copy_from_slice(&row_im);
                }
                for x in 0..N {
                    for y in 0..N {
                        row_re[y] = re[y * N + x];
                        row_im[y] = im[y * N + x];
                    }
                    fft_radix2(&mut row_re, &mut row_im);
                    for y in 0..N {
                        re[y * N + x] = row_re[y];
                        im[y * N + x] = row_im[y];
                    }
                }
                for (p, (r, i)) in power.iter_mut().zip(re.iter().zip(im.iter())) {
                    *p += r * r + i * i;
                }
            }
        }
        let edges = [0., 10., 20., 30., 40., 50., 60., 70., 90.];
        let mut band = [0f64; 8];
        let mut bins: Vec<(f64, f64)> = Vec::with_capacity(N * N);
        let mut total = 0.;
        for i in 0..N {
            let fy = if i <= N / 2 {
                i as f64
            } else {
                i as f64 - N as f64
            } / (N as f64 * p_mm);
            for j in 0..N {
                if i == 0 && j == 0 {
                    continue;
                }
                let fx = if j <= N / 2 {
                    j as f64
                } else {
                    j as f64 - N as f64
                } / (N as f64 * p_mm);
                let f = (fx * fx + fy * fy).sqrt();
                let pw = power[i * N + j];
                total += pw;
                for (k, edge) in edges.windows(2).enumerate() {
                    if f >= edge[0] && f < edge[1] {
                        band[k] += pw;
                        break;
                    }
                }
                bins.push((f, pw));
            }
        }
        let mut fractions = [0f64; 8];
        if total > 0. {
            for k in 0..8 {
                fractions[k] = band[k] / total;
            }
        }
        bins.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut cum = 0.;
        let (mut f50, mut f90) = (0., 0.);
        let (mut set50, mut set90) = (false, false);
        for (f, pw) in bins {
            cum += pw;
            let frac = cum / total.max(1e-30);
            if !set50 && frac >= 0.5 {
                f50 = f;
                set50 = true;
            }
            if !set90 && frac >= 0.9 {
                f90 = f;
                set90 = true;
            }
        }
        (fractions, f50, f90)
    }

    fn residual_corr_shift(res: &[f64], width: usize, height: usize, dx: usize, dy: usize) -> f64 {
        let (mut sx, mut sy, mut sxx, mut syy, mut sxy, mut n) = (0., 0., 0., 0., 0., 0f64);
        for y in dy..height {
            for x in dx..width {
                let a = res[y * width + x];
                let b = res[(y - dy) * width + (x - dx)];
                sx += a;
                sy += b;
                sxx += a * a;
                syy += b * b;
                sxy += a * b;
                n += 1.;
            }
        }
        let cov = sxy / n - (sx / n) * (sy / n);
        let va = sxx / n - (sx / n).powi(2);
        let vb = syy / n - (sy / n).powi(2);
        if va <= 1e-12 || vb <= 1e-12 {
            f64::NAN
        } else {
            cov / (va * vb).sqrt()
        }
    }

    #[test]
    #[ignore = "manual 57-stock catalogue comparison dataset (513 flat-field renders)"]
    fn catalogue_comparison() {
        let (width, height) = (6000u32, 720u32);
        let tones = [31u16, 115, 204];
        let seeds = [35u32, 1776, 9001];
        let pitch = f64::from(pixel_pitch(width, height));
        let npix = width as usize * height as usize;
        println!(
            "domain: flat fields 6000x720; pitch {pitch:.3} um; residual = out - base in 16-bit encoded sRGB display code; sd/mean_shift in 8-bit code units (16-bit/257); sd_density_g = sd16/65535/slope; layered=true rms=true dye_clouds=true halo=1 softness=0 dpi=4000; spectral bands are fractions of windowed 64x64 patch power, f50/f90 cycles/mm"
        );
        println!(
            "stock,tone,seed,width,height,pitch_um,reference,mean_shift_r,mean_shift_g,mean_shift_b,sd_r,sd_g,sd_b,mean_abs_shift,clip_lo,clip_hi,skew_g,excess_kurt_g,corr_x_g,corr_y_g,corr_rg,corr_rb,corr_gb,sd_luma,sd_lin_y,sd_density_g,f50,f90,b0,b1,b2,b3,b4,b5,b6,b7"
        );
        let mut names: Vec<String> = grain_models()
            .unwrap()
            .iter()
            .filter(|(_, m)| m.film_type.is_some())
            .map(|(n, _)| n.clone())
            .collect();
        names.sort();
        for name in &names {
            for &tone in &tones {
                let v16 = tone * 257;
                let base = Photo::from_pixel(width, height, Rgba([v16, v16, v16, 65535]));
                for &seed in &seeds {
                    let (mut p, mut scan) = recipe(name, 0.);
                    p.seed = seed;
                    scan.layered = true;
                    scan.rms_reference = true;
                    scan.dye_clouds = true;
                    let (out, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
                    let (mut sum, mut sq, mut cross) = ([0f64; 3], [0f64; 3], [0f64; 3]);
                    let (mut m3, mut m4) = (0f64, 0f64);
                    let (mut sum_y, mut sq_y) = (0f64, 0f64);
                    let (mut sum_lin, mut sq_lin) = (0f64, 0f64);
                    let (mut clip_lo, mut clip_hi) = (0usize, 0usize);
                    let mut res_g = vec![0f64; npix];
                    for (idx, (bo, oo)) in base.pixels().zip(out.pixels()).enumerate() {
                        let r = [
                            f64::from(oo[0]) - f64::from(bo[0]),
                            f64::from(oo[1]) - f64::from(bo[1]),
                            f64::from(oo[2]) - f64::from(bo[2]),
                        ];
                        for ch in 0..3 {
                            sum[ch] += r[ch];
                            sq[ch] += r[ch] * r[ch];
                        }
                        cross[0] += r[0] * r[1];
                        cross[1] += r[0] * r[2];
                        cross[2] += r[1] * r[2];
                        m3 += r[1].powi(3);
                        m4 += r[1].powi(4);
                        let y = 0.2126 * r[0] + 0.7152 * r[1] + 0.0722 * r[2];
                        sum_y += y;
                        sq_y += y * y;
                        let lin = |v: u16| f64::from(linear(f32::from(v) / 65535.));
                        let y_lin = 0.2126 * lin(oo[0]) + 0.7152 * lin(oo[1]) + 0.0722 * lin(oo[2])
                            - (0.2126 * lin(bo[0]) + 0.7152 * lin(bo[1]) + 0.0722 * lin(bo[2]));
                        sum_lin += y_lin;
                        sq_lin += y_lin * y_lin;
                        if oo[0] == 0 || oo[1] == 0 || oo[2] == 0 {
                            clip_lo += 1;
                        }
                        if oo[0] == 65535 || oo[1] == 65535 || oo[2] == 65535 {
                            clip_hi += 1;
                        }
                        res_g[idx] = r[1];
                    }
                    let nf = npix as f64;
                    let means = sum.map(|s| s / nf);
                    let vars: [f64; 3] =
                        std::array::from_fn(|ch| (sq[ch] / nf - means[ch].powi(2)).max(0.));
                    let sds = vars.map(|v| v.sqrt());
                    let var_g = vars[1].max(1e-12);
                    let skew_g = m3 / nf / var_g.powf(1.5);
                    let kurt_g = m4 / nf / (var_g * var_g) - 3.;
                    let cov = [
                        cross[0] / nf - means[0] * means[1],
                        cross[1] / nf - means[0] * means[2],
                        cross[2] / nf - means[1] * means[2],
                    ];
                    let corr = |c: f64, i: usize, j: usize| {
                        if vars[i] > 1e-12 && vars[j] > 1e-12 {
                            c / (vars[i] * vars[j]).sqrt()
                        } else {
                            f64::NAN
                        }
                    };
                    let corr_rg = corr(cov[0], 0, 1);
                    let corr_rb = corr(cov[1], 0, 2);
                    let corr_gb = corr(cov[2], 1, 2);
                    let corr_x = residual_corr_shift(&res_g, width as usize, height as usize, 1, 0);
                    let corr_y = residual_corr_shift(&res_g, width as usize, height as usize, 0, 1);
                    let sd_luma = (sq_y / nf - (sum_y / nf).powi(2)).max(0.).sqrt() / 257.;
                    let sd_lin_y = (sq_lin / nf - (sum_lin / nf).powi(2)).max(0.).sqrt();
                    let t = f64::from(tone) / 255.;
                    let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                    let sd_density_g = (sds[1] / 65535.) / slope;
                    let (bands, f50, f90) =
                        residual_spectrum(&res_g, width as usize, height as usize, pitch);
                    let mean_shift: [f64; 3] = means.map(|m| m / 257.);
                    let mean_abs_shift =
                        (mean_shift[0].abs() + mean_shift[1].abs() + mean_shift[2].abs()) / 3.;
                    println!(
                        "{name},{tone},{seed},{width},{height},{pitch:.3},\"{}\",{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.6},{:.6},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.6},{:.6},{:.4},{:.3},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5}",
                        info.strength,
                        mean_shift[0], mean_shift[1], mean_shift[2],
                        sds[0] / 257., sds[1] / 257., sds[2] / 257.,
                        mean_abs_shift,
                        clip_lo as f64 / nf, clip_hi as f64 / nf,
                        skew_g, kurt_g, corr_x, corr_y, corr_rg, corr_rb, corr_gb,
                        sd_luma, sd_lin_y, sd_density_g, f50, f90,
                        bands[0], bands[1], bands[2], bands[3], bands[4], bands[5], bands[6], bands[7]
                    );
                }
            }
        }
    }

    fn aperture_granularity(
        out: &Photo,
        mid: u16,
        slope: f64,
        diameter_um: f64,
        pitch_um: f64,
        channel: impl Fn(&Rgba<u16>) -> f64,
    ) -> f64 {
        // Circular aperture integrated over pixel area with 25x25 sub-pixel
        // samples; support derived from the actual radius and pitch.
        let radius = diameter_um / 2.;
        let reach = (radius / pitch_um).ceil() as i32 + 1;
        let samples = 25;
        let mut disc = Vec::new();
        for y in -reach..=reach {
            for x in -reach..=reach {
                let mut covered = 0;
                for j in 0..samples {
                    for i in 0..samples {
                        let dx = x as f64 + (i as f64 + 0.5) / samples as f64 - 0.5;
                        let dy = y as f64 + (j as f64 + 0.5) / samples as f64 - 0.5;
                        if dx.hypot(dy) * pitch_um < radius {
                            covered += 1;
                        }
                    }
                }
                if covered > 0 {
                    disc.push((x, y, covered as f64));
                }
            }
        }
        let area: f64 = disc.iter().map(|(_, _, w)| w).sum();
        let (mut sum, mut energy, mut count) = (0., 0., 0.);
        let step = (reach as usize + 1).max(2);
        for y in (reach..out.height() as i32 - reach).step_by(step) {
            for x in (reach..out.width() as i32 - reach).step_by(step) {
                let reading = disc
                    .iter()
                    .map(|&(dx, dy, weight)| {
                        let s = out.get_pixel((x + dx) as u32, (y + dy) as u32);
                        (channel(s) - mid as f64) * weight
                    })
                    .sum::<f64>()
                    / (area * 65535. * slope);
                count += 1.;
                sum += reading;
                energy += reading * reading;
            }
        }
        1000. * (energy / count - (sum / count).powi(2)).sqrt()
    }

    fn measured_lag_targets(profile: &str, density: f32) -> Option<[f64; 4]> {
        let mut samples: Vec<(f32, [f64; 4])> = profiles()
            .get(profile)?
            .iter()
            .filter_map(|b| {
                if !(0.05..=2.95).contains(&b.d) {
                    return None;
                }
                let norm = b.taps.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
                if norm <= 0. {
                    return None;
                }
                let mut lag = [0.; 4];
                for row in 0..SIDE {
                    for col in 0..SIDE {
                        let i = row * SIDE + col;
                        let v = f64::from(b.taps[i]);
                        if col > 0 {
                            lag[0] += v * f64::from(b.taps[i - 1]);
                            if col > 1 {
                                lag[2] += v * f64::from(b.taps[i - 2]);
                            }
                        }
                        if row > 0 {
                            lag[1] += v * f64::from(b.taps[i - SIDE]);
                            if row > 1 {
                                lag[3] += v * f64::from(b.taps[i - 2 * SIDE]);
                            }
                        }
                    }
                }
                Some((b.d, lag.map(|x| x / norm)))
            })
            .collect();
        samples.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        if samples.is_empty() {
            return None;
        }
        if density <= samples[0].0 {
            return Some(samples[0].1);
        }
        for pair in samples.windows(2) {
            if density <= pair[1].0 {
                let t = ((density - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-6)).clamp(0., 1.)
                    as f64;
                return Some(std::array::from_fn(|i| {
                    pair[0].1[i] + (pair[1].1[i] - pair[0].1[i]) * t
                }));
            }
        }
        Some(samples[samples.len() - 1].1)
    }

    #[test]
    #[ignore = "manual shape-prior vs baseline benchmark"]
    fn shape_prior_benchmark() {
        let base = gray(6000, 4000);
        for (name, push) in [("Ilford HP5 Plus", 0.), ("CineStill BwXX", -1.)] {
            for (label, shape) in [("baseline", false), ("shape_prior", true)] {
                let (p, mut scan) = recipe(name, push);
                scan.layered = true;
                let start = std::time::Instant::now();
                let out = if shape {
                    render_proof_with_shape_prior(&base, &p, &scan, &|| false)
                        .unwrap()
                        .0
                } else {
                    render_proof_with_spatial_axes(&base, &p, &scan, &|| false, None, false)
                        .unwrap()
                        .0
                };
                println!(
                    "{name} push={push} {label} 24 MP: {:?} ({:?})",
                    start.elapsed(),
                    out.dimensions()
                );
            }
        }
    }

    #[test]
    #[ignore = "manual Vision3/cs41 per-channel dense-ramp clipping / mean-shift diagnostic"]
    fn vision3_dense_ramp_report() {
        println!("stock,tone,seed,variant,channel,mean_shift,sd,clip_lo,clip_hi,skew,kurt");
        for name in [
            "Kodak Vision3 50D",
            "Kodak Vision3 250D",
            "Kodak Vision3 500T",
            "CineStill 800T",
        ] {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            for seed in [1776u32, 42, 2026] {
                let (mut p, mut scan) = recipe(name, 0.);
                p.seed = seed;
                scan.layered = true;
                for tone in [
                    8u8, 16, 32, 64, 128, 160, 192, 204, 216, 224, 232, 236, 244, 250, 254,
                ] {
                    let mid = u16::from(tone) * 257;
                    let base = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                    for (variant, out) in [
                        (
                            "baseline",
                            render_proof_without_vision3_chart(&base, &p, &scan, &|| false)
                                .unwrap()
                                .0,
                        ),
                        (
                            "unbounded",
                            render_proof_with_vision3_chart_unbounded(&base, &p, &scan, &|| false)
                                .unwrap()
                                .0,
                        ),
                        (
                            "bounded",
                            render_proof_with_vision3_chart(&base, &p, &scan, &|| false)
                                .unwrap()
                                .0,
                        ),
                    ] {
                        let n = (width as f64) * 96.;
                        for ch in 0..3 {
                            let (mut sum, mut sq, mut lo, mut hi) = (0., 0., 0u64, 0u64);
                            let mut vals = Vec::with_capacity(width as usize * 96);
                            for px in out.pixels() {
                                let x = (f64::from(px[ch]) - f64::from(mid)) / 257.;
                                sum += x;
                                sq += x * x;
                                vals.push(x);
                                if px[ch] == 0 {
                                    lo += 1;
                                }
                                if px[ch] == 65535 {
                                    hi += 1;
                                }
                            }
                            let mean = sum / n;
                            let var = (sq / n - mean * mean).max(0.);
                            let sd = var.sqrt().max(1e-9);
                            let (mut m3, mut m4) = (0., 0.);
                            for x in vals {
                                let z = (x - mean) / sd;
                                m3 += z * z * z;
                                m4 += z * z * z * z;
                            }
                            println!(
                                "{name},{tone},{seed},{variant},{},{mean:+.4},{sd:.4},{:.6},{:.6},{:+.4},{:+.4}",
                                ["R", "G", "B"][ch],
                                lo as f64 / n,
                                hi as f64 / n,
                                m3 / n,
                                m4 / n - 3.
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "manual Vision3 sensitometric density-indexing / slope experiment"]
    fn vision3_tone_indexing_report() {
        println!(
            "stock,tone,log_h,v3_green_net_density,generic_net_density,channel,base_sd8,cand_sd8,sd_ratio,base_density_read,cand_density_read,h1_target_at_v3_density,base_error,cand_error"
        );
        let tones = [31u8, 64, 115, 160, 192, 204, 236, 250];
        for name in [
            "Kodak Vision3 50D",
            "Kodak Vision3 250D",
            "Kodak Vision3 500T",
            "CineStill 800T",
        ] {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            let curve = vision3_curve(name).unwrap();
            let points = dye_profile(name).unwrap();
            for tone in tones {
                let t = f32::from(tone) / 255.;
                let mid = u16::from(tone) * 257;
                let log_h = chart_log_h(t);
                let v3_density = curve.green_net_density(log_h);
                let generic_density = negative_density(t) - negative_density(0.);
                let base = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let base_out = render_proof_without_vision3_chart(&base, &p, &scan, &|| false)
                    .unwrap()
                    .0;
                let cand_out = render_proof_with_vision3_chart(&base, &p, &scan, &|| false)
                    .unwrap()
                    .0;
                let base_slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                let cand_slopes = curve.inverse_slopes(t);
                let h1 = dye_mix(points, v3_density);
                let target = std::array::from_fn::<_, 3, _>(|ch| {
                    h1[ch][1..].iter().map(|v| v * v).sum::<f32>().sqrt()
                });
                for ch in 0..3 {
                    let base_sd = stats(&base_out, ch).1 / 257.;
                    let cand_sd = stats(&cand_out, ch).1 / 257.;
                    let base_read =
                        read_granularity(&base_out, mid, base_slope.into(), |v| f64::from(v[ch]));
                    let cand_read =
                        read_granularity(&cand_out, mid, f64::from(cand_slopes[ch]), |v| {
                            f64::from(v[ch])
                        });
                    let target = f64::from(target[ch]);
                    println!(
                        "{name},{tone},{log_h:.4},{v3_density:.4},{generic_density:.4},{},{base_sd:.4},{cand_sd:.4},{:.4},{base_read:.3},{cand_read:.3},{target:.3},{:.4},{:.4}",
                        ["R", "G", "B"][ch],
                        cand_sd / base_sd.max(1e-6),
                        base_read / target.max(1e-6) - 1.,
                        cand_read / target.max(1e-6) - 1.
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "manual shape-prior softness/DPI/size stress check"]
    fn shape_prior_edge_report() {
        for (name, push) in [("Ilford HP5 Plus", 0.), ("CineStill BwXX", -1.)] {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            for (softness, dpi, size_mul) in [
                (0., 4000, 1.),
                (4., 4000, 1.),
                (8., 4000, 1.),
                (0., 2000, 1.),
                (4., 2000, 1.),
                (0., 4000, 0.5),
                (0., 4000, 2.),
            ] {
                let density = 1.03f64;
                let t = ((density - 0.03) / 2.57).powf(1.45);
                let mid = (t * 65535.).round() as u16;
                let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                let base = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let mut scan = recipe(name, push).1;
                scan.layered = true;
                scan.softness = softness;
                scan.dpi = dpi;
                let mut p = recipe(name, push).0;
                p.size_multiplier = size_mul;
                let old = render_proof_with_spatial_axes(&base, &p, &scan, &|| false, None, false)
                    .unwrap()
                    .0;
                let new = render(&base, &p, &scan, &|| false).unwrap();
                let r_old = read_granularity(&old, mid, slope, |v| f64::from(v[1]));
                let r_new = read_granularity(&new, mid, slope, |v| f64::from(v[1]));
                println!(
                    "{name} push={push} softness={softness} dpi={dpi} size={size_mul}: old={r_old:.3} new={r_new:.3} ratio={:.4}",
                    r_new / r_old
                );
            }
        }
    }

    #[test]
    #[ignore = "manual normalized-kernel shape-prior experiment"]
    fn shape_prior_experiment_report() {
        println!(
            "kind,stock,push,candidate,tone,density,reading_48,ratio_20_48,ratio_100_48,lag_x1,lag_y1,lag_x2,lag_y2,skew,kurt,target_lag_x1,target_lag_y1,target_lag_x2,target_lag_y2"
        );
        for (name, profile, pushes) in [
            (
                "Ilford HP5 Plus",
                "hp5-plus-ei1600-1pass",
                &[0.0f32, -1.0, 1.5][..],
            ),
            ("CineStill BwXX", "bwxx-1pass", &[-1.0f32, -2.0][..]),
        ] {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let pitch = 36000. / f64::from(width);
            for &push in pushes {
                let (probe, probe_scan) = recipe(name, push);
                let density = rms_reference(&probe, &probe_scan).map_or(1.03, |t| t.density as f64);
                let t = ((density - 0.03) / 2.57).powf(1.45);
                let mid = (t * 65535.).round() as u16;
                let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                for (candidate, use_shape_prior) in [("baseline", false), ("shape_prior", true)] {
                    let render = |base: &Photo, p: &GrainParams, scan: &Scan| {
                        if use_shape_prior {
                            render_proof_with_shape_prior(base, p, scan, &|| false)
                                .unwrap()
                                .0
                        } else {
                            render_proof_with_spatial_axes(base, p, scan, &|| false, None, false)
                                .unwrap()
                                .0
                        }
                    };
                    let (p, mut scan) = recipe(name, push);
                    scan.layered = true;
                    let base = Photo::from_pixel(width, 720, Rgba([mid, mid, mid, 65535]));
                    let out = render(&base, &p, &scan);
                    let readings: Vec<f64> = [20., 48., 100.]
                        .into_iter()
                        .map(|d| {
                            aperture_granularity(&out, mid, slope, d, pitch, |v| f64::from(v[1]))
                        })
                        .collect();
                    let target = measured_lag_targets(profile, density as f32).unwrap_or([0.; 4]);
                    let (skew, kurt) = gray_moments(&out);
                    println!(
                        "aperture,{name},{push},{candidate},mid,{density:.4},{:.3},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{skew:.4},{kurt:.4},{:.4},{:.4},{:.4},{:.4}",
                        readings[1],
                        readings[0] / readings[1],
                        readings[2] / readings[1],
                        corr(&out, 1, 0, 1),
                        corr(&out, 0, 1, 1),
                        corr(&out, 2, 0, 1),
                        corr(&out, 0, 2, 1),
                        target[0],
                        target[1],
                        target[2],
                        target[3]
                    );
                    for tone in [31u8, 115, 204] {
                        let value = u16::from(tone) * 257;
                        let tf = f64::from(tone) / 255.;
                        let d = negative_density(tf as f32);
                        let slope_t = 1.45 / 2.57 * tf.powf(0.45 / 1.45);
                        let (p, mut scan) = recipe(name, push);
                        scan.layered = true;
                        let base =
                            Photo::from_pixel(width, 360, Rgba([value, value, value, 65535]));
                        let out = render(&base, &p, &scan);
                        let reading = aperture_granularity(&out, value, slope_t, 48., pitch, |v| {
                            f64::from(v[1])
                        });
                        let target = measured_lag_targets(profile, d).unwrap_or([0.; 4]);
                        let (skew, kurt) = gray_moments(&out);
                        println!(
                            "tone,{name},{push},{candidate},{tone},{d:.4},{reading:.3},,,{:.4},{:.4},{:.4},{:.4},{skew:.4},{kurt:.4},{:.4},{:.4},{:.4},{:.4}",
                            corr(&out, 1, 0, 1),
                            corr(&out, 0, 1, 1),
                            corr(&out, 2, 0, 1),
                            corr(&out, 0, 2, 1),
                            target[0],
                            target[1],
                            target[2],
                            target[3]
                        );
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "manual anisotropic spatial-prior experiment"]
    fn spatial_prior_experiment_report() {
        // Raw axes from the two single-pass profiles (0.662, 0.460 cells) and
        // axes adjusted so the synthetic three-scale mixture reproduces the
        // measured midtone pixel correlations after its per-filter 48 µm
        // calibration (HP5 0.648/0.449; BwXX 0.840/0.612).
        let raw = [0.662f32, 0.460];
        // Discrete 7x7 Gaussian axes matching the measured median lag-1
        // correlations (0.565 horizontal, 0.307 vertical) on the 6.35 µm grid.
        let discrete = [0.685f32, 0.524];
        println!(
            "kind,stock,push,candidate,tone,density,reading_10,reading_20,reading_48,reading_100,ratio_20_48,ratio_100_48,lag_x1,lag_y1,lag_x2,lag_y2,target_lag_x1,target_lag_y1,target_lag_x2,target_lag_y2,skew,kurt"
        );
        for (name, profile, pushes, fitted) in [
            (
                "Ilford HP5 Plus",
                "hp5-plus-ei1600-1pass",
                &[0.0f32, -1.0, 1.5][..],
                [0.648f32, 0.449],
            ),
            (
                "CineStill BwXX",
                "bwxx-1pass",
                &[-1.0f32, -2.0][..],
                [0.840f32, 0.612],
            ),
        ] {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let pitch = 36000. / f64::from(width);
            let relative_size = (size / 0.85).sqrt();
            let measured_width = spatial_prior_width(name, false).unwrap();
            let candidates = [
                ("three_iso", None, false),
                ("three_aniso_raw", Some(raw), false),
                ("three_aniso_fitted", Some(fitted), false),
                (
                    "single_iso",
                    Some([measured_width / relative_size; 2]),
                    true,
                ),
                (
                    "single_aniso",
                    Some([raw[0] / relative_size, raw[1] / relative_size]),
                    true,
                ),
                (
                    "single_aniso_discrete",
                    Some([discrete[0] / relative_size, discrete[1] / relative_size]),
                    true,
                ),
            ];
            for &push in pushes {
                let (probe, probe_scan) = recipe(name, push);
                let density = rms_reference(&probe, &probe_scan).map_or(1.03, |t| t.density as f64);
                let t = ((density - 0.03) / 2.57).powf(1.45);
                let mid = (t * 65535.).round() as u16;
                let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
                for (candidate, candidate_axes, single_scale) in candidates {
                    let (p, mut scan) = recipe(name, push);
                    scan.layered = true;
                    let base = Photo::from_pixel(width, 720, Rgba([mid, mid, mid, 65535]));
                    let (out, _) = render_proof_with_spatial_axes(
                        &base,
                        &p,
                        &scan,
                        &|| false,
                        candidate_axes,
                        single_scale,
                    )
                    .unwrap();
                    let mut readings = [0.; 4];
                    for (i, diameter) in [10., 20., 48., 100.].into_iter().enumerate() {
                        readings[i] =
                            aperture_granularity(&out, mid, slope, diameter, pitch, |v| {
                                f64::from(v[1])
                            });
                    }
                    let target = measured_lag_targets(profile, density as f32).unwrap_or([0.; 4]);
                    let (skew, kurt) = gray_moments(&out);
                    println!(
                        "aperture,{name},{push},{candidate},mid,{density:.4},{:.3},{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{skew:.4},{kurt:.4}",
                        readings[0],
                        readings[1],
                        readings[2],
                        readings[3],
                        readings[1] / readings[2],
                        readings[3] / readings[2],
                        corr(&out, 1, 0, 1),
                        corr(&out, 0, 1, 1),
                        corr(&out, 2, 0, 1),
                        corr(&out, 0, 2, 1),
                        target[0],
                        target[1],
                        target[2],
                        target[3]
                    );
                    for tone in [31u8, 115, 204] {
                        let (p, mut scan) = recipe(name, push);
                        scan.layered = true;
                        let value = u16::from(tone) * 257;
                        let base =
                            Photo::from_pixel(width, 360, Rgba([value, value, value, 65535]));
                        let (out, _) = render_proof_with_spatial_axes(
                            &base,
                            &p,
                            &scan,
                            &|| false,
                            candidate_axes,
                            single_scale,
                        )
                        .unwrap();
                        let d = negative_density(f32::from(tone) / 255.);
                        let target = measured_lag_targets(profile, d).unwrap_or([0.; 4]);
                        let (skew, kurt) = gray_moments(&out);
                        println!(
                            "tone,{name},{push},{candidate},{tone},{d:.4},,,,,,,{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{skew:.4},{kurt:.4}",
                            corr(&out, 1, 0, 1),
                            corr(&out, 0, 1, 1),
                            corr(&out, 2, 0, 1),
                            corr(&out, 0, 2, 1),
                            target[0],
                            target[1],
                            target[2],
                            target[3],
                        );
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "manual multi-aperture readback diagnostic"]
    fn multi_aperture_readback_report() {
        println!("stock,push,layered,diameter_um,pitch_um,width_px,reading,ratio_to_48");
        let mut names: Vec<String> = grain_models().unwrap().keys().cloned().collect();
        names.sort();
        for owned in &names {
            let name = owned.as_str();
            let push = if name == "Ilford HP5 Plus" { 2.0 } else { 0.0 };
            let model = &grain_models().unwrap()[name];
            let reversal = model.film_type.as_deref() == Some("color_rev");
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let pitch = 36000. / f64::from(width);
            let (probe, mut probe_scan) = recipe(name, push);
            probe_scan.layered = true;
            let density = rms_reference(&probe, &probe_scan).map_or(1.03, |t| t.density as f64);
            let t = ((density - 0.03) / 2.57).powf(1.45);
            let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
            let positive = if reversal { 1. - t } else { t };
            let mid = (positive * 65535.).round() as u16;
            for layered in [true, false] {
                let (p, mut scan) = recipe(name, push);
                scan.layered = layered;
                let base = Photo::from_pixel(width, 96, Rgba([mid, mid, mid, 65535]));
                let out = render(&base, &p, &scan, &|| false).unwrap();
                let mut readings = Vec::new();
                for diameter in [10., 20., 48., 100.] {
                    let g = aperture_granularity(&out, mid, slope, diameter, pitch, |v| {
                        f64::from(v[1])
                    });
                    readings.push((diameter, g));
                }
                let g48 = readings[2].1;
                for (diameter, g) in readings {
                    println!(
                        "{name},{push},{layered},{diameter},{pitch:.3},{width},{g:.3},{:.4}",
                        g / g48
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "manual clustering / squared-sample correlation diagnostic"]
    fn clustering_excess_report() {
        // For a zero-mean Gaussian field the correlation of squared samples at
        // lag r equals rho(r)^2. Compare with the rendered Layered output to see
        // whether the non-Gaussian layer shaping creates excess clustering.
        let (width, height) = (6000u32, 720u32);
        println!("stock,lag,rho,rho_squared,squared_sample_corr,excess,skew,excess_kurtosis");
        let stocks = [
            "Kodak Tri-X 400",
            "Kodak T-Max 400",
            "Ilford Delta 400",
            "Ilford HP5 Plus",
            "CineStill BwXX",
            "Kodak Portra 400",
            "Kodak Vision3 500T",
            "Kodak Ektachrome E100",
        ];
        for name in stocks {
            let (mut p, mut scan) = recipe(name, 0.);
            p.seed = 1776;
            scan.layered = true;
            let base = Photo::from_pixel(
                width,
                height,
                Rgba([119 * 257, 119 * 257, 119 * 257, 65535]),
            );
            let out = render(&base, &p, &scan, &|| false).unwrap();
            let w = width as usize;
            let h = height as usize;
            let n = (w * h) as f64;
            let mut z = vec![0f64; w * h];
            for (i, px) in out.pixels().enumerate() {
                z[i] = f64::from(px[1]) - f64::from(119u16 * 257);
            }
            let mean = z.iter().sum::<f64>() / n;
            for v in &mut z {
                *v -= mean;
            }
            let var = z.iter().map(|v| v * v).sum::<f64>() / n;
            let sd = var.sqrt();
            let skew = z.iter().map(|v| (v / sd).powi(3)).sum::<f64>() / n;
            let kurt = z.iter().map(|v| (v / sd).powi(4)).sum::<f64>() / n - 3.;
            let z2: Vec<f64> = z.iter().map(|v| v * v / var - 1.0).collect();
            // Standardize the squared sample so corr(z^2_i, z^2_j) equals rho^2
            // for a zero-mean Gaussian field.
            let var_z2 = z2.iter().map(|v| v * v).sum::<f64>() / n;
            for (label, dx, dy) in [
                ("x1", 1usize, 0usize),
                ("x2", 2, 0),
                ("y1", 0, 1),
                ("y2", 0, 2),
            ] {
                let mut sxy = 0.;
                let mut s22 = 0.;
                let mut count = 0.;
                for y in dy..h {
                    for x in dx..w {
                        let a = y * w + x;
                        let b = (y - dy) * w + (x - dx);
                        sxy += z[a] * z[b];
                        s22 += z2[a] * z2[b];
                        count += 1.;
                    }
                }
                let rho = sxy / count / var;
                let corr22 = s22 / count / var_z2;
                println!(
                    "{name},{label},{rho:.4},{:.4},{corr22:.4},{:.4},{skew:.4},{kurt:.4}",
                    rho * rho,
                    corr22 - rho * rho
                );
            }
        }
    }

    #[test]
    #[ignore = "manual dense neutral-ramp clipping / mean-shift diagnostic"]
    fn dense_ramp_report() {
        println!("stock,tone,mean_shift_g,sd_g,clip_lo,clip_hi,skew_g,kurt_g,headroom");
        let stocks = [
            "Kodak Tri-X 400",
            "Ilford HP5 Plus",
            "CineStill BwXX",
            "Kodak Portra 400",
            "Kodak Vision3 500T",
            "Kodak Ektachrome E100",
        ];
        let tones = [
            0u8, 8, 16, 24, 32, 48, 64, 96, 128, 160, 192, 224, 236, 244, 250, 254, 255,
        ];
        for name in stocks {
            let model = &grain_models().unwrap()[name];
            let size = model.grain_size_um.as_ref().unwrap().mean;
            let width = (36000. / (6.35 * (size / 0.85).sqrt())).floor() as u32;
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            for tone in tones {
                let v = u16::from(tone) * 257;
                let base = Photo::from_pixel(width, 96, Rgba([v, v, v, 65535]));
                let (out, _) = render_proof(&base, &p, &scan, &|| false).unwrap();
                let n = (width as f64) * 96.;
                let (mut sum, mut sq, mut m3, mut m4) = (0., 0., 0., 0.);
                let (mut lo, mut hi) = (0u64, 0u64);
                for px in out.pixels() {
                    let x = (f64::from(px[1]) - f64::from(v)) / 257.;
                    sum += x;
                    sq += x * x;
                    if px[1] == 0 {
                        lo += 1;
                    }
                    if px[1] == 65535 {
                        hi += 1;
                    }
                }
                let mean = sum / n;
                let var = (sq / n - mean * mean).max(0.);
                let sd = var.sqrt();
                for px in out.pixels() {
                    let x = (f64::from(px[1]) - f64::from(v)) / 257. - mean;
                    if sd > 0. {
                        m3 += (x / sd).powi(3);
                        m4 += (x / sd).powi(4);
                    }
                }
                let skew = if sd > 0. { m3 / n } else { 0. };
                let kurt = if sd > 0. { m4 / n - 3. } else { 0. };
                let t = f64::from(tone) / 255.;
                let headroom = (t.min(1. - t) * 12.).clamp(0., 1.);
                println!(
                    "{name},{tone},{mean:+.4},{sd:.4},{:.6},{:.6},{skew:+.4},{kurt:+.4},{headroom:.3}",
                    lo as f64 / n,
                    hi as f64 / n
                );
            }
        }
    }

    #[test]
    #[ignore = "manual CineStill 800T branch / 800T-vs-500T diagnostic"]
    fn cinestill_800t_branch_report() {
        // 1. Analytic ingredients: Cs41 chart fill vs default fill, and the
        // gamma_ratio_at multiplier that the dye path bypasses in RMS mode.
        let cs = layers::chart("CineStill 800T").unwrap();
        let toe = cs.density(0.);
        let anchor = srgb(0.18);
        println!(
            "ingredient,tone,d_model,fill_default,fill_cs_r,fill_cs_g,fill_cs_b,cs_density_r,cs_density_g,cs_density_b,q_r,q_g,q_b"
        );
        for v in [31u16, 115, 204] {
            let tone = f32::from(v) / 255.;
            let d = negative_density(tone);
            let dens = cs.density(tone);
            let fill: [f32; 3] =
                std::array::from_fn(|ch| 1. - (-((dens[ch] - toe[ch]).max(0.) / 0.7)).exp2());
            let q = cs.gamma_ratio_at(tone, anchor);
            println!(
                "cs41,{v},{d:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                tone.powf(1. / 1.45),
                fill[0],
                fill[1],
                fill[2],
                dens[0],
                dens[1],
                dens[2],
                q[0],
                q[1],
                q[2]
            );
        }
        // 2. 800T vs 500T renders on flat patches with halo disabled.
        println!("render,mode,stock,patch,sd_r,sd_g,sd_b,ratio_r_over_g,ratio_b_over_g,corr_rg,corr_rb,corr_gb");
        let patches = [
            ("neutral", 115u16, 115, 115),
            ("red", 204, 64, 48),
            ("green", 80, 180, 80),
            ("blue", 64, 96, 204),
            ("skin", 200, 150, 120),
            ("sky", 120, 160, 204),
        ];
        for rms in [true, false] {
            for stock in ["CineStill 800T", "Kodak Vision3 500T"] {
                for (label, r, g, b) in patches {
                    let base =
                        Photo::from_pixel(1200, 96, Rgba([r * 257, g * 257, b * 257, 65535]));
                    let (p, mut scan) = recipe(stock, 0.);
                    scan.layered = true;
                    scan.rms_reference = rms;
                    scan.halo = 0.;
                    let out = render(&base, &p, &scan, &|| false).unwrap();
                    let sds: [f64; 3] = std::array::from_fn(|ch| stats(&out, ch).1 / 257.);
                    println!(
                        "render,{},{stock},{label},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                        if rms { "rms" } else { "relative" },
                        sds[0],
                        sds[1],
                        sds[2],
                        sds[0] / sds[1],
                        sds[2] / sds[1],
                        channel_corr(&out, 0, 0, 0, 1),
                        channel_corr(&out, 0, 0, 0, 2),
                        channel_corr(&out, 0, 0, 1, 2)
                    );
                }
            }
        }
    }

    #[test]
    fn evidence_rows_describe_the_active_sources_for_every_stock() {
        let base = gray(64, 32);
        let properties = [
            "Film",
            "Strength",
            "Texture",
            "Tone",
            "Colour",
            "Development",
            "Halation",
            "Size",
            "Uncertainty",
        ];
        for name in grain_models().unwrap().keys() {
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(info.evidence.len(), properties.len(), "{name}");
            for prop in properties {
                let row = info
                    .evidence
                    .iter()
                    .find(|e| e.property == prop)
                    .unwrap_or_else(|| panic!("{name}: missing {prop}"));
                assert!(
                    !row.source.is_empty() && !row.detail.is_empty() && !row.evidence.is_empty(),
                    "{name} {prop}"
                );
            }
        }
        let row = |name: &str, push: f32, layered: bool, rms: bool, property: &str| {
            let (p, mut scan) = recipe(name, push);
            scan.layered = layered;
            scan.rms_reference = rms;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            info.evidence
                .iter()
                .find(|e| e.property == property)
                .unwrap_or_else(|| panic!("{name} {property}"))
                .clone()
        };
        // HP5: measured profile at +2, relative estimate + extra curve elsewhere.
        let hp5 = row("Ilford HP5 Plus", 2., true, true, "Strength");
        assert!(hp5.source.contains("Measured scan profile") && hp5.evidence == "measured");
        assert_eq!(
            row("Ilford HP5 Plus", 2., true, true, "Tone").source,
            "Measured density bins"
        );
        assert!(row("Ilford HP5 Plus", 2., true, true, "Development")
            .source
            .contains("Measured profile fixed"));
        assert!(row("Ilford HP5 Plus", 0., true, true, "Strength")
            .source
            .contains("Relative stock scale"));
        assert!(row("Ilford HP5 Plus", 0., true, true, "Tone")
            .source
            .contains("HP5 Plus ILFOTEC HC"));
        // BwXX: interpolated 0–2, derived parent RMS + class fallback below 0.
        let bw = row("CineStill BwXX", 0.5, true, true, "Strength");
        assert!(bw.source.contains("Interpolated scan profile") && bw.evidence == "interpolated");
        assert!(row("CineStill BwXX", -1., true, true, "Strength")
            .source
            .contains("Double-X 5222 datasheet"));
        assert_eq!(
            row("CineStill BwXX", -1., true, true, "Tone").source,
            "Class H&D slope fallback"
        );
        assert!(row("CineStill BwXX", -1., true, true, "Texture")
            .source
            .contains("normalized scan-kernel shape prior"));
        // Portra 800: PGI relative strength + push curves for tone.
        assert!(row("Kodak Portra 800", 2., true, true, "Tone")
            .source
            .contains("E-4040 Push 1/2"));
        assert!(row("Kodak Portra 800", 0., true, true, "Strength")
            .source
            .contains("Print Grain Index"));
        // CineStill 800T: Cs41 indexes density/local slope in RMS mode; the
        // granularity/dye table stays the labelled VISION3 500T ECN-2 proxy.
        let tone = row("CineStill 800T", 0., true, true, "Tone");
        assert!(tone.source.contains("Cs41") && tone.source.contains("proxy"));
        assert!(tone.detail.contains("density") && tone.detail.contains("bounded"));
        assert!(row("CineStill 800T", 0., true, false, "Tone")
            .source
            .contains("Relative mode"));
        assert!(row("CineStill 800T", 0., true, true, "Colour")
            .source
            .contains("ECN-2 proxy"));
        // E100: curve + 5294 sibling proxy note.
        let e100 = row("Kodak Ektachrome E100", 0., true, true, "Tone");
        assert!(e100.source.contains("E100") && e100.detail.contains("5294"));
        // Tri-X: datasheet RMS anchor + vector curve.
        assert!(row("Kodak Tri-X 400", 0., true, true, "Strength")
            .source
            .contains("48 µm diffuse RMS"));
        assert!(row("Kodak Tri-X 400", 0., true, true, "Tone")
            .source
            .contains("Tri-X 400 D-76"));
        // Classic drops curves and uses a flat tone mapping.
        assert_eq!(
            row("Kodak Tri-X 400", 0., false, true, "Tone").source,
            "Flat density mapping"
        );
        assert_eq!(
            row("Ilford HP5 Plus", 0., false, true, "Texture").source,
            "Modelled single scale"
        );
        // Film row carries the catalogue granularity with units.
        let film = row("Kodak Ektachrome E100", 0., true, true, "Film");
        assert!(film.detail.contains("RMS 8 diffuse"));
        assert!(film.detail.contains("48 µm aperture"));
        assert!(film.detail.contains("gross D=1"));
    }

    #[test]
    fn neutral_strength_measurement_matches_scale_and_separates_chroma() {
        let (width, height) = (4096u32, 96u32);
        for name in ["Kodak Portra 400", "Ilford HP5 Plus"] {
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            let full = measure_neutral_strength(width, height, &p, &scan, &|| false).unwrap();
            assert!(full.sigma > 0.05, "{name} sigma {}", full.sigma);
            assert!(full.clipped < 0.001, "{name} clipped {}", full.clipped);
            if name == "Ilford HP5 Plus" {
                assert!(full.chroma < 1e-4, "B&W chroma {}", full.chroma);
            } else {
                assert!(full.chroma > 0.005, "colour chroma {}", full.chroma);
            }
            // Halving the strength scale halves the measured residual amplitude.
            let mid = u16::from(STRENGTH_TONE_SRGB) * 257;
            let base = Photo::from_pixel(width, height, Rgba([mid, mid, mid, 65535]));
            let full_out = render(&base, &p, &scan, &|| false).unwrap();
            let half_out = render_proof_scaled(&base, &p, &scan, &|| false, 0.5)
                .unwrap()
                .0;
            let ratio = stats(&half_out, 1).1 / stats(&full_out, 1).1;
            assert!((ratio - 0.5).abs() < 0.01, "{name} ratio {ratio}");
        }
        // 0.25x and 2x stay finite and monotonic on a colour negative.
        let (p, mut scan) = recipe("Kodak Portra 400", 0.);
        scan.layered = true;
        let a = measure_neutral_strength(width, height, &p, &scan, &|| false).unwrap();
        let mid = u16::from(STRENGTH_TONE_SRGB) * 257;
        let base = Photo::from_pixel(width, height, Rgba([mid, mid, mid, 65535]));
        let low = render_proof_scaled(&base, &p, &scan, &|| false, 0.25)
            .unwrap()
            .0;
        let high = render_proof_scaled(&base, &p, &scan, &|| false, 2.0)
            .unwrap()
            .0;
        assert!(stats(&low, 1).1 < stats(&high, 1).1 * 0.2);
        assert!(a.sigma > 0.);
    }

    #[test]
    fn neutral_strength_patch_matches_full_frame_24mp() {
        let (width, height) = (6000u32, 4000u32);
        for name in ["Kodak Portra 400", "Ilford HP5 Plus"] {
            let (p, mut scan) = recipe(name, 0.);
            scan.layered = true;
            let start = std::time::Instant::now();
            let patch = measure_neutral_strength(width, height, &p, &scan, &|| false).unwrap();
            let patch_ms = start.elapsed().as_millis();
            let mid = u16::from(STRENGTH_TONE_SRGB) * 257;
            let base = Photo::from_pixel(width, height, Rgba([mid, mid, mid, 65535]));
            let start = std::time::Instant::now();
            let (out, _) = render_proof(&base, &p, &scan, &|| false).unwrap();
            let full_ms = start.elapsed().as_millis();
            let n = (f64::from(width) * f64::from(height)).max(1.0);
            let (mut sum_y, mut sq_y) = (0f64, 0f64);
            let (mut sum_a, mut sq_a, mut sum_b, mut sq_b) = (0f64, 0f64, 0f64, 0f64);
            for px in out.pixels() {
                let r = f64::from(px[0]) - 257.0 * f64::from(STRENGTH_TONE_SRGB);
                let g = f64::from(px[1]) - 257.0 * f64::from(STRENGTH_TONE_SRGB);
                let b = f64::from(px[2]) - 257.0 * f64::from(STRENGTH_TONE_SRGB);
                let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                sum_y += y;
                sq_y += y * y;
                let a = r - g;
                let c = b - g;
                sum_a += a;
                sq_a += a * a;
                sum_b += c;
                sq_b += c * c;
            }
            let full_sigma = ((sq_y / n - (sum_y / n).powi(2)).max(0.)).sqrt() / 257.;
            let var_a = (sq_a / n - (sum_a / n).powi(2)).max(0.);
            let var_b = (sq_b / n - (sum_b / n).powi(2)).max(0.);
            let full_chroma = ((var_a + var_b) * 0.5).sqrt() / 257.;
            println!(
                "{name}: full sigma {full_sigma:.5} chroma {full_chroma:.5} ({full_ms} ms); patch sigma {:.5} chroma {:.5} ({patch_ms} ms)",
                patch.sigma, patch.chroma
            );
            assert!((f64::from(patch.sigma) - full_sigma).abs() / full_sigma < 0.02);
            if full_chroma > 1e-4 {
                assert!((f64::from(patch.chroma) - full_chroma).abs() / full_chroma < 0.05);
            }
        }
    }
}
