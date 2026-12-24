//! Optional emulsion model. The C-41 charts describe mean density, not noise.
use super::*;

#[derive(Deserialize)]
pub(super) struct Chart {
    first_log_h: f32,
    rgb: Vec<[f32; 3]>,
}

pub(super) fn chart(name: &str) -> Option<&'static Chart> {
    static CHARTS: OnceLock<HashMap<String, Chart>> = OnceLock::new();
    CHARTS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../../c41_response.json"))
                .expect("compiled C-41 characteristic curves")
        })
        .get(name)
}

impl Chart {
    // Log H is indexed relative to the red gray-card midpoint, in 0.1 steps.
    // The positive's linear 18% patch is our assumed exposure anchor.
    fn position(&self, tone: f32) -> f32 {
        let log_h = (linear(tone) / 0.18).max(1e-6).log10();
        ((log_h - self.first_log_h) * 10.).clamp(0., (self.rgb.len() - 1) as f32)
    }

    pub(super) fn density(&self, tone: f32) -> [f32; 3] {
        let last = self.rgb.len() - 1;
        let u = self.position(tone);
        let a = self.rgb[u as usize];
        let b = self.rgb[(u as usize + 1).min(last)];
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u.fract())
    }

    // Normalize the local characteristic-curve slope at the existing 18%
    // anchor so this changes tone/channel response without changing strength.
    pub(super) fn gamma_ratio(&self, tone: f32) -> [f32; 3] {
        let gamma = self.gamma_at(tone);
        let anchor = self.gamma_at(srgb(0.18));
        std::array::from_fn(|ch| (gamma[ch] / anchor[ch].max(0.05)).clamp(0.15, 1.5))
    }

    fn gamma_at(&self, tone: f32) -> [f32; 3] {
        let last = self.rgb.len() - 1;
        let u = self.position(tone);
        let i = u as usize;
        // Interpolate centered differences so ramps don't jump at chart knots.
        let slope = |j: usize, ch: usize| {
            let lo = j.saturating_sub(1);
            let hi = (j + 1).min(last);
            (self.rgb[hi][ch] - self.rgb[lo][ch]) / ((hi - lo) as f32 * 0.1)
        };
        std::array::from_fn(|ch| {
            let a = slope(i, ch);
            (a + u.fract() * (slope((i + 1).min(last), ch) - a)).max(0.05)
        })
    }

    fn fill(&self, tone: f32) -> [f32; 4] {
        let density = self.density(tone);
        let toe = self.rgb[0];
        let rgb: [f32; 3] = std::array::from_fn(|ch| {
            // A bounded estimate of layer occupancy. The optical density of
            // the mask must not make the blue record look more exposed.
            let net = (density[ch] - toe[ch]).max(0.);
            1. - (-net / 0.7).exp2()
        });
        [luma(rgb), rgb[0], rgb[1], rgb[2]]
    }
}

// Three independently seeded populations. Their widths and occupancy are
// modelling choices, not measurements of individual coating layers. The base
// spread comes from the estimated lognormal grain-size sigma; crystal habit
// only modulates how broad the coarse/fine tails are (class-level estimate).
#[derive(Clone, Copy)]
struct Morphology {
    spread: f32,
    skew: f32,
}

fn morphology_profile(family: Option<&str>, size_sigma: Option<f32>) -> Morphology {
    // Cubic crystals have the broadest size distribution; sigma crystals are
    // compact and uniform; tabular plates are intermediate; core-shell retains
    // the neutral baseline. These are morphology-class estimates, not measured
    // per-film size spectra.
    let (factor, skew) = match family {
        Some("cubic") => (1.15, 1.0),
        Some("core_shell") => (1.0, 0.98),
        Some("tabular") => (0.90, 0.94),
        Some("sigma") => (0.80, 0.88),
        _ => (1.0, 1.0),
    };
    let sigma = size_sigma.unwrap_or(0.35).clamp(0.20, 0.60);
    let spread = 1.10 * sigma * factor;
    Morphology { spread, skew }
}

