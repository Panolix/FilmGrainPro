//! Reflection in the layered workflow. RGB here is a broad-band approximation;
//! a finished positive does not contain the incident spectrum or clipped light.
use super::{linear, rgb, HalationModel, Photo, Scan};
use image::{imageops, ImageBuffer, Rgb, Rgba};
use rayon::prelude::*;

type Light = ImageBuffer<Rgb<f32>, Vec<f32>>;

#[derive(Clone, Copy)]
struct Highlight {
    exposure: f32,
    knee: f32,
}

impl Highlight {
    fn emission(self, pixel: &Rgba<u16>) -> [f32; 3] {
        let alpha = pixel[3] as f32 / 65535.;
        let [r, g, b] = rgb(pixel).map(|v| linear(v) * self.exposure);
        // Broad overlapping sensitivities. A saturated blue point should not
        // emit the same red return as an equally bright warm light.
        [
            0.87 * r + 0.11 * g + 0.02 * b,
            0.10 * r + 0.82 * g + 0.08 * b,
            0.02 * r + 0.12 * g + 0.86 * b,
        ]
        .map(|v| {
            let t = ((v - self.knee) / (1. - self.knee)).clamp(0., 1.);
            alpha * t * t * (3. - 2. * t)
        })
    }
}

pub(super) struct Reflection {
    highlight: Highlight,
    core: Light,
    spread: Light,
    dimensions: (u32, u32),
    gain: f32,
}

impl Reflection {
    pub(super) fn new(
        base: &Photo,
        film: &HalationModel,
        scan: &Scan,
        pixel_pitch: f32,
        cancel: &(impl Fn() -> bool + Sync),
    ) -> Option<Self> {
        let (w, h) = base.dimensions();
        let scale = (w.max(h) as f32 / 2048.).max(1.);
        let mw = (w as f32 / scale).ceil() as u32;
        let mh = (h as f32 / scale).ceil() as u32;
        let strong = film.intensity.as_deref() == Some("strong");
        let highlight = Highlight {
            exposure: scan.exposure.exp2(),
            knee: if strong { 0.52 } else { 0.68 },
        };
        let mut mask = Light::new(mw, mh);
        // Threshold before reducing so a tiny bright source survives averaging.
        mask.as_mut()
            .par_chunks_mut(3 * mw as usize)
            .enumerate()
            .try_for_each(|(y, row)| {
                if cancel() {
                    return None;
                }
                let y = y as u32;
                for (x, out) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                    let x = x as u32;
                    let mut count = 0;
                    for sy in y * h / mh..(y + 1) * h / mh {
                        for sx in x * w / mw..(x + 1) * w / mw {
                            let light = highlight.emission(base.get_pixel(sx, sy));
                            for ch in 0..3 {
                                out[ch] += light[ch];
                            }
                            count += 1;
                        }
                    }
                    for v in out {
                        *v /= count as f32;
                    }
                }
                Some(())
            })?;
        if !mask.as_raw().iter().any(|v| *v > 0.) {
            return None;
        }
        let sigma = film.radius_um.unwrap_or(120.) / (pixel_pitch * scale);
        let core = imageops::blur(&mask, (sigma * 0.42).max(0.4));
        if cancel() {
            return None;
        }
        let spread = imageops::blur(&mask, (sigma * 1.6).max(0.4));
        Some(Self {
            highlight,
            core,
            spread,
            dimensions: (w, h),
            gain: scan.halo * if strong { 0.205 } else { 0.085 },
        })
    }

    pub(super) fn scatter(&self, x: u32, y: u32, pixel: &Rgba<u16>) -> [f32; 3] {
        let (w, h) = self.dimensions;
        let sample = |mask: &Light| {
            imageops::sample_bilinear(
                mask,
                (x as f32 + 0.5) / w as f32,
                (y as f32 + 0.5) / h as f32,
            )
            .unwrap_or(Rgb([0.; 3]))
            .0
        };
        let core = sample(&self.core);
        let spread = sample(&self.spread);
        let local = self.highlight.emission(pixel);
        // Model only excess light crossing into darker surroundings. A uniform
        // bright patch already contains its own reflection in the positive.
        std::array::from_fn(|ch| {
            let wide = [0.72, 0.27, 0.09][ch];
            let returned = core[ch] * (1. - wide) + spread[ch] * wide;
            (returned - local[ch] - 1e-6).max(0.) * self.gain * [1., 0.18, 0.038][ch]
        })
    }
}
