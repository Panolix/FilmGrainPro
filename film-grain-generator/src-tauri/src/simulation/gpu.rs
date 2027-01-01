//! Optional cross-backend compute acceleration for large Layered renders.
//!
//! The same WGSL kernels run on Vulkan, Direct3D 12, and Metal through wgpu.
//! Any init, capability, memory-limit or adapter failure falls back to the
//! exact CPU layering path in `simulation.rs`.

use super::{factor_kernel, normal_table, resample_dense, RankTerm, Response};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::util::DeviceExt;

pub(super) const MIN_PIXELS: usize = 4_000_000;
pub(super) const MAX_PIXELS: usize = 40_000_000;

pub(super) struct LayerFields<const C: usize> {
    pub(super) layers: [Vec<f32>; 3],
    pub(super) width: usize,
    pub(super) height: usize,
}

const SHADER: &str = r#"
struct Params {
    width: u32,
    height: u32,
    input_stride: u32,
    side: u32,
    seed: u32,
    channel: u32,
    radius: i32,
    add: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> conv_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> conv_out: array<f32>;
@group(0) @binding(3) var<storage, read> weights: array<f32>;
@group(0) @binding(4) var<storage, read> normal_table: array<f32>;

fn mul_wide(a: u32, b: u32) -> vec2<u32> {
    let a0 = a & 65535u;
    let a1 = a >> 16u;
    let b0 = b & 65535u;
    let b1 = b >> 16u;
    let p0 = a0 * b0;
    let p1 = a0 * b1;
    let p2 = a1 * b0;
    let p3 = a1 * b1;
    let mid = (p0 >> 16u) + (p1 & 65535u) + (p2 & 65535u);
    let lo = (p0 & 65535u) | (mid << 16u);
    let hi = p3 + (p1 >> 16u) + (p2 >> 16u) + (mid >> 16u);
    return vec2<u32>(lo, hi);
}

fn mul64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let p = mul_wide(a.x, b.x);
    return vec2<u32>(p.x, p.y + a.x * b.y + a.y * b.x);
}

fn add64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let lo = a.x + b.x;
    var carry = 0u;
    if (lo < a.x) { carry = 1u; }
    return vec2<u32>(lo, a.y + b.y + carry);
}

fn xor64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    return vec2<u32>(a.x ^ b.x, a.y ^ b.y);
}

fn shr64(a: vec2<u32>, n: u32) -> vec2<u32> {
    if (n == 0u) { return a; }
    return vec2<u32>((a.x >> n) | (a.y << (32u - n)), a.y >> n);
}

fn cell_seed(cx: i32, cy: i32, seed: vec2<u32>) -> vec2<u32> {
    let x64 = vec2<u32>(
        bitcast<u32>(cx),
        select(0u, 0xffffffffu, cx < 0),
    );
    let y64 = vec2<u32>(
        bitcast<u32>(cy),
        select(0u, 0xffffffffu, cy < 0),
    );
    let ax = mul64(x64, vec2<u32>(0x7f4a7c15u, 0x9e3779b9u));
    let ay = mul64(y64, vec2<u32>(0x1ce4e5b9u, 0xbf58476du));
    var x = xor64(xor64(ax, ay), seed);
    x = mul64(xor64(x, shr64(x, 30u)), vec2<u32>(0x1ce4e5b9u, 0xbf58476du));
    x = mul64(xor64(x, shr64(x, 27u)), vec2<u32>(0x133111ebu, 0x94d049bbu));
    return xor64(x, shr64(x, 31u));
}

@compute @workgroup_size(16, 16)
fn generate_noise(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.width || id.y >= params.height) { return; }
    let layer_seed = vec2<u32>(params.seed, 0u);
    let channel_seed = vec2<u32>(params.channel, params.channel);
    let seed = xor64(add64(layer_seed, channel_seed), vec2<u32>(0xb0dae600u, 0xa5a590c0u));
    let px = i32(id.x) - params.radius;
    let py = i32(id.y) - params.radius;
    let h = cell_seed(px, py, seed);
    let pos = f32(h.y) * (4096.0 / 4294967296.0);
    var value = normal_table[0];
    if (pos < 0.5) {
        value = normal_table[0];
    } else if (pos >= 4095.5) {
        value = normal_table[4095];
    } else {
        let shifted = pos - 0.5;
        let i = u32(shifted);
        let frac = shifted - f32(i);
        value = normal_table[i] + (normal_table[i + 1] - normal_table[i]) * frac;
    }
    conv_out[id.y * params.width + id.x] = value;
}