impl Morphology {
    fn scales(self) -> [f32; 3] {
        [self.spread.exp(), 1., (-self.spread).exp()]
    }
}

#[derive(Clone, Copy)]
struct Mix {
    weights: [f32; 3],
    skew: f32,
    tail: f32,
}

impl Mix {
    fn new(fill: f32, bias: f32, reduction: f32, skew_scale: f32) -> Self {
        // Variance shares [(1-t)², 2t(1-t), t²] sum to one. Increasing
        // density transfers power from fast/coarse to slow/fine populations.
        let t = 0.10 + 0.80 * fill;
        let t = t + bias * 4. * t * (1. - t);
        let mut weights = [1. - t, (2. * t * (1. - t)).sqrt(), t];
        // Sparse development has a longer positive tail, dense development
        // a longer negative one. H2/H3 are orthogonal for normal innovations.
        // Weaken both corrections as averaging combines independent sites.
        let skew = 0.095 * (1. - 2. * t) * reduction * skew_scale;
        let tail = 1.25 * skew * skew;
        let norm = (1. + 2. * skew * skew + 6. * tail * tail).sqrt();
        for weight in &mut weights {
            *weight /= norm;
        }
        Self {
            weights,
            skew,
            tail,
        }
    }

    #[inline]
    fn shape(&self, z: f32) -> f32 {
        z + self.skew * (z * z - 1.) + self.tail * z * (z * z - 3.)
    }
}

pub(super) struct Model {
    filters: [Response; 3],
    gains: [f32; 3],
    mix: Vec<[Mix; 4]>,
}

pub(super) struct ModelOptions<'a> {
    pub(super) clouds: bool,
    pub(super) reversal: bool,
    pub(super) family: Option<&'a str>,
    pub(super) size_sigma: Option<f32>,
    pub(super) spatial_width: Option<f32>,
    pub(super) reference_pitch: Option<f32>,
}

impl Model {
    pub(super) fn filters(&self) -> &[Response; 3] {
        &self.filters
    }

    pub(super) fn new(
        base: &Response,
        stock: &FilmStock,
        name: &str,
        options: ModelOptions<'_>,
        prepare: impl Fn(&mut Response) -> f32,
    ) -> Self {
        let ModelOptions {
            clouds,
            reversal,
            family,
            size_sigma,
            spatial_width,
            reference_pitch,
        } = options;
        let morphology = morphology_profile(family, size_sigma);
        let scales = morphology.scales();
        let width = spatial_width
            .filter(|w| w.is_finite() && *w > 0.)
            .unwrap_or_else(|| cluster_width(stock));
        let mut gains = [0.; 3];
        let filters = std::array::from_fn(|i| {
            let mut r = base.clone();
            let scale = scales[i];
            r.taps = if clouds {
                cloud_spectrum(width / 0.72, scale)
            } else {
                gaussian(width * scale)
            };
            normalize(&mut r.taps);
            // Preserve the same 48 µm measurement in each population *before*
            // applying optics or resizing. Relative/PGI stocks stay relative.
            let calibration = reference_pitch.map_or(1., |pitch| {
                aperture_gain(&base.taps, pitch) / aperture_gain(&r.taps, pitch)
            });
            gains[i] = calibration * prepare(&mut r);
            r.adjacent = adjacent(&r.taps);
            r
        });
        let c41 = chart(name);
        // Shared, cyan, magenta, yellow. Stronger blue coarsening for
        // 500T follows the qualitative trend in Montmea, figs. 41–42.
        let bias = if h1_stock(name) == "Kodak Vision3 500T" {
            [0., 0.05, 0., -0.19]
        } else {
            [0., 0.03, 0., -0.08]
        };
        let reduction = gains[1].min(1.);
        let mix = (0..=1024)
            .map(|i| {
                let tone = i as f32 / 1024.;
                let t = if reversal { 1. - tone } else { tone };
                let fill = c41.map_or_else(|| [t.powf(1. / 1.45); 4], |c| c.fill(t));
                std::array::from_fn(|ch| {
                    if reversal {
                        // Fast grains survive first development mainly in shadows.
                        // Keep density skew polarity and damp it in fine highlights.
                        let mut mix = Mix::new(
                            1. - fill[ch],
                            bias[ch],
                            reduction * (0.5 + 0.5 * fill[ch]),
                            morphology.skew,
                        );
                        mix.skew = -mix.skew;
                        mix
                    } else {
                        Mix::new(fill[ch], bias[ch], reduction, morphology.skew)
                    }
                })
            })
            .collect();
        Self {
            filters,
            gains,
            mix,
        }
    }
}

