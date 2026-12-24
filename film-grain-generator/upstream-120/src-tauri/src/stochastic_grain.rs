// Physically based stochastic Boolean film-grain synthesis after Newson, Faraj,
// Galerne, and Delon (2017), "A Stochastic Film Grain Model for Resolution-
// Independent Rendering" (Computer Graphics Forum).
//
// Models each emulsion layer as a Poisson random field of overlapping circular
// grains/dye-clouds with Beer-Lambert coverage expectation E[cov] = 1 - exp(-λ·π·r²),
// evaluated via jittered Monte Carlo integration per output pixel.
//
// When a stock carries:
//   - a CC BY 4.0 `grainifier` measured density-binned profile (`Ilford HP5 Plus`,
//     `CineStill BwXX`), local amplitude is modulated by `sigma_grain_common(D)`.
//   - vector/dot-digitized Kodak H-1 R/G/B granularity curves (`VISION3 50D/250D/500T`,
//     `CineStill 50D/400D/800T`), each R, G, and B dye layer independently follows
//     its own measured `RMS(D)` curve (capturing Blue's stronger grain fluctuation).

// The original disc integrator is retained as a reference for regression tests.
// The live renderer shares its spatial seed and Kodak curve readers.
#[cfg(test)]
use image::{ImageBuffer, RgbaImage};
#[cfg(test)]
use rayon::prelude::*;

/// Minimal zero-dependency deterministic SplitMix64 PRNG for fast stateless Poisson cells.
#[cfg(test)]
struct FastRng(u64);

#[cfg(test)]
impl FastRng {
    #[inline]
    fn from_seed(seed: u64) -> Self {
        Self(seed)
    }
    #[inline]
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as f32) * (1.0 / 16_777_216.0)
    }
}

#[cfg(test)]
use super::data::{density_grain_scale, grain_models, GrainModel};
use super::data::{measured_profiles, ChannelCurve, DatasheetGranularityCurve};
#[cfg(test)]
use super::export::apply_composite_halation;

