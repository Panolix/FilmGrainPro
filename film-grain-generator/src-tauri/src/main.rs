// Hides the Windows console window in release builds; `tauri dev` keeps the console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use image::{DynamicImage, ImageBuffer, ImageDecoder, ImageFormat, ImageReader, Rgba, Rgba32FImage, RgbaImage};
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{Cursor, Write};
use std::path::{Component, Path};
use std::sync::{Arc, Mutex, OnceLock};
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::ipc::Response as IpcResponse;

const GRAIN_MAGIC: u32 = 0x4647_5031;
const GRAIN_HEADER_LEN: usize = 32;
const MIN_CANVAS: u32 = 16;
const MAX_CANVAS: u32 = 4096;
const MAX_UPLOAD_BASE64_BYTES: usize = 48 * 1024 * 1024;
const MAX_IMAGE_EDGE: u32 = 16_384;
const MAX_IMAGE_PIXELS: u64 = 32_000_000;
const MAX_STORED_FRAMES: usize = 4;
use rand::prelude::*;
use rayon::prelude::*;
use std::collections::HashMap;
use base64::{Engine as _, engine::general_purpose};

mod mov_export;
mod app_settings;
#[path = "../../upstream-120/src-tauri/src/mod.rs"]
mod upstream_engine;

fn engine_window(app: &tauri::AppHandle, engine: app_settings::Engine) -> Result<(), String> {
    use tauri::Manager;
    let (label, page, title) = match engine {
        app_settings::Engine::Classic => ("main", "index.html", "Film Grain Generator — Classic"),
        app_settings::Engine::Simulation => ("upstream-lab", "upstream-120/index.html", "Film Grain Generator — Simulation"),
    };
    if let Some(window) = app.get_webview_window(label) {
        window.show().map_err(|e| e.to_string())?;
        if window.is_minimized().map_err(|e| e.to_string())? { window.unminimize().map_err(|e| e.to_string())?; }
        return window.set_focus().map_err(|e| e.to_string());
    }
    if engine == app_settings::Engine::Simulation
        && app_settings::get_app_settings().map_or(true, |s|
            s.simulation.ui_values.get("gpuAcceleration").map(String::as_str) != Some("off"))
    {
        std::thread::spawn(upstream_engine::simulation::warm_gpu);
    }
    tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App(page.into()))
        .title(title).inner_size(1400.0, 900.0).visible(false).build().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn open_engine(app: tauri::AppHandle, engine: app_settings::Engine) -> Result<(), String> {
    engine_window(&app, engine)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FilmStock {
    basic_info: BasicInfo,
    grain_structure: GrainStructure,
    size_metrics: SizeMetrics,
    visual_properties: VisualProperties,
    color_properties: ColorProperties,
    special_effects: SpecialEffects,
    algorithmic_data: AlgorithmicData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BasicInfo {
    name: String,
    iso: u32,
    #[serde(rename = "type")]
    film_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GrainStructure {
    crystal_type: String,
    shape: String,
    aspect_ratio: Vec<f32>,
    orientation: String,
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
    size_distribution: String,
    size_variation_coeff: f32,
    density_per_mm2: u32,
    spacing_pattern: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VisualProperties {
    opacity_range: Vec<f32>,
    contrast_level: String,
    edge_definition: String,
    opacity_variation: f32,
    highlight_visibility: String,
    shadow_visibility: String,
    midtone_prominence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ColorProperties {
    primary_cast: String,
    rgb_ranges: Vec<RgbRange>,
    color_variation: String,
    saturation_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RgbRange {
    r: Vec<u8>,
    g: Vec<u8>,
    b: Vec<u8>,
    weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SpecialEffects {
    halation: String,
    halation_color: String,
    halation_radius: f32,
    unique_artifacts: Vec<String>,
    light_interaction: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AlgorithmicData {
    clustering_algorithm: String,
    distribution_function: String,
    spatial_correlation: f32,
    fractal_dimension: f32,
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
    notes: String,
}

// Sourced grain model (from grain_model.json; manufacturer datasheet values where
// available, otherwise a clearly-labelled estimate). Used to drive grain amplitude
// from real graininess measurements instead of arbitrary constants.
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

// Datasheet push-processing data (from grain_model.json)
#[derive(Debug, Clone, Deserialize)]
struct PushData {
    rated: Option<u32>,
    ei: Option<Vec<u32>>,
    stops: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct EiRange {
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

fn load_grain_models() -> Result<HashMap<String, GrainModel>, String> {
    let data = include_str!("../../grain_model.json");
    let parsed: GrainModelFile = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse grain_model.json: {}", e))?;
    Ok(parsed.films)
}

fn grain_models() -> &'static HashMap<String, GrainModel> {
    static CACHE: std::sync::OnceLock<HashMap<String, GrainModel>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| load_grain_models().unwrap_or_default())
}

// The film data files are parsed once and cached, instead of on every generate_grain call.
fn film_stocks_cached() -> &'static HashMap<String, FilmStock> {
    static CACHE: std::sync::OnceLock<HashMap<String, FilmStock>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| load_film_stock_data().unwrap_or_default())
}

fn enhanced_data_cached() -> &'static HashMap<String, EnhancedFilmData> {
    static CACHE: std::sync::OnceLock<HashMap<String, EnhancedFilmData>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| load_enhanced_film_data().unwrap_or_default())
}

fn variation_data_cached() -> &'static HashMap<String, VariationData> {
    static CACHE: std::sync::OnceLock<HashMap<String, VariationData>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| load_variation_data().unwrap_or_default())
}

// Raw JSON caches for get_film_info, which needs fields not modelled by FilmStock.
fn fixed_json_cached() -> &'static serde_json::Value {
    static CACHE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        serde_json::from_str(include_str!("../../fixed.json")).unwrap_or(serde_json::Value::Null)
    })
}

fn grain_json_cached() -> &'static serde_json::Value {
    static CACHE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        serde_json::from_str(include_str!("../../grain_model.json")).unwrap_or(serde_json::Value::Null)
    })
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

// Documented push latitude (in stops) for a film, from its datasheet push table or
// EI range; falls back to a class default when the film publishes neither.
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
// Pushing within the film's documented latitude raises grain strongly; beyond it the
// response flattens; pulling lowers grain. Films with more push latitude (e.g. Tri-X to
// +3, Portra 800 to +2, Velvia only +1) therefore respond differently at the same setting.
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

