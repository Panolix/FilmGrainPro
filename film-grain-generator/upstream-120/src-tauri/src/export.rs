use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageFormat, ImageReader, Rgba, Rgba32FImage,
    RgbaImage,
};
use std::fs::OpenOptions;
use std::io::{Cursor, Write};
use std::path::{Component, Path};

use super::{AppState, GeneratedFrame, MAX_IMAGE_EDGE, MAX_IMAGE_PIXELS};

pub(super) fn downloads_dir() -> Result<std::path::PathBuf, String> {
    dirs::download_dir().ok_or_else(|| "Could not find Downloads directory".to_string())
}

/// Accept only a single normal filename ending in .png; reject paths/traversal.
pub(super) fn sanitize_png_filename(path: &str) -> Result<String, String> {
    if path.is_empty() || path.len() > 200 {
        return Err("Invalid file name".to_string());
    }
    let candidate = Path::new(path);
    let mut components = candidate.components();
    let name = match (components.next(), components.next()) {
        (Some(Component::Normal(name)), None) => name,
        _ => return Err("File name must not contain directories".to_string()),
    };
    let name = name
        .to_str()
        .ok_or_else(|| "File name is not valid UTF-8".to_string())?;
    if name.starts_with('.') || name.contains('\\') || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err("File name must be a visible .png file".to_string());
    }
    Ok(name.to_string())
}

