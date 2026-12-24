//! Keep the original and the selected full-resolution result in Rust. The web
//! view requests a fitted proof or a bounded 1:1 crop of those exact buffers.
use super::export::*;
use super::simulation::{self, Photo, Provenance, Scan};
use super::{next_nonzero_id, AppState, GrainParams, IpcResponse};
use image::{imageops, DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc, Mutex,
};
use tauri::async_runtime::spawn_blocking;

#[derive(Default)]
struct Cache {
    source: Option<Arc<Photo>>,
    source_id: u32,
    proof: Option<Proof>,
}
struct Proof {
    id: u32,
    primary: Arc<Photo>,
    comparison: Option<Arc<Photo>>,
    overlay: bool,
}
#[derive(Default, Clone)]
pub(super) struct Studio {
    cache: Arc<Mutex<Cache>>,
    generation: Arc<AtomicU32>,
}
impl Studio {
    fn next(&self) -> u32 {
        next_nonzero_id(&self.generation)
    }
    fn current(&self, id: u32) -> bool {
        self.generation.load(Ordering::SeqCst) == id
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[tauri::command]
pub(super) fn clear_studio(studio: tauri::State<'_, Studio>) {
    studio.next();
    *studio.lock() = Cache::default();
}

#[tauri::command]
pub(super) async fn load_source(
    studio: tauri::State<'_, Studio>,
    request: tauri::ipc::Request<'_>,
) -> Result<(u32, u32, u32), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Expected binary photo".into());
    };
    if bytes.len() > 192 * 1024 * 1024 {
        return Err("File exceeds 192 MiB".into());
    }
    let id = studio.next();
    let bytes = bytes.clone();
    let photo = spawn_blocking(move || decode_source(&bytes).map(DynamicImage::into_rgba16))
        .await
        .map_err(|e| e.to_string())??;
    let (w, h) = photo.dimensions();
    let mut cache = studio.lock();
    if !studio.current(id) {
        return Err("Upload superseded".into());
    }
    *cache = Cache {
        source: Some(Arc::new(photo)),
        source_id: id,
        proof: None,
    };
    Ok((id, w, h))
}

#[derive(Deserialize)]
pub(super) struct Recipe {
    source_id: u32,
    params: GrainParams,
    scan: Scan,
    compare: Option<String>,
    #[serde(default)]
    compare_models: bool,
    overlay_id: Option<u32>,
    respond: bool,
}

#[derive(Serialize)]
pub(super) struct ResultInfo {
    id: u32,
    ms: u64,
    provenance: Option<Provenance>,
    comparison: Option<Provenance>,
}

