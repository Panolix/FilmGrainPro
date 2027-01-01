//! Optional emulsion model. The C-41 charts describe mean density, not noise.
use super::*;
use std::borrow::Cow;

#[derive(Clone, Deserialize)]
pub(super) struct Chart {
    first_log_h: f32,
    rgb: Vec<[f32; 3]>,
    #[serde(default)]
    pub(super) label: Option<String>,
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

#[derive(Deserialize)]
struct ExtraCurveRecord {
    first_log_h: f32,
    label: String,
    #[serde(default)]
    rgb: Option<Vec<[f32; 3]>>,
    #[serde(default)]
    density: Option<Vec<f32>>,
}

#[derive(Deserialize)]
struct ExtraCurves {
    films: HashMap<String, ExtraCurveRecord>,
}

// Reversal and B&W characteristic curves digitized from primary datasheets.
// The renderer uses these only for local H&D slope modulation in the layered
// texture path (never for C-41 layer fill, ECN-2 dye mixing, or measured RMS
// endpoints). B&W curves arrive as a single density array and are replicated
// across the three neutral channels so they can share Chart's sampling code.
fn extra_charts() -> &'static HashMap<String, Chart> {
    static CHARTS: OnceLock<HashMap<String, Chart>> = OnceLock::new();
    CHARTS.get_or_init(|| {
        let raw: ExtraCurves = serde_json::from_str(include_str!(
            "../../../tools/extracted/reversal_bw_curves.json"
        ))
        .expect("compiled reversal/B&W characteristic curves");
        raw.films
            .into_iter()
            .map(|(name, record)| {
                let rgb = match (record.rgb, record.density) {
                    (Some(rgb), _) => rgb,
                    (None, Some(density)) => density.into_iter().map(|d| [d; 3]).collect(),
                    (None, None) => panic!("extra curve {name} has no RGB or density data"),
                };
                (
                    name,
                    Chart {
                        first_log_h: record.first_log_h,
                        rgb,
                        label: Some(record.label),
                    },
                )
            })
            .collect()
    })
}

pub(super) fn extra_chart(name: &str) -> Option<&'static Chart> {
    extra_charts().get(name)
}

#[derive(Deserialize)]
struct Portra800PushCharts {
    #[serde(rename = "EI 1600 (Push 1)")]
    push1: Chart,
    #[serde(rename = "EI 3200 (Push 2)")]
    push2: Chart,
}

fn portra800_push_charts() -> &'static Portra800PushCharts {
    static CHARTS: OnceLock<Portra800PushCharts> = OnceLock::new();
    CHARTS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../tools/extracted/kodak_portra800_push_curves.json"
        ))
        .expect("compiled Portra 800 push curves")
    })
}