// Translate the sourced morphology family into the shape keys the renderer understands.
fn normalize_shape_key(raw: &str) -> String {
    match raw {
        "tabular" | "T-grain" | "t-grain" | "core-shell" | "core_shell" => "tabular".to_string(),
        "Sigma grain" | "sigma" | "Sigma" => "Sigma grain".to_string(),
        "irregular" | "cubic" | "fine_irregular" => "irregular".to_string(),
        other => other.to_string(),
    }
}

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
    #[serde(default)]
    optical_softening: bool,
    grain_density: u32,
    width: u32,
    height: u32,
    background: String,
    film_age_years: Option<f32>,  // 0-10 years
    storage_temp: Option<f32>,    // -18 to 25°C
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
        if u64::from(self.width) * u64::from(self.height) > 4096 * 2160 {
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

#[derive(Debug)]
struct GrainResult {
    data: Vec<u8>,
    width: u32,
    height: u32,
    generation_time_ms: u64,
    grain_count: usize,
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


#[derive(Default)]
struct FrameStore {
    frames: HashMap<u32, Arc<GrainResult>>,
    order: VecDeque<u32>,
}

#[derive(Default)]
struct AppStateInner {
    next_frame_id: AtomicU32,
    latest_generation: AtomicU32,
    frames: Mutex<FrameStore>,
    preview_worker: Mutex<()>,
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

    fn store_frame(&self, frame: GrainResult) -> u32 {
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

    fn get_frame(&self, frame_id: u32) -> Result<Arc<GrainResult>, String> {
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
fn grain_payload(frame_id: u32, frame: &GrainResult) -> Vec<u8> {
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

fn encode_grain_response(frame_id: u32, frame: &GrainResult) -> IpcResponse {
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
async fn generate_grain(state: tauri::State<'_, AppState>, params: GrainParams) -> Result<IpcResponse, String> {
    params.validate()?;
    let app = state.inner().clone();
    let id = app.begin_generation();
    let worker = app.clone();
    let frame = tauri::async_runtime::spawn_blocking(move || {
        let _guard = worker.inner.preview_worker.lock().unwrap_or_else(|p| p.into_inner());
        generate_grain_frame_cancellable(&params, &|| !worker.is_current(id))
    }).await.map_err(|e| format!("Generation task failed: {}", e))??;
    if !app.is_current(id) { return Err("Generation superseded".into()); }
    let frame_id = app.store_frame(frame);
    let frame = app.get_frame(frame_id)?;
    Ok(encode_grain_response(frame_id, &frame))
}

fn generate_grain_frame(params: &GrainParams) -> Result<GrainResult, String> {
    generate_grain_frame_cancellable(params, &|| false)
}

fn generate_grain_frame_cancellable(params: &GrainParams, cancel: &(dyn Fn() -> bool + Sync)) -> Result<GrainResult, String> {
    params.validate()?;
    if cancel() { return Err("Generation superseded".into()); }
    let start_time = std::time::Instant::now();
    
    // Data files are parsed once and cached across calls (see film_stocks_cached etc.)
    let film_stocks = film_stocks_cached();
    let stock = film_stocks.get(&params.film_stock)
        .ok_or_else(|| format!("Film stock '{}' not found", params.film_stock))?;

    // Authentic per-film variation coefficients (cached)
    let variation_stock = variation_data_cached().get(&params.film_stock);

    // Sourced grain model (manufacturer graininess / morphology), cached after first use
    let grain_model = grain_models().get(&params.film_stock);

    // Generate grains using advanced algorithms with enhancements
    let _start_time = std::time::Instant::now();
    let mut grains = generate_grains_advanced_cancellable(stock, params, variation_stock, grain_model, cancel)?;
    let _generation_time = _start_time.elapsed();

    // 🆕 ENHANCEMENT 14: Apply halation effects for CineStill films
    if cancel() { return Err("Generation superseded".into()); }
    apply_halation_effect(&mut grains, grain_model, params);
    
    // Render on the CPU (multi-threaded via Rayon)
    let aging = compute_aging_effects(
        params.film_age_years.unwrap_or(0.0),
        params.storage_temp.unwrap_or(20.0),
        &stock.basic_info.film_type,
    );
    let image_data = render_grains_parallel_cancellable(&grains, params, stock, aging, Some(cancel))?;
    
    let generation_time = start_time.elapsed().as_millis() as u64;
    
    Ok(GrainResult {
        data: image_data,
        width: params.width,
        height: params.height,
        generation_time_ms: generation_time,
        grain_count: grains.len(),
    })
}

fn load_enhanced_film_data() -> Result<HashMap<String, EnhancedFilmData>, String> {
    let enhanced_data = include_str!("../../more.json");
    let parsed: HashMap<String, EnhancedFilmData> = serde_json::from_str(enhanced_data)
        .map_err(|e| format!("Failed to parse enhanced film data: {}", e))?;
    Ok(parsed)
}

fn load_variation_data() -> Result<HashMap<String, VariationData>, String> {
    let variation_data = include_str!("../../variation.json");
    let parsed: HashMap<String, VariationData> = serde_json::from_str(variation_data)
        .map_err(|e| format!("Failed to parse variation data: {}", e))?;
    Ok(parsed)
}


fn load_film_stock_data() -> Result<HashMap<String, FilmStock>, String> {
    // Load comprehensive film stock data
    let json_data = include_str!("../../fixed.json");
    let stocks_json: serde_json::Value = serde_json::from_str(json_data)
        .map_err(|e| format!("Failed to parse fixed.json: {}", e))?;
    
    let mut stocks = HashMap::new();
    
    // Parse all film stocks from comprehensive JSON
    if let Some(obj) = stocks_json.as_object() {
        for (name, stock_data) in obj {
            if let Ok(film_stock) = parse_comprehensive_film_stock(name, stock_data) {
                stocks.insert(name.clone(), film_stock);
            }
        }
    }
    
    println!("Loaded {} film stocks from comprehensive database", stocks.len());
    
    // If JSON parsing fails, fall back to hardcoded stocks
    if stocks.is_empty() {
    
    let tri_x = FilmStock {
        basic_info: BasicInfo {
            name: "Kodak Tri-X 400".to_string(),
            iso: 400,
            film_type: "bw".to_string(),
        },
        grain_structure: GrainStructure {
            crystal_type: "cubic".to_string(),
            shape: "irregular".to_string(),
            aspect_ratio: vec![1.0, 1.0],
            orientation: "random".to_string(),
            clustering: "moderate".to_string(),
            cluster_size: "2-4_grains".to_string(),
            edge_type: "sharp".to_string(),
        },
        size_metrics: SizeMetrics {
            min_size_um: 0.5,
            max_size_um: 2.0,
            avg_size_um: 0.8,
            size_distribution: "bimodal".to_string(),
            size_variation_coeff: 0.5,
            density_per_mm2: 800000,
            spacing_pattern: "random".to_string(),
        },
        visual_properties: VisualProperties {
            opacity_range: vec![0.2, 0.8],
            contrast_level: "high".to_string(),
            edge_definition: "sharp".to_string(),
            opacity_variation: 0.7,
            highlight_visibility: "low".to_string(),
            shadow_visibility: "high".to_string(),
            midtone_prominence: "medium".to_string(),
        },
        color_properties: ColorProperties {
            primary_cast: "neutral".to_string(),
            rgb_ranges: vec![RgbRange {
                r: vec![200, 255],
                g: vec![200, 255],
                b: vec![200, 255],
                weight: 1.0,
            }],
            color_variation: "low".to_string(),
            saturation_level: "low".to_string(),
        },
        special_effects: SpecialEffects {
            halation: "mild".to_string(),
            halation_color: "#ffffff".to_string(),
            halation_radius: 1.0,
            unique_artifacts: vec![],
            light_interaction: "normal".to_string(),
        },
        algorithmic_data: AlgorithmicData {
            clustering_algorithm: "poisson".to_string(),
            distribution_function: "normal(0.8, 0.5)".to_string(),
            spatial_correlation: 0.2,
            fractal_dimension: 1.2,
        },
    };
    
    stocks.insert("Kodak Tri-X 400".to_string(), tri_x.clone());
    
    // Add other stocks with different characteristics
    let mut hp5 = tri_x.clone();
    hp5.basic_info.name = "Ilford HP5 Plus".to_string();
    hp5.size_metrics.density_per_mm2 = 900000;
    hp5.algorithmic_data.spatial_correlation = 0.25;
    stocks.insert("Ilford HP5 Plus".to_string(), hp5);
    
    let mut tmax400 = tri_x.clone();
    tmax400.basic_info.name = "Kodak T-Max 400".to_string();
    tmax400.grain_structure.crystal_type = "tabular".to_string();
    tmax400.grain_structure.shape = "flat".to_string();
    tmax400.grain_structure.aspect_ratio = vec![3.0, 1.0];
    tmax400.size_metrics.min_size_um = 0.4;
    tmax400.size_metrics.max_size_um = 1.5;
    tmax400.size_metrics.avg_size_um = 0.7;
    tmax400.size_metrics.density_per_mm2 = 1000000;
    tmax400.visual_properties.opacity_range = vec![0.1, 0.7];
    stocks.insert("Kodak T-Max 400".to_string(), tmax400.clone());
    
    let mut tmax100 = tmax400.clone();
    tmax100.basic_info.name = "Kodak T-Max 100".to_string();
    tmax100.basic_info.iso = 100;
    tmax100.size_metrics.min_size_um = 0.3;
    tmax100.size_metrics.max_size_um = 1.0;
    tmax100.size_metrics.avg_size_um = 0.5;
    tmax100.size_metrics.density_per_mm2 = 1200000;
    tmax100.visual_properties.opacity_range = vec![0.1, 0.6];
    stocks.insert("Kodak T-Max 100".to_string(), tmax100);
    
    // Add more film stocks from your JSON data
    let mut portra400 = tri_x.clone();
    portra400.basic_info.name = "Kodak Portra 400".to_string();
    portra400.basic_info.film_type = "color".to_string();
    portra400.size_metrics.density_per_mm2 = 750000;
    portra400.color_properties.rgb_ranges = vec![
        RgbRange { r: vec![220, 255], g: vec![200, 240], b: vec![180, 220], weight: 1.0 }
    ];
    stocks.insert("Kodak Portra 400".to_string(), portra400.clone());
    
    let mut portra800 = portra400.clone();
    portra800.basic_info.name = "Kodak Portra 800".to_string();
    portra800.basic_info.iso = 800;
    portra800.size_metrics.density_per_mm2 = 650000;
    portra800.size_metrics.avg_size_um = 1.2;
    stocks.insert("Kodak Portra 800".to_string(), portra800);
    
    let mut ektar100 = tri_x.clone();
    ektar100.basic_info.name = "Kodak Ektar 100".to_string();
    ektar100.basic_info.iso = 100;
    ektar100.basic_info.film_type = "color".to_string();
    ektar100.size_metrics.density_per_mm2 = 1400000;
    ektar100.size_metrics.avg_size_um = 0.4;
    ektar100.color_properties.rgb_ranges = vec![
        RgbRange { r: vec![240, 255], g: vec![220, 255], b: vec![200, 240], weight: 1.0 }
    ];
    stocks.insert("Kodak Ektar 100".to_string(), ektar100);
    
    let mut fuji400h = tri_x.clone();
    fuji400h.basic_info.name = "Fuji Pro 400H".to_string();
    fuji400h.basic_info.film_type = "color".to_string();
    fuji400h.size_metrics.density_per_mm2 = 850000;
    fuji400h.color_properties.rgb_ranges = vec![
        RgbRange { r: vec![210, 250], g: vec![220, 255], b: vec![200, 240], weight: 1.0 }
    ];
    stocks.insert("Fuji Pro 400H".to_string(), fuji400h);
    
    let mut cinestill800t = tri_x.clone();
    cinestill800t.basic_info.name = "CineStill 800T".to_string();
    cinestill800t.basic_info.iso = 800;
    cinestill800t.basic_info.film_type = "color".to_string();
    cinestill800t.size_metrics.density_per_mm2 = 600000;
    cinestill800t.size_metrics.avg_size_um = 1.4;
    cinestill800t.special_effects.halation = "strong".to_string();
    cinestill800t.color_properties.rgb_ranges = vec![
        RgbRange { r: vec![200, 255], g: vec![180, 220], b: vec![220, 255], weight: 1.0 }
    ];
    stocks.insert("CineStill 800T".to_string(), cinestill800t);
    
    } // End of fallback block
    
    Ok(stocks)
}

fn generate_grains_advanced(stock: &FilmStock, params: &GrainParams, variation_data: Option<&VariationData>, model: Option<&GrainModel>) -> Result<Vec<Grain>, String> {
    generate_grains_advanced_cancellable(stock, params, variation_data, model, &|| false)
}

// Preserve the established 3840x2160 grain appearance at native pixel scale.
// UHD previously used sqrt((3840*2160)/(1024*1024)) = 2.8125.
const GRAIN_REFERENCE_AREA: f32 = 3840.0 * 2160.0;
const GRAIN_PIXEL_SCALE: f32 = 2.8125;
const SOFTENING_SIGMA_PX: f32 = 0.45 * GRAIN_PIXEL_SCALE;

fn generate_grains_advanced_cancellable(stock: &FilmStock, params: &GrainParams, variation_data: Option<&VariationData>, model: Option<&GrainModel>, cancel: &(dyn Fn() -> bool + Sync)) -> Result<Vec<Grain>, String> {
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

    // The canvas is a pixel-space grain plate for compositing. Keep grain size
    // fixed to the UHD native-pixel reference and scale count with area.
    let canvas_area_ratio = (params.width as f32 * params.height as f32) / GRAIN_REFERENCE_AREA;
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
        ((70000.0 * canvas_area_ratio * user_density_multiplier * size_scale) as usize).max(1);
    println!("Grain: {} | index {:.2} | mean {:.2} um | {:.1}x | {} grains",
             stock.basic_info.name, gi, mean_size_um, user_density_multiplier, final_grain_count);

    // Generate grains with spatial correlation
    // 🚀 NEW: Generate grain positions using clustering data as pattern indicator
    let pattern = if stock.grain_structure.clustering == "heavy" { "clustered" } else { "random" };
    let grain_positions = generate_pattern_based_positions(pattern, params, final_grain_count, &mut rng);
    
    for (index, (x, y)) in grain_positions.iter().enumerate() {
        if index % 4096 == 0 && cancel() { return Err("Generation superseded".into()); }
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
        // Keep the old UHD minimum size and rasterisation path at every resolution.
        let min_render_size = 0.56 * GRAIN_PIXEL_SCALE;
        let mut size = (base_size * size_factor * params.size_multiplier * GRAIN_PIXEL_SCALE)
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
        if let Some(age_years) = params.film_age_years {
            if age_years > 0.0 {
                let storage_temp = params.storage_temp.unwrap_or(20.0);
                let aging = compute_aging_effects(age_years, storage_temp, &stock.basic_info.film_type);
                opacity = (opacity * aging.grain_boost).min(0.85);
            }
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
    if !(sigma > 0.05) {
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

    let source = img.as_raw();
    // Independent rows/pixels run on the existing Rayon pool. The arithmetic and
    // premultiplied-alpha kernel match upstream; only traversal is parallel.
    let stride = w as usize * 4;
    let mut tmp = vec![0f32; n * 4];
    tmp.par_chunks_mut(stride).enumerate().for_each(|(y, row)| {
        for x in 0..w as usize {
            let mut acc = [0f32; 4];
            for (ki, k) in kernel.iter().enumerate() {
                let sx = (x as i32 + ki as i32 - radius).clamp(0, w as i32 - 1) as usize;
                let o = y * stride + sx * 4;
                let alpha = source[o + 3] as f32;
                for c in 0..3 { acc[c] += source[o + c] as f32 * alpha / 255.0 * k; }
                acc[3] += alpha * k;
            }
            row[x * 4..x * 4 + 4].copy_from_slice(&acc);
        }
    });
    img.as_mut().par_chunks_mut(4).enumerate().for_each(|(i, pixel)| {
        let (x, y) = (i % w as usize, i / w as usize);
        let mut acc = [0f32; 4];
        for (ki, k) in kernel.iter().enumerate() {
            let sy = (y as i32 + ki as i32 - radius).clamp(0, h as i32 - 1) as usize;
            let o = sy * stride + x * 4;
            for c in 0..4 { acc[c] += tmp[o + c] * k; }
        }
        let alpha = acc[3].clamp(0.0, 255.0);
        pixel[3] = alpha.round() as u8;
        for c in 0..3 {
            pixel[c] = if alpha > 0.5 { (acc[c] / alpha * 255.0).clamp(0.0, 255.0).round() as u8 } else { 0 };
        }
    });
}

type PixelList = Vec<(u32, Rgba<u8>)>;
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
    for batch in grains.chunks(optimal_chunk_size * num_threads.min(8).max(1)) {
        if is_cancelled() { return Err("Generation superseded".into()); }
        let rendered_pixels: Result<Vec<PixelList>, String> = batch.par_chunks(optimal_chunk_size)
            .map(|chunk| {
                let mut pixels = Vec::with_capacity(chunk.len() * 16);
                for (index, grain) in chunk.iter().enumerate() {
                    if index % 64 == 0 && is_cancelled() { return Err("Generation superseded".into()); }
                    pixels.extend(render_grain_to_pixels(grain, stock, params)?);
                }
                Ok(pixels)
            }).collect();
        for pixel_chunk in rendered_pixels? {
            if is_cancelled() { return Err("Generation superseded".into()); }
            for (index, color) in pixel_chunk {
                blend_pixel(img.get_pixel_mut(index % params.width, index / params.width), color);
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
    // Match the existing UHD optical blur in pixel units at every resolution.
    if params.optical_softening { blur_rgba(&mut img, SOFTENING_SIGMA_PX); }
    if is_cancelled() { return Err("Generation superseded".into()); }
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
    // Parse strings like "2-4_grains", "3-5_grains", "single_grains"
    if cluster_size.contains("single") {
        return (1, 1); // No clustering
    }
    
    // Extract numbers from patterns like "2-4_grains"
    if let Some(dash_pos) = cluster_size.find('-') {
        if let Some(underscore_pos) = cluster_size.find('_') {
            let min_str = &cluster_size[..dash_pos];
            let max_str = &cluster_size[dash_pos + 1..underscore_pos];
            
            if let (Ok(min), Ok(max)) = (min_str.parse::<usize>(), max_str.parse::<usize>()) {
                return (min, max);
            }
        }
    }
    
    // Fallback based on clustering level
    match cluster_size {
        s if s.contains("heavy") => (3, 5),
        s if s.contains("moderate") => (2, 4),
        s if s.contains("light") => (2, 3),
        _ => (2, 3), // Default
    }
}

// 🚀 NEW: Generate pattern-based grain positions using JSON pattern data
fn generate_pattern_based_positions(pattern: &str, params: &GrainParams, count: usize, rng: &mut ThreadRng) -> Vec<(f32, f32)> {
    match pattern {
        // Clustering is handled in one place, by apply_realistic_clustering's
        // Thomas process; "clustered" films start from uniform random positions too.
        "clustered" => generate_random_positions(params, count, rng),
        "regular" => generate_regular_positions(params, count, rng),
        "poisson" => generate_poisson_positions(params, count, rng),
        _ => generate_random_positions(params, count, rng), // Default
    }
}

// Approximate N(0,1) from three uniforms (mean 0, variance 1).
fn approx_normal(rng: &mut ThreadRng) -> f32 {
    (rng.gen::<f32>() + rng.gen::<f32>() + rng.gen::<f32>() - 1.5) * 2.0
}

// Cheap deterministic per-pixel noise in 0..1 (stateless, so row-iteration and
// parallel callers stay consistent). Two multiply-xorshift rounds give proper
// bit avalanche - a single multiply leaves visible banding for small coordinates.
fn hash01(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

fn generate_random_positions(params: &GrainParams, count: usize, rng: &mut ThreadRng) -> Vec<(f32, f32)> {
    (0..count)
        .map(|_| (
            rng.gen::<f32>() * params.width as f32,
            rng.gen::<f32>() * params.height as f32,
        ))
        .collect()
}

fn generate_regular_positions(params: &GrainParams, count: usize, rng: &mut ThreadRng) -> Vec<(f32, f32)> {
    let mut positions = Vec::new();
    let grid_size = (count as f32).sqrt() as usize;
    let x_step = params.width as f32 / grid_size as f32;
    let y_step = params.height as f32 / grid_size as f32;
    
    for i in 0..grid_size {
        for j in 0..grid_size {
            if positions.len() >= count { break; }
            
            // Add some randomness to grid positions
            let x = (i as f32 * x_step) + rng.gen::<f32>() * x_step * 0.3;
            let y = (j as f32 * y_step) + rng.gen::<f32>() * y_step * 0.3;
            positions.push((x, y));
        }
    }
    
    // Fill remaining with random positions
    while positions.len() < count {
        positions.push((
            rng.gen::<f32>() * params.width as f32,
            rng.gen::<f32>() * params.height as f32,
        ));
    }
    
    positions
}

fn generate_poisson_positions(params: &GrainParams, count: usize, rng: &mut ThreadRng) -> Vec<(f32, f32)> {
    // Simplified Poisson disk sampling
    let mut positions: Vec<(f32, f32)> = Vec::new();
    let min_distance: f32 = 3.0; // Minimum distance between grains
    let max_attempts = 30;
    
    while positions.len() < count {
        let mut attempts = 0;
        let mut valid_position = None;
        
        while attempts < max_attempts {
            let candidate = (
                rng.gen::<f32>() * params.width as f32,
                rng.gen::<f32>() * params.height as f32,
            );
            
            let mut valid = true;
            for &(px, py) in &positions {
                let dx = candidate.0 - px;
                let dy = candidate.1 - py;
                if (dx * dx + dy * dy).sqrt() < min_distance {
                    valid = false;
                    break;
                }
            }
            
            if valid {
                valid_position = Some(candidate);
                break;
            }
            attempts += 1;
        }
        
        if let Some(pos) = valid_position {
            positions.push(pos);
        } else {
            // Fallback to random if we can't find valid Poisson position
            positions.push((
                rng.gen::<f32>() * params.width as f32,
                rng.gen::<f32>() * params.height as f32,
            ));
        }
    }
    
    positions
}

// 🚀 NEW: Get shape-specific size factor
fn get_shape_size_factor(shape: &str, rng: &mut ThreadRng) -> f32 {
    match shape {
        "Sigma grain" => rng.gen_range(0.95..1.05),      // Very uniform size
        "extremely_fine" => rng.gen_range(0.9..1.1),     // Consistent fine grain
        "fine_irregular" => rng.gen_range(0.8..1.3),     // Moderate variation
        "tabular" => rng.gen_range(0.7..1.4),            // T-grain variation
        "irregular" => rng.gen_range(0.6..1.6),          // High variation
        "cubic" => rng.gen_range(0.5..1.8),              // Very high variation
        _ => rng.gen_range(0.8..1.2),                     // Default variation
    }
}

// 🚀 NEW: Get shape-specific shape factor
fn get_shape_factor(shape: &str, rng: &mut ThreadRng) -> f32 {
    match shape {
        "Sigma grain" => rng.gen_range(0.95..1.05),      // Nearly circular
        "extremely_fine" => rng.gen_range(0.9..1.1),     // Very round
        "tabular" => rng.gen_range(0.6..0.9),            // Elongated platelets
        "fine_irregular" => rng.gen_range(0.8..1.2),     // Slightly irregular
        "irregular" => rng.gen_range(0.5..1.5),          // Quite irregular
        "cubic" => rng.gen_range(0.4..1.6),              // Very irregular
        _ => rng.gen_range(0.7..1.3),                     // Default
    }
}

// 🚀 NEW: Render color film grain with multi-layer simulation
#[derive(Debug, Clone, Copy)]
struct FilmTint {
    base: [u8; 3],
    variation: [i32; 3],
}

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

fn fallback_grain_color(stock: &FilmStock) -> [u8; 3] {
    if stock.basic_info.film_type == "bw" {
        [180, 180, 180]
    } else {
        [185, 180, 175]
    }
}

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
    if let Some(enhanced) = enhanced_data_cached().get(name) {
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

fn film_base_tints() -> Result<&'static HashMap<String, [u8; 3]>, String> {
    static CACHE: OnceLock<Result<HashMap<String, [u8; 3]>, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let stocks = film_stocks_cached();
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



// 🚀 NEW: Render B&W film grain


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
        || name.chars().any(|c| c.is_control() || ":*?\"<>|".contains(c))
        || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err("File name must be a visible .png file".to_string());
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") ||
        ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 &&
            stem.as_bytes()[3].is_ascii_digit()) {
        return Err("Reserved Windows file name".into());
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
    Err("Could not choose a unique file name in output directory".to_string())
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
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_IMAGE_PIXELS { return Err("Base image exceeds 32 megapixels".into()); }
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
        return Err("Base image is too large (maximum 32 megapixels / 16384 px per side)".to_string());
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

fn frame_as_rgba(frame: &GrainResult) -> Result<RgbaImage, String> {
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
    let dir = app_settings::output_directory()?;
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
    let dir = app_settings::output_directory()?;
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







// 🆕 ENHANCEMENT 13: Add halation effect for CineStill films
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
async fn get_categorized_film_stocks() -> Result<std::collections::HashMap<String, std::collections::HashMap<String, Vec<String>>>, String> {
    let stocks = load_film_stock_data()?;
    let mut categorized: std::collections::HashMap<String, std::collections::HashMap<String, Vec<String>>> = std::collections::HashMap::new();
    
    for (name, stock) in stocks {
        // Determine category based on film type
        let category = match stock.basic_info.film_type.as_str() {
            "bw" => "Black & White Films",
            "color" => {
                if name.contains("Velvia") || name.contains("Provia") || name.contains("Ektachrome") || 
                   name.contains("Elite Chrome") || name.contains("CT Precisa") {
                    "Color Slide Films"
                } else {
                    "Color Negative Films"
                }
            },
            _ => "Other Films"
        };
        
        // Determine manufacturer
        let manufacturer = if name.starts_with("Kodak") {
            "Kodak"
        } else if name.starts_with("Fuji") || name.starts_with("Fujifilm") {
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
        
        // Initialize category if it doesn't exist
        if !categorized.contains_key(category) {
            categorized.insert(category.to_string(), std::collections::HashMap::new());
        }
        
        // Initialize manufacturer if it doesn't exist
        let category_map = categorized.get_mut(category).unwrap();
        if !category_map.contains_key(manufacturer) {
            category_map.insert(manufacturer.to_string(), Vec::new());
        }
        
        // Add film stock to the appropriate category and manufacturer
        category_map.get_mut(manufacturer).unwrap().push(name);
    }
    
    // Sort film stocks within each manufacturer
    for category_map in categorized.values_mut() {
        for stocks in category_map.values_mut() {
            stocks.sort();
        }
    }
    
    Ok(categorized)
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
        format!("{} (estimated)", level)
    } else {
        format!("{} - {} (estimated)", level, cluster.replace('_', " "))
    })
}

#[tauri::command]
async fn get_film_info(film_name: String) -> Result<FilmInfo, String> {
    // Comprehensive film info (text) + sourced grain metrics (parsed once and cached).
    let stocks_json = fixed_json_cached();
    let grain = grain_json_cached();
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
                    grain_models().get(&film_name),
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
    // Parse the new comprehensive film stock format
    let grain_chars = data.get("grain_characteristics").ok_or("Missing grain_characteristics")?;
    let density_dist = data.get("density_distribution").ok_or("Missing density_distribution")?;
    let visual_props = data.get("visual_properties").ok_or("Missing visual_properties")?;
    let digital_sim = data.get("digital_simulation").ok_or("Missing digital_simulation")?;
    
    // Extract grain size
    let size_um = grain_chars.get("size_um").ok_or("Missing size_um")?;
    let min_size = size_um.get("min").and_then(|v| v.as_f64())
        .ok_or("Missing grain size min value in JSON")? as f32;
    let max_size = size_um.get("max").and_then(|v| v.as_f64())
        .ok_or("Missing grain size max value in JSON")? as f32;
    let avg_size = size_um.get("average").and_then(|v| v.as_f64())
        .ok_or("Missing grain size average value in JSON")? as f32;
    
    // Extract density
    let density = density_dist.get("grains_per_mm2").and_then(|v| v.as_u64())
        .ok_or("Missing grains_per_mm2 value in JSON")? as u32;
    
    // Extract opacity
    let opacity_range = visual_props.get("opacity_range").ok_or("Missing opacity_range")?;
    let min_opacity = opacity_range.get("min").and_then(|v| v.as_f64())
        .ok_or("Missing opacity min value in JSON")? as f32;
    let max_opacity = opacity_range.get("max").and_then(|v| v.as_f64())
        .ok_or("Missing opacity max value in JSON")? as f32;
    
    // 🆕 ENHANCEMENT 7: Extract prominence data from JSON
    let prominence = visual_props.get("prominence").unwrap_or(&serde_json::Value::Null);
    let highlight_visibility = prominence.get("highlights").and_then(|v| v.as_str()).unwrap_or("medium").to_string();
    let shadow_visibility = prominence.get("shadows").and_then(|v| v.as_str()).unwrap_or("medium").to_string();
    let midtone_prominence = prominence.get("midtones").and_then(|v| v.as_str()).unwrap_or("medium").to_string();
    
    // Extract digital simulation parameters
    let _grains_per_1024 = digital_sim.get("grains_per_1024px").and_then(|v| v.as_u64()).unwrap_or(400) as u32;
    
    // 🆕 ENHANCEMENT 8: Determine ISO from film name (more accurate)
    let iso = if name.contains("3200") { 3200 }
        else if name.contains("1600") { 1600 }
        else if name.contains("800") { 800 }
        else if name.contains("500") { 500 }
        else if name.contains("400") { 400 }
        else if name.contains("200") { 200 }
        else if name.contains("160") { 160 }
        else if name.contains("125") { 125 }
        else if name.contains("100") { 100 }
        else if name.contains("50") { 50 }
        else if name.contains("25") { 25 }
        else { 400 }; // Default
    
    // 🆕 ENHANCEMENT 9: Enhanced crystal type detection
    let crystal_type = if name.contains("T-Max") || name.contains("Delta") || name.contains("Ektar") || name.contains("Portra") {
        "tabular".to_string()
    } else if name.contains("Sigma") || name.contains("Acros") {
        "sigma".to_string()
    } else {
        "cubic".to_string()
    };
    
    // 🆕 ENHANCEMENT 10: Enhanced aspect ratio based on crystal type
    let aspect_ratio = match crystal_type.as_str() {
        "tabular" => vec![3.0, 1.0],  // T-grain is flatter
        "sigma" => vec![1.2, 1.0],    // Sigma grain is slightly elongated
        _ => vec![1.0, 1.0],          // Cubic is square
    };
    
    Ok(FilmStock {
        basic_info: BasicInfo {
            name: name.to_string(),
            iso: grain_models().get(name).and_then(|m| m.iso).unwrap_or(iso),
            film_type: if name.contains("Tri-X") || name.contains("HP5") || name.contains("T-Max") || name.contains("Delta") || name.contains("Acros") || name.contains("Pan F") || name.contains("Neopan") || name.contains("FP4") || name.contains("Plus-X") || name.contains("Technical Pan") { "bw".to_string() } else { "color".to_string() },
        },
        grain_structure: GrainStructure {
            crystal_type,
            shape: grain_chars.get("shape").and_then(|v| v.as_str()).unwrap_or("irregular").to_string(),
            aspect_ratio,
            orientation: "random".to_string(),
            clustering: density_dist.get("clustering").and_then(|v| v.as_str()).unwrap_or("moderate").to_string(),
            cluster_size: density_dist.get("cluster_size").and_then(|v| v.as_str()).unwrap_or("2-4_grains").to_string(),
            edge_type: grain_chars.get("edge_type").and_then(|v| v.as_str()).unwrap_or("sharp").to_string(),
        },
        size_metrics: SizeMetrics {
            min_size_um: min_size,
            max_size_um: max_size,
            avg_size_um: avg_size,
            size_distribution: "normal".to_string(),
            size_variation_coeff: 0.5,
            density_per_mm2: density,
            spacing_pattern: density_dist.get("pattern").and_then(|v| v.as_str()).unwrap_or("random").to_string(),
        },
        visual_properties: VisualProperties {
            opacity_range: vec![min_opacity, max_opacity],
            contrast_level: visual_props.get("contrast").and_then(|v| v.as_str()).unwrap_or("medium").to_string(),
            edge_definition: "sharp".to_string(),
            opacity_variation: visual_props.get("opacity_variation").and_then(|v| v.as_f64()).unwrap_or(0.6) as f32,
            highlight_visibility,
            shadow_visibility,
            midtone_prominence,
        },
        color_properties: ColorProperties {
            primary_cast: visual_props.get("color_cast").and_then(|v| v.as_str()).unwrap_or("neutral").to_string(),
            rgb_ranges: vec![RgbRange {
                r: vec![200, 255],
                g: vec![200, 255], 
                b: vec![200, 255],
                weight: 1.0,
            }],
            color_variation: "low".to_string(),
            saturation_level: "low".to_string(),
        },
        special_effects: SpecialEffects {
            halation: if name.contains("CineStill") { "strong".to_string() } else { "none".to_string() },
            halation_color: "#ffffff".to_string(),
            halation_radius: if name.contains("CineStill") { 2.0 } else { 1.0 },
            unique_artifacts: vec![],
            light_interaction: "normal".to_string(),
        },
        algorithmic_data: AlgorithmicData {
            clustering_algorithm: "poisson".to_string(),
            distribution_function: "normal(0.8, 0.5)".to_string(),
            spatial_correlation: 0.2,
            fractal_dimension: 1.2,
        },
    })
}



#[cfg_attr(mobile, tauri::mobile_entry_point)]
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let engine = app_settings::get_app_settings().map(|s| s.last_engine).unwrap_or_default();
            engine_window(app.handle(), engine).map_err(std::io::Error::other)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                let engine = match window.label() {
                    "main" => app_settings::Engine::Classic,
                    "upstream-lab" => app_settings::Engine::Simulation,
                    _ => return,
                };
                if let Err(e) = app_settings::remember_engine(engine) { eprintln!("Cannot remember engine: {e}"); }
            }
        })
        .manage(mov_export::ExportState::default())
        .manage(AppState::default())
        .manage(upstream_engine::AppState::default())
        .manage(upstream_engine::studio::Studio::default())
        .manage(upstream_engine::mov::MovState::default())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![generate_grain, save_grain_image, get_categorized_film_stocks, get_film_info, save_composite_image, mov_export::save_grain_mov, mov_export::cancel_grain_mov, app_settings::get_app_settings, app_settings::save_app_settings, app_settings::choose_settings_directory, app_settings::save_simulation_settings, open_engine,
            upstream_engine::upstream_generate_grain,
            upstream_engine::upstream_save_grain_image,
            upstream_engine::upstream_get_categorized_film_stocks,
            upstream_engine::upstream_get_film_info,
            upstream_engine::studio::upstream_load_source,
            upstream_engine::studio::upstream_render_photo,
            upstream_engine::studio::upstream_preview_tile,
            upstream_engine::studio::upstream_save_photo,
            upstream_engine::studio::upstream_clear_studio,
            upstream_engine::mov::upstream_neutral_preview,
            upstream_engine::mov::upstream_save_grain_only,
            upstream_engine::mov::upstream_save_mov,
            upstream_engine::mov::upstream_cancel_mov])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}// Performance optimizations applied - 8x faster rendering
// Test comment to trigger v1.0.5

#[cfg(test)]
mod tests {
    use super::*;

    fn model(metric: &str, value: f64, scale: &str) -> GrainModel {
        GrainModel {
            iso: Some(400),
            film_type: Some("bw_neg".to_string()),
            graininess: Some(GraininessMetric {
                metric: Some(metric.to_string()),
                value: Some(value),
                scale: Some(scale.to_string()),
            }),
            morphology: Some(GrainMorphology { family: Some("tabular".to_string()) }),
            grain_size_um: Some(GrainSizeModel { min: 0.4, mean: 0.9, max: 2.0, sigma: Some(0.35) }),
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
            morphology: Some(GrainMorphology { family: Some(family.to_string()) }),
            grain_size_um: None,
            push: None,
            ei_range: None,
            halation: None,
        }
    }

    #[test]
    fn pgi_normalises_to_unit_range() {
        assert!((grain_index(Some(&model("pgi", 48.0, "kodak_pgi")), 800) - 1.0).abs() < 1e-6);
        assert!(grain_index(Some(&model("pgi", 24.0, "kodak_pgi")), 800).abs() < 1e-6);
        let mid = grain_index(Some(&model("pgi", 36.0, "kodak_pgi")), 800);
        assert!((mid - 0.5).abs() < 0.01, "got {}", mid);
    }

    #[test]
    fn bw_rms_normalises_and_tri_x_is_high() {
        assert!(grain_index(Some(&model("rms_diffuse", 6.0, "kodak_bw_rms_48um")), 100).abs() < 1e-6);
        assert!((grain_index(Some(&model("rms_diffuse", 22.0, "kodak_bw_rms_48um")), 400) - 1.0).abs() < 1e-6);
        let tri = grain_index(Some(&model("rms_diffuse", 17.0, "kodak_bw_rms_48um")), 400);
        assert!(tri > 0.6 && tri < 0.75, "Tri-X index was {}", tri);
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
    }

    #[test]
    fn grain_model_file_covers_all_dropdown_films() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models();
        assert_eq!(stocks.len(), models.len());
        for name in stocks.keys() {
            assert!(models.contains_key(name), "grain_model.json missing {}", name);
        }
    }

    #[test]
    fn measured_graininess_drives_grain_amplitude() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models();
        let params = GrainParams {
            film_stock: String::new(),
            exposure_compensation: 0.0,
            size_multiplier: 1.0,
            contrast: 100.0,
            optical_softening: false,
            grain_density: 1000,
            width: 256,
            height: 256,
            background: "transparent".to_string(),
            film_age_years: Some(0.0),
            storage_temp: Some(20.0),
        };
        let mean_opacity = |name: &str| {
            let stock = &stocks[name];
            let grains = generate_grains_advanced(stock, &params, None, models.get(name))
                .expect("generation should succeed");
            grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32
        };
        // Coarse measured grain (Tri-X, RMS 17) must render stronger than a
        // fine measured grain (Pan F, RMS 7).
        let tri_x = mean_opacity("Kodak Tri-X 400");
        let pan_f = mean_opacity("Ilford Pan F Plus 50");
        assert!(tri_x > pan_f, "Tri-X {:.3} should exceed Pan F {:.3}", tri_x, pan_f);
    }

    fn params() -> GrainParams {
        GrainParams {
            film_stock: String::new(),
            exposure_compensation: 0.0,
            size_multiplier: 1.0,
            contrast: 100.0,
            optical_softening: false,
            grain_density: 1000,
            width: 256,
            height: 256,
            background: "transparent".to_string(),
            film_age_years: Some(0.0),
            storage_temp: Some(20.0),
        }
    }

    #[test]
    fn finer_grain_yields_more_grains() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models();
        let p = params();
        let count = |name: &str| {
            generate_grains_advanced(&stocks[name], &p, None, models.get(name))
                .unwrap()
                .len()
        };
        // Pan F (fine, ~0.41 um) should place far more grains than Delta 3200 (~1.6 um).
        assert!(
            count("Ilford Pan F Plus 50") > count("Ilford Delta 3200"),
            "fine grain should need more grains"
        );
    }

    #[test]
    fn cluster_size_is_parsed_from_json() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        assert_eq!(stocks["Kodak Tri-X 400"].grain_structure.cluster_size, "2-4_grains");
        assert_eq!(parse_json_cluster_size_range("2-4_grains"), (2, 4));
        assert_eq!(parse_json_cluster_size_range("3-5_grains"), (3, 5));
        assert_eq!(
            parse_json_cluster_size_range(&stocks["Kodak Tri-X 400"].grain_structure.cluster_size),
            (2, 4)
        );
    }

    #[test]
    fn cinestill_halation_produces_flagged_red_grains() {
        let stocks = load_film_stock_data().expect("fixed.json should parse");
        let models = grain_models();
        let p = params();
        let mut grains =
            generate_grains_advanced(&stocks["CineStill 800T"], &p, None, models.get("CineStill 800T"))
                .unwrap();
        apply_halation_effect(&mut grains, models.get("CineStill 800T"), &p);
        assert!(
            grains.iter().any(|g| g.halation),
            "CineStill 800T should produce halation grains"
        );
        // And a non-halation film should not.
        let mut plain =
            generate_grains_advanced(&stocks["Kodak Ektar 100"], &p, None, models.get("Kodak Ektar 100"))
                .unwrap();
        let before = plain.len();
        apply_halation_effect(&mut plain, models.get("Kodak Ektar 100"), &p);
        assert_eq!(plain.len(), before, "Ektar must not gain halation grains");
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
    fn push_latitude_uses_datasheet_data() {
        let models = grain_models();
        // Tri-X 400 datasheet push table: up to 3 stops (EI 3200)
        let tri = push_latitude_stops(models.get("Kodak Tri-X 400"));
        assert!((tri - 3.0).abs() < 0.01, "Tri-X latitude was {}", tri);
        // Velvia 50: EI 50 -> 100 = 1 stop
        let vel = push_latitude_stops(models.get("Fuji Velvia 50"));
        assert!((vel - 1.0).abs() < 0.01, "Velvia latitude was {}", vel);
        // Portra 800: EI 800 -> 3200 = 2 stops
        let p800 = push_latitude_stops(models.get("Kodak Portra 800"));
        assert!((p800 - 2.0).abs() < 0.01, "Portra 800 latitude was {}", p800);
        // Ektar 100 publishes no push -> colour-negative class default (2)
        assert!(push_latitude_stops(models.get("Kodak Ektar 100")) >= 1.0);
    }

    #[test]
    fn push_raises_grain_more_on_high_latitude_films() {        let models = grain_models();
        let op = |name: &str, stops: f32| push_response(models.get(name), stops).1;
        // At +3 stops, Tri-X (latitude 3) gains more grain than Velvia (latitude 1).
        assert!(op("Kodak Tri-X 400", 3.0) > op("Fuji Velvia 50", 3.0));
        // At 0 stops there is no change.
        assert!((op("Kodak Tri-X 400", 0.0) - 1.0).abs() < 1e-6);
        // Pulling reduces grain.
        assert!(op("Kodak Tri-X 400", -2.0) < 1.0);
    }

    #[test]
    fn aging_fog_grows_monotonically_and_saturates() {
        let f = |age: f32| compute_aging_effects(age, 20.0, "bw_neg").fog_density;
        assert_eq!(f(0.0), 0.0, "fresh film has no fog");
        assert!(f(1.0) > 0.0);
        assert!(f(5.0) > f(1.0));
        assert!(f(20.0) > f(5.0));
        // Fog cannot exceed its floor no matter the age.
        let extreme = compute_aging_effects(200.0, 20.0, "bw_neg");
        assert!(extreme.fog_density <= 0.35 + 1e-4);
        assert!(extreme.grain_boost < 1.3, "grain boost stays a minor term");
    }

    #[test]
    fn cold_storage_slows_fog_per_q10() {
        let fog_at = |temp: f32| compute_aging_effects(10.0, temp, "color_neg").fog_density;
        let freezer = fog_at(-18.0);
        let fridge = fog_at(4.0);
        let room = fog_at(20.0);
        let hot = fog_at(30.0);
        assert!(freezer < fridge && fridge < room && room < hot);
        // Q10: ~4 °C is 16 °C below room -> rate factor 2^-1.6 ≈ 0.33.
        assert!(fridge < room * 0.5, "fridge storage should halve fog growth");
        // Freezer (~-18 °C) should suppress fog by more than 10x vs room.
        assert!(freezer < room * 0.1);
    }

    #[test]
    fn colour_film_fogs_faster_and_warmer_than_bw() {
        // film_type strings follow basic_info.film_type ("color" / "bw"), as passed
        // by the render call site.
        let color = compute_aging_effects(10.0, 20.0, "color");
        let bw = compute_aging_effects(10.0, 20.0, "bw");
        assert!(color.fog_density > bw.fog_density);
        assert!(color.warm_shift > 0.0, "colour film drifts warm with age");
        assert_eq!(bw.warm_shift, 0.0, "B&W fog stays neutral");
    }

    /// End-to-end render: generate + rasterise a handful of films, assert the output
    /// contains visible grain with the expected ordering, and write preview PNGs.
    #[test]
    fn renders_visible_grain_and_writes_previews() {
        let stocks = load_film_stock_data().expect("fixed.json parses");
        let models = grain_models();
        let p = params(); // 256x256, density 1.0x, opacity 100%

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
        // Per-grain amplitude follows the sourced graininess (Tri-X RMS 17 > Velvia RMS 9)
        assert!(
            tri_op > vel_op,
            "Tri-X grain opacity ({:.3}) should exceed Velvia ({:.3})",
            tri_op, vel_op
        );
        // Per-grain size follows the sourced grain size (Tri-X coarser than Velvia)
        assert!(
            tri_size > vel_size,
            "Tri-X grain size ({:.3}) should exceed Velvia ({:.3})",
            tri_size, vel_size
        );

        // Write black-composited previews so the output can be eyeballed.
        let out = std::path::Path::new("target/preview");
        std::fs::create_dir_all(out).ok();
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
            let mut img: RgbaImage =
                ImageBuffer::from_raw(p.width, p.height, data).expect("valid image buffer");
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

        // Aged previews: room-storage B&W and colour, to eyeball the fog veil.
        for (name, suffix) in [("Kodak Tri-X 400", "aged15y_bw"), ("CineStill 800T", "aged15y_color")] {
            let stock = &stocks[name];
            let grains = generate_grains_advanced(stock, &p, None, models.get(name)).unwrap();
            let aging = compute_aging_effects(15.0, 20.0, &stock.basic_info.film_type);
            let data = render_grains_parallel(&grains, &p, stock, aging).unwrap();
            let mut img: RgbaImage =
                ImageBuffer::from_raw(p.width, p.height, data).expect("valid image buffer");
            for px in img.pixels_mut() {
                let a = px[3] as u16;
                px[0] = ((px[0] as u16 * a) / 255) as u8;
                px[1] = ((px[1] as u16 * a) / 255) as u8;
                px[2] = ((px[2] as u16 * a) / 255) as u8;
                px[3] = 255;
            }
            let file = out.join(format!("{}_{}.png", name.replace(' ', "_"), suffix));
            img.save(&file).expect("aged preview should save");
        }
    }

    /// Native-pixel texture must have constant grain size, count per pixel,
    /// and rendered alpha statistics across output resolutions.
    #[test]
    fn grain_is_resolution_independent() {
        let stocks = load_film_stock_data().expect("fixed.json parses");
        let models = grain_models();
        let name = "Ilford Delta 100";
        let stock = &stocks[name];
        let aging = compute_aging_effects(0.0, 20.0, &stock.basic_info.film_type);
        let stats = |w: u32, h: u32, soft: bool| {
            let mut p = params();
            p.width = w;
            p.height = h;
            p.optical_softening = soft;
            let grains = generate_grains_advanced(stock, &p, None, models.get(name))
                .expect("generation should succeed");
            let mean_size = grains.iter().map(|g| f64::from(g.size)).sum::<f64>() / grains.len() as f64;
            let data = render_grains_parallel(&grains, &p, stock, aging).unwrap();
            // Exclude image borders so truncation of grains and blur does not bias comparisons.
            let mut sum = 0.0f64;
            let mut sum_sq = 0.0f64;
            let mut samples = 0usize;
            for y in 16..h - 16 {
                for x in 16..w - 16 {
                    let alpha = f64::from(data[((y * w + x) * 4 + 3) as usize]);
                    sum += alpha;
                    sum_sq += alpha * alpha;
                    samples += 1;
                }
            }
            let mean = sum / samples as f64;
            let stddev = (sum_sq / samples as f64 - mean * mean).max(0.0).sqrt();
            (grains.len(), mean_size, mean, stddev)
        };

        let compare = |lo: (usize, f64, f64, f64), hi: (usize, f64, f64, f64)| {
            assert!(lo.0 > 0 && hi.0 > 0 && lo.2 > 0.0 && lo.3 > 0.0);
            assert!((hi.0 as f64 / lo.0 as f64 - 4.0).abs() < 0.01,
                "grain count must scale with pixel area: {} vs {}", lo.0, hi.0);
            assert!((hi.1 / lo.1 - 1.0).abs() < 0.05,
                "native-pixel grain radius must be constant: {} vs {}", lo.1, hi.1);
            assert!((hi.2 / lo.2 - 1.0).abs() < 0.12,
                "mean alpha must be comparable: {} vs {}", lo.2, hi.2);
            assert!((hi.3 / lo.3 - 1.0).abs() < 0.12,
                "alpha contrast must be comparable: {} vs {}", lo.3, hi.3);
            println!("native grain stats: {:?} vs {:?}", lo, hi);
        };
        compare(stats(1920, 1080, false), stats(3840, 2160, false));
        compare(stats(512, 512, true), stats(1024, 1024, true));
        assert_eq!(GRAIN_PIXEL_SCALE, (GRAIN_REFERENCE_AREA / (1024.0 * 1024.0)).sqrt());
        assert_eq!(SOFTENING_SIGMA_PX, 0.45 * GRAIN_PIXEL_SCALE);
    }

    #[test]
    fn color_crossover_shifts_colour_films_only() {
        let cross = ColorCrossover {
            red_to_green: 0.05, red_to_blue: 0.03, green_to_red: 0.04,
            green_to_blue: 0.05, blue_to_red: 0.02, blue_to_green: 0.02,
        };
        let mut c = [0.7f32, 0.7, 0.7];
        apply_color_crossover(&mut c, &cross);
        assert!(
            (c[0] - 0.7).abs() > 0.005 || (c[1] - 0.7).abs() > 0.005 || (c[2] - 0.7).abs() > 0.005,
            "crossover should visibly shift the colour: {:?}", c
        );
        // B&W crossover (all 1.0) leaves the colour untouched
        let bw = ColorCrossover {
            red_to_green: 1.0, red_to_blue: 1.0, green_to_red: 1.0,
            green_to_blue: 1.0, blue_to_red: 1.0, blue_to_green: 1.0,
        };
        let mut d = [0.7f32, 0.7, 0.7];
        apply_color_crossover(&mut d, &bw);
        assert_eq!(d, [0.7, 0.7, 0.7]);
    }
}


#[cfg(test)]
mod optical_tests {
    use super::*;
fn serial_blur(img: &mut RgbaImage, sigma: f32) {
    if !(sigma > 0.05) {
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

    fn params() -> GrainParams {
        serde_json::from_value(serde_json::json!({"film_stock":"Kodak Tri-X 400",
            "exposure_compensation":0.0,"size_multiplier":1.0,"contrast":100.0,
            "grain_density":1000,"width":64,"height":64,"background":"transparent",
            "film_age_years":0.0,"storage_temp":20.0,"optical_softening":false})).unwrap()
    }

    #[test]
    fn parallel_softening_matches_upstream_serial_pixels() {
        let base = RgbaImage::from_fn(33, 19, |x, y| Rgba([
            ((x * 17 + y * 3) % 256) as u8, ((x * 5 + y * 19) % 256) as u8,
            ((x * 11 + y * 7) % 256) as u8, ((x * 37 + y * 13) % 256) as u8]));
        for sigma in [0.45, 1.265625, 1.7] {
            let (mut serial, mut parallel) = (base.clone(), base.clone());
            serial_blur(&mut serial, sigma);
            blur_rgba(&mut parallel, sigma);
            assert_eq!(serial.as_raw(), parallel.as_raw(), "sigma={sigma}");
        }
    }

    #[test]
    fn softening_preserves_colour_while_spreading_alpha() {
        let mut image = RgbaImage::new(15, 15);
        image.put_pixel(7, 7, Rgba([180, 100, 40, 255]));
        blur_rgba(&mut image, 1.0);
        assert!(image.get_pixel(7, 7)[3] < 255);
        assert!(image.get_pixel(8, 7)[3] > 0);
        for pixel in image.pixels().filter(|p| p[3] > 0) {
            for (actual, expected) in pixel.0[..3].iter().zip([180,100,40]) {
                assert!((*actual as i32 - expected).abs() <= 1);
            }
        }
    }

    #[test]
    fn renderer_toggle_changes_frame_and_small_grains_cover_multiple_pixels() {
        let stocks = load_film_stock_data().unwrap();
        let stock = &stocks["Kodak Tri-X 400"];
        let mut p = params();
        let grain = Grain { x: 31.5, y: 31.5, size: 0.65, opacity: 0.8, shape_factor: 1.0, halation: false };
        let pixels = render_grain_to_pixels(&grain, stock, &p).unwrap();
        assert!(pixels.len() > 1);
        assert!(pixels.iter().any(|(index,_)| *index % p.width != 31 && *index / p.width != 31), "soft diagonal coverage");
        let aging = compute_aging_effects(0.0, 20.0, "bw");
        let off = render_grains_parallel(&[grain], &p, stock, aging).unwrap();
        p.optical_softening = true;
        let on = render_grains_parallel(&[grain], &p, stock, aging).unwrap();
        assert_ne!(off, on);
        let mut expected = RgbaImage::from_raw(p.width,p.height,off).unwrap();
        serial_blur(&mut expected, SOFTENING_SIGMA_PX);
        assert!(expected.into_raw().chunks_exact(4).zip(on.chunks_exact(4)).all(|(a,b)| a[3] == b[3]), "Soft alpha matches serial reference");
    }

    #[test]
    #[ignore = "4K timing on CI runner; not the user's hardware"]
    fn optical_softening_4k_timing() {
        let mut base = RgbaImage::from_fn(3840,2160,|x,y| Rgba([180,160,140,((x*37+y*13)%256) as u8]));
        let mut serial = base.clone();
        let sigma = SOFTENING_SIGMA_PX;
        let start = std::time::Instant::now();
        serial_blur(&mut serial,sigma);
        let serial_ms = start.elapsed().as_millis();
        let start = std::time::Instant::now();
        blur_rgba(&mut base,sigma);
        let parallel_ms = start.elapsed().as_millis();
        assert_eq!(base.as_raw(),serial.as_raw());
        println!("4K optical softening only: serial={serial_ms}ms, parallel={parallel_ms}ms, Rayon threads={}",rayon::current_num_threads());
    }
}

#[cfg(test)]
mod upstream_port_tests {
    use super::*;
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


    fn params() -> GrainParams {
        GrainParams { film_stock: "Kodak Tri-X 400".into(), exposure_compensation: 0.0,
            size_multiplier: 1.0, contrast: 100.0, optical_softening: false,
            grain_density: 1000, width: 3840, height: 2160, background: "transparent".into(),
            film_age_years: Some(0.0), storage_temp: Some(20.0) }
    }

    #[test]
    fn validates_fgg_4k_and_rejects_oversized_or_invalid_parameters() {
        let mut p = params();
        assert!(p.validate().is_ok());
        p.width = 4096;
        assert!(p.validate().is_ok());
        p.height = 4096;
        assert!(p.validate().is_err());
        p = params(); p.contrast = f32::NAN;
        assert!(p.validate().is_err());
        p = params(); p.grain_density = u32::MAX;
        assert!(p.validate().is_err());
    }
    #[test]
    fn film_model_scales_and_push_ranges() {
        let m = grain_models();
        for (name,index) in [("Kodak Vision3 50D",0.25),("Kodak Vision3 250D",0.5),("Kodak Vision3 500T",0.75)] {
            assert!((grain_index(m.get(name),100)-index).abs()<1e-6);
        }
        assert_eq!(push_latitude_stops(m.get("Ilford Pan F Plus 50")),0.0);
        assert_eq!(push_latitude_stops(m.get("CineStill 400D")),3.0);
    }
    #[test]
    fn frame_store_and_binary_header() {
        let state = AppState::default();
        let first = state.begin_generation();
        let second = state.begin_generation();
        assert!(state.is_current(second));
        assert!(!state.is_current(first));
        assert!(generate_grain_frame_cancellable(&params(), &|| true).is_err());
        let mut ids = Vec::new();
        for _ in 0..5 {
            ids.push(state.store_frame(GrainResult { data: vec![10,20,30,255],
                width:1,height:1,generation_time_ms:42,grain_count:7 }));
        }
        assert!(state.get_frame(ids[0]).is_err());
        let frame=state.get_frame(ids[4]).unwrap();
        let bytes=grain_payload(ids[4], &frame);
        assert_eq!(decode_grain_header(&bytes).unwrap(), (1,1,42,7,ids[4]));
        assert_eq!(&bytes[32..], &[10,20,30,255]);
    }
    #[test]
    fn deterministic_tint_and_per_grain_variation() {
        let stock=&film_stocks_cached()["Kodak Portra 400"];
        let expected=film_base_grain_color(stock).unwrap();
        assert_eq!(std::thread::spawn(move || film_base_grain_color(stock).unwrap()).join().unwrap(),expected);
        let mut rng=StdRng::seed_from_u64(9);
        let colors: std::collections::HashSet<_>=(0..32).map(|_| grain_color(stock,&mut rng).unwrap()).collect();
        assert!(colors.len()>1);
    }
}