/// Deterministic integer hash -> uniform [0, 1) for stateless spatial Poisson seeding.
#[inline]
pub(super) fn cell_seed(cx: i32, cy: i32, layer_seed: u64) -> u64 {
    let mut x = ((cx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ ((cy as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ layer_seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Draw a Poisson(λ) variate (Knuth algorithm, exact for small λ; normal approx for large λ).
#[inline]
#[cfg(test)]
fn sample_poisson(rng: &mut FastRng, lambda: f32) -> u32 {
    if lambda <= 0.0 {
        return 0;
    }
    if lambda > 18.0 {
        // Box-Muller normal approximation with continuity clamp
        let u1 = rng.next_f32().max(1e-6);
        let u2 = rng.next_f32();
        let z = (-2.0_f32 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
        return (lambda + z * lambda.sqrt()).round().max(0.0) as u32;
    }
    let l = (-lambda).exp();
    let mut k = 0u32;
    let mut p = 1.0f32;
    loop {
        k += 1;
        p *= rng.next_f32();
        if p <= l || k >= 64 {
            return k - 1;
        }
    }
}

/// Interpolate the tabulated RMS at density above minimum, in density units.
pub(super) fn channel_curve_rms(curve: &ChannelCurve, d_above: f32) -> f32 {
    if curve.points.is_empty() {
        return 6.0;
    }
    let mut prev: Option<(f32, f32)> = None;
    let mut next: Option<(f32, f32)> = None;
    for pt in &curve.points {
        if pt.d_above_dmin <= d_above {
            prev = Some((pt.d_above_dmin, pt.rms));
        } else {
            next = Some((pt.d_above_dmin, pt.rms));
            break;
        }
    }
    match (prev, next) {
        (Some((_, r0)), None) => r0,
        (None, Some((_, r1))) => r1,
        (Some((d0, r0)), Some((d1, r1))) => {
            let t = ((d_above - d0) / (d1 - d0).max(1e-4)).clamp(0.0, 1.0);
            r0 + (r1 - r0) * t
        }
        (None, None) => 6.0,
    }
}

/// Resolve the underlying Kodak VISION3 H-1 curve for both VISION3 and CineStill stocks.
pub(super) fn h1_stock(film_stock: &str) -> &str {
    match film_stock {
        "CineStill 50D" => "Kodak Vision3 50D",
        "CineStill 400D" => "Kodak Vision3 250D",
        "CineStill 800T" => "Kodak Vision3 500T",
        other => other,
    }
}

pub(super) fn resolve_h1_curve(film_stock: &str) -> Option<&'static DatasheetGranularityCurve> {
    measured_profiles()
        .ok()?
        .datasheet_granularity_curves
        .get(h1_stock(film_stock))
}

/// Evaluate one Boolean-model film-grain channel at pixel `(px, py)` with base value `u` in [0, 1].
/// Returns a physically bounded noisy value in [0, 1] whose spatial texture comes from
/// overlapping circular crystals of radius `grain_radius_px`.
#[inline]
#[cfg(test)]
fn eval_boolean_pixel(
    px: u32,
    py: u32,
    u: f32,
    grain_radius_px: f32,
    amplitude: f32,
    n_samples: u32,
    layer_seed: u64,
) -> f32 {
    // Tone-dependent opacity g: avoid injecting visible grain into pure crushed black
    // or hard-clipped white where real film has minimal modulation visibility.
    let u_clamped = u.clamp(0.0, 1.0);
    let g = (0.04 + 0.90 * u_clamped).clamp(0.01, 0.96);
    let grain_area = std::f32::consts::PI * grain_radius_px * grain_radius_px;
    let lambda_per_cell = (-((1.0 - g).ln()) / grain_area.max(0.08)).clamp(0.0, 18.0);

    // Search the 3×3 neighborhood of unit-pixel Poisson cells around (px, py).
    let mut prng = FastRng::from_seed(cell_seed(px as i32, py as i32, layer_seed ^ 0x55AA));
    let mut sample_hits = 0u32;

    // Pre-gather candidate grain centers around this pixel once for all MC sub-samples.
    let reach = (grain_radius_px.ceil() as i32).clamp(1, 2);
    let mut grains: Vec<(f32, f32, f32)> = Vec::with_capacity(24);
    let r2_base = grain_radius_px * grain_radius_px;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let cx = px as i32 + dx;
            let cy = py as i32 + dy;
            let mut crng = FastRng::from_seed(cell_seed(cx, cy, layer_seed));
            let n = sample_poisson(&mut crng, lambda_per_cell);
            for _ in 0..n {
                let gx = cx as f32 + crng.next_f32();
                let gy = cy as f32 + crng.next_f32();
                // Mild lognormal radius spread for organic polydisperse crystal sizing.
                let spread = 0.80 + 0.40 * crng.next_f32();
                grains.push((gx, gy, r2_base * spread * spread));
            }
        }
    }

    for _ in 0..n_samples {
        let sx = px as f32 + prng.next_f32();
        let sy = py as f32 + prng.next_f32();
        for &(gx, gy, r2) in &grains {
            let dx = sx - gx;
            let dy = sy - gy;
            if dx * dx + dy * dy <= r2 {
                sample_hits += 1;
                break;
            }
        }
    }

    let cov = sample_hits as f32 / n_samples.max(1) as f32;
    // Center residual around the expected Beer-Lambert value g so overall exposure
    // and tonal curve are strictly preserved (zero mean shift!).
    let delta = (cov - g) * amplitude;
    (u_clamped + delta).clamp(0.0, 1.0)
}

/// Apply physically based stochastic Boolean grain + measured density profiles
/// + per-channel Kodak H-1 RGB dye-cloud curves + highlight-driven optical halation
///   directly onto a base RGBA image.
#[cfg(test)]
pub(super) fn apply_stochastic_film_composite(
    base: &RgbaImage,
    film_stock: &str,
    strength: f32,
    size_mult: f32,
    seed: u64,
) -> RgbaImage {
    let (w, h) = base.dimensions();
    let model: Option<&GrainModel> = grain_models().ok().and_then(|m| m.get(film_stock));
    let is_color = model
        .and_then(|m| m.film_type.as_deref())
        .map(|t| t != "bw_neg")
        .unwrap_or(false);

    // Derive physical crystal radius in pixels from stock's mean um size & resolution
    // (normalized to a 1024px frame edge so grain scales realistically with output size).
    let mean_um = model
        .and_then(|m| m.grain_size_um.as_ref())
        .map(|s| s.mean)
        .unwrap_or(0.85)
        .clamp(0.35, 1.6);
    let edge_scale = (w.max(h) as f32 / 1024.0).clamp(0.65, 2.0);
    let radius_px = (0.38 + (mean_um - 0.35) * 0.48) * edge_scale * size_mult.clamp(0.5, 2.5);

    // Base fluctuation amplitude from RMS/PGI index (subtle, photographic!).
    let base_rms = model
        .and_then(|m| m.graininess.as_ref())
        .and_then(|g| match g.metric.as_deref() {
            Some("pgi") => g.value.map(|v| (v as f32) * 0.24),
            _ => g.value.map(|v| v as f32),
        })
        .unwrap_or(10.0)
        .clamp(3.0, 24.0);
    let base_amp = (0.045 + (base_rms / 24.0) * 0.19) * strength.clamp(0.0, 2.5);

    let scan_profile = measured_profiles()
        .ok()
        .and_then(|mp| mp.scan_profiles.get(film_stock));
    let h1_curve = resolve_h1_curve(film_stock);

    // Monte Carlo sub-pixel sample count: 16 gives clean anti-aliased Boolean grain fast.
    const N_SAMPLES: u32 = 16;

    let mut out_buf = vec![0u8; (w * h * 4) as usize];
    out_buf
        .par_chunks_mut((w * 4) as usize)
        .enumerate()
        .for_each(|(y_usize, row)| {
            let y = y_usize as u32;
            for x in 0..w {
                let p = base.get_pixel(x, y);
                let r0 = p[0] as f32 / 255.0;
                let g0 = p[1] as f32 / 255.0;
                let b0 = p[2] as f32 / 255.0;
                let luma = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;

                // Bell-like film-tone visibility envelope (rich midtones/shadows, gentle rolloff).
                let tone_env = (4.0 * luma * (1.0 - luma)).powf(0.35).clamp(0.22, 1.0);

                let (r1, g1, b1) = if !is_color {
                    // Monochrome silver halide: one shared luminance grain field (R=G=B neutral!)
                    let prof_scale = scan_profile
                        .map(|prof| density_grain_scale(prof, luma))
                        .unwrap_or(1.0);
                    let amp = base_amp * prof_scale * tone_env;
                    let noisy = eval_boolean_pixel(
                        x,
                        y,
                        luma,
                        radius_px,
                        amp,
                        N_SAMPLES,
                        seed.wrapping_add(0xA11CE),
                    );
                    let delta = noisy - luma;
                    (
                        (r0 + delta).clamp(0.0, 1.0),
                        (g0 + delta).clamp(0.0, 1.0),
                        (b0 + delta).clamp(0.0, 1.0),
                    )
                } else {
                    // Color film: three independent dye-cloud layers (R, G, B).
                    // For Kodak VISION3 / CineStill stocks, modulate each channel directly
                    // from its digitized H-1 RMS granularity curve!
                    let (ar, ag, ab) = if let Some(curve) = h1_curve {
                        let ref_g = channel_curve_rms(&curve.channels["green"], 0.5).max(1.0);
                        let sr = (channel_curve_rms(&curve.channels["red"], r0) / ref_g)
                            .clamp(0.55, 1.8);
                        let sg = (channel_curve_rms(&curve.channels["green"], g0) / ref_g)
                            .clamp(0.55, 1.8);
                        let sb = (channel_curve_rms(&curve.channels["blue"], b0) / ref_g)
                            .clamp(0.55, 2.8);
                        (
                            base_amp * sr * tone_env,
                            base_amp * sg * tone_env,
                            base_amp * sb * tone_env,
                        )
                    } else {
                        (
                            base_amp * 0.92 * tone_env,
                            base_amp * 1.00 * tone_env,
                            base_amp * 1.25 * tone_env,
                        )
                    };
                    (
                        eval_boolean_pixel(
                            x,
                            y,
                            r0,
                            radius_px,
                            ar,
                            N_SAMPLES,
                            seed.wrapping_add(11),
                        ),
                        eval_boolean_pixel(
                            x,
                            y,
                            g0,
                            radius_px,
                            ag,
                            N_SAMPLES,
                            seed.wrapping_add(23),
                        ),
                        eval_boolean_pixel(
                            x,
                            y,
                            b0,
                            radius_px,
                            ab,
                            N_SAMPLES,
                            seed.wrapping_add(37),
                        ),
                    )
                };

                let o = (x * 4) as usize;
                row[o] = (r1 * 255.0).round() as u8;
                row[o + 1] = (g1 * 255.0).round() as u8;
                row[o + 2] = (b1 * 255.0).round() as u8;
                row[o + 3] = p[3];
            }
        });

    let mut out: RgbaImage = ImageBuffer::from_raw(w, h, out_buf).unwrap_or_else(|| base.clone());

    if let Some(halation) = model
        .and_then(|m| m.halation.as_ref())
        .filter(|h| h.enabled)
    {
        apply_composite_halation(&mut out, halation);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn boolean_grain_preserves_mean_and_scales_blue_above_red() {
        // Uniform mid-grey test patch: mean must stay tightly centered around 0.50!
        let base: RgbaImage = ImageBuffer::from_pixel(128, 128, Rgba([128, 128, 128, 255]));
        let bw = apply_stochastic_film_composite(&base, "CineStill BwXX", 1.0, 1.0, 42);
        let mean_bw = bw.pixels().map(|p| p[0] as f64).sum::<f64>() / (128.0 * 128.0);
        assert!(
            (mean_bw - 128.0).abs() < 4.0,
            "BwXX mean drifted: {mean_bw:.2}"
        );
        // Verify neutral B&W invariance on grey base
        assert!(bw.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));

        // VISION3 500T: Blue channel must have measurably higher grain SD than Red!
        let v3 = apply_stochastic_film_composite(&base, "Kodak Vision3 500T", 1.0, 1.0, 42);
        let sd = |ch: usize| {
            let vals: Vec<f64> = v3.pixels().map(|p| p[ch] as f64).collect();
            let mean = vals.iter().sum::<f64>() / vals.len() as f64;
            (vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / vals.len() as f64).sqrt()
        };
        let (sd_r, sd_g, sd_b) = (sd(0), sd(1), sd(2));
        assert!(
            sd_b > sd_r * 1.4 && sd_g > 1.0,
            "expected VISION3 500T Blue SD >> Red SD, got R={sd_r:.2} G={sd_g:.2} B={sd_b:.2}"
        );
    }

    #[test]
    fn generate_visual_comparison_previews() {
        // Only write inspection PNGs when explicitly requested via env var so normal
        // CI runs never leave stray files around.
        let Ok(out_dir) = std::env::var("FGP_PREVIEW_DIR") else {
            return;
        };
        std::fs::create_dir_all(&out_dir).expect("preview dir");

        // Build a rich 320x320 synthetic scene: tonal ramp + crisp architecture + night lights
        let (w, h) = (320u32, 320u32);
        let mut scene: RgbaImage = ImageBuffer::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let fy = y as f32 / h as f32;
                let fx = x as f32 / w as f32;
                let (r, g, b) = if y < 140 {
                    // Smooth sky gradient (tests tonal ramp & dye clouds)
                    let t = fy / (140.0 / h as f32);
                    (0.10 + 0.45 * t, 0.14 + 0.48 * t, 0.25 + 0.52 * t)
                } else if y < 230 {
                    // Architectural midtone strip with dark shadow bands & grey card steps
                    let step = ((fx * 6.0).floor() / 5.0).clamp(0.05, 0.92);
                    (step, step * 0.98, step * 0.95)
                } else {
                    // Night street with three bright lamps (tests real halation bloom!)
                    let mut v = 0.04f32;
                    for &(lx, ly, rad) in &[
                        (70.0f32, 275.0f32, 9.0f32),
                        (160.0, 270.0, 14.0),
                        (255.0, 280.0, 7.0),
                    ] {
                        let d = ((x as f32 - lx).powi(2) + (y as f32 - ly).powi(2)).sqrt();
                        if d < rad {
                            v = 1.0;
                        } else if d < rad + 2.0 {
                            v = v.max(0.6);
                        }
                    }
                    (v, v, v)
                };
                scene.put_pixel(
                    x,
                    y,
                    Rgba([
                        (r * 255.0).round() as u8,
                        (g * 255.0).round() as u8,
                        (b * 255.0).round() as u8,
                        255,
                    ]),
                );
            }
        }

        let make_side_by_side = |left: &RgbaImage, right: &RgbaImage, path: String| {
            let mut sbs: RgbaImage = ImageBuffer::new(w * 2 + 4, h);
            for y in 0..h {
                for x in 0..w {
                    sbs.put_pixel(x, y, *left.get_pixel(x, y));
                    sbs.put_pixel(x + w + 4, y, *right.get_pixel(x, y));
                }
                for x in w..w + 4 {
                    sbs.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                }
            }
            sbs.save(path).expect("save comparison png");
        };

        let cs800 = apply_stochastic_film_composite(&scene, "CineStill 800T", 1.1, 1.0, 77);
        make_side_by_side(
            &scene,
            &cs800,
            format!("{out_dir}/compare_cinestill_800t.png"),
        );

        // Monochrome scene for HP5 Plus & BwXX comparison
        let mut mono_scene = scene.clone();
        for p in mono_scene.pixels_mut() {
            let l =
                (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).round() as u8;
            *p = Rgba([l, l, l, 255]);
        }
        let hp5 = apply_stochastic_film_composite(&mono_scene, "Ilford HP5 Plus", 1.15, 1.0, 77);
        make_side_by_side(&mono_scene, &hp5, format!("{out_dir}/compare_hp5_plus.png"));

        let bwxx = apply_stochastic_film_composite(&mono_scene, "CineStill BwXX", 1.15, 1.0, 77);
        make_side_by_side(&mono_scene, &bwxx, format!("{out_dir}/compare_bwxx.png"));
    }
}