// Select the normal C-41 chart, except for Portra 800 at positive push: use
// E-4040 Push 1/2 curves, linearly interpolating the two nearest push curves at
// half stops. Push 0 returns the exact normal c41_response curve.
pub(super) fn chart_for(name: &str, push: f32) -> Option<Cow<'static, Chart>> {
    let normal = chart(name)?;
    if name != "Kodak Portra 800" || push <= 0. || !push.is_finite() {
        return Some(Cow::Borrowed(normal));
    }
    let push = push.min(2.);
    let sets = portra800_push_charts();
    let at = |step: usize| match step {
        0 => normal,
        1 => &sets.push1,
        _ => &sets.push2,
    };
    let lo = (push.floor() as usize).min(2);
    let frac = push - lo as f32;
    if frac < 1e-6 || lo == 2 {
        return Some(Cow::Borrowed(at(lo)));
    }
    let a = at(lo);
    let b = at(lo + 1);
    let count = a.rgb.len().min(b.rgb.len());
    let mut rgb = Vec::with_capacity(count);
    for i in 0..count {
        let x = a.first_log_h + 0.1 * i as f32;
        let mut lower = a.rgb[i];
        let mut upper = b.rgb[i];
        if (b.first_log_h - a.first_log_h).abs() > 1e-4 {
            let u = ((x - b.first_log_h) / 0.1).clamp(0., (b.rgb.len() - 1) as f32);
            let j = (u as usize).min(b.rgb.len() - 2);
            let t = u - j as f32;
            upper = std::array::from_fn(|ch| b.rgb[j][ch] + (b.rgb[j + 1][ch] - b.rgb[j][ch]) * t);
            let ua = ((x - a.first_log_h) / 0.1).clamp(0., (a.rgb.len() - 1) as f32);
            let ja = (ua as usize).min(a.rgb.len() - 2);
            let ta = ua - ja as f32;
            lower =
                std::array::from_fn(|ch| a.rgb[ja][ch] + (a.rgb[ja + 1][ch] - a.rgb[ja][ch]) * ta);
        }
        rgb.push(std::array::from_fn(|ch| {
            lower[ch] + (upper[ch] - lower[ch]) * frac
        }));
    }
    Some(Cow::Owned(Chart {
        first_log_h: a.first_log_h,
        rgb,
        label: None,
    }))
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
    #[cfg(test)]
    pub(super) fn gamma_ratio(&self, tone: f32) -> [f32; 3] {
        self.gamma_ratio_at(tone, srgb(0.18))
    }

    pub(super) fn gamma_ratio_at(&self, tone: f32, anchor_tone: f32) -> [f32; 3] {
        let gamma = self.gamma_at(tone);
        let anchor = self.gamma_at(anchor_tone);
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
            // Reversal H&D curves descend with log H, so use the slope magnitude.
            (a + u.fract() * (slope((i + 1).min(last), ch) - a))
                .abs()
                .max(0.05)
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

    // Cs41 is stored on the same 0.1 log-H grid and is reused by the VISION3
    // density-indexing path for CineStill 800T so there is one copy of the curve.
    pub(super) fn first_log_h(&self) -> f32 {
        self.first_log_h
    }

    pub(super) fn rgb(&self) -> &[[f32; 3]] {
        &self.rgb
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
    pub(super) push: f32,
    pub(super) family: Option<&'a str>,
    pub(super) size_sigma: Option<f32>,
    pub(super) spatial_width: Option<f32>,
    /// Test-only anisotropic separable Gaussian widths in 4000 dpi cells
    /// (horizontal, vertical). Production callers pass `None`.
    pub(super) spatial_axes: Option<[f32; 2]>,
    /// Test-only collapse of the three synthetic populations into one
    /// Gaussian/cloud field with the supplied axes or width.
    pub(super) single_scale: bool,
    pub(super) reference_pitch: Option<f32>,
}

impl Model {
    pub(super) fn filters(&self) -> &[Response; 3] {
        &self.filters
    }

    /// Effective 48 µm aperture gain of this model's rendered mixture at a
    /// tone/channel, including per-filter calibration and mixing skew/tail
    /// variance. Used only as a shape-prior calibration envelope.
    pub(super) fn aperture_gain_at(
        &self,
        tone: usize,
        channel: usize,
        filter_gains: &[f32; 3],
    ) -> f32 {
        let mix = &self.mix[tone][channel];
        let shape_variance = 1. + 2. * mix.skew * mix.skew + 6. * mix.tail * mix.tail;
        let sum = (0..3)
            .map(|i| (mix.weights[i] * self.gains[i] * filter_gains[i]).powi(2))
            .sum::<f32>();
        (sum * shape_variance).sqrt()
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
            push,
            family,
            size_sigma,
            spatial_width,
            spatial_axes,
            single_scale,
            reference_pitch,
        } = options;
        let morphology = morphology_profile(family, size_sigma);
        let scales = if single_scale {
            [1.; 3]
        } else {
            morphology.scales()
        };
        let width = spatial_width
            .filter(|w| w.is_finite() && *w > 0.)
            .unwrap_or_else(|| cluster_width(stock));
        let mut gains = [0.; 3];
        let filters = std::array::from_fn(|i| {
            let mut r = base.clone();
            let scale = scales[i];
            r.taps = if clouds {
                cloud_spectrum(width / 0.72, scale)
            } else if let Some([sx, sy]) = spatial_axes {
                gaussian_xy(sx * scale, sy * scale)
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
        let c41 = chart_for(name, push);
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
                if single_scale {
                    return [Mix {
                        weights: [0., 1., 0.],
                        skew: 0.,
                        tail: 0.,
                    }; 4];
                }
                let tone = i as f32 / 1024.;
                let t = if reversal { 1. - tone } else { tone };
                let fill = c41
                    .as_ref()
                    .map_or_else(|| [t.powf(1. / 1.45); 4], |c| c.fill(t));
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
            Some(FieldSource::Profiles(kernels)) => {
                assert_eq!(kernels.width, width, "profile kernels width mismatch");
                assert!(
                    kernels.radius >= 0,
                    "profile kernels radius must be non-negative"
                );
                Self {
                    center: Sampler::Tone(
                        kernels,
                        ToneField::new(width, y, rows, kernels.radius, seed),
                    ),
                    extra: None,
                }
            }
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
        assert!(chart("CineStill 800T").is_some());
        assert!(chart("CineStill 400D").is_none());
    }

    #[test]
    fn portra_800_push_charts_are_selected_and_interpolated() {
        let normal = chart("Kodak Portra 800").unwrap();
        let push = portra800_push_charts();
        let at = |push: f32| chart_for("Kodak Portra 800", push).unwrap();
        assert_eq!(at(0.).rgb, normal.rgb);
        assert_eq!(at(-1.).rgb, normal.rgb);
        assert_eq!(at(1.).rgb, push.push1.rgb);
        assert_eq!(at(2.).rgb, push.push2.rgb);

        // Half-stop interpolation stays between the two primary curves.
        for (lo, hi, p) in [
            (&normal.rgb, &push.push1.rgb, 0.5f32),
            (&push.push1.rgb, &push.push2.rgb, 1.5f32),
        ] {
            let mid = at(p);
            assert_eq!(mid.first_log_h, normal.first_log_h);
            assert_eq!(mid.rgb.len(), lo.len().min(hi.len()));
            for (i, row) in mid.rgb.iter().enumerate() {
                for ch in 0..3 {
                    let expected = lo[i][ch] + (hi[i][ch] - lo[i][ch]) * (p - p.floor());
                    assert!((row[ch] - expected).abs() < 1e-5, "{p} row {i} ch {ch}");
                }
            }
        }
        // Central slope rises with push on every channel; slope normalisation
        // keeps the gray anchor ratio at one for every selected chart.
        let slope = |c: &Chart, ch: usize| {
            let pts: Vec<_> = c
                .rgb
                .iter()
                .enumerate()
                .map(|(i, row)| (c.first_log_h + 0.1 * i as f32, row[ch]))
                .filter(|(x, _)| (-0.5 - 1e-6..=0.5 + 1e-6).contains(x))
                .collect();
            let denom: f32 = pts.iter().map(|(x, _)| x * x).sum();
            pts.iter().map(|(x, y)| x * y).sum::<f32>() / denom
        };
        for ch in 0..3 {
            assert!(slope(&at(1.), ch) > slope(normal, ch) + 0.05);
            assert!(slope(&at(2.), ch) > slope(&at(1.), ch) + 0.02);
        }
        for p in [0., 0.5, 1., 1.5, 2.] {
            let c = at(p);
            assert_eq!(c.gamma_ratio_at(srgb(0.18), srgb(0.18)), [1.; 3]);
            assert!(c.fill(srgb(0.18)).iter().all(|v| v.is_finite() && *v >= 0.));
        }
        // Other stocks ignore the push selector.
        let other = chart_for("Kodak Portra 400", 2.).unwrap();
        assert_eq!(other.rgb, chart("Kodak Portra 400").unwrap().rgb);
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
    fn extra_reversal_and_bw_curves_are_loaded_and_normalized() {
        let names = [
            "Kodak Ektachrome E100",
            "Kodak Ektachrome E100VS",
            "Kodak Ektachrome E200",
            "Fuji Provia 100F",
            "Fujichrome Provia 400F",
            "Fuji Provia 400X",
            "Fuji Velvia 100",
            "Fuji Astia 100F",
            "Fuji Sensia 400",
            "Agfa CT Precisa 100",
            "Agfachrome CTprecisa 200",
            "Fuji Velvia 50",
            "Kodak Tri-X 400",
            "Kodak T-Max 100",
            "Kodak T-Max 400",
            "Kodak T-Max P3200",
            "Agfapan APX 400",
            "Fuji Acros 100",
            "Fuji Neopan 400",
            "Fuji Neopan 1600",
            "Ilford Delta 100",
            "Ilford Delta 400",
            "Ilford Delta 3200",
            "Ilford HP5 Plus",
            "Ilford FP4 Plus",
            "Ilford Pan F Plus 50",
        ];
        for name in names {
            let chart = extra_chart(name).unwrap_or_else(|| panic!("missing curve for {name}"));
            assert!(chart.label.as_deref().is_some_and(|l| !l.is_empty()));
            assert!(chart.rgb.len() >= 25, "{name}");
            assert!(chart
                .rgb
                .iter()
                .flatten()
                .all(|v| v.is_finite() && (0.0..=4.6).contains(v)));
            assert_eq!(chart.gamma_ratio_at(0.4, 0.4), [1.; 3]);
            // Any tone-dependent curve must actually show slope variation.
            assert!(
                [0.3f32, 0.5, 0.65, 0.8].into_iter().any(|tone| chart
                    .gamma_ratio_at(tone, 0.4)
                    .iter()
                    .any(|r| (*r - 1.).abs() > 0.02)),
                "{name}: flat slope ratio"
            );
        }
        assert!(extra_chart("CineStill BwXX").is_none());
        assert!(extra_chart("Kodak Portra 400").is_none());
        for name in ["Kodak Tri-X 400", "Ilford HP5 Plus", "Fuji Velvia 50"] {
            let grey = ["Kodak Tri-X 400", "Ilford HP5 Plus"].contains(&name);
            let chart = extra_chart(name).unwrap();
            if grey {
                assert!(chart
                    .rgb
                    .iter()
                    .all(|row| row[0] == row[1] && row[1] == row[2]));
            } else {
                // Velvia 50's separated shoulder has a higher green than red density.
                assert!(chart.rgb[4][1] > chart.rgb[4][0] + 0.2);
            }
        }
        // Reversal curves descend with log H; abs-slope keeps the ratio positive.
        let e100 = extra_chart("Kodak Ektachrome E100").unwrap();
        assert!(e100.rgb.first().unwrap()[1] > e100.rgb.last().unwrap()[1]);
        let stress = e100.gamma_ratio_at(0.95, 1. - 0.272f32);
        assert!(stress.iter().all(|v| *v > 0.15 && *v <= 1.5));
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