@compute @workgroup_size(16, 16)
fn horizontal(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.width || id.y >= params.height) { return; }
    var sum = 0.0;
    for (var k = 0u; k < params.side; k++) {
        sum += conv_in[id.y * params.input_stride + id.x + k] * weights[k];
    }
    conv_out[id.y * params.width + id.x] = sum;
}

@compute @workgroup_size(16, 16)
fn vertical(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.width || id.y >= params.height) { return; }
    var sum = 0.0;
    for (var k = 0u; k < params.side; k++) {
        sum += conv_in[(id.y + k) * params.input_stride + id.x] * weights[k];
    }
    let i = id.y * params.width + id.x;
    if (params.add == 0u) {
        conv_out[i] = sum;
    } else {
        conv_out[i] += sum;
    }
}
"#;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    noise_pipeline: wgpu::ComputePipeline,
    horizontal_pipeline: wgpu::ComputePipeline,
    vertical_pipeline: wgpu::ComputePipeline,
    normal_table: wgpu::Buffer,
    dummy: wgpu::Buffer,
    failed: Arc<AtomicBool>,
}

enum GpuContext {
    Uninitialized,
    Unavailable,
    Ready(Gpu),
}

static CONTEXT: OnceLock<Mutex<GpuContext>> = OnceLock::new();

/// Serialize access to the shared GPU context while allowing a device-lost or
/// uncaptured-error event to evict the device. A failed render always returns
/// `None` so callers fall back to the exact CPU path.
fn with_gpu<T>(f: impl FnOnce(&Gpu) -> Option<T>) -> Option<T> {
    let slot = CONTEXT.get_or_init(|| Mutex::new(GpuContext::Uninitialized));
    let mut state = slot.lock().unwrap_or_else(|error| error.into_inner());
    if matches!(*state, GpuContext::Unavailable) {
        return None;
    }
    if matches!(&*state, GpuContext::Ready(gpu) if gpu.failed.load(Ordering::SeqCst)) {
        *state = GpuContext::Uninitialized;
    }
    if matches!(*state, GpuContext::Uninitialized) {
        *state = match init() {
            Ok(gpu) if !gpu.failed.load(Ordering::SeqCst) => GpuContext::Ready(gpu),
            _ => GpuContext::Unavailable,
        };
    }
    let GpuContext::Ready(gpu) = &*state else {
        return None;
    };
    if gpu.failed.load(Ordering::SeqCst) {
        *state = GpuContext::Uninitialized;
        return None;
    }
    let failed = Arc::clone(&gpu.failed);
    let result = f(gpu);
    if failed.load(Ordering::SeqCst) {
        // Evict the poisoned device so the next render can re-initialize; this
        // render falls back to the CPU path.
        *state = GpuContext::Uninitialized;
        return None;
    }
    result
}

fn init() -> Result<Gpu, String> {
    if std::env::var("FGP_GPU").ok().as_deref() == Some("0") {
        return Err("disabled by FGP_GPU=0".into());
    }
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| format!("No compute adapter: {e}"))?;
    if adapter.get_info().device_type == wgpu::DeviceType::Cpu
        || !adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
    {
        return Err("Adapter has no hardware compute support".into());
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("FilmGrainPro grain compute"),
        required_features: wgpu::Features::empty(),
        required_limits: adapter.limits(),
        default_queue: wgpu::QueueDescriptor { label: None },
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|e| format!("Could not create compute device: {e}"))?;

    let failed = Arc::new(AtomicBool::new(false));
    {
        let failed = Arc::clone(&failed);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            failed.store(true, Ordering::SeqCst);
            eprintln!("wgpu uncaptured error; falling back to CPU: {error}");
        }));
    }
    {
        let failed = Arc::clone(&failed);
        device.set_device_lost_callback(move |reason, message| {
            failed.store(true, Ordering::SeqCst);
            eprintln!("wgpu device lost ({reason:?}); falling back to CPU: {message}");
        });
    }

    let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let uniform = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("grain compute layout"),
        entries: &[
            uniform(0),
            storage(1, true),
            storage(2, false),
            storage(3, true),
            storage(4, true),
        ],
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("grain compute shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = |entry: &str| {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        })
    };
    let noise_pipeline = pipeline("generate_noise");
    let horizontal_pipeline = pipeline("horizontal");
    let vertical_pipeline = pipeline("vertical");
    let normal_table = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("grain normal table"),
        contents: bytemuck::cast_slice(normal_table()),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let dummy = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::bytes_of(&0f32),
        usage: wgpu::BufferUsages::STORAGE,
    });
    Ok(Gpu {
        device,
        queue,
        layout,
        noise_pipeline,
        horizontal_pipeline,
        vertical_pipeline,
        normal_table,
        dummy,
        failed,
    })
}