#[tauri::command]
pub(super) async fn render_photo(
    studio: tauri::State<'_, Studio>,
    state: tauri::State<'_, AppState>,
    recipe: Recipe,
) -> Result<ResultInfo, String> {
    let studio = studio.inner().clone();
    let state = state.inner().clone();
    recipe.params.validate()?;
    if recipe.compare_models && (recipe.compare.is_some() || recipe.overlay_id.is_some()) {
        return Err("Model comparison requires one stock in simulation mode".into());
    }
    let (id, source) = {
        let mut cache = studio.lock();
        if cache.source_id != recipe.source_id {
            return Err("Source changed".into());
        }
        let source = cache.source.clone().ok_or("Load an image first")?;
        cache.proof = None;
        (studio.next(), source)
    };
    spawn_blocking(move || {
        let start = std::time::Instant::now();
        let cancel = || !studio.current(id);
        let mut params = recipe.params;
        let mut comparison = None;
        let mut label = None;
        let (primary, provenance) = if let Some(frame_id) = recipe.overlay_id {
            let frame = state.get_frame(frame_id)?;
            if frame.film_stock != params.film_stock {
                return Err("Overlay stock changed".into());
            }
            let plate =
                resize_rgba_premultiplied(&frame_as_rgba(&frame)?, source.width(), source.height());
            let base = to_preview(&source);
            let image = DynamicImage::ImageRgba8(composite_images(&base, &plate, recipe.respond)?);
            (image.into_rgba16(), None)
        } else {
            let (photo, info) = simulation::render_proof(&source, &params, &recipe.scan, &cancel)?;
            (photo, Some(info))
        };
        if recipe.compare.is_some() || recipe.compare_models {
            if recipe.overlay_id.is_some() {
                return Err("Switch to simulation to compare stocks".into());
            }
            let mut other = recipe.scan;
            if let Some(stock) = recipe.compare {
                params.film_stock = stock;
            } else {
                other.layered = !other.layered;
            }
            let (photo, info) = simulation::render_proof(&source, &params, &other, &cancel)?;
            comparison = Some(Arc::new(photo));
            label = Some(info);
        }
        let mut cache = studio.lock();
        if cancel() {
            return Err("Generation superseded".into());
        }
        cache.proof = Some(Proof {
            id,
            primary: Arc::new(primary),
            comparison,
            overlay: recipe.overlay_id.is_some(),
        });
        Ok(ResultInfo {
            id,
            ms: start.elapsed().as_millis() as u64,
            provenance,
            comparison: label,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn to_preview(img: &Photo) -> image::RgbaImage {
    image::RgbaImage::from_fn(img.width(), img.height(), |x, y| {
        image::Rgba(
            img.get_pixel(x, y)
                .0
                .map(|v| ((v as u32 + 128) / 257) as u8),
        )
    })
}

#[derive(Deserialize)]
pub(super) struct View {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    fit: bool,
    layer: String,
}

fn tile(photo: &Photo, view: &View) -> Result<Vec<u8>, String> {
    let (w, h) = (view.width, view.height);
    if !(1..=2048).contains(&w)
        || !(1..=2048).contains(&h)
        || w > photo.width()
        || h > photo.height()
        || view.x > photo.width() - w
        || view.y > photo.height() - h
    {
        return Err("Invalid preview area".into());
    }
    let proof = if view.fit && photo.dimensions() != (w, h) {
        // Symmetric, antialiased resampling: imageops::thumbnail's integer
        // filter shifted subpixel geometry and made Fit circles look uneven.
        imageops::resize(photo, w, h, imageops::FilterType::Triangle)
    } else {
        imageops::crop_imm(photo, view.x, view.y, w, h).to_image()
    };
    Ok(to_preview(&proof).into_raw())
}

#[tauri::command]
pub(super) async fn preview_tile(
    studio: tauri::State<'_, Studio>,
    id: u32,
    view: View,
) -> Result<IpcResponse, String> {
    let photo = {
        let cache = studio.lock();
        let proof = cache
            .proof
            .as_ref()
            .filter(|p| p.id == id)
            .ok_or("Proof changed")?;
        match view.layer.as_str() {
            "source" => cache.source.clone(),
            "comparison" => proof.comparison.clone(),
            "primary" => Some(proof.primary.clone()),
            _ => None,
        }
        .ok_or("Preview unavailable")?
    };
    spawn_blocking(move || tile(&photo, &view).map(IpcResponse::new))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Format {
    Png8,
    Png16,
    Tiff16,
}

fn write_photo(
    dir: &Path,
    requested: &str,
    photo: &Photo,
    format: Format,
) -> Result<String, String> {
    // Accept the same safe PNG basename as grain export. Only the enum chooses
    // the extension. Stream into a new file, removing partial encodes on error.
    let filename = sanitize_png_filename(requested)?;
    for attempt in 0..1000 {
        let mut name = numbered_png_name(&filename, attempt);
        if format == Format::Tiff16 {
            name.truncate(name.len() - 4);
            name.push_str(".tiff");
        }
        let path = dir.join(&name);
        let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        let mut out = BufWriter::new(file);
        let result = match format {
            Format::Png8 => to_preview(photo).write_to(&mut out, ImageFormat::Png),
            Format::Png16 => photo.write_to(&mut out, ImageFormat::Png),
            Format::Tiff16 => photo.write_to(&mut out, ImageFormat::Tiff),
        }
        .and_then(|_| out.flush().map_err(Into::into));
        if let Err(e) = result {
            drop(out);
            let _ = std::fs::remove_file(&path);
            return Err(e.to_string());
        }
        return Ok(name);
    }
    Err("Could not choose a unique filename".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_preview_keeps_circle_geometry() {
        // imageops::thumbnail's fast integer filter shifts subpixel positions
        // by up to 0.8 px, which made the chart's white highlight targets look
        // uneven at Fit. A symmetric resampling filter keeps the geometry.
        let (w, h) = (1536u32, 1024u32);
        let circles = [(0.696, 0.012_f64), (0.809, 0.024), (0.922, 0.05)];
        let photo: Photo = image::ImageBuffer::from_fn(w, h, |x, y| {
            let (mut covered, mut samples) = (0u32, 0u32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x as f64 + (sx as f64 + 0.5) / 4.;
                    let py = y as f64 + (sy as f64 + 0.5) / 4.;
                    samples += 1;
                    for &(cx, rf) in &circles {
                        let dx = px - cx * f64::from(w);
                        let dy = py - 0.86 * f64::from(h);
                        if dx * dx + dy * dy <= (rf * f64::from(h)).powi(2) {
                            covered += 1;
                            break;
                        }
                    }
                }
            }
            let v = ((11. + 244. * f64::from(covered) / f64::from(samples)).round() as u16) * 257;
            image::Rgba([v, v, v, 65535])
        });
        for (tw, th) in [(1500u32, 1000u32), (900, 600)] {
            let view = View {
                x: 0,
                y: 0,
                width: tw,
                height: th,
                fit: true,
                layer: "primary".into(),
            };
            let raw = tile(&photo, &view).unwrap();
            assert_eq!(raw.len(), (tw * th * 4) as usize);
            for &(cx, rf) in &circles {
                let (cx0, cy0, r0) = (cx * f64::from(tw), 0.86 * f64::from(th), rf * f64::from(th));
                let reach = r0 + 4.;
                let (mut mass, mut mx, mut my, mut mxx, mut myy) = (0., 0., 0., 0., 0.);
                for y in ((cy0 - reach).floor().max(0.) as u32)
                    ..((cy0 + reach).ceil().min(f64::from(th)) as u32)
                {
                    for x in ((cx0 - reach).floor().max(0.) as u32)
                        ..((cx0 + reach).ceil().min(f64::from(tw)) as u32)
                    {
                        let g = f64::from(raw[((y * tw + x) * 4 + 1) as usize]);
                        let a = ((g - 11.) / 244.).clamp(0., 1.);
                        let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                        mass += a;
                        mx += a * px;
                        my += a * py;
                        mxx += a * px * px;
                        myy += a * py * py;
                    }
                }
                let (ox, oy) = (mx / mass, my / mass);
                let rx = 2. * (mxx / mass - ox * ox).max(0.).sqrt();
                let ry = 2. * (myy / mass - oy * oy).max(0.).sqrt();
                assert!(
                    (ox - cx0).abs() < 0.08 && (oy - cy0).abs() < 0.08,
                    "Fit {tw}×{th} circle {cx}: centroid offset ({:.3},{:.3})",
                    ox - cx0,
                    oy - cy0
                );
                assert!(
                    (rx - r0).abs() < 0.08 && (ry - r0).abs() < 0.08 && (rx - ry).abs() < 0.06,
                    "Fit {tw}×{th} circle {cx}: radii {rx:.3}/{ry:.3} vs {r0:.3}"
                );
                let area = std::f64::consts::PI * r0 * r0;
                assert!(
                    (mass / area - 1.).abs() < 0.01,
                    "Fit {tw}×{th} circle {cx}: area ratio {:.4}",
                    mass / area
                );
            }
        }
    }

    #[test]
    #[ignore = "manual performance benchmark"]
    fn benchmark_fit_preview() {
        let photo: Photo = Photo::from_pixel(6000, 4000, image::Rgba([32768, 32768, 32768, 65535]));
        let view = View {
            x: 0,
            y: 0,
            width: 1500,
            height: 1000,
            fit: true,
            layer: "primary".into(),
        };
        for _ in 0..3 {
            let start = std::time::Instant::now();
            let resized = imageops::resize(&photo, 1500, 1000, imageops::FilterType::Triangle);
            let resize = start.elapsed();
            let start = std::time::Instant::now();
            let preview = to_preview(&resized);
            let convert = start.elapsed();
            let start = std::time::Instant::now();
            let raw = tile(&photo, &view).unwrap();
            let total = start.elapsed();
            println!(
                "24 MP -> 1500×1000 Fit: resize {resize:?}, convert {convert:?}, tile total {total:?}, bytes {}",
                raw.len()
            );
            assert_eq!(raw.len(), 1500 * 1000 * 4);
            assert_eq!(preview.dimensions(), (1500, 1000));
        }
    }

    #[test]
    fn crop_and_16_bit_exports_share_the_same_pixels() {
        let dir = std::env::temp_dir().join(format!("filmgrain-35mm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = Photo::from_fn(64, 32, |x, y| {
            image::Rgba([(x * 997) as u16, (y * 187) as u16, 13783, 45678])
        });
        let view = View {
            x: 8,
            y: 3,
            width: 16,
            height: 18,
            fit: false,
            layer: "primary".into(),
        };
        let crop = tile(&img, &view).unwrap();
        for format in [Format::Png16, Format::Tiff16, Format::Png8] {
            let file = write_photo(&dir, "export.png", &img, format).unwrap();
            let decoded = decode_source(&std::fs::read(dir.join(&file)).unwrap()).unwrap();
            if format != Format::Png8 {
                assert_eq!(decoded.as_rgba16().unwrap(), &img);
            }
            assert_eq!(tile(&decoded.into_rgba16(), &view).unwrap(), crop);
        }
        assert!(write_photo(&dir, "../out.png", &img, Format::Tiff16).is_err());
        assert!(tile(
            &img,
            &View {
                x: u32::MAX,
                ..view
            }
        )
        .is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[tauri::command]
pub(super) async fn save_photo(
    studio: tauri::State<'_, Studio>,
    id: u32,
    path: String,
    format: Format,
) -> Result<String, String> {
    let result = {
        let cache = studio.lock();
        let proof = cache
            .proof
            .as_ref()
            .filter(|p| p.id == id)
            .ok_or("Render the current settings first")?;
        if proof.overlay && format != Format::Png8 {
            return Err("Overlays support 8-bit PNG".into());
        }
        proof.primary.clone()
    };
    spawn_blocking(move || write_photo(&downloads_dir()?, &path, &result, format))
        .await
        .map_err(|e| e.to_string())?
}