enum Sampler<'a, const C: usize> {
    Lattice(Tile<C>),
    Kernel(Resampled<C>),
    Tone(&'a ProfileKernels, ToneField<C>),
    Precomputed {
        data: &'a [f32],
        width: usize,
        height: usize,
    },
}

impl<const C: usize> Sampler<'_, C> {
    #[inline]
    fn sample(&self, x: usize, y: usize, response: &Response, tones: [usize; C]) -> [f32; C] {
        match self {
            Self::Lattice(tile) => tile.sample(x, y, response),
            Self::Kernel(field) => field.sample(x, y),
            Self::Tone(kernels, field) => field.sample(x, y, tones[0], kernels),
            Self::Precomputed {
                data,
                width,
                height,
            } => {
                let index = y * width + x;
                let plane = width * height;
                std::array::from_fn(|ch| data[ch * plane + index])
            }
        }
    }
}

pub(super) struct Fields<'a, const C: usize> {
    center: Sampler<'a, C>,
    extra: Option<(&'a Model, Sampler<'a, C>, Sampler<'a, C>)>,
}

impl<'a, const C: usize> Fields<'a, C> {
    pub(super) fn new(
        width: usize,
        y: usize,
        rows: usize,
        step: f32,
        seed: u32,
        source: Option<FieldSource<'a>>,
        precomputed: Option<&'a gpu::LayerFields<C>>,
    ) -> Self {
        if let (Some(fields), Some(FieldSource::Model(m))) = (precomputed, source) {
            let sampler = |layer: usize| -> Sampler<'a, C> {
                Sampler::Precomputed {
                    data: fields.layers[layer].as_slice(),
                    width: fields.width,
                    height: fields.height,
                }
            };
            return Self {
                center: sampler(1),
                extra: Some((m, sampler(0), sampler(2))),
            };
        }
        let tile = |salt| Sampler::Lattice(Tile::new(width, y, rows, step, seed ^ salt));
        match source {
            Some(FieldSource::Profiles(kernels)) => Self {
                center: Sampler::Tone(
                    kernels,
                    ToneField::new(width, y, rows, kernels.radius, seed),
                ),
                extra: None,
            },
            Some(FieldSource::Classic(response)) => Self {
                center: Sampler::Kernel(Resampled::new(width, y, rows, step, seed, &response.taps)),
                extra: None,
            },
            Some(FieldSource::Model(m)) if step < 1. => {
                let field = |salt, filter: &Response| {
                    Sampler::Kernel(Resampled::new(
                        width,
                        y,
                        rows,
                        step,
                        seed ^ salt,
                        &filter.taps,
                    ))
                };
                Self {
                    center: field(0, &m.filters[1]),
                    extra: Some((
                        m,
                        field(0x9e3779b9, &m.filters[0]),
                        field(0x85ebca6b, &m.filters[2]),
                    )),
                }
            }
            other => Self {
                center: tile(0),
                extra: match other {
                    Some(FieldSource::Model(m)) => Some((m, tile(0x9e3779b9), tile(0x85ebca6b))),
                    _ => None,
                },
            },
        }
    }

    #[inline]
    pub(super) fn sample(
        &self,
        x: usize,
        y: usize,
        base: &Response,
        tones: [usize; C],
    ) -> [f32; C] {
        let Some((m, coarse, fine)) = &self.extra else {
            return self.center.sample(x, y, base, tones);
        };
        let noise = [
            coarse.sample(x, y, &m.filters[0], tones),
            self.center.sample(x, y, &m.filters[1], tones),
            fine.sample(x, y, &m.filters[2], tones),
        ];
        std::array::from_fn(|ch| {
            let mix = m.mix[tones[ch]][ch];
            (0..3)
                .map(|i| mix.weights[i] * m.gains[i] * mix.shape(noise[i][ch]))
                .sum()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gray_card_matches_kodak_red_density_ranges() {
        for (name, lo, hi) in [
            ("Kodak Portra 160", 0.79, 0.89),
            ("Kodak Portra 400", 0.77, 0.87),
            ("Kodak Portra 800", 0.75, 0.95),
            ("Kodak Ektar 100", 0.77, 0.87),
            ("Kodak Gold 200", 0.85, 1.05),
            ("Kodak UltraMax 400", 0.8, 1.),
        ] {
            let c = chart(name).unwrap();
            assert_eq!(c.gamma_ratio(srgb(0.18)), [1.; 3]);
            for i in 1..c.rgb.len() - 1 {
                let h = c.first_log_h + i as f32 * 0.1;
                let [left, right] =
                    [-0.00001, 0.00001].map(|dx| c.gamma_ratio(srgb(0.18 * 10f32.powf(h + dx))));
                for (a, b) in left.into_iter().zip(right) {
                    assert!((a - b).abs() < 0.001, "{name} at {h}");
                }
            }
            let gray = c.density(srgb(0.18));
            assert!((gray[0] - (lo + hi) * 0.5).abs() < 0.001, "{name}");
            assert_eq!(c.density(0.), c.rgb[0]);
            for (ch, value) in gray.into_iter().enumerate() {
                assert!(c.density(0.2)[ch] < value && value < c.density(0.8)[ch]);
            }
        }
        assert!(chart("CineStill 800T").is_none());
    }

    #[test]
    fn morphology_family_controls_estimated_layer_spread_without_weakening_variance() {
        let cubic = morphology_profile(Some("cubic"), Some(0.35)).scales();
        let tabular = morphology_profile(Some("tabular"), Some(0.35)).scales();
        let core_shell = morphology_profile(Some("core_shell"), Some(0.35)).scales();
        let sigma = morphology_profile(Some("sigma"), Some(0.35)).scales();
        assert!(cubic[0] > core_shell[0] && core_shell[0] > tabular[0]);
        assert!(tabular[0] > sigma[0]);
        assert!(cubic[2] < core_shell[2] && core_shell[2] < tabular[2]);
        assert!(tabular[2] < sigma[2]);
        for scales in [cubic, tabular, core_shell, sigma] {
            assert!(scales[0] > 1. && scales[1] == 1. && scales[2] < 1.);
            assert!((scales[0] * scales[2] - 1.).abs() < 1e-6);
        }
        // A smaller measured/model sigma narrows the tails; a missing family
        // keeps the historical baseline, and regular-ish families reduce skew.
        let narrow = morphology_profile(None, Some(0.25)).scales();
        let baseline = morphology_profile(None, Some(0.35)).scales();
        assert!(narrow[0] < baseline[0] && narrow[2] > baseline[2]);
        assert!(morphology_profile(Some("cubic"), None).skew == 1.);
        assert!(morphology_profile(Some("sigma"), None).skew < 1.);
        assert!(morphology_profile(Some("tabular"), None).skew < 1.);
    }

    #[test]
    fn c41_gamma_is_normalized_and_tracks_curve_toe() {
        let c = chart("Kodak Portra 400").unwrap();
        let mid = c.gamma_ratio(srgb(0.18));
        assert!(mid.into_iter().all(|v| (v - 1.).abs() < 0.02));
        let toe = c.gamma_ratio(srgb(0.01));
        assert!(
            toe[2] > toe[0] * 1.5,
            "toe gamma should preserve Portra blue separation"
        );
    }
}