/// Size of a combined staging buffer covering all `C` output planes for one
/// layer, or `None` when single-channel staging is already optimal or the
/// combined buffer would exceed the device's `max_buffer_size` limit.
fn batched_staging_bytes<const C: usize>(plane_bytes: u64, max_buffer_size: u64) -> Option<u64> {
    if C <= 1 || !plane_bytes.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT) {
        return None;
    }
    let total = plane_bytes.checked_mul(C as u64)?;
    (total <= max_buffer_size).then_some(total)
}

impl Gpu {
    fn params_buffer(&self, words: [u32; 8]) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&words),
                usage: wgpu::BufferUsages::UNIFORM,
            })
    }

    fn group(
        &self,
        params: &wgpu::Buffer,
        input: &wgpu::Buffer,
        output: &wgpu::Buffer,
        weights: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: output.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: weights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.normal_table.as_entire_binding(),
                },
            ],
        })
    }

    fn render_fields<const C: usize>(
        &self,
        filters: &[Response; 3],
        step: f32,
        width: usize,
        height: usize,
        seed: u32,
        cancel: &impl Fn() -> bool,
    ) -> Option<LayerFields<C>> {
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let internal = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
        let result = self.render_fields_unchecked::<C>(filters, step, width, height, seed, cancel);
        let error = [
            pollster::block_on(internal.pop()),
            pollster::block_on(oom.pop()),
            pollster::block_on(validation.pop()),
        ]
        .into_iter()
        .flatten()
        .next();
        if let Some(error) = error {
            if matches!(&error, wgpu::Error::Internal { .. }) {
                self.failed.store(true, Ordering::SeqCst);
            }
            eprintln!("wgpu render error; falling back to CPU: {error}");
            return None;
        }
        result
    }

    fn render_fields_unchecked<const C: usize>(
        &self,
        filters: &[Response; 3],
        step: f32,
        width: usize,
        height: usize,
        seed: u32,
        cancel: &impl Fn() -> bool,
    ) -> Option<LayerFields<C>> {
        if cancel() {
            return None;
        }
        let plane = width.checked_mul(height)?;
        if plane == 0 || width > u32::MAX as usize || height > u32::MAX as usize {
            return None;
        }
        let mut layer_terms: Vec<Vec<RankTerm>> = Vec::with_capacity(3);
        let mut radius = 0i32;
        let mut side = 0usize;
        for (i, filter) in filters.iter().enumerate() {
            let (r, kernel) = resample_dense(&filter.taps, step);
            let s = (2 * r + 1) as usize;
            if i == 0 {
                radius = r;
                side = s;
            } else if r != radius {
                return None;
            }
            let terms = factor_kernel(&kernel, s);
            if terms.is_empty() {
                return None;
            }
            layer_terms.push(terms);
        }
        let r = radius as u32;
        let padded_width = (width as u32).checked_add(2 * r)?;
        let padded_height = (height as u32).checked_add(2 * r)?;
        let padded = (padded_width as usize).checked_mul(padded_height as usize)?;
        let horizontal_len = width.checked_mul(padded_height as usize)?;
        let plane_bytes = (plane as u64).checked_mul(4)?;
        let padded_bytes = (padded as u64).checked_mul(4)?;
        let horizontal_bytes = (horizontal_len as u64).checked_mul(4)?;
        let limits = self.device.limits();
        let max_binding = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        if plane_bytes > max_binding || padded_bytes > max_binding || horizontal_bytes > max_binding
        {
            return None;
        }
        let storage_copy = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let noise = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grain noise"),
            size: padded_bytes,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let temp = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grain horizontal field"),
            size: horizontal_bytes,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let outputs: [wgpu::Buffer; C] = std::array::from_fn(|ch| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("grain layer channel {ch}")),
                size: plane_bytes,
                usage: storage_copy,
                mapped_at_creation: false,
            })
        });
        let batched_bytes = batched_staging_bytes::<C>(plane_bytes, limits.max_buffer_size);
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grain readback"),
            size: batched_bytes.unwrap_or(plane_bytes),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let seeds = [seed ^ 0x9e37_79b9, seed, seed ^ 0x85eb_ca6b];
        let mut layers: [Vec<f32>; 3] = std::array::from_fn(|_| Vec::with_capacity(C * plane));
        for layer in 0..3 {
            if cancel() {
                return None;
            }
            let weight_buffers: Vec<(wgpu::Buffer, wgpu::Buffer)> = layer_terms[layer]
                .iter()
                .map(|term| {
                    let make = |values: &[f32]| {
                        self.device
                            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                label: None,
                                contents: bytemuck::cast_slice(values),
                                usage: wgpu::BufferUsages::STORAGE,
                            })
                    };
                    (make(&term.horizontal), make(&term.vertical))
                })
                .collect();
            let mut keep_params = Vec::new();
            let mut keep_groups = Vec::new();
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            for (ch, output) in outputs.iter().enumerate() {
                let noise_params = self.params_buffer([
                    padded_width,
                    padded_height,
                    0,
                    0,
                    seeds[layer],
                    ch as u32,
                    radius as u32,
                    0,
                ]);
                let noise_group = self.group(&noise_params, &temp, &noise, &self.dummy);
                keep_params.push(noise_params);
                keep_groups.push(noise_group);
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: None,
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.noise_pipeline);
                    pass.set_bind_group(0, keep_groups.last().unwrap(), &[]);
                    pass.dispatch_workgroups(
                        padded_width.div_ceil(16),
                        padded_height.div_ceil(16),
                        1,
                    );
                }
                for (term_index, (horizontal_weights, vertical_weights)) in
                    weight_buffers.iter().enumerate()
                {
                    let horizontal_params = self.params_buffer([
                        width as u32,
                        padded_height,
                        padded_width,
                        side as u32,
                        0,
                        0,
                        0,
                        0,
                    ]);
                    let horizontal_group =
                        self.group(&horizontal_params, &noise, &temp, horizontal_weights);
                    keep_params.push(horizontal_params);
                    keep_groups.push(horizontal_group);
                    {
                        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: None,
                            timestamp_writes: None,
                        });
                        pass.set_pipeline(&self.horizontal_pipeline);
                        pass.set_bind_group(0, keep_groups.last().unwrap(), &[]);
                        pass.dispatch_workgroups(
                            (width as u32).div_ceil(16),
                            padded_height.div_ceil(16),
                            1,
                        );
                    }
                    let vertical_params = self.params_buffer([
                        width as u32,
                        height as u32,
                        width as u32,
                        side as u32,
                        0,
                        0,
                        0,
                        u32::from(term_index > 0),
                    ]);
                    let vertical_group =
                        self.group(&vertical_params, &temp, output, vertical_weights);
                    keep_params.push(vertical_params);
                    keep_groups.push(vertical_group);
                    {
                        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: None,
                            timestamp_writes: None,
                        });
                        pass.set_pipeline(&self.vertical_pipeline);
                        pass.set_bind_group(0, keep_groups.last().unwrap(), &[]);
                        pass.dispatch_workgroups(
                            (width as u32).div_ceil(16),
                            (height as u32).div_ceil(16),
                            1,
                        );
                    }
                }
            }
            if batched_bytes.is_some() {
                for (ch, output) in outputs.iter().enumerate() {
                    encoder.copy_buffer_to_buffer(
                        output,
                        0,
                        &staging,
                        ch as u64 * plane_bytes,
                        plane_bytes,
                    );
                }
                if cancel() {
                    return None;
                }
                self.queue.submit([encoder.finish()]);
                let slice = staging.slice(..);
                slice.map_async(wgpu::MapMode::Read, |_| {});
                self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
                if cancel() {
                    return None;
                }
                let mapped = slice.get_mapped_range().ok()?;
                let values: &[f32] = bytemuck::cast_slice(&mapped);
                if values.len() != C * plane {
                    return None;
                }
                layers[layer].extend_from_slice(values);
                drop(mapped);
                staging.unmap();
            } else {
                if cancel() {
                    return None;
                }
                self.queue.submit([encoder.finish()]);
                for output in &outputs {
                    if cancel() {
                        return None;
                    }
                    let mut copy_encoder = self
                        .device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                    copy_encoder.copy_buffer_to_buffer(output, 0, &staging, 0, plane_bytes);
                    self.queue.submit([copy_encoder.finish()]);
                    let slice = staging.slice(..);
                    slice.map_async(wgpu::MapMode::Read, |_| {});
                    self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
                    let mapped = slice.get_mapped_range().ok()?;
                    let values: &[f32] = bytemuck::cast_slice(&mapped);
                    if values.len() != plane {
                        return None;
                    }
                    layers[layer].extend_from_slice(values);
                    drop(mapped);
                    staging.unmap();
                }
            }
        }
        Some(LayerFields {
            layers,
            width,
            height,
        })
    }
}