pub(super) fn numbered_png_name(filename: &str, attempt: u32) -> String {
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
pub(super) fn write_png_unique(
    dir: &Path,
    requested: &str,
    img: &RgbaImage,
) -> Result<String, String> {
    let mut encoded = Cursor::new(Vec::new());
    img.write_to(&mut encoded, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode PNG: {}", e))?;
    let bytes = encoded.into_inner();
    for attempt in 0..1000 {
        let name = numbered_png_name(requested, attempt);
        let full_path = dir.join(&name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&full_path)
        {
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
#[cfg(test)]
pub(super) fn decode_oriented_image(bytes: &[u8]) -> Result<RgbaImage, String> {
    Ok(decode_source(bytes)?.into_rgba8())
}

pub(super) fn decode_source(bytes: &[u8]) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("Failed to inspect base image: {}", e))?;
    let format = reader.format().ok_or_else(|| {
        "Unsupported image format (use PNG, TIFF, JPEG, WebP, GIF or BMP)".to_string()
    })?;
    if !matches!(
        format,
        ImageFormat::Png
            | ImageFormat::Tiff
            | ImageFormat::Jpeg
            | ImageFormat::WebP
            | ImageFormat::Gif
            | ImageFormat::Bmp
    ) {
        return Err(format!(
            "Unsupported image format {:?} (use PNG, TIFF, JPEG, WebP, GIF or BMP)",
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
        return Err(
            "Base image is too large (maximum 100 megapixels / 16384 px per side)".to_string(),
        );
    }
    Ok(image)
}

/// Resize straight-alpha RGBA correctly by premultiplying, resizing, then
/// unpremultiplying so transparent neighbours do not darken grain colour.
pub(super) fn resize_rgba_premultiplied(img: &RgbaImage, width: u32, height: u32) -> RgbaImage {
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
    let resized = image::imageops::resize(
        &premultiplied,
        width,
        height,
        image::imageops::FilterType::Lanczos3,
    );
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
pub(super) fn composite_pixel(base: Rgba<u8>, grain: Rgba<u8>, overlay_response: bool) -> Rgba<u8> {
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

pub(super) fn composite_images(
    base: &RgbaImage,
    grain: &RgbaImage,
    overlay_response: bool,
) -> Result<RgbaImage, String> {
    if base.dimensions() != grain.dimensions() {
        return Err("Grain and base image dimensions do not match".to_string());
    }
    let mut out = base.clone();
    for (base_pixel, grain_pixel) in out.pixels_mut().zip(grain.pixels()) {
        *base_pixel = composite_pixel(*base_pixel, *grain_pixel, overlay_response);
    }
    Ok(out)
}

/// Physically motivated highlight-driven red-orange halation pass for
/// rem-jet-removed cinema stocks (e.g. CineStill 50D / 400D / 800T).
/// Extracts luminance above a bright highlight knee, blurs with a separable
/// Gaussian PSF scaled by radius_um, and screen-blends into R >> G > B.
#[cfg(test)]
pub(super) fn apply_composite_halation(img: &mut RgbaImage, halation: &super::data::HalationModel) {
    if !halation.enabled {
        return;
    }
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let is_strong = halation.intensity.as_deref() != Some("soft");
    let knee = if is_strong { 0.72f32 } else { 0.80f32 };
    let strength = if is_strong { 0.65f32 } else { 0.38f32 };
    let max_dim = w.max(h) as f32;
    let radius_um = halation.radius_um.unwrap_or(120.0).clamp(40.0, 240.0);
    // Scale PSF sigma proportionally to image size so halation reads consistently.
    let sigma = ((max_dim / 1024.0) * (radius_um / 120.0) * 14.0).clamp(2.0, 36.0);

    let mut mask = vec![0f32; (w * h) as usize];
    let mut any_bright = false;
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            let luma = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
            if luma > knee {
                let excess = ((luma - knee) / (1.0 - knee)).powf(1.35);
                mask[(y * w + x) as usize] = excess;
                any_bright = true;
            }
        }
    }
    if !any_bright {
        return;
    }

    // Two-scale separable Gaussian PSF: tight bright red-orange core + softer wide
    // outer red scatter, mimicking internal reflection off the pressure plate.
    let blur_1d = |src: &[f32], s: f32| -> Vec<f32> {
        let r = (s * 2.5).ceil() as i32;
        let mut kernel: Vec<f32> = (-r..=r)
            .map(|i| (-((i * i) as f32) / (2.0 * s * s)).exp())
            .collect();
        let ksum: f32 = kernel.iter().sum();
        for k in &mut kernel {
            *k /= ksum;
        }
        let mut tmp = vec![0f32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let mut acc = 0f32;
                for (ki, k) in kernel.iter().enumerate() {
                    let sx = (x as i32 + ki as i32 - r).clamp(0, w as i32 - 1) as u32;
                    acc += src[(y * w + sx) as usize] * k;
                }
                tmp[(y * w + x) as usize] = acc;
            }
        }
        let mut out = vec![0f32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let mut acc = 0f32;
                for (ki, k) in kernel.iter().enumerate() {
                    let sy = (y as i32 + ki as i32 - r).clamp(0, h as i32 - 1) as u32;
                    acc += tmp[(sy * w + x) as usize] * k;
                }
                out[(y * w + x) as usize] = acc;
            }
        }
        out
    };

    let glow_inner = blur_1d(&mask, sigma);
    let glow_outer = blur_1d(&mask, (sigma * 2.8).clamp(5.0, 48.0));

    // Inner core is warm red-orange; outer scatter falls off deeper red.
    const CORE_TINT: [f32; 3] = [1.0, 0.28, 0.08];
    const OUTER_TINT: [f32; 3] = [1.0, 0.12, 0.02];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let gi = (glow_inner[idx] * strength).clamp(0.0, 1.0);
            let go = (glow_outer[idx] * strength * 0.55).clamp(0.0, 1.0);
            if gi <= 0.002 && go <= 0.002 {
                continue;
            }
            let p = img.get_pixel_mut(x, y);
            for ch in 0..3 {
                let base = p[ch] as f32 / 255.0;
                let hval = (gi * CORE_TINT[ch] + go * OUTER_TINT[ch]).clamp(0.0, 1.0);
                let out = 1.0 - (1.0 - base) * (1.0 - hval);
                p[ch] = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
}

pub(super) fn frame_as_rgba(frame: &GeneratedFrame) -> Result<RgbaImage, String> {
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

pub(super) fn save_grain_blocking(
    app_state: &AppState,
    frame_id: u32,
    requested_path: &str,
) -> Result<String, String> {
    let frame = app_state.get_frame(frame_id)?;
    let filename = sanitize_png_filename(requested_path)?;
    let img = frame_as_rgba(&frame)?;
    let dir = downloads_dir()?;
    write_png_unique(&dir, &filename, &img)
}
