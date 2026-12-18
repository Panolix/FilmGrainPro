// Hides the Windows console window in release builds; `tauri dev` keeps the console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose, Engine as _};
use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageFormat, ImageReader, Rgba, Rgba32FImage, RgbaImage,
};
use rand::prelude::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::OpenOptions;
use std::io::{Cursor, Write};
use std::path::{Component, Path};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::ipc::Response as IpcResponse;

const GRAIN_MAGIC: u32 = 0x4647_5031; // "FGP1"
const GRAIN_HEADER_LEN: usize = 32;
const MIN_CANVAS: u32 = 16;
const MAX_CANVAS: u32 = 2048;
const MAX_UPLOAD_BASE64_BYTES: usize = 48 * 1024 * 1024;
const MAX_IMAGE_EDGE: u32 = 16_384;
const MAX_IMAGE_PIXELS: u64 = 100_000_000;
const MAX_STORED_FRAMES: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FilmStock {
    basic_info: BasicInfo,
    grain_structure: GrainStructure,
    size_metrics: SizeMetrics,
    visual_properties: VisualProperties,
    color_properties: ColorProperties,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BasicInfo {
    name: String,
    iso: u32,
    /// "bw" or "color" for the renderer.
    film_type: String,
    /// Sourced emulsion class from grain_model.json: bw_neg / color_neg / color_rev.
    emulsion_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GrainStructure {
    shape: String,
    clustering: String,
    #[serde(default)]
    cluster_size: String,
    edge_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SizeMetrics {
    min_size_um: f32,
    max_size_um: f32,
    avg_size_um: f32,
    size_variation_coeff: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VisualProperties {
    contrast_level: String,
    opacity_variation: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ColorProperties {
    primary_cast: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ColorCrossover {
    red_to_green: f32,
    red_to_blue: f32,
    green_to_red: f32,
    green_to_blue: f32,
    blue_to_red: f32,
    blue_to_green: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EnhancedFilmData {
    color_crossover: ColorCrossover,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VariationData {
    size_variation_coeff: f32,
    opacity_variation: f32,
}

// Sourced grain model (grain_model.json; manufacturer datasheet values where
// available, otherwise a clearly-labelled estimate).
#[derive(Debug, Clone, Deserialize)]
struct GraininessMetric {
    metric: Option<String>,
    value: Option<f64>,
    scale: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct GrainMorphology {
    family: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct GrainSizeModel {
    min: f32,
    mean: f32,
    max: f32,
    sigma: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct PushData {
    rated: Option<u32>,
    ei: Option<Vec<u32>>,
    stops: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct EiRange {
    #[allow(dead_code)]
    min: Option<u32>,
    max: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
struct HalationModel {
    #[serde(default)]
    enabled: bool,
    intensity: Option<String>,
    #[allow(dead_code)]
    color: Option<String>,
    radius_um: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct GrainModel {
    iso: Option<u32>,
    #[serde(rename = "type")]
    film_type: Option<String>,
    graininess: Option<GraininessMetric>,
    morphology: Option<GrainMorphology>,
    grain_size_um: Option<GrainSizeModel>,
    push: Option<PushData>,
    ei_range: Option<EiRange>,
    halation: Option<HalationModel>,
}

#[derive(Debug, Clone, Deserialize)]
struct GrainModelFile {
    films: HashMap<String, GrainModel>,
}

#[derive(Debug, Clone, Copy)]
struct FilmTint {
    base: [u8; 3],
    variation: [i32; 3],
}

fn load_grain_models() -> Result<HashMap<String, GrainModel>, String> {
    let data = include_str!("../../grain_model.json");
    let parsed: GrainModelFile = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse grain_model.json: {}", e))?;
    if parsed.films.is_empty() {
        return Err("grain_model.json contains no films".to_string());
    }
    Ok(parsed.films)
}

fn grain_models() -> Result<&'static HashMap<String, GrainModel>, String> {
    static CACHE: OnceLock<Result<HashMap<String, GrainModel>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_grain_models)
        .as_ref()
        .map_err(|e| e.clone())
}

fn load_film_stock_data() -> Result<HashMap<String, FilmStock>, String> {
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

fn film_stocks() -> Result<&'static HashMap<String, FilmStock>, String> {
    static CACHE: OnceLock<Result<HashMap<String, FilmStock>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_film_stock_data)
        .as_ref()
        .map_err(|e| e.clone())
}

fn load_enhanced_film_data() -> Result<HashMap<String, EnhancedFilmData>, String> {
    let enhanced_data = include_str!("../../more.json");
    serde_json::from_str(enhanced_data)
        .map_err(|e| format!("Failed to parse enhanced film data: {}", e))
}

fn enhanced_data() -> Result<&'static HashMap<String, EnhancedFilmData>, String> {
    static CACHE: OnceLock<Result<HashMap<String, EnhancedFilmData>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_enhanced_film_data)
        .as_ref()
        .map_err(|e| e.clone())
}

fn load_variation_data() -> Result<HashMap<String, VariationData>, String> {
    let variation_data = include_str!("../../variation.json");
    serde_json::from_str(variation_data)
        .map_err(|e| format!("Failed to parse variation data: {}", e))
}

fn variation_data() -> Result<&'static HashMap<String, VariationData>, String> {
    static CACHE: OnceLock<Result<HashMap<String, VariationData>, String>> = OnceLock::new();
    CACHE
        .get_or_init(load_variation_data)
        .as_ref()
        .map_err(|e| e.clone())
}

// Raw JSON caches for get_film_info, which needs fields not modelled by GrainModel.
fn fixed_json() -> Result<&'static serde_json::Value, String> {
    static CACHE: OnceLock<Result<serde_json::Value, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../fixed.json"))
                .map_err(|e| format!("Failed to parse fixed.json: {}", e))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

fn grain_json() -> Result<&'static serde_json::Value, String> {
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
fn film_tints() -> Result<&'static HashMap<String, FilmTint>, String> {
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
                    base.and_then(|b| b.get("r")).and_then(|v| v.as_u64()).unwrap_or(180) as u8,
                    base.and_then(|b| b.get("g")).and_then(|v| v.as_u64()).unwrap_or(180) as u8,
                    base.and_then(|b| b.get("b")).and_then(|v| v.as_u64()).unwrap_or(180) as u8,
                ];
                let variation = entry.get("color_variation");
                let var_rgb = [
                    variation.and_then(|v| v.get("r")).and_then(|v| v.as_i64()).unwrap_or(10) as i32,
                    variation.and_then(|v| v.get("g")).and_then(|v| v.as_i64()).unwrap_or(10) as i32,
                    variation.and_then(|v| v.get("b")).and_then(|v| v.as_i64()).unwrap_or(10) as i32,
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
// RMS and PGI use different scales, so normalise within each measurement family.
fn grain_index(model: Option<&GrainModel>, iso: u32) -> f32 {
    if let Some(m) = model {
        if let Some(g) = &m.graininess {
            if let (Some(metric), Some(v)) = (g.metric.as_deref(), g.value) {
                let (lo, hi) = match metric {
                    "pgi" => (24.0, 48.0),
                    _ => match g.scale.as_deref() {
                        Some("fuji_colneg_rms_48um") => (3.0, 5.0),
                        // Curve-read Kodak motion-picture negative values span
                        // 6.0-7.0; map them across 5.5-7.5 so the three tiers
                        // sit at 0.25 / 0.50 / 0.75 without clamping.
                        Some("kodak_mp_neg_rms_48um") => (5.5, 7.5),
                        Some("reverse_rms_48um") => (6.0, 12.0),
                        Some("ilford_bw_rms_48um") => (6.0, 22.0),
                        _ => (6.0, 22.0), // B&W RMS and third-party estimates
                    },
                };
                return (((v - lo) / (hi - lo)) as f32).clamp(0.0, 1.0);
            }
        }
    }
    // Fallback: ISO-based expectation when no graininess value exists.
    let iso = iso.max(25) as f32;
    ((iso.ln() - 50f32.ln()) / (3200f32.ln() - 50f32.ln())).clamp(0.0, 1.0)
}

// Relative visibility of grain by emulsion class: B&W silver grain is the most
// prominent, colour-negative dye clouds are softer, reversal slides the finest.
fn class_weight(model: Option<&GrainModel>) -> f32 {
    match model.and_then(|m| m.film_type.as_deref()) {
        Some("bw_neg") => 1.0,
        Some("color_neg") => 0.8,
        Some("color_rev") => 0.65,
        _ => 1.0,
    }
}

/// Documented push latitude (stops). An explicit EI range that does not extend
/// past the rated ISO (e.g. Pan F 25-50) means no push latitude, not a class default.
fn push_latitude_stops(model: Option<&GrainModel>) -> f32 {
    if let Some(m) = model {
        if let Some(p) = &m.push {
            if let Some(s) = p.stops {
                return s.max(0.0);
            }
            if let (Some(rated), Some(ei)) = (p.rated, p.ei.as_ref().and_then(|v| v.last().copied())) {
                if rated > 0 && ei > rated {
                    return (ei as f32 / rated as f32).log2();
                }
            }
            return 0.0;
        }
        if let Some(r) = &m.ei_range {
            if let (Some(iso), Some(hi)) = (m.iso, r.max) {
                if iso > 0 {
                    return if hi > iso {
                        (hi as f32 / iso as f32).log2()
                    } else {
                        0.0
                    };
                }
            }
        }
    }
    match model.and_then(|m| m.film_type.as_deref()) {
        Some("color_rev") => 1.0,
        Some("color_neg") => 2.0,
        Some("bw_neg") => 3.0,
        _ => 2.0,
    }
}

// Grain response to the exposure/push slider, in stops: returns (size_mult, opacity_mult).
fn push_response(model: Option<&GrainModel>, exposure_stops: f32) -> (f32, f32) {
    if exposure_stops > 0.0 {
        let lat = push_latitude_stops(model).max(0.0);
        let within = exposure_stops.min(lat);
        let beyond = (exposure_stops - lat).max(0.0);
        let eff = within + beyond * 0.35;
        (1.0 + 0.06 * eff, 1.0 + 0.22 * eff)
    } else if exposure_stops < 0.0 {
        let pull = (-exposure_stops).min(2.0);
        (1.0 - 0.05 * pull, (1.0 - 0.12 * pull).max(0.4))
    } else {
        (1.0, 1.0)
    }
}

fn normalize_shape_key(raw: &str) -> String {
    match raw {
        "tabular" | "T-grain" | "t-grain" | "core-shell" | "core_shell" => "tabular".to_string(),
        "Sigma grain" | "sigma" | "Sigma" => "Sigma grain".to_string(),
        "irregular" | "cubic" | "fine_irregular" => "irregular".to_string(),
        other => other.to_string(),
    }
}

// Translate the sourced morphology family into the shape keys the renderer understands.
fn morphology_shape_key(model: Option<&GrainModel>, fallback: &str) -> String {
    if let Some(m) = model {
        if let Some(mp) = &m.morphology {
            if let Some(f) = mp.family.as_deref() {
                return match f {
                    "tabular" | "core_shell" => "tabular".to_string(),
                    "sigma" => "Sigma grain".to_string(),
                    "cubic" => "irregular".to_string(),
                    other => normalize_shape_key(other),
                };
            }
        }
    }
    normalize_shape_key(fallback)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GrainParams {
    film_stock: String,
    exposure_compensation: f32,
    size_multiplier: f32,
    contrast: f32,
    grain_density: u32,
    width: u32,
    height: u32,
    film_age_years: Option<f32>,
    storage_temp: Option<f32>,
}

impl GrainParams {
    fn validate(&self) -> Result<(), String> {
        let finite = |value: f32, name: &str, lo: f32, hi: f32| -> Result<(), String> {
            if !value.is_finite() || !(lo..=hi).contains(&value) {
                Err(format!("{} must be between {} and {}", name, lo, hi))
            } else {
                Ok(())
            }
        };
        if !(MIN_CANVAS..=MAX_CANVAS).contains(&self.width) || !(MIN_CANVAS..=MAX_CANVAS).contains(&self.height)
        {
            return Err(format!(
                "Canvas width and height must be between {} and {}",
                MIN_CANVAS, MAX_CANVAS
            ));
        }
        if self.width.checked_mul(self.height).is_none() {
            return Err("Canvas dimensions are too large".to_string());
        }
        finite(self.exposure_compensation, "Exposure compensation", -2.0, 2.0)?;
        finite(self.size_multiplier, "Grain size", 0.2, 5.0)?;
        finite(self.contrast, "Grain opacity", 20.0, 100.0)?;
        if !(500..=5000).contains(&self.grain_density) {
            return Err("Grain density must be between 0.5x and 5.0x".to_string());
        }
        finite(self.film_age_years.unwrap_or(0.0), "Film age", 0.0, 10.0)?;
        finite(self.storage_temp.unwrap_or(20.0), "Storage temperature", -18.0, 25.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Grain {
    x: f32,
    y: f32,
    size: f32,
    opacity: f32,
    shape_factor: f32,
    /// Halation grains render with a red-orange tint (light scatter into the red layer).
    halation: bool,
}

#[derive(Debug)]
struct GeneratedFrame {
    data: Vec<u8>,
    width: u32,
    height: u32,
    generation_time_ms: u64,
    grain_count: usize,
}

#[derive(Default)]
struct FrameStore {
    frames: HashMap<u32, Arc<GeneratedFrame>>,
    order: VecDeque<u32>,
}

#[derive(Default)]
struct AppStateInner {
    next_frame_id: AtomicU32,
    latest_generation: AtomicU32,
    frames: Mutex<FrameStore>,
}

#[derive(Clone, Default)]
struct AppState {
    inner: Arc<AppStateInner>,
}

fn next_nonzero_id(counter: &AtomicU32) -> u32 {
    loop {
        let current = counter.load(Ordering::Relaxed);
        let next = current.wrapping_add(1).max(1);
        if counter
            .compare_exchange_weak(current, next, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
        {
            return next;
        }
    }
}

impl AppState {
    fn begin_generation(&self) -> u32 {
        next_nonzero_id(&self.inner.latest_generation)
    }

    fn is_current(&self, generation_id: u32) -> bool {
        self.inner.latest_generation.load(Ordering::SeqCst) == generation_id
    }

    fn store_frame(&self, frame: GeneratedFrame) -> u32 {
        let frame_id = next_nonzero_id(&self.inner.next_frame_id);
        let mut store = self
            .inner
            .frames
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        store.frames.insert(frame_id, Arc::new(frame));
        store.order.push_back(frame_id);
        while store.order.len() > MAX_STORED_FRAMES {
            if let Some(old) = store.order.pop_front() {
                store.frames.remove(&old);
            }
        }
        frame_id
    }

    fn get_frame(&self, frame_id: u32) -> Result<Arc<GeneratedFrame>, String> {
        let store = self
            .inner
            .frames
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        store
            .frames
            .get(&frame_id)
            .cloned()
            .ok_or_else(|| "Generated grain frame is no longer available; regenerate and try again".to_string())
    }
}

/// Binary IPC header (32 bytes, little-endian):
/// magic u32, version u32, width u32, height u32, time_ms u32, grain_count u32,
/// frame_id u32, reserved u32 — followed by width*height*4 unpremultiplied RGBA bytes.
fn grain_payload(frame_id: u32, frame: &GeneratedFrame) -> Vec<u8> {
    let mut buf = Vec::with_capacity(GRAIN_HEADER_LEN + frame.data.len());
    buf.extend_from_slice(&GRAIN_MAGIC.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&frame.width.to_le_bytes());
    buf.extend_from_slice(&frame.height.to_le_bytes());
    buf.extend_from_slice(&(frame.generation_time_ms.min(u32::MAX as u64) as u32).to_le_bytes());
    buf.extend_from_slice(&(frame.grain_count.min(u32::MAX as usize) as u32).to_le_bytes());
    buf.extend_from_slice(&frame_id.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&frame.data);
    buf
}

fn encode_grain_response(frame_id: u32, frame: &GeneratedFrame) -> IpcResponse {
    IpcResponse::new(grain_payload(frame_id, frame))
}

#[cfg(test)]
fn decode_grain_header(buf: &[u8]) -> Result<(u32, u32, u64, usize, u32), String> {
    if buf.len() < GRAIN_HEADER_LEN {
        return Err("Invalid grain response: too short".to_string());
    }
    let read_u32 = |offset: usize| -> u32 {
        u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
    };
    if read_u32(0) != GRAIN_MAGIC || read_u32(4) != 1 {
        return Err("Invalid grain response header".to_string());
    }
    Ok((
        read_u32(8),
        read_u32(12),
        read_u32(16) as u64,
        read_u32(20) as usize,
        read_u32(24),
    ))
}

#[tauri::command]
async fn generate_grain(
    state: tauri::State<'_, AppState>,
    params: GrainParams,
) -> Result<IpcResponse, String> {
    params.validate()?;
    let app_state = state.inner().clone();
    let generation_id = app_state.begin_generation();
    let worker_state = app_state.clone();
    let frame = tauri::async_runtime::spawn_blocking(move || {
        let cancel = || !worker_state.is_current(generation_id);
        generate_grain_blocking(&worker_state, &params, generation_id, &cancel)
    })
    .await
    .map_err(|e| format!("Generation task failed: {}", e))??;
    if !app_state.is_current(generation_id) {
        return Err("Generation superseded".to_string());
    }
    let frame_id = app_state.store_frame(frame);
    let frame = app_state.get_frame(frame_id)?;
    Ok(encode_grain_response(frame_id, &frame))
}

/// Core generation pipeline shared by the Tauri command and tests.
fn generate_grain_blocking(
    app_state: &AppState,
    params: &GrainParams,
    generation_id: u32,
    cancel: &(dyn Fn() -> bool + Sync),
) -> Result<GeneratedFrame, String> {
    let start_time = std::time::Instant::now();
    let stocks = film_stocks()?;
    let stock = stocks
        .get(&params.film_stock)
        .ok_or_else(|| format!("Film stock '{}' not found", params.film_stock))?;
    let variation_stock = variation_data()?.get(&params.film_stock);
    let grain_model = grain_models()?.get(&params.film_stock);

    let mut grains =
        generate_grains_advanced_cancellable(stock, params, variation_stock, grain_model, cancel)?;
    if !app_state.is_current(generation_id) || cancel() {
        return Err("Generation superseded".to_string());
    }
    apply_halation_effect(&mut grains, grain_model, params);
    let aging = compute_aging_effects(
        params.film_age_years.unwrap_or(0.0),
        params.storage_temp.unwrap_or(20.0),
        &stock.basic_info.film_type,
    );
    let image_data =
        render_grains_parallel_cancellable(&grains, params, stock, aging, Some(cancel))?;
    if !app_state.is_current(generation_id) || cancel() {
        return Err("Generation superseded".to_string());
    }
    if image_data.len() != (params.width as usize) * (params.height as usize) * 4 {
        return Err("Internal error: rendered image has an unexpected size".to_string());
    }
    Ok(GeneratedFrame {
        data: image_data,
        width: params.width,
        height: params.height,
        generation_time_ms: start_time.elapsed().as_millis() as u64,
        grain_count: grains.len(),
    })
}

#[cfg(test)]
fn generate_grains_advanced(
    stock: &FilmStock,
    params: &GrainParams,
    variation_data: Option<&VariationData>,
    model: Option<&GrainModel>,
) -> Result<Vec<Grain>, String> {
    generate_grains_advanced_cancellable(stock, params, variation_data, model, &|| false)
}

fn generate_grains_advanced_cancellable(
    stock: &FilmStock,
    params: &GrainParams,
    variation_data: Option<&VariationData>,
    model: Option<&GrainModel>,
    cancel: &(dyn Fn() -> bool + Sync),
) -> Result<Vec<Grain>, String> {
    let mut rng = thread_rng();
    let mut grains = Vec::new();

    // Published graininess mapped to a 0..1 index. Drives grain amplitude so that
    // measured coarse-grained films render stronger than measured fine-grained ones.
    let iso = model.and_then(|m| m.iso).unwrap_or(stock.basic_info.iso);
    let gi = grain_index(model, iso);
    let shape_key = morphology_shape_key(model, &stock.grain_structure.shape);

    let type_weight = class_weight(model);

    // Grain size range: prefer the sourced model, fall back to the legacy stock data.
    let (size_min_um, size_max_um) = match model.and_then(|m| m.grain_size_um.as_ref()) {
        Some(sz) if sz.max > sz.min => (sz.min, sz.max),
        _ => (stock.size_metrics.min_size_um, stock.size_metrics.max_size_um),
    };

    // The canvas is a film frame, not a fixed texture: a larger canvas is just a
    // higher-resolution scan of the same frame. Grain count stays at the 1024px
    // baseline (so extending the canvas never changes how dense the grain looks)
    // while the grain itself grows in pixels with the canvas (see size below).
    let canvas_area_ratio = (params.width * params.height) as f32 / (1024.0 * 1024.0);
    let canvas_linear_scale = canvas_area_ratio.sqrt().max(1.0);
    let resolved_area_ratio = canvas_area_ratio.min(1.0);
    let user_density_multiplier = params.grain_density as f32 / 1000.0; // Convert from 0.5-5.0 range

    // Count is calibrated from the sourced grain size instead of the unpublished
    // grains-per-mm2 figure: finer emulsions need more grains for a comparable
    // coverage, coarser ones fewer. The 0.9 um reference matches a mid-speed film.
    let mean_size_um = model
        .and_then(|m| m.grain_size_um.as_ref())
        .map(|s| s.mean)
        .filter(|v| *v > 0.0)
        .unwrap_or(stock.size_metrics.avg_size_um)
        .max(0.2);
    let size_scale = (0.9 / mean_size_um).powi(2).clamp(0.3, 3.0);
    let final_grain_count =
        (70000.0 * resolved_area_ratio * user_density_multiplier * size_scale) as usize;

    // Clustering is applied once below via apply_realistic_clustering; positions
    // start uniformly random for every film.
    let grain_positions = generate_random_positions(params, final_grain_count, &mut rng);
    let aging_boost = if params.film_age_years.unwrap_or(0.0) > 0.0 {
        compute_aging_effects(
            params.film_age_years.unwrap_or(0.0),
            params.storage_temp.unwrap_or(20.0),
            &stock.basic_info.film_type,
        )
        .grain_boost
    } else {
        1.0
    };

    for (index, (x, y)) in grain_positions.iter().enumerate() {
        if index % 4096 == 0 && cancel() {
            return Err("Generation superseded".to_string());
        }
        let x = *x;
        let y = *y;
        
        // Use authentic variation coefficient from research data
        let size_variation_coeff = variation_data
            .map(|v| v.size_variation_coeff)
            .unwrap_or(stock.size_metrics.size_variation_coeff); // Fallback to hardcoded
            
        let size_factor = {
            let rand_val = rng.gen::<f32>();
            if rand_val < 0.6 {
                // 60% average size grains
                rng.gen_range(1.0 - size_variation_coeff * 0.5..1.0 + size_variation_coeff * 0.5)
            } else if rand_val < 0.9 {
                // 30% smaller grains
                rng.gen_range(0.4..1.0 - size_variation_coeff * 0.3)
            } else {
                // 10% larger grains
                rng.gen_range(1.0 + size_variation_coeff * 0.3..1.8)
            }
        };
        
        // Sourced grain size: lognormal as declared in grain_model.json (mean-preserving,
        // with the coarse long tail that the previous normal approximation flattened).
        let size_range_um = match model.and_then(|m| m.grain_size_um.as_ref()) {
            Some(sz) => {
                let sigma = sz.sigma.unwrap_or(0.35);
                (sz.mean * (sigma * approx_normal(&mut rng) - 0.5 * sigma * sigma).exp()).clamp(sz.min, sz.max)
            }
            None => rng.gen_range(size_min_um..=size_max_um),
        };
        let shape_size_factor = get_shape_size_factor(&shape_key, &mut rng);
        let base_size = size_range_um * 0.5 * shape_size_factor;
        // The 0.56px floor matches the single-pixel splat used by the rasteriser,
        // scaled with the canvas so the smallest grains keep the same apparent
        // size relative to the frame at every resolution.
        let min_render_size = 0.56 * canvas_linear_scale;
        let mut size = (base_size * size_factor * params.size_multiplier * canvas_linear_scale)
            .max(min_render_size);

        // Amplitude anchored on published graininess: fine-grained films stay subtle,
        // coarse-grained films render stronger. The opacity slider still scales it.
        let base_opacity = (0.15 + 0.40 * gi) * type_weight * rng.gen_range(0.85..1.15);
        let opacity_var = variation_data
            .map(|v| v.opacity_variation)
            .unwrap_or(stock.visual_properties.opacity_variation);

        let opacity_variation = rng.gen_range(1.0 - opacity_var * 0.5..1.0 + opacity_var * 0.5);
        let user_contrast_factor = params.contrast / 100.0;   // User opacity control

        // Apply film-specific contrast from JSON
        let film_contrast_factor = match stock.visual_properties.contrast_level.as_str() {
            "very high" => 1.3,
            "high" => 1.15,
            "medium-high" => 1.05,
            "medium" => 1.0,
            "low-medium" => 0.95,
            "low" => 0.85,
            _ => 1.0,
        };
        let contrast_factor = user_contrast_factor * film_contrast_factor;

        // Exposure slider -> datasheet push/pull response for this film
        let (push_size_mult, push_opacity_mult) = push_response(model, params.exposure_compensation);
        size *= push_size_mult;

        let mut opacity = (base_opacity * contrast_factor * opacity_variation * push_opacity_mult).clamp(0.05, 1.0);

        // Aging: fog development and contrast loss raise grain visibility slightly.
        if aging_boost > 1.0 {
            opacity = (opacity * aging_boost).min(0.85);
        }

        // 🚀 NEW: Create grain with shape-based characteristics and ISO effects
        let base_shape_factor = get_shape_factor(&shape_key, &mut rng);
        let iso_irregularity = get_iso_irregularity_factor(iso);
        let shape_factor = base_shape_factor * rng.gen_range(1.0 - iso_irregularity * 0.2..1.0 + iso_irregularity * 0.2);
        
        grains.push(Grain {
            x,
            y,
            size,
            opacity,
            shape_factor,
            halation: false,
        });
    }
    
    // Apply realistic clustering based on film stock characteristics from JSON
    let clustering_strength = match stock.grain_structure.clustering.as_str() {
        "heavy" => 0.8,
        "moderate" => 0.4,
        "light" => 0.2,
        "none" => 0.0,
        _ => 0.2,
    };
    
    if clustering_strength > 0.0 {
        // Cluster sizes come from the per-film cluster_size field (e.g. "2-4_grains")
        let cluster_size_range = parse_json_cluster_size_range(&stock.grain_structure.cluster_size);
        apply_realistic_clustering(&mut grains, &mut rng, params.width, params.height, clustering_strength, cluster_size_range);
    }
    
    Ok(grains)
}

// Thomas (Neyman-Scott) cluster process: a strength-scaled random subset of grains is
// repositioned as Gaussian-scattered offspring of randomly chosen parents, so clumps
// form irregular chains of overlapping grains (as developed silver does) instead of
// discrete duplicated blobs. Grain count is preserved exactly; the unclustered
// remainder stays a uniform random background.
fn apply_realistic_clustering(grains: &mut [Grain], rng: &mut ThreadRng, width: u32, height: u32, strength: f32, cluster_size_range: (usize, usize)) {
    if grains.is_empty() || strength <= 0.0 {
        return;
    }
    let (_lo, hi) = cluster_size_range;
    if hi <= 1 {
        return; // "single_grains": isolated grains by definition
    }

    let clustered_fraction = (strength * 0.5).clamp(0.05, 0.5);
    let n_clustered = ((grains.len() as f32 * clustered_fraction) as usize).min(grains.len());
    if n_clustered == 0 {
        return;
    }

    let mean_offspring = (((cluster_size_range.0 + cluster_size_range.1) as f32) * 0.5).max(2.0);
    let n_parents = ((n_clustered as f32 / mean_offspring).ceil() as usize).max(1);

    // Partial Fisher-Yates shuffle: grains[0..n_clustered] become a uniform random
    // subset to reposition; the rest keep their independent positions.
    let n = grains.len();
    for i in 0..n_clustered {
        grains.swap(i, rng.gen_range(i..n));
    }

    // Copy parents out before their slots can be overwritten by offspring.
    let parents: Vec<Grain> = (0..n_parents)
        .map(|_| grains[rng.gen_range(0..n)])
        .collect();

    for g in &mut grains[..n_clustered] {
        let parent = &parents[rng.gen_range(0..parents.len())];
        // Offspring spread scales with the parent grain; widened so clumps read as
        // visible clusters roughly an order of magnitude above a single grain.
        let sigma = parent.size * rng.gen_range(2.0..3.5);
        let dx = approx_normal(rng) * sigma;
        let dy = approx_normal(rng) * sigma;
        *g = Grain {
            x: (parent.x + dx).rem_euclid(width as f32),
            y: (parent.y + dy).rem_euclid(height as f32),
            size: (parent.size * rng.gen_range(0.8..1.2)).max(0.3),
            opacity: (parent.opacity * rng.gen_range(0.9..1.1)).clamp(0.05, 1.0),
            shape_factor: parent.shape_factor,
            halation: parent.halation,
        };
    }
}

// Optical / MTF softening for the rendered plate. Premultiplied so spreading alpha
// onto previously transparent pixels does not darken the grain colour.
fn blur_rgba(img: &mut RgbaImage, sigma: f32) {
    if sigma.is_nan() || sigma <= 0.05 {
        return;
    }
    let radius = (sigma * 3.0).ceil() as i32;
    if radius < 1 {
        return;
    }
    let mut kernel: Vec<f32> = (-radius..=radius)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = kernel.iter().sum();
    if sum <= 0.0 {
        return;
    }
    for k in &mut kernel {
        *k /= sum;
    }

    let (w, h) = img.dimensions();
    let n = (w * h) as usize;

    // Horizontal pass, premultiplied.
    let mut tmp = vec![0f32; n * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for (ki, k) in kernel.iter().enumerate() {
                let sx = (x as i32 + ki as i32 - radius).clamp(0, w as i32 - 1) as u32;
                let p = img.get_pixel(sx, y);
                let a = p[3] as f32;
                acc[0] += p[0] as f32 * a / 255.0 * k;
                acc[1] += p[1] as f32 * a / 255.0 * k;
                acc[2] += p[2] as f32 * a / 255.0 * k;
                acc[3] += a * k;
            }
            let o = ((y * w + x) as usize) * 4;
            tmp[o..o + 4].copy_from_slice(&acc);
        }
    }

    // Vertical pass, then unpremultiply back into the image.
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for (ki, k) in kernel.iter().enumerate() {
                let sy = (y as i32 + ki as i32 - radius).clamp(0, h as i32 - 1) as u32;
                let idx = ((sy * w + x) as usize) * 4;
                for c in 0..4 {
                    acc[c] += tmp[idx + c] * k;
                }
            }
            let p = img.get_pixel_mut(x, y);
            let a = acc[3].clamp(0.0, 255.0);
            p[3] = a.round() as u8;
            if a > 0.5 {
                p[0] = ((acc[0] / a * 255.0).clamp(0.0, 255.0)).round() as u8;
                p[1] = ((acc[1] / a * 255.0).clamp(0.0, 255.0)).round() as u8;
                p[2] = ((acc[2] / a * 255.0).clamp(0.0, 255.0)).round() as u8;
            } else {
                p[0] = 0;
                p[1] = 0;
                p[2] = 0;
            }
        }
    }
}

type PixelList = Vec<(u32, Rgba<u8>)>;

#[cfg(test)]
fn render_grains_parallel(
    grains: &[Grain],
    params: &GrainParams,
    stock: &FilmStock,
    aging: AgingEffects,
) -> Result<Vec<u8>, String> {
    render_grains_parallel_cancellable(grains, params, stock, aging, None)
}

fn render_grains_parallel_cancellable(
    grains: &[Grain],
    params: &GrainParams,
    stock: &FilmStock,
    aging: AgingEffects,
    cancel: Option<&(dyn Fn() -> bool + Sync)>,
) -> Result<Vec<u8>, String> {
    if params.width == 0 || params.height == 0 {
        return Err("Canvas width and height must be non-zero".to_string());
    }
    let is_cancelled = || cancel.is_some_and(|c| c());
    let num_threads = rayon::current_num_threads();

    let mut img: RgbaImage = ImageBuffer::new(params.width, params.height);
    if is_cancelled() {
        return Err("Generation superseded".to_string());
    }

    // Render grains into compact flat-index pixel lists in parallel, then merge
    // sequentially in grain order. This avoids copying/sorting every row.
    let optimal_chunk_size = (grains.len() / (num_threads * 4)).clamp(128, 2048);
    let grain_chunks: Vec<&[Grain]> = grains.chunks(optimal_chunk_size).collect();
    let rendered_pixels: Result<Vec<PixelList>, String> = grain_chunks
        .par_iter()
        .map(|chunk| {
            if is_cancelled() {
                return Err("Generation superseded".to_string());
            }
            let mut pixels = Vec::with_capacity(chunk.len() * 16);
            for (index, grain) in chunk.iter().enumerate() {
                if index % 256 == 0 && is_cancelled() {
                    return Err("Generation superseded".to_string());
                }
                pixels.extend(render_grain_to_pixels(grain, stock, params)?);
            }
            Ok(pixels)
        })
        .collect();
    let rendered_pixels = rendered_pixels?;
    if is_cancelled() {
        return Err("Generation superseded".to_string());
    }

    for pixel_chunk in rendered_pixels {
        for (index, color) in pixel_chunk {
            let x = index % params.width;
            let y = index / params.width;
            if x < params.width && y < params.height {
                blend_pixel(img.get_pixel_mut(x, y), color);
            }
        }
    }

    // Aging base fog: a faint, slightly noisy veil that lifts the black point, the
    // way an aged negative scans milky. Fresh film contributes almost nothing.
    if aging.fog_density > 0.001 {
        let warm = aging.warm_shift;
        let veil_rgb = [
            (255.0 * (1.0 - 0.10 * warm)) as u8,
            (255.0 * (1.0 - 0.22 * warm)) as u8,
            (255.0 * (1.0 - 0.40 * warm)) as u8,
        ];
        let base_alpha = (aging.fog_density * 0.6 * 255.0).min(70.0);
        for y in 0..params.height {
            if y % 64 == 0 && is_cancelled() {
                return Err("Generation superseded".to_string());
            }
            for x in 0..params.width {
                let n = hash01(x, y);
                let a = (base_alpha * (0.85 + 0.3 * n)) as u8;
                if a > 0 {
                    let pixel = img.get_pixel_mut(x, y);
                    blend_pixel(pixel, Rgba([veil_rgb[0], veil_rgb[1], veil_rgb[2], a]));
                }
            }
        }
    }

    if is_cancelled() {
        return Err("Generation superseded".to_string());
    }
    // Optical / MTF softening, scaled with the canvas so texture character is
    // resolution independent.
    let canvas_scale = ((params.width * params.height) as f32 / (1024.0 * 1024.0)).sqrt().max(1.0);
    blur_rgba(&mut img, 0.45 * canvas_scale);
    Ok(img.into_raw())
}

fn render_grain_to_pixels(
    grain: &Grain,
    stock: &FilmStock,
    params: &GrainParams,
) -> Result<PixelList, String> {
    let mut rng = thread_rng();
    let (mut final_r, mut final_g, mut final_b) = grain_color(stock, &mut rng)?;

    // Halation renders as a red-orange glow (light scattered into the red-sensitive layer)
    if grain.halation {
        final_r = (final_r as f32 * 0.4 + 255.0 * 0.6) as u8;
        final_g = (final_g as f32 * 0.4 + 70.0 * 0.6) as u8;
        final_b = (final_b as f32 * 0.4 + 30.0 * 0.6) as u8;
    }

    // Film contrast is already applied to grain.opacity during generation; do not
    // apply the JSON contrast multiplier again here.
    let alpha = ((grain.opacity.powf(0.8)) * 255.0).clamp(20.0, 255.0) as u8;
    let width = params.width;

    // Semi-axes of the grain ellipse in pixels (shape_factor squashes the x axis).
    let r_y = grain.size;
    let r_x = (grain.size * grain.shape_factor).max(0.05);
    let r_max = r_x.max(r_y);
    let mut pixels = Vec::new();

    if r_max < 1.0 {
        // Sub-pixel grains: splat across a 3x3 sub-pixel Gaussian.
        let sigma = r_max.max(0.35);
        let x0 = grain.x.floor() as i32;
        let y0 = grain.y.floor() as i32;
        let mut weights = [0f32; 9];
        let mut weight_sum = 0.0f32;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let px = (x0 + dx) as f32 + 0.5;
                let py = (y0 + dy) as f32 + 0.5;
                let d2 = (px - grain.x).powi(2) + (py - grain.y).powi(2);
                let w = (-d2 / (2.0 * sigma * sigma)).exp();
                weights[((dy + 1) * 3 + (dx + 1)) as usize] = w;
                weight_sum += w;
            }
        }
        if weight_sum <= 0.0 {
            return Ok(pixels);
        }
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let x = x0 + dx;
                let y = y0 + dy;
                if x < 0 || y < 0 || x >= params.width as i32 || y >= params.height as i32 {
                    continue;
                }
                let w = weights[((dy + 1) * 3 + (dx + 1)) as usize] / weight_sum;
                let a = (alpha as f32 * w).round() as u8;
                if a > 0 {
                    pixels.push((y as u32 * width + x as u32, Rgba([final_r, final_g, final_b, a])));
                }
            }
        }
        return Ok(pixels);
    }

    let center_x = grain.x.floor() as i32;
    let center_y = grain.y.floor() as i32;
    let edge_softness = get_json_edge_softness(&stock.grain_structure.edge_type).clamp(0.4, 2.0);
    let extent = (r_max + edge_softness + 1.0).ceil() as i32;

    if center_x + extent < 0
        || center_y + extent < 0
        || center_x - extent >= params.width as i32
        || center_y - extent >= params.height as i32
    {
        return Ok(Vec::new());
    }

    let cx = grain.x;
    let cy = grain.y;

    for dy in -extent..=extent {
        let y = center_y + dy;
        if y < 0 || y >= params.height as i32 {
            continue;
        }
        let py = y as f32 + 0.5;
        for dx in -extent..=extent {
            let x = center_x + dx;
            if x < 0 || x >= params.width as i32 {
                continue;
            }
            let px = x as f32 + 0.5;
            let ddx = px - cx;
            let ddy = py - cy;
            let q = ((ddx / r_x).powi(2) + (ddy / r_y).powi(2)).sqrt();
            let d_px = if q < 1e-4 {
                r_x.min(r_y)
            } else {
                let grad = ((ddx / (r_x * r_x)).powi(2) + (ddy / (r_y * r_y)).powi(2)).sqrt();
                (1.0 - q) * q / grad
            };
            let edge_alpha = (0.5 + d_px / edge_softness).clamp(0.0, 1.0);
            let final_alpha = (alpha as f32 * edge_alpha) as u8;
            if final_alpha > 6 {
                pixels.push((y as u32 * width + x as u32, Rgba([final_r, final_g, final_b, final_alpha])));
            }
        }
    }
    Ok(pixels)
}

// 🚀 NEW: Get JSON color cast multiplier from primary_cast field
fn get_json_color_cast_multiplier(color_cast: &str) -> (f32, f32, f32) {
    match color_cast {
        "neutral" | "neutral_gray" => (1.0, 1.0, 1.0),
        "warm" | "warm_brown" => (1.1, 1.05, 0.9),
        "cool" | "cool_blue" => (0.95, 0.98, 1.08),
        "warm_yellow" => (1.08, 1.05, 0.92),
        "cool_green" => (0.98, 1.02, 1.0),
        "sepia" => (1.2, 1.1, 0.8),
        "cyan_tint" => (0.9, 1.0, 1.1),
        "magenta_tint" => (1.1, 0.95, 1.05),
        "yellow_tint" => (1.05, 1.05, 0.9),
        "tungsten (warm cast)" => (1.15, 1.08, 0.85), // Fixed CineStill 800T
        "slight green bias" => (0.98, 1.02, 1.0),
        "saturated warm" => (1.12, 1.08, 0.88),
        // Additional casts present in fixed.json
        "warm (slight magenta bias)" => (1.08, 1.0, 1.03),
        "warm (orange-red bias)" => (1.12, 1.02, 0.9),
        "cool_gray" => (0.98, 1.0, 1.03),
        "faithful neutral" => (1.0, 1.0, 1.0),
        "neutral (slightly warm)" => (1.04, 1.01, 0.98),
        "slightly warm" => (1.05, 1.02, 0.97),
        "saturated vibrant" => (1.0, 1.0, 1.0),
        _ => (1.0, 1.0, 1.0),
    }
}

// 🚀 NEW: Get edge softness from JSON edge_type field
fn get_json_edge_softness(edge_type: &str) -> f32 {
    match edge_type {
        "soft" => 1.4,          // More gradual falloff
        "sharp" => 0.8,         // Crisp edges
        "hard" => 0.6,          // Very sharp cutoff
        "crystalline" => 0.5,   // Very sharp, faceted edges
        _ => 1.0,               // Default
    }
}

// 🚀 NEW: Parse JSON cluster_size field (e.g., "2-4_grains", "3-5_grains")
fn parse_json_cluster_size_range(cluster_size: &str) -> (usize, usize) {
    let lower = cluster_size.to_ascii_lowercase();
    if lower.contains("single") {
        return (1, 1);
    }
    // Parse tokens like "2-4_grains" safely; malformed strings fall back instead of panicking.
    for token in lower.split('_') {
        if let Some((min_str, max_str)) = token.split_once('-') {
            if let (Ok(min), Ok(max)) = (min_str.parse::<usize>(), max_str.parse::<usize>()) {
                if min >= 1 && max >= min {
                    return (min, max);
                }
            }
        }
    }
    match lower {
        s if s.contains("heavy") => (3, 5),
        s if s.contains("moderate") => (2, 4),
        s if s.contains("light") => (2, 3),
        _ => (2, 3),
    }
}

// Approximate N(0,1) from three uniforms (mean 0, variance 1).
fn approx_normal(rng: &mut ThreadRng) -> f32 {
    (rng.gen::<f32>() + rng.gen::<f32>() + rng.gen::<f32>() - 1.5) * 2.0
}

// Cheap deterministic per-pixel noise in 0..1 (stateless).
fn hash01(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

fn generate_random_positions(params: &GrainParams, count: usize, rng: &mut ThreadRng) -> Vec<(f32, f32)> {
    (0..count)
        .map(|_| {
            (
                rng.gen::<f32>() * params.width as f32,
                rng.gen::<f32>() * params.height as f32,
            )
        })
        .collect()
}

fn get_shape_size_factor(shape: &str, rng: &mut ThreadRng) -> f32 {
    match shape {
        "Sigma grain" => rng.gen_range(0.95..1.05),
        "tabular" => rng.gen_range(0.7..1.4),
        _ => rng.gen_range(0.6..1.6), // irregular/cubic
    }
}

fn get_shape_factor(shape: &str, rng: &mut ThreadRng) -> f32 {
    match shape {
        "Sigma grain" => rng.gen_range(0.95..1.05),
        "tabular" => rng.gen_range(0.6..0.9),
        _ => rng.gen_range(0.5..1.5), // irregular/cubic
    }
}

fn fallback_grain_color(stock: &FilmStock) -> [u8; 3] {
    if stock.basic_info.film_type == "bw" {
        [180, 180, 180]
    } else {
        [185, 180, 175]
    }
}

/// Deterministic tinted base colour: color.json base RGB, crossover from
/// more.json, and the film's color cast multiplier. No randomness is involved.
fn compute_film_base_color(stock: &FilmStock) -> Result<[u8; 3], String> {
    let name = &stock.basic_info.name;
    let base = film_tints()?
        .get(name)
        .map(|t| t.base)
        .unwrap_or_else(|| fallback_grain_color(stock));
    let mut grain_color = [
        base[0] as f32 / 255.0,
        base[1] as f32 / 255.0,
        base[2] as f32 / 255.0,
    ];
    if let Some(enhanced) = enhanced_data()?.get(name) {
        apply_color_crossover(&mut grain_color, &enhanced.color_crossover);
    }
    let (cast_r, cast_g, cast_b) = get_json_color_cast_multiplier(&stock.color_properties.primary_cast);
    grain_color[0] *= cast_r;
    grain_color[1] *= cast_g;
    grain_color[2] *= cast_b;
    Ok([
        (grain_color[0] * 255.0).clamp(0.0, 255.0) as u8,
        (grain_color[1] * 255.0).clamp(0.0, 255.0) as u8,
        (grain_color[2] * 255.0).clamp(0.0, 255.0) as u8,
    ])
}

/// Deterministic base colours cached once per film (thread-count independent).
fn film_base_tints() -> Result<&'static HashMap<String, [u8; 3]>, String> {
    static CACHE: OnceLock<Result<HashMap<String, [u8; 3]>, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let stocks = film_stocks()?;
            let mut map = HashMap::new();
            for (name, stock) in stocks {
                map.insert(name.clone(), compute_film_base_color(stock)?);
            }
            Ok(map)
        })
        .as_ref()
        .map_err(|e| e.clone())
}

fn film_base_grain_color(stock: &FilmStock) -> Result<[u8; 3], String> {
    if let Some(color) = film_base_tints()?.get(&stock.basic_info.name) {
        return Ok(*color);
    }
    compute_film_base_color(stock)
}

/// Per-grain colour: deterministic base tint plus independent per-channel jitter
/// from color.json and (for colour film) emulsion-layer strength variation.
fn grain_color<R: Rng + ?Sized>(stock: &FilmStock, rng: &mut R) -> Result<(u8, u8, u8), String> {
    let base = film_base_grain_color(stock)?;
    let variation = film_tints()?
        .get(&stock.basic_info.name)
        .map(|t| t.variation)
        .unwrap_or([10, 10, 10]);
    let mut rgb = [0f32; 3];
    for channel in 0..3 {
        let jitter = rng.gen_range(-variation[channel]..=variation[channel]) as f32;
        rgb[channel] = (base[channel] as f32 + jitter).clamp(0.0, 255.0);
    }
    if stock.basic_info.film_type == "color" {
        for channel in &mut rgb {
            *channel = (*channel * rng.gen_range(0.92..1.08)).clamp(0.0, 255.0);
        }
    }
    Ok((rgb[0].round() as u8, rgb[1].round() as u8, rgb[2].round() as u8))
}

// 🚀 NEW: Get ISO-based irregularity factor
fn get_iso_irregularity_factor(iso: u32) -> f32 {
    match iso {
        25..=100 => 0.1,      // Very uniform grain
        101..=400 => 0.2,     // Moderate variation
        401..=800 => 0.4,     // More irregular
        801..=1600 => 0.6,    // Much more irregular
        _ => 0.8,             // Very irregular, chaotic
    }
}

// 🚀 NEW: Apply realistic aging effects based on UI parameters
#[derive(Debug, Clone, Copy)]
struct AgingEffects {
    /// Uniform base-fog veil density in D units, 0 (fresh) .. ~0.5 (heavily fogged).
    fog_density: f32,
    /// 0 = neutral veil, 1 = fully warm-shifted veil (colour films only).
    warm_shift: f32,
    /// Small relative boost to grain visibility as fog lowers scene contrast.
    grain_boost: f32,
}

// Physical-ish aging model. Storage temperature follows the Q10 rule (chemical fog
// grows roughly twice as fast per +10 °C, so freezer storage is ~14x slower than
// room temperature). Fog rises exponentially toward a floor - base fog cannot exceed
// ~0.4-0.5 D no matter the age - instead of scaling grain opacity without bound.
// B&W emulsions fog markedly slower than colour film's three dye layers.
fn compute_aging_effects(age_years: f32, storage_temp: f32, film_type: &str) -> AgingEffects {
    if age_years <= 0.0 {
        return AgingEffects { fog_density: 0.0, warm_shift: 0.0, grain_boost: 1.0 };
    }

    let rate = 2.0f32.powf((storage_temp - 20.0) / 10.0);
    let effective_age = age_years * rate;

    let (tau_years, fog_max) = match film_type {
        "color" => (12.0, 0.45),
        _ => (25.0, 0.35),
    };
    let fog_density = fog_max * (1.0 - (-effective_age / tau_years).exp());

    // Dye fading in colour film strikes blue-sensitive dyes first -> warm drift.
    let warm_shift = if film_type == "color" { (fog_density / fog_max).min(1.0) } else { 0.0 };

    let grain_boost = 1.0 + 0.25 * (fog_density / fog_max);

    AgingEffects { fog_density, warm_shift, grain_boost }
}

fn apply_color_crossover(grain_color: &mut [f32; 3], crossover: &ColorCrossover) {
    // Skip crossover for B&W films (all coefficients = 1.0)
    if crossover.red_to_green >= 1.0 { return; }

    // Coefficient values in more.json are the fraction of one dye layer leaking into
    // another (typically 0.01-0.05, larger for CineStill). Apply at face value; the
    // previous 0.1 damping made the effect negligible.
    const STRENGTH: f32 = 1.0;
    let original = *grain_color;
    grain_color[0] += (original[1] * crossover.green_to_red + original[2] * crossover.blue_to_red) * STRENGTH;
    grain_color[1] += (original[0] * crossover.red_to_green + original[2] * crossover.blue_to_green) * STRENGTH;
    grain_color[2] += (original[0] * crossover.red_to_blue + original[1] * crossover.green_to_blue) * STRENGTH;

    // Normalize to prevent oversaturation
    for channel in grain_color {
        *channel = channel.min(1.0);
    }
}

// Standard source-over compositing with unpremultiplied RGBA storage: overlapping
// grains accumulate coverage toward opacity instead of saturating, and the stored
// RGB stays the grain colour so saved overlays composite cleanly over any content.
fn blend_pixel(base_pixel: &mut Rgba<u8>, new_pixel: Rgba<u8>) {
    let sa = new_pixel[3] as u32;
    if sa == 0 {
        return;
    }
    if sa == 255 {
        *base_pixel = new_pixel;
        return;
    }
    let da = base_pixel[3] as u32;
    let out_a = (sa + da * (255 - sa) / 255).min(255);
    let src_num = sa * 255;
    let dst_num = da * (255 - sa);
    let den = out_a * 255;
    let mix = |s: u8, d: u8| -> u8 {
        (((s as u32 * src_num + d as u32 * dst_num) + den / 2) / den) as u8
    };
    *base_pixel = Rgba([
        mix(new_pixel[0], base_pixel[0]),
        mix(new_pixel[1], base_pixel[1]),
        mix(new_pixel[2], base_pixel[2]),
        out_a as u8,
    ]);
}


fn downloads_dir() -> Result<std::path::PathBuf, String> {
    dirs::download_dir().ok_or_else(|| "Could not find Downloads directory".to_string())
}

/// Accept only a single normal filename ending in .png; reject paths/traversal.
fn sanitize_png_filename(path: &str) -> Result<String, String> {
    if path.is_empty() || path.len() > 200 {
        return Err("Invalid file name".to_string());
    }
    let candidate = Path::new(path);
    let mut components = candidate.components();
    let name = match (components.next(), components.next()) {
        (Some(Component::Normal(name)), None) => name,
        _ => return Err("File name must not contain directories".to_string()),
    };
    let name = name.to_str().ok_or_else(|| "File name is not valid UTF-8".to_string())?;
    if name.starts_with('.')
        || name.contains('\\')
        || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err("File name must be a visible .png file".to_string());
    }
    Ok(name.to_string())
}

fn numbered_png_name(filename: &str, attempt: u32) -> String {
    if attempt == 0 {
        return filename.to_string();
    }
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("grain");
    format!("{}-{}.png", stem, attempt)
}

/// Encode a PNG and write it to Downloads without overwriting existing files.
fn write_png_unique(dir: &Path, requested: &str, img: &RgbaImage) -> Result<String, String> {
    let mut encoded = Cursor::new(Vec::new());
    img.write_to(&mut encoded, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode PNG: {}", e))?;
    let bytes = encoded.into_inner();
    for attempt in 0..1000 {
        let name = numbered_png_name(requested, attempt);
        let full_path = dir.join(&name);
        match OpenOptions::new().write(true).create_new(true).open(&full_path) {
            Ok(mut file) => {
                if let Err(err) = file.write_all(&bytes) {
                    drop(file);
                    let _ = std::fs::remove_file(&full_path);
                    return Err(format!("Failed to save image: {}", err));
                }
                return Ok(name);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(format!("Failed to create image file: {}", err)),
        }
    }
    Err("Could not choose a unique file name in Downloads".to_string())
}

/// Decode a supported image, enforce size limits, and apply EXIF orientation.
fn decode_oriented_image(bytes: &[u8]) -> Result<RgbaImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("Failed to inspect base image: {}", e))?;
    let format = reader
        .format()
        .ok_or_else(|| "Unsupported image format (use PNG, JPEG, WebP, GIF or BMP)".to_string())?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif | ImageFormat::Bmp
    ) {
        return Err(format!(
            "Unsupported image format {:?} (use PNG, JPEG, WebP, GIF or BMP)",
            format
        ));
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_EDGE);
    limits.max_image_height = Some(MAX_IMAGE_EDGE);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Failed to decode base image: {}", e))?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("Failed to decode base image: {}", e))?;
    image.apply_orientation(orientation);
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 {
        return Err("Base image has no pixels".to_string());
    }
    if width > MAX_IMAGE_EDGE
        || height > MAX_IMAGE_EDGE
        || (width as u64) * (height as u64) > MAX_IMAGE_PIXELS
    {
        return Err("Base image is too large (maximum 100 megapixels / 16384 px per side)".to_string());
    }
    Ok(image.to_rgba8())
}

/// Resize straight-alpha RGBA correctly by premultiplying, resizing, then
/// unpremultiplying so transparent neighbours do not darken grain colour.
fn resize_rgba_premultiplied(img: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if img.width() == width && img.height() == height {
        return img.clone();
    }
    let (src_w, src_h) = img.dimensions();
    let mut premultiplied: Rgba32FImage = ImageBuffer::new(src_w, src_h);
    for (x, y, pixel) in img.enumerate_pixels() {
        let alpha = pixel[3] as f32 / 255.0;
        premultiplied.put_pixel(
            x,
            y,
            Rgba([
                pixel[0] as f32 / 255.0 * alpha,
                pixel[1] as f32 / 255.0 * alpha,
                pixel[2] as f32 / 255.0 * alpha,
                alpha,
            ]),
        );
    }
    let resized = image::imageops::resize(&premultiplied, width, height, image::imageops::FilterType::Lanczos3);
    let mut out: RgbaImage = ImageBuffer::new(width, height);
    for (x, y, pixel) in resized.enumerate_pixels() {
        let alpha = pixel[3].clamp(0.0, 1.0);
        let (r, g, b) = if alpha > 1e-4 {
            (
                (pixel[0] / alpha).clamp(0.0, 1.0),
                (pixel[1] / alpha).clamp(0.0, 1.0),
                (pixel[2] / alpha).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        out.put_pixel(
            x,
            y,
            Rgba([
                (r * 255.0).round() as u8,
                (g * 255.0).round() as u8,
                (b * 255.0).round() as u8,
                (alpha * 255.0).round() as u8,
            ]),
        );
    }
    out
}

/// Porter-Duff source-over composite with optional Canvas-compatible overlay
/// blend ("background response"). Handles alpha on both base and grain layers.
fn composite_pixel(base: Rgba<u8>, grain: Rgba<u8>, overlay_response: bool) -> Rgba<u8> {
    let sa = grain[3] as f32 / 255.0;
    if sa <= 0.0 {
        return base;
    }
    let ba = base[3] as f32 / 255.0;
    let mut premultiplied = [0f32; 3];
    for channel in 0..3 {
        let cs = grain[channel] as f32 / 255.0;
        let cb = base[channel] as f32 / 255.0;
        let blended = if overlay_response {
            if cb <= 0.5 {
                2.0 * cb * cs
            } else {
                1.0 - 2.0 * (1.0 - cb) * (1.0 - cs)
            }
        } else {
            cs
        };
        premultiplied[channel] = sa * (1.0 - ba) * cs + sa * ba * blended + (1.0 - sa) * ba * cb;
    }
    let out_a = sa + ba * (1.0 - sa);
    if out_a <= 1e-6 {
        return Rgba([0, 0, 0, 0]);
    }
    Rgba([
        ((premultiplied[0] / out_a).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((premultiplied[1] / out_a).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((premultiplied[2] / out_a).clamp(0.0, 1.0) * 255.0).round() as u8,
        (out_a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ])
}

fn composite_images(base: &RgbaImage, grain: &RgbaImage, overlay_response: bool) -> Result<RgbaImage, String> {
    if base.dimensions() != grain.dimensions() {
        return Err("Grain and base image dimensions do not match".to_string());
    }
    let mut out = base.clone();
    for (base_pixel, grain_pixel) in out.pixels_mut().zip(grain.pixels()) {
        *base_pixel = composite_pixel(*base_pixel, *grain_pixel, overlay_response);
    }
    Ok(out)
}

fn frame_as_rgba(frame: &GeneratedFrame) -> Result<RgbaImage, String> {
    let expected = (frame.width as usize)
        .checked_mul(frame.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "Grain frame dimensions are invalid".to_string())?;
    if frame.data.len() != expected {
        return Err("Failed to create image from data".to_string());
    }
    ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(frame.width, frame.height, frame.data.clone())
        .ok_or_else(|| "Failed to create image from data".to_string())
}

fn save_grain_blocking(app_state: &AppState, frame_id: u32, requested_path: &str) -> Result<String, String> {
    let frame = app_state.get_frame(frame_id)?;
    let filename = sanitize_png_filename(requested_path)?;
    let img = frame_as_rgba(&frame)?;
    let dir = downloads_dir()?;
    write_png_unique(&dir, &filename, &img)
}

fn save_composite_blocking(
    app_state: &AppState,
    frame_id: u32,
    base_image_data: &str,
    background_response: bool,
    requested_path: &str,
) -> Result<String, String> {
    if base_image_data.len() > MAX_UPLOAD_BASE64_BYTES {
        return Err("Base image is too large to composite".to_string());
    }
    let filename = sanitize_png_filename(requested_path)?;
    let frame = app_state.get_frame(frame_id)?;
    let grain_img = frame_as_rgba(&frame)?;
    let base_bytes = general_purpose::STANDARD
        .decode(base_image_data.trim())
        .map_err(|e| format!("Failed to decode base image: {}", e))?;
    let base_rgba = decode_oriented_image(&base_bytes)?;
    let grain_resized = resize_rgba_premultiplied(&grain_img, base_rgba.width(), base_rgba.height());
    let composite = composite_images(&base_rgba, &grain_resized, background_response)?;
    let dir = downloads_dir()?;
    write_png_unique(&dir, &filename, &composite)
}

#[tauri::command]
async fn save_grain_image(
    state: tauri::State<'_, AppState>,
    frame_id: u32,
    path: String,
) -> Result<String, String> {
    let app_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || save_grain_blocking(&app_state, frame_id, &path))
        .await
        .map_err(|e| format!("Save task failed: {}", e))?
}

#[tauri::command]
async fn save_composite_image(
    state: tauri::State<'_, AppState>,
    frame_id: u32,
    base_image_data: String,
    background_response: Option<bool>,
    path: String,
) -> Result<String, String> {
    let app_state = state.inner().clone();
    let overlay = background_response.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        save_composite_blocking(&app_state, frame_id, &base_image_data, overlay, &path)
    })
    .await
    .map_err(|e| format!("Composite task failed: {}", e))?
}

/// Add halation grains around bright grains for films whose sourced model enables it.
fn apply_halation_effect(grains: &mut Vec<Grain>, model: Option<&GrainModel>, params: &GrainParams) {
    let Some(halation) = model.and_then(|m| m.halation.as_ref()).filter(|h| h.enabled) else {
        return;
    };
    let intensity = halation.intensity.as_deref().unwrap_or("strong");
    let (probability, size_lo, size_hi, opacity_lo, opacity_hi, dist_lo, dist_hi) = match intensity {
        "soft" => (0.18, 1.2, 2.2, 0.05, 0.14, 1.5, 3.5),
        _ => (0.30, 1.5, 3.0, 0.08, 0.22, 2.0, 5.0),
    };
    let radius_scale = (halation.radius_um.unwrap_or(120.0) / 120.0).clamp(0.25, 2.0);
    let mut rng = thread_rng();
    let mut halation_grains = Vec::new();
    for grain in grains.iter() {
        if grain.opacity > 0.20 && rng.gen::<f32>() < probability {
            let halation_distance = grain.size * radius_scale * rng.gen_range(dist_lo..dist_hi);
            let angle = rng.gen::<f32>() * 2.0 * std::f32::consts::PI;
            let halation_grain = Grain {
                x: grain.x + angle.cos() * halation_distance,
                y: grain.y + angle.sin() * halation_distance,
                size: grain.size * rng.gen_range(size_lo..size_hi),
                opacity: grain.opacity * rng.gen_range(opacity_lo..opacity_hi),
                shape_factor: 1.0,
                halation: true,
            };
            if halation_grain.x >= 0.0
                && halation_grain.y >= 0.0
                && halation_grain.x < params.width as f32
                && halation_grain.y < params.height as f32
            {
                halation_grains.push(halation_grain);
            }
        }
    }
    grains.extend(halation_grains);
}

#[tauri::command]
async fn get_categorized_film_stocks(
) -> Result<BTreeMap<String, BTreeMap<String, Vec<String>>>, String> {
    let stocks = film_stocks()?;
    let mut categorized: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for (name, stock) in stocks {
        let category = match stock.basic_info.emulsion_type.as_str() {
            "bw_neg" => "Black & White Films",
            "color_rev" => "Color Slide Films",
            "color_neg" => "Color Negative Films",
            _ => "Other Films",
        };
        let manufacturer = if name.starts_with("Kodak") {
            "Kodak"
        } else if name.starts_with("Fuji") {
            "Fujifilm"
        } else if name.starts_with("Ilford") {
            "Ilford"
        } else if name.starts_with("Agfa") {
            "Agfa"
        } else if name.starts_with("CineStill") {
            "CineStill"
        } else if name.starts_with("Lomography") {
            "Lomography"
        } else {
            "Other"
        };
        categorized
            .entry(category.to_string())
            .or_default()
            .entry(manufacturer.to_string())
            .or_default()
            .push(name.clone());
    }
    for category in categorized.values_mut() {
        for stocks in category.values_mut() {
            stocks.sort();
        }
    }
    Ok(categorized)
}

#[derive(Debug, Serialize)]
struct FilmInfo {
    description: String,
    primary_uses: Vec<String>,
    characteristics: Vec<String>,
    famous_users: Vec<String>,
    ideal_conditions: Vec<String>,
    era: String,
    price_category: String,
    // Sourced grain metrics (manufacturer datasheets where available)
    iso: Option<u32>,
    graininess: Option<String>,
    relative_index: Option<String>,
    data_quality: String,
    morphology: Option<String>,
    grain_size_um: Option<String>,
    clustering: Option<String>,
    push_range: Option<String>,
    resolving_power: Option<String>,
}

fn fmt_graininess(g: &serde_json::Value) -> Option<String> {
    let metric = g.get("metric")?.as_str()?;
    let value = g.get("value")?.as_f64()?;
    let scale = g.get("scale").and_then(|v| v.as_str()).unwrap_or("");
    let conf = g.get("confidence").and_then(|v| v.as_str()).unwrap_or("");
    let label = match metric {
        "pgi" => format!("Print Grain Index {} (35 mm, 4x6 in print)", value),
        _ => {
            let origin = match scale {
                "kodak_bw_rms_48um" => "Kodak B&W",
                "ilford_bw_rms_48um" => "Ilford B&W",
                "fuji_bw_rms_48um" => "Fujifilm B&W",
                "fuji_colneg_rms_48um" => "Fujifilm colour negative",
                "kodak_mp_neg_rms_48um" => "Kodak motion-picture colour negative",
                "reverse_rms_48um" => "reversal film",
                "third_party_estimate" => "class estimate",
                _ => "diffuse",
            };
            format!("RMS {} ({}, 48 um aperture, D=1.0)", value, origin)
        }
    };
    Some(if conf == "datasheet" {
        label
    } else {
        format!("{} [{}]", label, conf.replace('_', " "))
    })
}

fn fmt_morphology(m: &serde_json::Value) -> Option<String> {
    let s = match m.get("family")?.as_str()? {
        "tabular" => "Tabular grain (T-GRAIN)",
        "core_shell" => "Tabular grain (core-shell)",
        "sigma" => "Sigma grain",
        "cubic" => "Cubic silver halide",
        other => other,
    };
    Some(s.to_string())
}

fn fmt_size(sz: &serde_json::Value) -> Option<String> {
    let min = sz.get("min")?.as_f64()?;
    let mean = sz.get("mean")?.as_f64()?;
    let max = sz.get("max")?.as_f64()?;
    let est = sz.get("confidence").and_then(|v| v.as_str()) == Some("estimated");
    Some(if est {
        format!("{:.2}-{:.2} um (mean {:.2}, estimated)", min, max, mean)
    } else {
        format!("{:.2}-{:.2} um (mean {:.2})", min, max, mean)
    })
}

fn fmt_push(push: Option<&serde_json::Value>, ei_range: Option<&serde_json::Value>) -> Option<String> {
    if let Some(p) = push {
        let stops = p.get("stops").and_then(|v| v.as_u64());
        if let Some(ei) = p.get("ei").and_then(|v| v.as_array()) {
            if let (Some(lo), Some(hi)) = (
                ei.first().and_then(|v| v.as_u64()),
                ei.last().and_then(|v| v.as_u64()),
            ) {
                return Some(match stops {
                    Some(s) if s > 0 => format!("EI {} - {} (up to {} stop push)", lo, hi, s),
                    _ => format!("EI {} - {}", lo, hi),
                });
            }
        }
    }
    if let Some(r) = ei_range {
        let lo = r.get("min").and_then(|v| v.as_u64());
        let hi = r.get("max").and_then(|v| v.as_u64());
        if let (Some(lo), Some(hi)) = (lo, hi) {
            return Some(format!("EI {} - {}", lo, hi));
        }
    }
    None
}

fn fmt_resolving(r: &serde_json::Value) -> Option<String> {
    let a = r.get("toc_1_6_to_1")?.as_u64()?;
    let b = r.get("toc_1000_to_1")?.as_u64()?;
    Some(format!("{} / {} lines/mm (1.6:1 / 1000:1)", a, b))
}

// Provenance of the grain numbers, so the UI never implies measurement where
// there is only a literature-based estimate.
fn fmt_quality(gm: Option<&serde_json::Value>) -> String {
    let conf = gm
        .and_then(|g| g.get("graininess"))
        .and_then(|g| g.get("confidence"))
        .and_then(|v| v.as_str())
        .unwrap_or("estimated");
    match conf {
        "datasheet" => "Measured - manufacturer datasheet".to_string(),
        "derived" => "Derived - computed from a published parent emulsion".to_string(),
        "estimated_from_curve" => "Modelled - read from a published granularity curve".to_string(),
        _ => "Modelled - class / literature estimate".to_string(),
    }
}

// The renderer normalises published RMS and PGI values onto a 0..1 scale so
// different metrics can share one amplitude control. That index is relative:
// it is not a density measurement and must not be presented as one.
fn fmt_index(model: Option<&GrainModel>, iso: u32) -> Option<String> {
    let model = model?;
    let index = grain_index(Some(model), iso);
    Some(format!("{:.2} / 1.00 (relative scale, not a physical measurement)", index))
}

fn fmt_clustering(stock: &serde_json::Value) -> Option<String> {
    let d = stock.get("density_distribution")?;
    let level = d.get("clustering").and_then(|v| v.as_str()).unwrap_or("unknown");
    let cluster = d.get("cluster_size").and_then(|v| v.as_str()).unwrap_or("");
    Some(if cluster.is_empty() {
        format!("{} (unverified baseline)", level)
    } else {
        format!("{} - {} (unverified baseline)", level, cluster.replace('_', " "))
    })
}

#[tauri::command]
async fn get_film_info(film_name: String) -> Result<FilmInfo, String> {
    // Comprehensive film info (text) + sourced grain metrics (parsed once and cached).
    let stocks_json = fixed_json()?;
    let grain = grain_json()?;
    let gm = grain.get("films").and_then(|f| f.get(&film_name));

    if let Some(stock_data) = stocks_json.get(&film_name) {
        if let Some(film_info) = stock_data.get("film_info") {
            return Ok(FilmInfo {
                description: film_info.get("description").and_then(|v| v.as_str()).unwrap_or("No description available").to_string(),
                primary_uses: film_info.get("primary_uses").and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect())
                    .unwrap_or_else(|| vec!["General photography".to_string()]),
                characteristics: film_info.get("characteristics").and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect())
                    .unwrap_or_else(|| vec!["Standard characteristics".to_string()]),
                famous_users: film_info.get("famous_users").and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect())
                    .unwrap_or_else(|| vec!["Many photographers".to_string()]),
                ideal_conditions: film_info.get("ideal_conditions").and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect())
                    .unwrap_or_else(|| vec!["Various lighting".to_string()]),
                era: film_info.get("era").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string(),
                price_category: film_info.get("price_category").and_then(|v| v.as_str()).unwrap_or("mid-range").to_string(),
                iso: gm.and_then(|g| g.get("iso")).and_then(|v| v.as_u64()).map(|v| v as u32),
                graininess: gm.and_then(|g| g.get("graininess")).and_then(fmt_graininess),
                relative_index: fmt_index(
                    grain_models()?.get(&film_name),
                    gm.and_then(|g| g.get("iso")).and_then(|v| v.as_u64()).unwrap_or(400) as u32,
                ),
                data_quality: fmt_quality(gm),
                morphology: gm.and_then(|g| g.get("morphology")).and_then(fmt_morphology),
                grain_size_um: gm.and_then(|g| g.get("grain_size_um")).and_then(fmt_size),
                clustering: fmt_clustering(stock_data),
                push_range: gm.and_then(|g| {
                    fmt_push(g.get("push"), g.get("ei_range"))
                }),
                resolving_power: gm
                    .and_then(|g| g.get("resolving_power_lines_mm"))
                    .and_then(fmt_resolving),
            });
        }
    }

    Err(format!("Film info not found for {}", film_name))
}