/// Whether the platform's automatic render path should try the GPU backend.
/// On Apple Silicon the NEON low-rank CPU path is faster than unified-memory
/// Metal for large Layered renders, so Metal stays opt-in there via FGP_GPU=1.
/// Other platforms keep the existing automatic GPU path.
pub(super) fn auto_enabled() -> bool {
    let setting = std::env::var("FGP_GPU").ok();
    if setting.as_deref() == Some("0") {
        return false;
    }
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        setting.as_deref() == Some("1")
    } else {
        true
    }
}

pub(super) fn warm() {
    if auto_enabled() {
        let _ = with_gpu(|_| Some(()));
    }
}

pub(super) fn render_fields<const C: usize>(
    filters: &[Response; 3],
    step: f32,
    width: usize,
    height: usize,
    seed: u32,
    cancel: &impl Fn() -> bool,
) -> Option<LayerFields<C>> {
    with_gpu(|gpu| gpu.render_fields::<C>(filters, step, width, height, seed, cancel))
}

#[cfg(test)]
mod tests {
    use super::{batched_staging_bytes, SHADER};

    #[test]
    fn batched_staging_respects_channel_count_alignment_and_limit() {
        const MB: u64 = 1024 * 1024;
        // Single-channel staging is already a single copy and map.
        assert_eq!(batched_staging_bytes::<1>(64 * MB, 256 * MB), None);
        // 24 MP color: 4 × ~92 MiB fits inside a 512 MiB limit, not 256 MiB.
        let plane_24mp = 24_000_000 * 4;
        assert_eq!(
            batched_staging_bytes::<4>(plane_24mp, 512 * MB),
            Some(plane_24mp * 4)
        );
        assert_eq!(batched_staging_bytes::<4>(plane_24mp, 256 * MB), None);
        // 40 MP color exceeds a 256 MiB default buffer limit and falls back.
        let plane_40mp = 40_000_000 * 4;
        assert_eq!(batched_staging_bytes::<4>(plane_40mp, 256 * MB), None);
        assert_eq!(
            batched_staging_bytes::<4>(plane_40mp, 1024 * MB),
            Some(plane_40mp * 4)
        );
        // Reject unaligned or overflowing sizes.
        assert_eq!(batched_staging_bytes::<4>(10, 1024), None);
        assert_eq!(batched_staging_bytes::<4>(u64::MAX - 3, u64::MAX), None);
    }

    #[test]
    fn wgsl_validates_and_translates_to_metal() {
        use wgpu::naga::{back::msl, front::wgsl, valid};
        let module = wgsl::parse_str(SHADER).expect("shader parses");
        let mut validator =
            valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty());
        let info = validator.validate(&module).expect("shader validates");
        let options = msl::Options::default();
        let pipeline_options = msl::PipelineOptions::default();
        let mut out = String::new();
        let mut writer = msl::Writer::new(&mut out);
        writer
            .write(&module, &info, &options, &pipeline_options)
            .expect("shader translates to Metal Shading Language");
        assert!(out.contains("metal"), "Metal output missing header");
        assert!(out.contains("generate_noise"));
        assert!(out.contains("horizontal"));
        assert!(out.contains("vertical"));
    }
}
