use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

use super::normalize_shape_key;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct FilmStock {
    pub(super) basic_info: BasicInfo,
    pub(super) grain_structure: GrainStructure,
    pub(super) size_metrics: SizeMetrics,
    pub(super) visual_properties: VisualProperties,
    pub(super) color_properties: ColorProperties,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct BasicInfo {
    pub(super) name: String,
    pub(super) iso: u32,
    /// "bw" or "color" for the renderer.
    pub(super) film_type: String,
    /// Sourced emulsion class from grain_model.json: bw_neg / color_neg / color_rev.
    pub(super) emulsion_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct GrainStructure {
    pub(super) shape: String,
    pub(super) clustering: String,
    #[serde(default)]
    pub(super) cluster_size: String,
    pub(super) edge_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct SizeMetrics {
    pub(super) min_size_um: f32,
    pub(super) max_size_um: f32,
    pub(super) avg_size_um: f32,
    pub(super) size_variation_coeff: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VisualProperties {
    pub(super) contrast_level: String,
    pub(super) opacity_variation: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ColorProperties {
    pub(super) primary_cast: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ColorCrossover {
    pub(super) red_to_green: f32,
    pub(super) red_to_blue: f32,
    pub(super) green_to_red: f32,
    pub(super) green_to_blue: f32,
    pub(super) blue_to_red: f32,
    pub(super) blue_to_green: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct EnhancedFilmData {
    pub(super) color_crossover: ColorCrossover,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VariationData {
    pub(super) size_variation_coeff: f32,
    pub(super) opacity_variation: f32,
}

// Sourced grain model (grain_model.json; manufacturer datasheet values where
// available, otherwise a clearly-labelled estimate).
#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct GraininessMetric {
    pub(super) metric: Option<String>,
    pub(super) value: Option<f64>,
    pub(super) scale: Option<String>,
    pub(super) aperture_um: Option<f32>,
    pub(super) at_density: Option<f32>,
    pub(super) density_basis: Option<String>,
    pub(super) confidence: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct GrainMorphology {
    pub(super) family: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct GrainSizeModel {
    pub(super) min: f32,
    pub(super) mean: f32,
    pub(super) max: f32,
    pub(super) sigma: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PushData {
    pub(super) rated: Option<u32>,
    pub(super) ei: Option<Vec<u32>>,
    pub(super) stops: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct EiRange {
    #[allow(dead_code)]
    pub(super) min: Option<u32>,
    pub(super) max: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct DevelopmentPoint {
    pub(super) stops: f32,
    pub(super) rms: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct DevelopmentSeries {
    pub(super) points: Vec<DevelopmentPoint>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct HalationModel {
    #[serde(default)]
    pub(super) enabled: bool,
    pub(super) intensity: Option<String>,
    #[allow(dead_code)]
    pub(super) color: Option<String>,
    pub(super) radius_um: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct GrainModel {
    pub(super) iso: Option<u32>,
    #[serde(rename = "type")]
    pub(super) film_type: Option<String>,
    pub(super) graininess: Option<GraininessMetric>,
    pub(super) morphology: Option<GrainMorphology>,
    pub(super) grain_size_um: Option<GrainSizeModel>,
    pub(super) push: Option<PushData>,
    pub(super) ei_range: Option<EiRange>,
    pub(super) halation: Option<HalationModel>,
    pub(super) development_series: Option<DevelopmentSeries>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct GrainModelFile {
    pub(super) films: HashMap<String, GrainModel>,
}

// Measured density-domain scan profiles (grainifier, CC BY 4.0) and vector-
// digitized datasheet granularity curves (e.g. Kodak H-1-5219t).
#[cfg(test)]
#[derive(Debug, Clone, Deserialize)]
pub(super) struct MeasuredDensityBin {
    pub(super) d_mid: f32,
    pub(super) n_sel: usize,
    pub(super) sigma_d: f32,
    pub(super) sigma_grain_common: Option<f32>,
    #[allow(dead_code)]
    pub(super) sigma_scanner_g: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PassUncertaintyRange {
    pub(super) min: f32,
    pub(super) median: f32,
    pub(super) max: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PassBlurUm {
    pub(super) x: f32,
    pub(super) y: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PassUncertainty {
    pub(super) single_pass_rolls: Option<u32>,
    pub(super) sigma_d_at_1_0: Option<PassUncertaintyRange>,
    pub(super) sigma_sqrt_area_at_1_0: Option<PassUncertaintyRange>,
    pub(super) three_pass_blur_um: Option<PassBlurUm>,
    pub(super) note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct MeasuredScanProfile {
    #[allow(dead_code)]
    pub(super) id: String,
    pub(super) stock: String,
    pub(super) exposure_index: String,
    pub(super) developer: String,
    pub(super) scanner: String,
    pub(super) dpi: f32,
    pub(super) n_frames: usize,
    pub(super) n_patches_selected: usize,
    pub(super) peak_sigma_grain_d: Option<f32>,
    #[cfg(test)]
    pub(super) median_sigma_grain_d: Option<f32>,
    #[cfg(test)]
    pub(super) density_bins: Vec<MeasuredDensityBin>,
    pub(super) license: String,
    pub(super) attribution: String,
    pub(super) note: String,
    #[serde(default)]
    pub(super) pass_uncertainty: Option<PassUncertainty>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct CurvePoint {
    pub(super) d_above_dmin: f32,
    #[allow(dead_code)]
    pub(super) log_e: f32,
    pub(super) rms: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct ChannelCurve {
    #[allow(dead_code)]
    pub(super) dmin: f32,
    pub(super) points: Vec<CurvePoint>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct DatasheetGranularityCurve {
    pub(super) source: String,
    #[allow(dead_code)]
    pub(super) process: String,
    #[allow(dead_code)]
    pub(super) note: String,
    pub(super) channels: HashMap<String, ChannelCurve>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct MeasuredProfilesFile {
    pub(super) scan_profiles: HashMap<String, MeasuredScanProfile>,
    #[allow(dead_code)]
    pub(super) reference_scan_profiles: HashMap<String, MeasuredScanProfile>,
    pub(super) datasheet_granularity_curves: HashMap<String, DatasheetGranularityCurve>,
}

pub(super) fn measured_profiles() -> Result<&'static MeasuredProfilesFile, String> {
    static CACHE: OnceLock<Result<MeasuredProfilesFile, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../measured_profiles.json"))
                .map_err(|e| format!("Failed to parse measured_profiles.json: {}", e))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

/// Interpolate a measured density-domain grain amplitude multiplier from a
/// normalized base-image luminance (0..1), returning ~1.0 at the profile median.
#[cfg(test)]
pub(super) fn density_grain_scale(profile: &MeasuredScanProfile, luma: f32) -> f32 {
    let median = profile
        .median_sigma_grain_d
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(0.0);
    if median <= 0.0 || profile.density_bins.is_empty() {
        return 1.0;
    }
    let d_target = super::simulation::negative_density(luma);
    let mut prev: Option<(f32, f32)> = None;
    let mut next: Option<(f32, f32)> = None;
    for bin in &profile.density_bins {
        let sigma = bin.sigma_grain_common.unwrap_or(bin.sigma_d);
        if !sigma.is_finite() || sigma <= 0.0 || bin.n_sel < 20 {
            continue;
        }
        if bin.d_mid <= d_target {
            prev = Some((bin.d_mid, sigma));
        } else {
            next = Some((bin.d_mid, sigma));
            break;
        }
    }
    let sigma = match (prev, next) {
        (Some((_, s0)), None) => s0,
        (None, Some((_, s1))) => s1,
        (Some((d0, s0)), Some((d1, s1))) => {
            let t = ((d_target - d0) / (d1 - d0).max(1e-5)).clamp(0.0, 1.0);
            s0 + (s1 - s0) * t
        }
        (None, None) => return 1.0,
    };
    (sigma / median).clamp(0.45, 1.55)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct FilmTint {
    pub(super) base: [u8; 3],
    pub(super) variation: [i32; 3],
}

pub(super) fn load_grain_models() -> Result<HashMap<String, GrainModel>, String> {
    let data = include_str!("../../grain_model.json");
    let parsed: GrainModelFile = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse grain_model.json: {}", e))?;
    if parsed.films.is_empty() {
        return Err("grain_model.json contains no films".to_string());
    }
    Ok(parsed.films)
}

pub(super) fn grain_models() -> Result<&'static HashMap<String, GrainModel>, String> {
    static CACHE: OnceLock<Result<HashMap<String, GrainModel>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_grain_models)
        .as_ref()
        .map_err(|e| e.clone())
}

pub(super) fn load_film_stock_data() -> Result<HashMap<String, FilmStock>, String> {
    grain_models()?;
    let json_data = include_str!("../../fixed.json");
    let stocks_json: serde_json::Value = serde_json::from_str(json_data)
        .map_err(|e| format!("Failed to parse fixed.json: {}", e))?;
    let obj = stocks_json
        .as_object()
        .ok_or_else(|| "fixed.json must contain a JSON object".to_string())?;
    let mut stocks = HashMap::new();
    for (name, stock_data) in obj {
        let stock = parse_comprehensive_film_stock(name, stock_data)
            .map_err(|e| format!("fixed.json entry '{}': {}", name, e))?;
        stocks.insert(name.clone(), stock);
    }
    if stocks.is_empty() {
        return Err("fixed.json contains no film stocks".to_string());
    }
    Ok(stocks)
}

pub(super) fn film_stocks() -> Result<&'static HashMap<String, FilmStock>, String> {
    static CACHE: OnceLock<Result<HashMap<String, FilmStock>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_film_stock_data)
        .as_ref()
        .map_err(|e| e.clone())
}

pub(super) fn load_enhanced_film_data() -> Result<HashMap<String, EnhancedFilmData>, String> {
    let enhanced_data = include_str!("../../more.json");
    serde_json::from_str(enhanced_data)
        .map_err(|e| format!("Failed to parse enhanced film data: {}", e))
}

pub(super) fn enhanced_data() -> Result<&'static HashMap<String, EnhancedFilmData>, String> {
    static CACHE: OnceLock<Result<HashMap<String, EnhancedFilmData>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_enhanced_film_data)
        .as_ref()
        .map_err(|e| e.clone())
}

pub(super) fn load_variation_data() -> Result<HashMap<String, VariationData>, String> {
    let variation_data = include_str!("../../variation.json");
    serde_json::from_str(variation_data)
        .map_err(|e| format!("Failed to parse variation data: {}", e))
}

pub(super) fn variation_data() -> Result<&'static HashMap<String, VariationData>, String> {
    static CACHE: OnceLock<Result<HashMap<String, VariationData>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_variation_data)
        .as_ref()
        .map_err(|e| e.clone())
}

// Raw JSON caches for get_film_info, which needs fields not modelled by GrainModel.
pub(super) fn fixed_json() -> Result<&'static serde_json::Value, String> {
    static CACHE: OnceLock<Result<serde_json::Value, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../fixed.json"))
                .map_err(|e| format!("Failed to parse fixed.json: {}", e))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

pub(super) fn grain_json() -> Result<&'static serde_json::Value, String> {
    static CACHE: OnceLock<Result<serde_json::Value, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../grain_model.json"))
                .map_err(|e| format!("Failed to parse grain_model.json: {}", e))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

/// Deterministic base RGB and absolute jitter ranges from color.json.
pub(super) fn film_tints() -> Result<&'static HashMap<String, FilmTint>, String> {
    static CACHE: OnceLock<Result<HashMap<String, FilmTint>, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let colors: serde_json::Value = serde_json::from_str(include_str!("../../color.json"))
                .map_err(|e| format!("Failed to parse color.json: {}", e))?;
            let obj = colors
                .as_object()
                .ok_or_else(|| "color.json must contain an object".to_string())?;
            let mut tints = HashMap::new();
            for (name, entry) in obj {
                let base = entry.get("base_grain_color");
                let base_rgb = [
                    base.and_then(|b| b.get("r"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(180) as u8,
                    base.and_then(|b| b.get("g"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(180) as u8,
                    base.and_then(|b| b.get("b"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(180) as u8,
                ];
                let variation = entry.get("color_variation");
                let var_rgb = [
                    variation
                        .and_then(|v| v.get("r"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(10) as i32,
                    variation
                        .and_then(|v| v.get("g"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(10) as i32,
                    variation
                        .and_then(|v| v.get("b"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(10) as i32,
                ];
                tints.insert(
                    name.clone(),
                    FilmTint {
                        base: base_rgb,
                        variation: [var_rgb[0].abs(), var_rgb[1].abs(), var_rgb[2].abs()],
                    },
                );
            }
            Ok(tints)
        })
        .as_ref()
        .map_err(|e| e.clone())
}

// Map a published graininess value onto a normalised 0..1 grain index.

pub(super) fn parse_comprehensive_film_stock(
    name: &str,
    data: &serde_json::Value,
) -> Result<FilmStock, String> {
    let grain_chars = data
        .get("grain_characteristics")
        .ok_or("Missing grain_characteristics")?;
    let density_dist = data
        .get("density_distribution")
        .ok_or("Missing density_distribution")?;
    let visual_props = data
        .get("visual_properties")
        .ok_or("Missing visual_properties")?;

    let size_um = grain_chars.get("size_um").ok_or("Missing size_um")?;
    let min_size = size_um
        .get("min")
        .and_then(|v| v.as_f64())
        .ok_or("Missing grain size min value in JSON")? as f32;
    let max_size = size_um
        .get("max")
        .and_then(|v| v.as_f64())
        .ok_or("Missing grain size max value in JSON")? as f32;
    let avg_size = size_um
        .get("average")
        .and_then(|v| v.as_f64())
        .ok_or("Missing grain size average value in JSON")? as f32;
    if !(min_size.is_finite() && avg_size.is_finite() && max_size.is_finite())
        || min_size <= 0.0
        || avg_size <= 0.0
        || max_size <= 0.0
    {
        return Err("Invalid grain size values in fixed.json".to_string());
    }

    let model = grain_models()?
        .get(name)
        .ok_or_else(|| format!("grain_model.json is missing entry for '{}'", name))?;
    let iso = model
        .iso
        .ok_or_else(|| format!("grain_model.json missing ISO for '{}'", name))?;
    let emulsion_type = model
        .film_type
        .clone()
        .ok_or_else(|| format!("grain_model.json missing film type for '{}'", name))?;
    let film_type = match emulsion_type.as_str() {
        "bw_neg" => "bw",
        "color_neg" | "color_rev" => "color",
        other => return Err(format!("Unknown film type '{}' for '{}'", other, name)),
    };

    let clustering = density_dist
        .get("clustering")
        .and_then(|v| v.as_str())
        .unwrap_or("moderate")
        .to_string();
    let cluster_size = density_dist
        .get("cluster_size")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if clustering == "none" {
                "single_grains".to_string()
            } else {
                "2-4_grains".to_string()
            }
        });
    let shape = grain_chars
        .get("shape")
        .and_then(|v| v.as_str())
        .unwrap_or("irregular");

    Ok(FilmStock {
        basic_info: BasicInfo {
            name: name.to_string(),
            iso,
            film_type: film_type.to_string(),
            emulsion_type,
        },
        grain_structure: GrainStructure {
            shape: normalize_shape_key(shape),
            clustering,
            cluster_size,
            edge_type: grain_chars
                .get("edge_type")
                .and_then(|v| v.as_str())
                .unwrap_or("sharp")
                .to_string(),
        },
        size_metrics: SizeMetrics {
            min_size_um: min_size,
            max_size_um: max_size,
            avg_size_um: avg_size,
            size_variation_coeff: 0.5,
        },
        visual_properties: VisualProperties {
            contrast_level: visual_props
                .get("contrast")
                .and_then(|v| v.as_str())
                .unwrap_or("medium")
                .to_string(),
            opacity_variation: visual_props
                .get("opacity_variation")
                .and_then(|v| v.as_f64())
                .filter(|v| (0.0..=1.0).contains(v))
                .unwrap_or(0.6) as f32,
        },
        color_properties: ColorProperties {
            primary_cast: visual_props
                .get("color_cast")
                .and_then(|v| v.as_str())
                .unwrap_or("neutral")
                .to_string(),
        },
    })
}