fn parse_comprehensive_film_stock(name: &str, data: &serde_json::Value) -> Result<FilmStock, String> {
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
    let iso = model.iso.ok_or_else(|| format!("grain_model.json missing ISO for '{}'", name))?;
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![generate_grain, save_grain_image, get_categorized_film_stocks, get_film_info, save_composite_image])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}// Performance optimizations applied - 8x faster rendering
// Test comment to trigger v1.0.5

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::future::Future;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = Box::pin(future);
        let waker = Waker::noop();
        let mut context = Context::from_waker(waker);
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("test future unexpectedly yielded"),
        }
    }

    fn model(metric: &str, value: f64, scale: &str) -> GrainModel {
        GrainModel {
            iso: Some(400),
            film_type: Some("bw_neg".to_string()),
            graininess: Some(GraininessMetric {
                metric: Some(metric.to_string()),
                value: Some(value),
                scale: Some(scale.to_string()),
            }),
            morphology: Some(GrainMorphology {
                family: Some("tabular".to_string()),
            }),
            grain_size_um: Some(GrainSizeModel {
                min: 0.4,
                mean: 0.9,
                max: 2.0,
                sigma: Some(0.35),
            }),
            push: None,
            ei_range: None,
            halation: None,
        }
    }

    fn morph(family: &str) -> GrainModel {
        GrainModel {
            iso: None,
            film_type: None,
            graininess: None,
            morphology: Some(GrainMorphology {
                family: Some(family.to_string()),
            }),
            grain_size_um: None,
            push: None,
            ei_range: None,
            halation: None,
        }
    }

    fn params() -> GrainParams {
        GrainParams {
            film_stock: String::new(),
            exposure_compensation: 0.0,
            size_multiplier: 1.0,
            contrast: 100.0,
            grain_density: 1000,
            width: 256,
            height: 256,
            film_age_years: Some(0.0),
            storage_temp: Some(20.0),
        }
    }

    #[test]
    fn pgi_normalises_to_unit_range_including_ektar_24() {
        assert!((grain_index(Some(&model("pgi", 48.0, "kodak_pgi")), 800) - 1.0).abs() < 1e-6);
        assert!(grain_index(Some(&model("pgi", 24.0, "kodak_pgi")), 100).abs() < 1e-6);
        let mid = grain_index(Some(&model("pgi", 36.0, "kodak_pgi")), 800);
        assert!((mid - 0.5).abs() < 0.01, "got {}", mid);
    }

    #[test]
    fn bw_rms_normalises_and_tri_x_is_high() {
        assert!(grain_index(Some(&model("rms_diffuse", 6.0, "kodak_bw_rms_48um")), 100).abs() < 1e-6);
        assert!(
            (grain_index(Some(&model("rms_diffuse", 22.0, "kodak_bw_rms_48um")), 400) - 1.0).abs()
                < 1e-6
        );
        let tri = grain_index(Some(&model("rms_diffuse", 17.0, "kodak_bw_rms_48um")), 400);
        assert!(tri > 0.6 && tri < 0.75, "Tri-X index was {}", tri);
    }

    #[test]
    fn motion_picture_negative_scale_and_cross_class_ordering() {
        let mp = |value: f64| grain_index(Some(&model("rms_diffuse", value, "kodak_mp_neg_rms_48um")), 800);
        assert!((mp(6.0) - 0.25).abs() < 1e-6);
        assert!((mp(6.5) - 0.5).abs() < 1e-6);
        assert!((mp(7.0) - 0.75).abs() < 1e-6);

        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models().expect("grain_model.json should parse");
        let mean_opacity = |name: &str| {
            let p = params();
            let grains = generate_grains_advanced(&stocks[name], &p, None, models.get(name))
                .expect("generation should succeed");
            grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32
        };
        let cs800 = mean_opacity("CineStill 800T");
        let velvia = mean_opacity("Fuji Velvia 50");
        let c200 = mean_opacity("Fuji C200");
        let portra800 = mean_opacity("Kodak Portra 800");
        let cs50 = mean_opacity("CineStill 50D");
        let ektar = mean_opacity("Kodak Ektar 100");
        assert!(cs800 > velvia, "CineStill 800T {:.3} should exceed Velvia 50 {:.3}", cs800, velvia);
        assert!(cs800 > c200, "CineStill 800T {:.3} should exceed Fuji C200 {:.3}", cs800, c200);
        assert!(portra800 > cs800, "Portra 800 {:.3} should exceed CineStill 800T {:.3}", portra800, cs800);
        assert!(cs50 > ektar, "CineStill 50D {:.3} should exceed Ektar 100 {:.3}", cs50, ektar);
        assert_eq!(
            models["Kodak Vision3 500T"].graininess.as_ref().unwrap().scale.as_deref(),
            Some("kodak_mp_neg_rms_48um")
        );
        assert_eq!(
            models["CineStill 50D"].graininess.as_ref().unwrap().scale.as_deref(),
            Some("kodak_mp_neg_rms_48um")
        );
    }

    #[test]
    fn falls_back_to_iso_when_not_published() {
        assert_eq!(grain_index(None, 50), 0.0);
        assert_eq!(grain_index(None, 3200), 1.0);
        assert!(grain_index(None, 800) > grain_index(None, 100));
    }

    #[test]
    fn morphology_maps_to_renderer_shape_keys() {
        assert_eq!(morphology_shape_key(Some(&morph("tabular")), "x"), "tabular");
        assert_eq!(morphology_shape_key(Some(&morph("core_shell")), "x"), "tabular");
        assert_eq!(morphology_shape_key(Some(&morph("sigma")), "x"), "Sigma grain");
        assert_eq!(morphology_shape_key(Some(&morph("cubic")), "x"), "irregular");
        assert_eq!(morphology_shape_key(None, "custom"), "custom");
        assert_eq!(morphology_shape_key(None, "T-grain"), "tabular");
        assert_eq!(morphology_shape_key(None, "core-shell"), "tabular");
    }

    #[test]
    fn grain_model_file_covers_all_dropdown_films_and_metadata() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models().expect("grain_model.json should parse");
        assert_eq!(stocks.len(), 37, "expected 37 film stocks");
        assert_eq!(models.len(), 37, "expected 37 grain models");
        for (name, stock) in &stocks {
            let model = models.get(name).unwrap_or_else(|| panic!("grain_model.json missing {}", name));
            assert_eq!(stock.basic_info.iso, model.iso.unwrap(), "ISO mismatch for {}", name);
            let expected_type = match model.film_type.as_deref().unwrap() {
                "bw_neg" => "bw",
                "color_neg" | "color_rev" => "color",
                other => panic!("unexpected type {other}"),
            };
            assert_eq!(stock.basic_info.film_type, expected_type, "type mismatch for {}", name);
            assert_eq!(stock.basic_info.emulsion_type, model.film_type.clone().unwrap());
            assert!(!stock.grain_structure.cluster_size.is_empty());
            assert!(!stock.grain_structure.shape.is_empty());
        }
        assert_eq!(stocks["Kodak Vision3 250D"].basic_info.iso, 250);
        assert_eq!(stocks["Ilford FP4 Plus"].basic_info.iso, 125);
        assert_eq!(stocks["Fuji Acros 100"].basic_info.emulsion_type, "bw_neg");
        assert_eq!(stocks["CineStill 800T"].basic_info.emulsion_type, "color_neg");
    }

    #[test]
    fn fixed_json_metadata_matches_grain_model() {
        let fixed = fixed_json().expect("fixed.json");
        let models = grain_models().expect("grain_model.json");
        let shape_map = [
            ("tabular", "tabular"),
            ("core_shell", "tabular"),
            ("sigma", "Sigma grain"),
            ("cubic", "irregular"),
        ];
        for (name, model) in models {
            let fx = &fixed[name];
            let family = model.morphology.as_ref().unwrap().family.as_deref().unwrap();
            let expected_shape = shape_map
                .iter()
                .find(|(key, _)| *key == family)
                .map(|(_, value)| *value)
                .unwrap();
            assert_eq!(fx["grain_characteristics"]["shape"], expected_shape, "shape {}", name);
            assert_ne!(
                fx["density_distribution"]["cluster_size"],
                serde_json::Value::Null,
                "cluster {}",
                name
            );
            let hal = fx["technical_specs"]["halation"].as_str().unwrap_or("");
            assert!(!hal.starts_with("moderate"), "stale halation text for {}", name);
            let processing = fx["film_info"]["processing"].as_array().unwrap();
            let expected_base = match model.film_type.as_deref().unwrap() {
                "bw_neg" => "B&W",
                "color_neg" => "C-41",
                _ => "E-6",
            };
            assert_eq!(processing[0], expected_base, "processing base {}", name);
            if model.push.is_some() || model.ei_range.is_some() {
                assert!(processing.len() >= 2, "push text missing {}", name);
            }
        }
    }

    #[test]
    fn get_film_info_labels_motion_picture_scale_correctly() {
        let info = block_on(get_film_info("Kodak Vision3 500T".to_string())).expect("film info");
        let graininess = info.graininess.expect("graininess");
        assert!(graininess.contains("Kodak motion-picture colour negative"), "{}", graininess);
        assert!(!graininess.contains("reversal film"), "{}", graininess);
        let compatible = block_on(get_film_info("Kodak Tri-X 400".to_string())).expect("film info");
        assert_eq!(compatible.iso, Some(400));
        let info = block_on(get_film_info("CineStill 400D".to_string())).expect("film info");
        assert!(info.push_range.is_some(), "CineStill 400D should expose its sourced push range");
    }

    #[test]
    fn categorized_film_stocks_are_sorted_by_emulsion_class() {
        let categorized = block_on(get_categorized_film_stocks()).expect("categories");
        let keys: Vec<&str> = categorized.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["Black & White Films", "Color Negative Films", "Color Slide Films"]);
        assert!(categorized["Color Slide Films"]["Fujifilm"].contains(&"Fuji Velvia 50".to_string()));
        assert!(!categorized["Color Negative Films"].values().flatten().any(|n| n.contains("Velvia")));
        let negatives: Vec<&String> = categorized["Color Negative Films"].values().flatten().collect();
        assert!(negatives.iter().any(|n| n.as_str() == "CineStill 400D"));
        assert!(negatives.iter().any(|n| n.as_str() == "Kodak Vision3 500T"));
    }

    #[test]
    fn measured_graininess_drives_grain_amplitude() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models().expect("grain_model.json should parse");
        let params = params();
        let mean_opacity = |name: &str| {
            let stock = &stocks[name];
            let grains = generate_grains_advanced(stock, &params, None, models.get(name))
                .expect("generation should succeed");
            grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32
        };
        let tri_x = mean_opacity("Kodak Tri-X 400");
        let pan_f = mean_opacity("Ilford Pan F Plus 50");
        assert!(tri_x > pan_f, "Tri-X {:.3} should exceed Pan F {:.3}", tri_x, pan_f);
    }

    #[test]
    fn finer_grain_yields_more_grains() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models().expect("grain_model.json should parse");
        let p = params();
        let count = |name: &str| {
            generate_grains_advanced(&stocks[name], &p, None, models.get(name))
                .unwrap()
                .len()
        };
        assert!(
            count("Ilford Pan F Plus 50") > count("Ilford Delta 3200"),
            "fine grain should need more grains"
        );
    }

    #[test]
    fn cluster_size_is_parsed_safely_from_json() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        assert_eq!(stocks["Kodak Tri-X 400"].grain_structure.cluster_size, "2-4_grains");
        assert_eq!(parse_json_cluster_size_range("2-4_grains"), (2, 4));
        assert_eq!(parse_json_cluster_size_range("3-5_grains"), (3, 5));
        assert_eq!(parse_json_cluster_size_range("single_grains"), (1, 1));
        assert_eq!(parse_json_cluster_size_range("2_4-6_grains"), (4, 6));
        assert_eq!(parse_json_cluster_size_range("heavy"), (3, 5));
        assert_eq!(parse_json_cluster_size_range(""), (2, 3));
        assert_eq!(parse_json_cluster_size_range("0-0"), (2, 3));
        assert_eq!(
            parse_json_cluster_size_range(&stocks["Kodak Tri-X 400"].grain_structure.cluster_size),
            (2, 4)
        );
    }

    #[test]
    fn halation_uses_sourced_intensity_and_skips_non_halating_films() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models().expect("grain_model.json should parse");
        let p = params();
        let base = generate_grains_advanced(
            &stocks["CineStill 800T"],
            &p,
            variation_data().unwrap().get("CineStill 800T"),
            models.get("CineStill 800T"),
        )
        .unwrap();
        let strong_model = models.get("CineStill 800T").unwrap().clone();
        let mut soft_model = strong_model.clone();
        soft_model.halation.as_mut().unwrap().intensity = Some("soft".to_string());
        let mut strong = base.clone();
        apply_halation_effect(&mut strong, Some(&strong_model), &p);
        let strong_hal: Vec<&Grain> = strong.iter().filter(|g| g.halation).collect();
        let mut soft = base.clone();
        apply_halation_effect(&mut soft, Some(&soft_model), &p);
        let soft_hal: Vec<&Grain> = soft.iter().filter(|g| g.halation).collect();
        assert!(!strong_hal.is_empty() && !soft_hal.is_empty());
        assert!(
            strong_hal.len() > soft_hal.len(),
            "strong halation ({}) should add more grains than soft ({})",
            strong_hal.len(),
            soft_hal.len()
        );
        let mean_op = |g: &[&Grain]| g.iter().map(|x| x.opacity).sum::<f32>() / g.len() as f32;
        assert!(mean_op(&strong_hal) > mean_op(&soft_hal));

        let mut plain = generate_grains_advanced(
            &stocks["Kodak Ektar 100"],
            &p,
            variation_data().unwrap().get("Kodak Ektar 100"),
            models.get("Kodak Ektar 100"),
        )
        .unwrap();
        let before = plain.len();
        apply_halation_effect(&mut plain, models.get("Kodak Ektar 100"), &p);
        assert_eq!(plain.len(), before, "Ektar must not gain halation grains");
        assert_eq!(
            models["CineStill 50D"].halation.as_ref().unwrap().intensity.as_deref(),
            Some("soft")
        );
        assert_eq!(
            models["CineStill 800T"].halation.as_ref().unwrap().intensity.as_deref(),
            Some("strong")
        );
    }

    #[test]
    fn emulsion_class_orders_grain_visibility() {
        let mk = |t: &str| GrainModel {
            iso: None,
            film_type: Some(t.to_string()),
            graininess: None,
            morphology: None,
            grain_size_um: None,
            push: None,
            ei_range: None,
            halation: None,
        };
        assert!(class_weight(Some(&mk("bw_neg"))) > class_weight(Some(&mk("color_neg"))));
        assert!(class_weight(Some(&mk("color_neg"))) > class_weight(Some(&mk("color_rev"))));
        assert_eq!(class_weight(None), 1.0);
    }

    #[test]
    fn push_latitude_uses_datasheet_data_including_pull_only_panf() {
        let models = grain_models().expect("grain_model.json should parse");
        let tri = push_latitude_stops(models.get("Kodak Tri-X 400"));
        assert!((tri - 3.0).abs() < 0.01, "Tri-X latitude was {}", tri);
        let vel = push_latitude_stops(models.get("Fuji Velvia 50"));
        assert!((vel - 1.0).abs() < 0.01, "Velvia latitude was {}", vel);
        let p800 = push_latitude_stops(models.get("Kodak Portra 800"));
        assert!((p800 - 2.0).abs() < 0.01, "Portra 800 latitude was {}", p800);
        assert!(push_latitude_stops(models.get("Kodak Ektar 100")) >= 1.0);
        assert_eq!(push_latitude_stops(models.get("Ilford Pan F Plus 50")), 0.0);
        let panf_boost = push_response(models.get("Ilford Pan F Plus 50"), 2.0).1;
        let trix_boost = push_response(models.get("Kodak Tri-X 400"), 2.0).1;
        assert!(
            panf_boost < trix_boost,
            "Pan F {panf_boost} should respond less than Tri-X {trix_boost}"
        );
        assert!((push_latitude_stops(models.get("CineStill 400D")) - 3.0).abs() < 0.01);
    }

    #[test]
    fn push_raises_grain_more_on_high_latitude_films() {
        let models = grain_models().expect("grain_model.json should parse");
        let op = |name: &str, stops: f32| push_response(models.get(name), stops).1;
        assert!(op("Kodak Tri-X 400", 3.0) > op("Fuji Velvia 50", 3.0));
        assert!((op("Kodak Tri-X 400", 0.0) - 1.0).abs() < 1e-6);
        assert!(op("Kodak Tri-X 400", -2.0) < 1.0);
    }

    #[test]
    fn params_validation_rejects_unsafe_inputs() {
        let valid = params();
        assert!(valid.validate().is_ok());
        let mut bad = valid.clone();
        bad.width = 8;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.height = 4096;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.grain_density = 10;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.grain_density = 1_000_000;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.contrast = f32::NAN;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.size_multiplier = 0.0;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.exposure_compensation = 3.0;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.film_age_years = Some(11.0);
        assert!(bad.validate().is_err());
        let mut bad = valid;
        bad.storage_temp = Some(99.0);
        assert!(bad.validate().is_err());
    }

    #[test]
    fn aging_fog_grows_monotonically_and_saturates() {
        let f = |age: f32| compute_aging_effects(age, 20.0, "bw_neg").fog_density;
        assert_eq!(f(0.0), 0.0, "fresh film has no fog");
        assert!(f(1.0) > 0.0);
        assert!(f(5.0) > f(1.0));
        assert!(f(20.0) > f(5.0));
        let extreme = compute_aging_effects(200.0, 20.0, "bw_neg");
        assert!(extreme.fog_density <= 0.35 + 1e-4);
        assert!(extreme.grain_boost < 1.3, "grain boost stays a minor term");
    }

    #[test]
    fn cold_storage_slows_fog_per_q10() {
        let fog_at = |temp: f32| compute_aging_effects(10.0, temp, "color").fog_density;
        let freezer = fog_at(-18.0);
        let fridge = fog_at(4.0);
        let room = fog_at(20.0);
        let hot = fog_at(30.0);
        assert!(freezer < fridge && fridge < room && room < hot);
        assert!(fridge < room * 0.5, "fridge storage should halve fog growth");
        assert!(freezer < room * 0.15, "freezer storage should suppress fog ~10x vs room");
    }

    #[test]
    fn colour_film_fogs_faster_and_warmer_than_bw() {
        let color = compute_aging_effects(10.0, 20.0, "color");
        let bw = compute_aging_effects(10.0, 20.0, "bw");
        assert!(color.fog_density > bw.fog_density);
        assert!(color.warm_shift > 0.0, "colour film drifts warm with age");
        assert_eq!(bw.warm_shift, 0.0, "B&W fog stays neutral");
    }

    #[test]
    fn film_tint_is_deterministic_across_threads_and_varies_per_grain() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let stock = stocks["Kodak Portra 400"].clone();
        let expected = film_base_grain_color(&stock).unwrap();
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let stock = stock.clone();
                std::thread::spawn(move || film_base_grain_color(&stock).unwrap())
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap(), expected);
        }
        let mut colors = std::collections::HashSet::new();
        for seed in 0..32u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            colors.insert(grain_color(&stock, &mut rng).unwrap());
        }
        assert!(colors.len() > 1, "per-grain colour variation should not be cached");
        let mut rng_a = StdRng::seed_from_u64(7);
        let mut rng_b = StdRng::seed_from_u64(7);
        assert_eq!(
            grain_color(&stock, &mut rng_a).unwrap(),
            grain_color(&stock, &mut rng_b).unwrap()
        );
    }

    #[test]
    fn ipc_grain_payload_roundtrip() {
        let frame = GeneratedFrame {
            data: vec![10, 20, 30, 255],
            width: 1,
            height: 1,
            generation_time_ms: 42,
            grain_count: 7,
        };
        let payload = grain_payload(9, &frame);
        assert_eq!(payload.len(), GRAIN_HEADER_LEN + 4);
        let (width, height, time, count, frame_id) = decode_grain_header(&payload).unwrap();
        assert_eq!((width, height, time, count, frame_id), (1, 1, 42, 7, 9));
        assert_eq!(&payload[GRAIN_HEADER_LEN..], &frame.data[..]);
        let mut bad = payload.clone();
        bad[0] ^= 0xff;
        assert!(decode_grain_header(&bad).is_err());
        assert!(decode_grain_header(&payload[..8]).is_err());
    }

    #[test]
    fn frame_store_keeps_recent_frames_and_rejects_unknown_ids() {
        let state = AppState::default();
        let mut ids = Vec::new();
        for index in 0..(MAX_STORED_FRAMES + 2) {
            let frame = GeneratedFrame {
                data: vec![0; 4],
                width: 1,
                height: 1,
                generation_time_ms: index as u64,
                grain_count: index,
            };
            ids.push(state.store_frame(frame));
        }
        assert!(state.get_frame(ids[0]).is_err());
        assert!(state.get_frame(ids[1]).is_err());
        assert_eq!(
            state.get_frame(*ids.last().unwrap()).unwrap().generation_time_ms,
            (MAX_STORED_FRAMES + 1) as u64
        );
        assert!(state.get_frame(999_999).is_err());
        let first = state.begin_generation();
        assert!(state.is_current(first));
        let second = state.begin_generation();
        assert!(!state.is_current(first));
        assert!(state.is_current(second));
    }

    #[test]
    fn superseded_generation_is_cancelled() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models().expect("grain_model.json should parse");
        let state = AppState::default();
        let old = state.begin_generation();
        let _new = state.begin_generation();
        let mut p = params();
        p.film_stock = "Kodak Tri-X 400".to_string();
        let stock = &stocks["Kodak Tri-X 400"];
        let cancel = || !state.is_current(old);
        let result = generate_grains_advanced_cancellable(
            stock,
            &p,
            variation_data().unwrap().get("Kodak Tri-X 400"),
            models.get("Kodak Tri-X 400"),
            &cancel,
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("superseded"));
    }

    #[test]
    fn full_generation_blocking_pipeline() {
        let state = AppState::default();
        let generation_id = state.begin_generation();
        let mut p = params();
        p.film_stock = "CineStill 800T".to_string();
        let frame = generate_grain_blocking(&state, &p, generation_id, &|| false).unwrap();
        assert_eq!(frame.width, 256);
        assert_eq!(frame.height, 256);
        assert_eq!(frame.data.len(), 256 * 256 * 4);
        assert!(frame.grain_count > 0);
        assert!(frame.data.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
        let state = AppState::default();
        let generation_id = state.begin_generation();
        let p = params();
        let cancelled = generate_grain_blocking(&state, &p, generation_id, &|| true);
        assert!(cancelled.is_err());
    }

    #[test]
    fn resize_premultiplied_preserves_colour_on_alpha_edges() {
        let mut img: RgbaImage = ImageBuffer::new(3, 1);
        img.put_pixel(0, 0, Rgba([220, 200, 180, 255]));
        img.put_pixel(1, 0, Rgba([0, 0, 0, 0]));
        img.put_pixel(2, 0, Rgba([220, 200, 180, 255]));
        let up = resize_rgba_premultiplied(&img, 9, 1);
        let mut checked = 0;
        for x in 0..9 {
            let pixel = up.get_pixel(x, 0);
            if pixel[3] > 20 && pixel[3] < 240 {
                checked += 1;
                assert!((pixel[0] as i32 - 220).abs() <= 4, "R {} at x={}", pixel[0], x);
                assert!((pixel[1] as i32 - 200).abs() <= 4, "G {} at x={}", pixel[1], x);
                assert!((pixel[2] as i32 - 180).abs() <= 4, "B {} at x={}", pixel[2], x);
            }
        }
        assert!(checked > 0, "expected transparent edge pixels");
        let same = resize_rgba_premultiplied(&img, 3, 1);
        assert_eq!(same.get_pixel(0, 0).0, [220, 200, 180, 255]);
    }

    #[test]
    fn compositing_handles_base_alpha_and_overlay_response() {
        let out = composite_pixel(Rgba([0, 0, 0, 0]), Rgba([200, 100, 50, 128]), false);
        assert!((out[3] as i32 - 128).abs() <= 1, "alpha {}", out[3]);
        assert_eq!([out[0], out[1], out[2]], [200, 100, 50]);

        let out = composite_pixel(Rgba([100, 100, 100, 255]), Rgba([200, 200, 200, 128]), false);
        assert!((out[0] as i32 - 150).abs() <= 1, "flat {}", out[0]);
        assert_eq!(out[3], 255);

        let black = composite_pixel(Rgba([0, 0, 0, 255]), Rgba([255, 255, 255, 255]), true);
        assert_eq!(black[0], 0);
        let white = composite_pixel(Rgba([255, 255, 255, 255]), Rgba([128, 128, 128, 255]), true);
        assert_eq!(white[0], 255);
        let mid = composite_pixel(Rgba([140, 140, 140, 255]), Rgba([200, 200, 200, 128]), true);
        let flat = composite_pixel(Rgba([140, 140, 140, 255]), Rgba([200, 200, 200, 128]), false);
        assert!(mid[0] > flat[0], "overlay upper-midtone {} should exceed flat {}", mid[0], flat[0]);
    }

    #[test]
    fn composite_images_matches_dimensions() {
        let base = ImageBuffer::from_pixel(2, 2, Rgba([10u8, 20, 30, 255]));
        let grain = ImageBuffer::from_pixel(2, 2, Rgba([200u8, 200, 200, 0]));
        let same = composite_images(&base, &grain, false).unwrap();
        assert_eq!(same.get_pixel(0, 0).0, [10, 20, 30, 255]);
        let wrong = ImageBuffer::from_pixel(1, 2, Rgba([0u8, 0, 0, 0]));
        assert!(composite_images(&base, &wrong, false).is_err());
    }

    #[test]
    fn sanitize_png_filename_rejects_paths_and_non_png() {
        assert_eq!(
            sanitize_png_filename("grain_Kodak_Tri-X_400.png").unwrap(),
            "grain_Kodak_Tri-X_400.png"
        );
        assert_eq!(sanitize_png_filename("UPPER.PNG").unwrap(), "UPPER.PNG");
        for bad in ["", "../evil.png", "/tmp/evil.png", "sub/evil.png", "evil.jpg", ".hidden.png", "a\\b.png"] {
            assert!(sanitize_png_filename(bad).is_err(), "should reject {:?}", bad);
        }
    }

    #[test]
    fn write_png_unique_does_not_overwrite() {
        let dir = std::env::temp_dir().join(format!("fgp-png-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img = ImageBuffer::from_pixel(2, 2, Rgba([1u8, 2, 3, 255]));
        let first = write_png_unique(&dir, "grain.png", &img).unwrap();
        let second = write_png_unique(&dir, "grain.png", &img).unwrap();
        assert_eq!(first, "grain.png");
        assert_eq!(second, "grain-1.png");
        assert!(dir.join(&first).is_file());
        assert!(dir.join(&second).is_file());
        let decoded = decode_oriented_image(&std::fs::read(dir.join(&first)).unwrap()).unwrap();
        assert_eq!(decoded.dimensions(), (2, 2));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn decode_oriented_image_applies_exif_orientation() {
        // 64x32 JPEG with EXIF Orientation=6 (rotate 90 CW); oriented size is 32x64.
        let fixture = concat!(
            "/9j/4AAQSkZJRgABAQAASABIAAD/4QBYRXhpZgAATU0AKgAAAAgAAgESAAMAAAABAAYAAIdpAAQAAAABAAAAJgAAAAAAA6ABAAMA",
            "AAABAAEAAKACAAQAAAABAAAAQKADAAQAAAABAAAAIAAAAAD/7QA4UGhvdG9zaG9wIDMuMAA4QklNBAQAAAAAAAA4QklNBCUAAAAA",
            "ABDUHYzZjwCyBOmACZjs+EJ+/8AAEQgAIABAAwEiAAIRAQMRAf/EAB8AAAEFAQEBAQEBAAAAAAAAAAABAgMEBQYHCAkKC//EALUQ",
            "AAIBAwMCBAMFBQQEAAABfQECAwAEEQUSITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYXGBkaJSYnKCkqNDU2Nzg5OkNE",
            "RUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6Slpqeoqaqys7S1tre4ubrCw8TFxsfIycrS",
            "09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+v/EAB8BAAMBAQEBAQEBAQEAAAAAAAABAgMEBQYHCAkKC//EALURAAIBAgQEAwQH",
            "BQQEAAECdwABAgMRBAUhMQYSQVEHYXETIjKBCBRCkaGxwQkjM1LwFWJy0QoWJDThJfEXGBkaJicoKSo1Njc4OTpDREVGR0hJSlNU",
            "VVZXWFlaY2RlZmdoaWpzdHV2d3h5eoKDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ",
            "2uLj5OXm5+jp6vLz9PX29/j5+v/bAEMAAgICAgICAwICAwUDAwMFBgUFBQUGCAYGBgYGCAoICAgICAgKCgoKCgoKCgwMDAwMDA4O",
            "Dg4ODw8PDw8PDw8PD//bAEMBAgICBAQEBwQEBxALCQsQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ",
            "EBAQEBAQEP/dAAQABP/aAAwDAQACEQMRAD8A/cr4g+P/AAn8LvB2qePfHF+um6Lo8Xm3EzAnAJCqqqMlndiFVRyWIAr8b/iB/wAF",
            "d9Vl1Kaz+EvgSE2aE7LnV5neSRR/EYLcoE/7+tX13/wU9Yp+yNrx9dQ03/0oWv5mLJhJaaih5zCg/wDI0daRirXGld2P1R/4e0/t",
            "C548PeGP+/Vz/wDJdH/D2n9oX/oXvDH/AH6uf/kuvu7wT45+H2meC9CsBomlx/Z7G1Q/6JBywiUHPydSetdOfiR4AU4/sfTMjP8A",
            "y6QdP++KyjO6Tsb1acIycbvT+u5+dX/D2n9oX/oXvDH/AH6uf/kugf8ABWn9oXP/ACL3hj/v1c//ACXX6L/8LI+Hv/QG0wd/+PSD",
            "/wCIrlfHfjn4eaj4L16w/sXTH+02Fyg/0SD7zRMFx8nY9DTlOyvYKdOEpKN3r/Xc+a/AH/BXjV4tShtPiz4Dh+xuRvuNImdJI1P8",
            "QguC4f8A7+r9a/ZD4d/ELwl8VfBml+P/AANfrqWi6xF5sEygqeCVZWU4KujAqynkEEV/GPfMI7SwQcARSAfTz5K/pe/4JesX/ZK0",
            "ck/8xLUv/R1XJK1zCSs7H//Q+7/+CohI/ZD18jtqGmf+lC1/MppEgMV/uOAIUJ+nnxV/aH8Rfh54R+K3grVfh947sF1LQ9Zi8q4h",
            "YlTgEMrKw5V0YBlYchgCK/Ff4h/8Edtft9Vmvfg78QIBZuSY7bWYXjljU/wm4tw4k47+Uv0q4vSw07O58GT/ABw1iyuJbKLzWigY",
            "opCsQQpwMEcYwOKgHx513j5Zxj/ZfvX1F/w6U/ahXhfFPhnA6f6Rdf8AyHS/8Olf2o/+hp8M/wDgRdf/ACHWcYWSVzerUhKTlZ6/",
            "12Plz/hfOtEEBZxn/Yfn9Kkh+N+s3rx2EomCTMqHKsFAY4JPGMYr6f8A+HSv7Uf/AENPhn/wIuv/AJDpP+HSn7ULcN4p8M4PX/SL",
            "r/5DolC6tcKVSEZKVnp/XY/L7WJAIrHacgxSEH1Bnlr+mP8A4JbEn9kbRie+p6l/6Or4z+H3/BHbxFc6pDe/GH4gW/2NCPMt9Hhe",
            "SWRR/CJ7gII/r5TfSv2n+G/w58H/AAl8E6V8PfAdgum6Jo0XlQQqSx5JZndjyzuxLMx5JJNaSeljCTu7n//Z",
        );
        let bytes = general_purpose::STANDARD.decode(fixture).unwrap();
        let decoded = decode_oriented_image(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (32, 64));

        let mut png_img: RgbaImage = ImageBuffer::new(2, 3);
        png_img.put_pixel(0, 0, Rgba([9, 8, 7, 255]));
        let mut cursor = Cursor::new(Vec::new());
        png_img.write_to(&mut cursor, ImageFormat::Png).unwrap();
        let decoded = decode_oriented_image(cursor.get_ref()).unwrap();
        assert_eq!(decoded.dimensions(), (2, 3));
        assert_eq!(decoded.get_pixel(0, 0).0, [9, 8, 7, 255]);

        assert!(decode_oriented_image(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>").is_err());
        assert!(decode_oriented_image(b"not an image").is_err());
    }

    #[test]
    fn renders_visible_grain_and_writes_previews() {
        let stocks = load_film_stock_data().expect("fixed.json parses");
        let models = grain_models().expect("grain_model.json parses");
        let p = params();
        let render = |name: &str| -> (usize, f32, f32, f32, Vec<u8>) {
            let stock = &stocks[name];
            let grains = generate_grains_advanced(stock, &p, None, models.get(name)).unwrap();
            let mean_op = grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32;
            let mean_size = grains.iter().map(|g| g.size).sum::<f32>() / grains.len() as f32;
            let aging = compute_aging_effects(0.0, 20.0, &stock.basic_info.film_type);
            let data = render_grains_parallel(&grains, &p, stock, aging).unwrap();
            let npx = data.len() / 4;
            let mut a_sum: u64 = 0;
            for i in 0..npx {
                a_sum += data[i * 4 + 3] as u64;
            }
            (grains.len(), mean_op, mean_size, a_sum as f32 / npx as f32, data)
        };

        let (tri_n, tri_op, tri_size, tri_a, _) = render("Kodak Tri-X 400");
        let (vel_n, vel_op, vel_size, vel_a, _) = render("Fuji Velvia 50");
        assert!(tri_n > 0 && vel_n > 0, "grains should be generated");
        assert!(tri_a > 0.0 && vel_a > 0.0, "render should contain visible grain");
        assert!(tri_op > vel_op, "Tri-X grain opacity ({:.3}) should exceed Velvia ({:.3})", tri_op, vel_op);
        assert!(tri_size > vel_size, "Tri-X grain size ({:.3}) should exceed Velvia ({:.3})", tri_size, vel_size);

        let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/preview");
        std::fs::create_dir_all(&out).ok();
        for name in [
            "Kodak Tri-X 400",
            "Kodak T-Max 100",
            "Kodak Portra 400",
            "Kodak Ektar 100",
            "Fuji Velvia 50",
            "Fuji Acros 100",
            "Ilford HP5 Plus",
            "CineStill 800T",
            "Kodak Vision3 250D",
            "CineStill 400D",
        ] {
            let stock = &stocks[name];
            let grains = generate_grains_advanced(stock, &p, None, models.get(name)).unwrap();
            let aging = compute_aging_effects(0.0, 20.0, &stock.basic_info.film_type);
            let data = render_grains_parallel(&grains, &p, stock, aging).unwrap();
            let mut img: RgbaImage = ImageBuffer::from_raw(p.width, p.height, data).expect("valid image buffer");
            for px in img.pixels_mut() {
                let a = px[3] as u16;
                px[0] = ((px[0] as u16 * a) / 255) as u8;
                px[1] = ((px[1] as u16 * a) / 255) as u8;
                px[2] = ((px[2] as u16 * a) / 255) as u8;
                px[3] = 255;
            }
            let file = out.join(format!("{}.png", name.replace(' ', "_")));
            img.save(&file).expect("preview should save");
        }
    }

    #[test]
    fn grain_is_resolution_independent() {
        let stocks = load_film_stock_data().expect("fixed.json parses");
        let models = grain_models().expect("grain_model.json parses");
        let stats = |w: u32, h: u32| {
            let mut p = params();
            p.width = w;
            p.height = h;
            let grains = generate_grains_advanced(&stocks["Kodak Tri-X 400"], &p, None, models.get("Kodak Tri-X 400"))
                .expect("generation should succeed");
            let mean = grains.iter().map(|g| g.size).sum::<f32>() / grains.len() as f32;
            (grains.len(), mean)
        };
        let (n_lo, s_lo) = stats(1024, 1024);
        let (n_hi, s_hi) = stats(2048, 2048);
        assert_eq!(n_lo, n_hi, "grain count must not grow with canvas resolution");
        assert!((s_hi / s_lo - 2.0).abs() < 0.05, "grain size should double when the canvas doubles: {:.2} -> {:.2}", s_lo, s_hi);
        let (n_small, s_small) = stats(512, 512);
        assert!((n_small as f32 / n_lo as f32 - 0.25).abs() < 0.01, "small canvases keep area-scaled density");
        assert!((s_small / s_lo - 1.0).abs() < 0.05, "small canvases keep the baseline grain size: {:.3} vs {:.3}", s_small, s_lo);
    }

    #[test]
    fn color_crossover_shifts_colour_films_only() {
        let cross = ColorCrossover {
            red_to_green: 0.05,
            red_to_blue: 0.03,
            green_to_red: 0.04,
            green_to_blue: 0.05,
            blue_to_red: 0.02,
            blue_to_green: 0.02,
        };
        let mut c = [0.7f32, 0.7, 0.7];
        apply_color_crossover(&mut c, &cross);
        assert!(
            (c[0] - 0.7).abs() > 0.005 || (c[1] - 0.7).abs() > 0.005 || (c[2] - 0.7).abs() > 0.005,
            "crossover should visibly shift the colour: {:?}",
            c
        );
        let bw = ColorCrossover {
            red_to_green: 1.0,
            red_to_blue: 1.0,
            green_to_red: 1.0,
            green_to_blue: 1.0,
            blue_to_red: 1.0,
            blue_to_green: 1.0,
        };
        let mut d = [0.7f32, 0.7, 0.7];
        apply_color_crossover(&mut d, &bw);
        assert_eq!(d, [0.7, 0.7, 0.7]);
    }
}
