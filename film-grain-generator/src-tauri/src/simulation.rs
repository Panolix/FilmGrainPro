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

#[derive(Deserialize)]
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
                None | Some("D-76" | "XTOL" | "Rodinal")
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

// Catalogue coverage, including conditions that are inactive in this proof.
pub(super) fn coverage(name: &str, model: &GrainModel) -> Vec<(&'static str, &'static str)> {
    let bw = model.film_type.as_deref() == Some("bw_neg");
    let dye = dye_profile(name).is_some();
    let spatial = match name {
        "Ilford HP5 Plus" => {
            "Measured scan spectra at EI 1600 only. Other settings use measured spatial-width prior with estimated amplitude."
        }
        "CineStill BwXX" => {
            "Measured Double-X spectra at EI 250 and 1000. Other settings use measured spatial-width prior with estimated amplitude."
        }
        _ => "Estimated size and clustering. No stock-specific scan spectrum.",
    };
    let tone = if layers::chart(name).is_some() {
        "Kodak C-41 curves guide layer balance and estimated grain response. PGI sets relative strength."
    } else if dye && h1_stock(name) != name {
        "VISION3 ECN-2 proxy. C-41 response unmeasured."
    } else if dye {
        "Digitized ECN-2 RGB granularity curves."
    } else if bw && matches!(name, "Ilford HP5 Plus" | "CineStill BwXX") {
        "Density bins at the measured scan settings. Otherwise modelled."
    } else if model.film_type.as_deref() == Some("color_rev") {
        "Modelled reversal: fine highlights, coarser shadows and reduced variation near maximum density."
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

#[derive(Serialize)]
pub(super) struct Provenance {
    strength: String,
    texture: &'static str,
    colour: &'static str,
    conditions: String,
}

// Describe the inputs actually selected for this proof, separately from the
// stock catalogue (which can include measurements at other settings).
fn provenance(
    p: &GrainParams,
    model: &GrainModel,
    profile: Option<&str>,
    target: Option<&RmsReference>,
    dye_table: Option<&[DyePoint]>,
    clouds: bool,
) -> Provenance {
    if let Some(id) = profile {
        let (source, scan) = match id {
            "hp5-plus-ei1600-1pass" => ("HP5 Plus EI 1600 (+2)", "114 frames, single pass"),
            "bwxx-1pass" => ("Double-X EI 250", "124 frames, single pass"),
            "bwxx-push2" => (
                "Double-X EI 1000 (+2)",
                "37 frames, three passes. Push and scanner softness cannot be separated",
            ),
            _ => unreachable!("unknown compiled scan profile"),
        };
        return Provenance {
            strength: format!("Measured · {source}"),
            texture: "Fitted to measured scan spectra",
            colour: "Neutral grain",
            conditions: format!("4000 dpi · {scan}. Developer unspecified."),
        };
    }

    let name = p.film_stock.as_str();
    let grain = model.graininess.as_ref();
    let (strength, mut conditions) = if resolve_h1_curve(name).is_some() {
        let parent = h1_stock(name);
        let reference = if parent == name {
            "ECN-2 · digitized Kodak curves.".into()
        } else {
            format!("{parent} ECN-2 proxy. C-41 results may differ.")
        };
        let basis = if dye_table.is_some() {
            "48 µm RGB RMS curves"
        } else {
            "Relative RGB curve ratios"
        };
        (basis.into(), reference)
    } else if let Some(r) = target {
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
        let scale = if grain.and_then(|g| g.metric.as_deref()) == Some("pgi") {
            "Relative · Print Grain Index"
        } else {
            "Relative stock scale"
        };
        let response = if layers::chart(name).is_some() {
            "Kodak C-41 curves available for layered texture. Grain response estimated."
        } else {
            "Modelled tone response."
        };
        (scale.into(), response.into())
    };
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
        if spatial_prior_width(name, profile.is_some()).is_some() {
            conditions.push_str(
                " Spatial width prior from measured scan profile; amplitude and development estimated.",
            );
        }
    }
    if matches!(model.film_type.as_deref(), Some("bw_neg" | "color_neg"))
        && layers::chart(name).is_none()
        && resolve_h1_curve(name).is_none()
    {
        conditions.push_str(" No digitized H&D curve; class-level tone slope estimated.");
    }
    Provenance {
        strength,
        texture: if clouds {
            "Modelled dye clouds and clusters"
        } else {
            "Modelled single scale"
        },
        colour: if dye_table.is_some() {
            "Calculated dye overlap"
        } else if model.film_type.as_deref() == Some("bw_neg") {
            "Neutral grain"
        } else {
            "Assumed RGB correlation (0.64)"
        },
        conditions,
    }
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
    fn new(base: &Photo, h: &HalationModel, scan: &Scan) -> Option<Self> {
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
        let sigma = (h.radius_um.unwrap_or(120.) / (pixel_pitch(w, height) * shrink)).max(0.4);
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
    let values = ["D-76", "XTOL", "Rodinal"]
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
    // Colour-negative range 3.4 is fitted against the six digitized Kodak C-41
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
    if !scan.rms_reference || profile_id(p).is_some() || resolve_h1_curve(&p.film_stock).is_some() {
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
    let radius = 24. / pitch;
    let reach = radius.ceil() as i32;
    let side = 2 * reach as usize + SIDE;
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
            for (i, tap) in taps.iter().enumerate() {
                combined[offset + i / SIDE * side + i % SIDE] += *tap * hits as f32;
            }
        }
    }
    combined.iter().map(|v| v * v).sum::<f32>().sqrt() / area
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

#[allow(clippy::uninit_vec)]
fn resize_uninit(buffer: &mut Vec<f32>, len: usize) {
    buffer.clear();
    buffer.reserve(len);
    // SAFETY: every call site writes all `len` elements of the active region
    // before reading them (noise is filled by fill_noise_planar, horizontal
    // and field planes by their convolution passes).
    unsafe { buffer.set_len(len) };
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
        field.clear();
        field.reserve(field_len);
        if terms.is_empty() {
            field.resize(field_len, 0.);
        }
        // SAFETY: non-empty terms write every field element in their first
        // vertical pass before anything reads the buffer.
        #[allow(clippy::uninit_vec)]
        unsafe {
            field.set_len(field_len)
        };
        FIELD_SCRATCH.with(|scratch| {
            let scratch = &mut *scratch.borrow_mut();
            resize_uninit(&mut scratch.noise, noise_len);
            let stride = fill_noise_planar::<C>(&mut scratch.noise, width, y, rows, radius, seed);
            resize_uninit(&mut scratch.horizontal, horizontal_len);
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
        Self { radius, kernels }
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
        let (noise, stride) = pixel_noise(width, y, rows, radius, seed);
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

pub(super) fn render_proof(
    base: &Photo,
    p: &GrainParams,
    scan: &Scan,
    cancel: &(impl Fn() -> bool + Sync),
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
    let profile = profile_id.map(|id| &profiles()[id]);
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
    let pixel_pitch = pixel_pitch(w, h);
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
    let gain =
        p.contrast / 100. * (p.grain_density as f32 / 1000.).sqrt() * push_gain * age.grain_boost;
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
    let layers = (scan.layered && profile.is_none()).then(|| {
        layers::Model::new(
            &fallback,
            stock,
            &p.film_stock,
            layers::ModelOptions {
                clouds,
                reversal,
                family: model.morphology.as_ref().and_then(|m| m.family.as_deref()),
                size_sigma: model.grain_size_um.as_ref().and_then(|s| s.sigma),
                spatial_width: spatial_prior_width(&p.film_stock, profile.is_some()),
                reference_pitch: (target.is_some() || dye_table.is_some())
                    .then_some(reference_pitch),
            },
            prepare,
        )
    });
    let fallback_gain = if layers.is_some() {
        calibration
    } else {
        calibration * prepare(&mut fallback)
    };
    let chart = layers.as_ref().and_then(|_| layers::chart(&p.film_stock));
    let slide_anchor = target.as_ref().map_or(1., |r| r.density) - negative_density(0.);
    let class_anchor = target
        .as_ref()
        .map(|r| r.density)
        .or_else(|| study_default(&p.film_stock, model).map(|_| developer_study().optical_density))
        .or_else(|| model_rms_density(&p.film_stock, model))
        .unwrap_or_else(|| negative_density(srgb(0.18)));
    let table: Vec<_> = (0..=1024)
        .map(|i| {
            let tone = i as f32 / 1024.;
            let t = if reversal { 1. - tone } else { tone };
            let d = negative_density(t);
            let mut response = if let Some(bins) = &bins {
                empirical(bins, d)
            } else {
                let mut r = fallback.clone();
                if let Some(points) = dye_table {
                    r.colour = dye_mix(points, d - negative_density(0.));
                    r.amplitude = [fallback_gain; 3];
                } else {
                    r.amplitude = relative_amplitude(model, stock, &p.film_stock, d)
                        .map(|v| v * fallback_gain);
                    if let Some(chart) = chart {
                        // Mean H&D slope is only a proxy. Blend equal variances
                        // with the baseline and scale the whole output row.
                        for (a, ratio) in r.amplitude.iter_mut().zip(chart.gamma_ratio(tone)) {
                            *a *= ((1. + ratio * ratio) * 0.5).sqrt();
                        }
                    } else if reversal && layers.is_some() {
                        // Estimated finite dye supply. Replace generic visibility,
                        // retaining the stock's gross/net reference point.
                        let net = d - negative_density(0.);
                        let variance = |x: f32| x * (1. - 0.7 * (x / 2.57).powi(2));
                        let factor = (variance(net) / variance(slide_anchor)).sqrt();
                        r.amplitude = fallback.amplitude.map(|a| a * fallback_gain * factor);
                    } else if layers.is_some()
                        && dye_table.is_none()
                        && resolve_h1_curve(&p.film_stock).is_none()
                    {
                        // No digitized curve for this negative: use the class
                        // H&D slope estimate, equal-variance blended and
                        // normalized at the stock reference density.
                        let ratio = class_hd_ratio(
                            model.film_type.as_deref().unwrap_or(""),
                            d,
                            class_anchor,
                        );
                        let blend = ((1. + ratio * ratio) * 0.5).sqrt();
                        for a in &mut r.amplitude {
                            *a *= blend;
                        }
                    }
                    for (ch, row) in r.colour.iter_mut().enumerate() {
                        row[0] = COMMON;
                        row[ch + 1] = INDEPENDENT;
                    }
                }
                r
            };
            // First-order density residual -> positive. The derivative preserves
            // the original mean away from clipping; ease off at both endpoints.
            let slope = 1.45 / 2.57 * t.powf(0.45 / 1.45);
            let headroom = (tone.min(1. - tone) * 12.).clamp(0., 1.);
            for a in &mut response.amplitude {
                *a *= gain * slope * headroom * if reversal { -1. } else { 1. };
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
        .and_then(|h| Glow::new(base, h, scan));
    let reflection = halo
        .filter(|_| scan.layered)
        .and_then(|h| halation::Reflection::new(base, h, scan, cancel));
    if cancel() {
        return Err("Generation superseded".into());
    }
    let mut result = Photo::new(w, h);
    let width = w as usize;
    // Measured scan profiles have density-dependent spectra: when the output
    // is finer than the 4000 dpi cell, synthesize each tone with its own
    // stationary pixel-grid kernel instead of bilinearly blending lattice noise.
    let profile_kernels = (layers.is_none() && profile.is_some() && step < 1.)
        .then(|| ProfileKernels::new(&table, step, width));
    // Non-profile Classic keeps one constant 7 × 7 kernel per tone, so it can
    // use the same stationary pixel-grid sampler without a tone table.
    let classic_kernel =
        (layers.is_none() && profile.is_none() && step < 1.).then(|| table[0].clone());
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
            layers
                .as_ref()
                .and_then(|m| gpu::render_fields::<1>(m.filters(), step, width, h as usize, p.seed))
        })
        .flatten();
    let gpu_color = (gpu_eligible && color)
        .then(|| {
            layers
                .as_ref()
                .and_then(|m| gpu::render_fields::<4>(m.filters(), step, width, h as usize, p.seed))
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
                for ch in 0..3 {
                    let veil = 1. - age.warm_shift * [0.1, 0.22, 0.4][ch];
                    let value =
                        positive[ch] + (veil - positive[ch]) * age.fog_density * 0.6 + delta[ch];
                    out[ch] = (value.clamp(0., 1.) * 65535.).round() as u16;
                }
                out[3] = src[3];
            }
            Ok(())
        })?;
    let mut info = provenance(p, model, profile_id, target.as_ref(), dye_table, clouds);
    if layers.is_some() {
        info.texture = if clouds {
            "Modelled layers · dye clouds and clusters"
        } else if color {
            "Modelled layers · one scale per layer"
        } else {
            "Modelled fine, medium and coarse silver grain"
        };
        if halo.is_some() {
            info.conditions
                .push_str(" Estimated color-dependent halation.");
        }
        if color && dye_table.is_none() {
            info.colour = "Estimated RGB mixing and channel textures";
        }
    }
    Ok((result, info))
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
        assert_eq!(count, 36);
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

    #[test]
    fn layered_vision3_retains_aperture_strength_and_distinguishes_colour_texture() {
        let tone = (1.0f64 / 2.57).powf(1.45);
        let mid = (65535. * tone).round() as u16;
        let slope = 1.45 / 2.57 * tone.powf(0.45 / 1.45);
        for (name, expected) in [
            ("Kodak Vision3 50D", [4.56, 4.36, 8.24]),
            ("Kodak Vision3 250D", [5.8, 5.97, 13.42]),
            ("Kodak Vision3 500T", [6.19, 7.03, 19.07]),
        ] {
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
            let rms: [f64; 3] =
                std::array::from_fn(|ch| read_granularity(&out, mid, slope, |v| v[ch] as f64));
            let spatial = [0, 1, 2].map(|ch| channel_corr(&out, 1, 0, ch, ch));
            println!("{name} layered · RMS {rms:.3?} / expected {expected:?}; adjacent RGB {spatial:.3?}");
            for (a, b) in rms.into_iter().zip(expected) {
                assert!((a / b - 1.).abs() < 0.04, "{name}");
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
        // net D=1. The other channels need not reach that density there.
        let tone = (1.0f64 / 2.57).powf(1.45);
        let mid = (65535. * tone).round() as u16;
        let slope = 1.45 / 2.57 * tone.powf(0.45 / 1.45);
        for (name, target) in [
            ("Kodak Vision3 50D", [4.56, 4.36, 8.24]),
            ("Kodak Vision3 250D", [5.8, 5.97, 13.42]),
            ("Kodak Vision3 500T", [6.19, 7.03, 19.07]),
        ] {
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
                read_granularity(&result, mid, slope, |pixel| pixel[ch] as f64)
            });
            // Predicted from the digitized dye curves. This checks the renderer,
            // not the agreement of the prediction with physical scans.
            let predicted = match name {
                "Kodak Vision3 50D" => [0.248, 0.201, 0.108],
                "Kodak Vision3 250D" => [0.229, 0.223, 0.031],
                _ => [0.216, 0.378, 0.015],
            };
            let correlations =
                [(0, 1), (1, 2), (0, 2)].map(|(a, b)| channel_corr(&result, 0, 0, a, b));
            println!(
                "{name} RGB RMS: {observed:.3?}, target {target:?}, RG/GB/RB={correlations:.3?}"
            );
            for (actual, expected) in correlations.into_iter().zip(predicted) {
                assert!(
                    (actual - expected).abs() < 0.015,
                    "{name}: {actual} vs {expected}"
                );
            }
            for (ch, v) in observed.iter().enumerate() {
                assert!((v / target[ch] - 1.).abs() < 0.04);
                assert!((stats(&result, ch).0 - mid as f64).abs() < 22.);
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
            ("CineStill BwXX", 1., true),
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
        assert!(profile_id(&recipe("CineStill BwXX", 1.).0).is_none());
        assert!(profile_id(&recipe("Ilford HP5 Plus", 1.5).0).is_none());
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
                family: model.morphology.as_ref().and_then(|m| m.family.as_deref()),
                size_sigma: model.grain_size_um.as_ref().and_then(|s| s.sigma),
                spatial_width: spatial_prior_width(name, profile_id(&p).is_some()),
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
        assert!(tmax_info
            .conditions
            .contains("No digitized H&D curve; class-level tone slope estimated."));
        assert!(delta_info
            .conditions
            .contains("No digitized H&D curve; class-level tone slope estimated."));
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
        let Some(fields) = gpu::render_fields::<1>(&filters, step, width, height, seed) else {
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
        let Some(color_fields) = gpu::render_fields::<4>(&filters, step, w4, h4, seed) else {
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
        for (name, push, measured, detail) in [
            ("CineStill BwXX", 0., true, "Double-X EI 250"),
            ("CineStill BwXX", 2., true, "Double-X EI 1000 (+2)"),
            ("Ilford HP5 Plus", 2., true, "HP5 Plus EI 1600 (+2)"),
            (
                "CineStill BwXX",
                0.5,
                false,
                "Derived from Double-X in D-96",
            ),
            (
                "CineStill BwXX",
                1.5,
                false,
                "Derived from Double-X in D-96",
            ),
            ("Ilford HP5 Plus", 0., false, "Relative stock scale"),
            (
                "Ilford HP5 Plus",
                1.5,
                false,
                "Modelled development: +1.5 stops",
            ),
        ] {
            let (p, mut scan) = recipe(name, push);
            scan.layered = true;
            let (_, info) = render_proof(&base, &p, &scan, &|| false).unwrap();
            assert_eq!(
                info.strength.contains("Measured"),
                measured,
                "{name} {push}: {}",
                info.strength
            );
            assert!(
                info.strength.contains(detail) || info.conditions.contains(detail),
                "{name} {push}: {detail} not in {:?} / {:?}",
                info.strength,
                info.conditions
            );
            if measured {
                assert!(info.texture.contains("Fitted to measured scan spectra"));
                assert!(!info.conditions.contains("No scan profile"));
            } else {
                assert!(info
                    .texture
                    .contains("Modelled fine, medium and coarse silver grain"));
                assert!(info
                    .conditions
                    .contains("No scan profile at this setting; estimated response."));
                assert!(info
                    .conditions
                    .contains("Spatial width prior from measured scan profile; amplitude and development estimated."));
            }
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
            halation::Reflection::new(&base, film, &scan, &|| false)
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
}
