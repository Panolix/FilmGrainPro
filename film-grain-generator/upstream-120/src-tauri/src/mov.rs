// Independent export path. The legacy encoder contract is shared, not its grain engine.
use super::{AppState, GrainParams, GeneratedFrame, IpcResponse, grain_payload, generate_grain_blocking};
use super::simulation::{self, Photo, Scan};
use crate::mov_export::{encoder, gray_texture, MovMode};
use image::Rgba;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{io::{Read, Write}, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering}}};
use tauri::Emitter;

#[derive(Default)]
pub(crate) struct MovState {
    active: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Engine { Overlay, Simulation }

#[derive(Deserialize)]
pub(crate) struct Options {
    fps: u32,
    seconds: u32,
    mode: MovMode,
    #[serde(default)]
    chromatic: bool,
    #[serde(default = "default_gain")]
    gain: f64,
}
fn default_gain() -> f64 { 1.0 }
fn validate_gain(gain:f64) -> Result<(),String> {
    if !(1.0..=4.0).contains(&gain) { return Err("Residual gain must be between 1.0x and 4.0x.".into()); }
    Ok(())
}
#[derive(Clone, Serialize)]
struct Progress { frame: u32, total: u32 }

fn validate(p: &GrainParams, scan: &Scan, engine: Engine, o: &Options) -> Result<u32, String> {
    p.validate()?;
    if p.width < 512 || p.height < 512 || p.width % 2 != 0 || p.height % 2 != 0 {
        return Err("Use even dimensions, at least 512 pixels per side.".into());
    }
    if ![24,25,30,50,60].contains(&o.fps) || !(1..=60).contains(&o.seconds) {
        return Err("Choose 24/25/30/50/60 fps and 1–60 seconds.".into());
    }
    if o.chromatic && (!matches!(engine, Engine::Simulation) || !matches!(o.mode, MovMode::NeutralGray4444)) {
        return Err("Chromatic residuals require Film Simulation and ProRes 4444.".into());
    }
    if matches!(engine, Engine::Simulation) {
        scan.validate()?;
        validate_gain(o.gain)?;
        if matches!(o.mode, MovMode::Transparent) {
            return Err("Film Simulation produces signed grain residuals. Select a neutral-gray MOV or use Grain Overlay for alpha.".into());
        }
    }
    Ok(o.fps * o.seconds)
}

fn overlay(p: &GrainParams, cancel: &(dyn Fn() -> bool + Sync)) -> Result<Vec<u8>, String> {
    let state = AppState::default();
    let id = state.begin_generation();
    Ok(generate_grain_blocking(&state, p, id, cancel)?.data)
}

// Extract luma deviations directly from the 16-bit simulated positive.
// On a uniform target all non-grain terms are spatially constant. Subtract
// the frame mean (not the absolute 18% gray code) to remove exposure/fog.
fn simulation_luma(photo: &Photo, gain: f64) -> Vec<u16> {
    let luma = |p: &Rgba<u16>| (0.2126*f64::from(p[0]) + 0.7152*f64::from(p[1]) + 0.0722*f64::from(p[2])) / 65535.;
    let n = (photo.width() as usize) * (photo.height() as usize);
    let mean = photo.pixels().map(luma).sum::<f64>() / n as f64;
    photo.pixels().map(|p| (512. + (luma(p)-mean)*876.*gain).round().clamp(64.,940.) as u16).collect()
}

// Preserve the spatially correlated RGB residual already produced by the
// Simulation engine. Center each signal channel independently on code 512;
// no invented noise, tone curve, exposure/fog, or static color cast is exported.
// Use the same display-referred luma coefficients and gain as the legacy
// gray plate, with BT.709 chroma scale and 10-bit limited-range bounds.
fn simulation_chromatic(photo: &Photo, gain: f64, monochrome: bool) -> Vec<u8> {
    let luma = |p: &Rgba<u16>| (0.2126*f64::from(p[0]) + 0.7152*f64::from(p[1]) + 0.0722*f64::from(p[2])) / 65535.;
    let n = photo.width() as usize * photo.height() as usize;
    // Accumulate Y in the identical order used by simulation_luma so the
    // optional format does not change luma rounding/calibration.
    let (sum_y, sum_r, sum_b) = photo.pixels().fold((0., 0u64, 0u64), |(y,r,b), p| {
        (y + luma(p), r + u64::from(p[0]), b + u64::from(p[2]))
    });
    let mean_y = sum_y / n as f64;
    let mean_r = sum_r as f64 / (65535. * n as f64);
    let mean_b = sum_b as f64 / (65535. * n as f64);
    let mut bytes = vec![0u8; n*6];
    let (y_plane, uv) = bytes.split_at_mut(n*2);
    let (u_plane, v_plane) = uv.split_at_mut(n*2);
    y_plane.par_chunks_exact_mut(2)
        .zip(u_plane.par_chunks_exact_mut(2))
        .zip(v_plane.par_chunks_exact_mut(2))
        .zip(photo.as_raw().par_chunks_exact(4))
        .for_each(|(((y,u),v),pixel)| {
            let dy = luma(&Rgba([pixel[0],pixel[1],pixel[2],pixel[3]])) - mean_y;
            let y_code = (512. + dy*876.*gain).round().clamp(64.,940.) as u16;
            let (u_code,v_code) = if monochrome { (512u16,512u16) } else {
                let db = f64::from(pixel[2])/65535. - mean_b;
                let dr = f64::from(pixel[0])/65535. - mean_r;
                ((512. + (db-dy)/1.8556*896.*gain).round().clamp(64.,960.) as u16,
                 (512. + (dr-dy)/1.5748*896.*gain).round().clamp(64.,960.) as u16)
            };
            y.copy_from_slice(&y_code.to_le_bytes());
            u.copy_from_slice(&u_code.to_le_bytes());
            v.copy_from_slice(&v_code.to_le_bytes());
        });
    bytes
}

fn neutral(p: &GrainParams, scan: &Scan, engine: Engine, mode: MovMode, gain: f64, cancel: &(impl Fn() -> bool + Sync)) -> Result<Vec<u8>, String> {
    neutral_with_backend(p, scan, engine, mode, gain, false, cancel).map(|(bytes, _)| bytes)
}

fn neutral_with_backend(p: &GrainParams, scan: &Scan, engine: Engine, mode: MovMode, gain: f64, chromatic: bool, cancel: &(impl Fn() -> bool + Sync)) -> Result<(Vec<u8>, bool), String> {
    if chromatic && (!matches!(engine, Engine::Simulation) || !matches!(mode, MovMode::NeutralGray4444)) {
        return Err("Chromatic residuals require Film Simulation and ProRes 4444.".into());
    }
    match engine {
        Engine::Overlay => Ok((gray_texture(&overlay(p, cancel)?, mode), false)),
        Engine::Simulation => {
            validate_gain(gain)?;
            let target = Photo::from_pixel(p.width, p.height, Rgba([118*257,118*257,118*257,65535]));
            let mut scan = scan.clone();
            scan.halo = 0.; // no scene-dependent halation in a reusable grain plate
            let (proof, info) = simulation::render_proof(&target, p, &scan, cancel)?;
            if chromatic {
                let model = super::data::grain_models()?.get(&p.film_stock).ok_or("Missing grain model")?;
                let monochrome = model.film_type.as_deref() == Some("bw_neg");
                return Ok((simulation_chromatic(&proof, gain, monochrome), info.compute_backend == "GPU + CPU"));
            }
            let luma = simulation_luma(&proof, gain);
            let chroma = if matches!(mode, MovMode::NeutralGray4444) { luma.len()*2 } else { luma.len() };
            let mut bytes = Vec::with_capacity((luma.len()+chroma)*2);
            for v in luma { bytes.extend_from_slice(&v.to_le_bytes()); }
            for _ in 0..chroma { bytes.extend_from_slice(&512u16.to_le_bytes()); }
            Ok((bytes, info.compute_backend == "GPU + CPU"))
        }
    }
}

#[tauri::command]
pub(crate) async fn upstream_neutral_preview(state: tauri::State<'_, AppState>, params: GrainParams, scan: Scan, engine: Engine, gain: f64, chromatic: Option<bool>) -> Result<IpcResponse, String> {
    params.validate()?;
    let state = state.inner().clone();
    let id = state.begin_generation();
    tauri::async_runtime::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let cancel = || !state.is_current(id);
        let chromatic = chromatic.unwrap_or(false);
        let mode = if chromatic { MovMode::NeutralGray4444 } else { MovMode::NeutralGray };
        let (bytes, gpu_used) = neutral_with_backend(&params, &scan, engine, mode, gain, chromatic, &cancel)?;
        if cancel() { return Err("Generation superseded".into()); }
        let rgba = residual_preview_rgba(&bytes, params.width, params.height, chromatic);
        let mut payload = grain_payload(0, &GeneratedFrame { data: rgba, width: params.width, height: params.height,
            generation_time_ms: start.elapsed().as_millis() as u64, grain_count: 0, film_stock: params.film_stock });
        // Reserved IPC word 28: actual GPU usage for this exact neutral preview.
        payload[28..32].copy_from_slice(&u32::from(gpu_used).to_le_bytes());
        Ok(IpcResponse::new(payload))
    }).await.map_err(|e| e.to_string())?
}

// Display-only BT.709 Y'CbCr-to-R'G'B' conversion of the actual raw plate.
// The existing neutral-gray preview keeps identical 8-bit rounding.
fn residual_preview_rgba(bytes: &[u8], width: u32, height: u32, chromatic: bool) -> Vec<u8> {
    let count = width as usize * height as usize;
    let mut rgba = Vec::with_capacity(count*4);
    let read = |i: usize| f64::from(u16::from_le_bytes([bytes[i*2],bytes[i*2+1]]));
    let code = |v: f64| (v*255.).round().clamp(0.,255.) as u8;
    for i in 0..count {
        let y = (read(i)-64.)/876.;
        if chromatic {
            let cb = (read(count+i)-512.)/896.;
            let cr = (read(count*2+i)-512.)/896.;
            let r = y + 1.5748*cr;
            let b = y + 1.8556*cb;
            let g = (y - 0.2126*r - 0.0722*b)/0.7152;
            rgba.extend_from_slice(&[code(r),code(g),code(b),255]);
        } else {
            // Do not alter the previous gray path's operation order.
            let v = ((read(i)-64.)*255./876.).round().clamp(0.,255.) as u8;
            rgba.extend_from_slice(&[v,v,v,255]);
        }
    }
    rgba
}

// Preserve the exact neutral MOV luma plate in a full-range PNG container.
fn neutral_png(bytes: &[u8], width: u32, height: u32) -> Photo {
    let samples = bytes[..width as usize * height as usize * 2].chunks_exact(2);
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for p in samples {
        let y = u16::from_le_bytes([p[0], p[1]]);
        let v = ((f64::from(y) - 64.) * 65535. / 876.).round().clamp(0., 65535.) as u16;
        pixels.extend_from_slice(&[v, v, v, 65535]);
    }
    Photo::from_raw(width, height, pixels).expect("matching luma dimensions")
}

#[tauri::command]
pub(crate) async fn upstream_save_grain_only(params: GrainParams, scan: Scan, engine: Engine, gain: f64, path: String) -> Result<String, String> {
    params.validate()?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = crate::app_settings::output_directory()?;
        match engine {
            Engine::Overlay => {
                let path = super::export::sanitize_png_filename(&path)?;
                let rgba = overlay(&params, &|| false)?;
                let img = image::RgbaImage::from_raw(params.width, params.height, rgba).ok_or("Invalid overlay dimensions")?;
                super::export::write_png_unique(&dir, &path, &img)
            }
            Engine::Simulation => {
                let bytes = neutral(&params, &scan, engine, MovMode::NeutralGray, gain, &|| false)?;
                let photo = neutral_png(&bytes, params.width, params.height);
                super::studio::write_photo(&dir, &path, &photo, super::studio::Format::Png16)
            }
        }
    }).await.map_err(|e| e.to_string())?
}

fn reserve(folder: &Path, p: &GrainParams, engine: Engine, fps: u32, mode: MovMode, gain: f64, chromatic: bool) -> Result<(PathBuf,PathBuf),String> {
    let stock: String = p.film_stock.chars().map(|c| if c.is_ascii_alphanumeric() {c} else {'_'}).collect();
    let kind = match engine { Engine::Simulation => "Sim", Engine::Overlay => "Overlay" };
    let format = if chromatic { "Color4444" } else { match mode { MovMode::NeutralGray => "422HQ", MovMode::NeutralGray4444 => "4444", MovMode::Transparent => "Alpha" } };
    let gain_suffix = if matches!(engine,Engine::Simulation) && gain != 1.0 { format!("_Gain{gain:.1}x") } else { String::new() };
    let stem = format!("{stock}_U140_{kind}_{}x{}_{fps}fps_{format}{gain_suffix}", p.width,p.height);
    for index in 1..u32::MAX {
        let tail = if index == 1 { String::new() } else { format!("_{index}") };
        let final_path = folder.join(format!("{stem}{tail}.mov"));
        if final_path.exists() { continue; }
        let partial = final_path.with_extension("partial.mov");
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&partial) {
            Ok(_) => return Ok((final_path,partial)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("No available filename".into())
}

fn export(mut p: GrainParams, scan: Scan, engine: Engine, o: Options, cancelled: Arc<AtomicBool>, progress: impl Fn(u32,u32)) -> Result<String,String> {
    let total = validate(&p,&scan,engine,&o)?;
    let cancel = || cancelled.load(Ordering::SeqCst);
    let folder = crate::app_settings::output_directory()?;
    let (output,partial) = reserve(&folder,&p,engine,o.fps,o.mode,o.gain,o.chromatic)?;
    let result = (|| -> Result<(),String> {
        // Pixel format, codec and metadata identical to the legacy MOV contract.
        let mut child = encoder(&partial,p.width,p.height,o.fps,o.mode)?.spawn().map_err(|e| format!("Cannot start FFmpeg: {e}"))?;
        let mut stderr = child.stderr.take().expect("piped stderr");
        let reader = std::thread::spawn(move || {
            let mut out = Vec::new(); let mut b = [0u8;4096];
            while let Ok(n) = stderr.read(&mut b) { if n == 0 { break; } out.extend_from_slice(&b[..n]); if out.len()>65536 { out.drain(..out.len()-65536); } }
            String::from_utf8_lossy(&out).into_owned()
        });
        let writing = (|| -> Result<(),String> {
            let mut input = child.stdin.take().ok_or("Missing FFmpeg stdin")?;
            for i in 0..total {
                if cancel() { return Err("MOV export cancelled.".into()); }
                let bytes = if matches!(o.mode,MovMode::Transparent) { overlay(&p,&cancel)? }
                    else { neutral_with_backend(&p,&scan,engine,o.mode,o.gain,o.chromatic,&cancel)?.0 };
                if cancel() { return Err("MOV export cancelled.".into()); }
                input.write_all(&bytes).map_err(|e| format!("FFmpeg write failed: {e}"))?;
                p.seed = p.seed.wrapping_add(1);
                progress(i+1,total);
            }
            Ok(())
        })();
        if writing.is_err() { let _=child.kill(); }
        let status=child.wait();
        let diagnostic=reader.join().unwrap_or_default();
        writing.map_err(|e| format!("{e}\n{diagnostic}"))?;
        if cancel() { return Err("MOV export cancelled.".into()); }
        if !status.map_err(|e|e.to_string())?.success() {return Err(format!("FFmpeg failed: {diagnostic}"));}
        std::fs::rename(&partial,&output).map_err(|e|e.to_string())
    })();
    if let Err(e)=result { let _=std::fs::remove_file(&partial); return Err(e); }
    Ok(output.to_string_lossy().into_owned())
}

#[tauri::command]
pub(crate) async fn upstream_save_mov(app: tauri::AppHandle, state: tauri::State<'_,MovState>, params: GrainParams, scan: Scan, engine: Engine, options: Options) -> Result<String,String> {
    validate(&params,&scan,engine,&options)?;
    if state.active.compare_exchange(false,true,Ordering::SeqCst,Ordering::SeqCst).is_err() {return Err("Upstream MOV export already running.".into());}
    state.cancelled.store(false,Ordering::SeqCst);
    let active=state.active.clone(); let cancelled=state.cancelled.clone();
    let result=tauri::async_runtime::spawn_blocking(move || export(params,scan,engine,options,cancelled,|frame,total| {
        let _=app.emit_to("upstream-lab","upstream-mov-progress",Progress{frame,total});
    })).await;
    active.store(false,Ordering::SeqCst);
    result.map_err(|e|e.to_string())?
}
#[tauri::command]
pub(crate) fn upstream_cancel_mov(state: tauri::State<'_,MovState>) { state.cancelled.store(true,Ordering::SeqCst); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neutral_png_preserves_luma_and_opaque_alpha() {
        let bytes: Vec<u8> = [64u16, 512, 940, 512].iter().flat_map(|v| v.to_le_bytes()).collect();
        let photo = neutral_png(&bytes, 3, 1);
        assert_eq!(photo.get_pixel(0, 0).0, [0, 0, 0, 65535]);
        assert_eq!(photo.get_pixel(2, 0).0, [65535; 4]);
        let mid = ((512. - 64.) * 65535. / 876.0_f64).round() as u16;
        assert_eq!(photo.get_pixel(1, 0).0, [mid, mid, mid, 65535]);
    }
    #[test]
    fn residual_centered_signed_and_16bit_sensitive() {
        let mut photo=Photo::from_pixel(4,1,Rgba([30000,30000,30000,65535]));
        photo.put_pixel(0,0,Rgba([29000,29000,29000,65535]));
        photo.put_pixel(3,0,Rgba([31000,31000,31000,65535]));
        let y=simulation_luma(&photo,1.0);
        assert!(y[0]<512 && y[3]>512);
        assert_eq!(y.iter().map(|v|u32::from(*v)).sum::<u32>(),2048);
        for gain in [2.,4.] {
            let scaled=simulation_luma(&photo,gain);
            assert_eq!(scaled.iter().map(|v|u32::from(*v)).sum::<u32>(),2048);
            assert!(((i32::from(scaled[3])-512) as f64 - (i32::from(y[3])-512) as f64*gain).abs() <= 2.);
        }
        assert!(validate_gain(f64::NAN).is_err());
        assert!(validate_gain(4.1).is_err());
    }
    #[test]
    fn chromatic_residual_preserves_luma_and_centering() {
        let mut photo=Photo::from_pixel(4,1,Rgba([30000,31000,32000,65535]));
        photo.put_pixel(0,0,Rgba([28000,31000,34000,65535]));
        photo.put_pixel(3,0,Rgba([32000,31000,30000,65535]));
        for gain in [1.,4.] {
            let raw=simulation_chromatic(&photo,gain,false);
            let codes: Vec<_>=raw.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect();
            assert_eq!(&codes[..4],simulation_luma(&photo,gain).as_slice());
            for plane in [&codes[4..8],&codes[8..12]] {
                assert!(plane.iter().any(|v|*v<512));
                assert!(plane.iter().any(|v|*v>512));
                assert_eq!(plane.iter().map(|v|u32::from(*v)).sum::<u32>(),2048);
            }
            let preview=residual_preview_rgba(&raw,4,1,true);
            assert_ne!(preview[0],preview[2]);
            let mono=simulation_chromatic(&photo,gain,true);
            assert_eq!(&mono[..8],&raw[..8]);
            assert!(mono[8..].chunks_exact(2).all(|b|b==512u16.to_le_bytes()));
        }
        let constant=Photo::from_pixel(4,1,Rgba([20000,31000,48000,65535]));
        assert!(simulation_chromatic(&constant,4.,false).chunks_exact(2).all(|b|b==512u16.to_le_bytes()));
    }
    #[test]
    fn chromatic_simulation_prores_p010_round_trip() {
        let mut p: GrainParams=serde_json::from_value(serde_json::json!({"seed":35,"film_stock":"Kodak Vision3 250D","exposure_compensation":0,"size_multiplier":1,"contrast":100,"grain_density":5000,"width":512,"height":512})).unwrap();
        let scan:Scan=serde_json::from_value(serde_json::json!({"layered":true,"gpu_acceleration":false,"rms_reference":true,"dye_clouds":true,"developer":null,"exposure":0,"softness":0,"halo":0,"dpi":4000})).unwrap();
        let options=Options{fps:24,seconds:1,mode:MovMode::NeutralGray4444,chromatic:true,gain:4.};
        assert!(validate(&p,&scan,Engine::Simulation,&options).is_ok());
        assert!(validate(&p,&scan,Engine::Overlay,&options).is_err());
        let raw=neutral_with_backend(&p,&scan,Engine::Simulation,options.mode,4.,true,&||false).unwrap().0;
        let gray=neutral(&p,&scan,Engine::Simulation,options.mode,4.,&||false).unwrap();
        let n=512*512;
        assert_eq!(raw.len(),n*6);
        assert_eq!(&raw[..n*2],&gray[..n*2]);
        for plane in [&raw[n*2..n*4],&raw[n*4..]] {
            let samples:Vec<_>=plane.chunks_exact(2).map(|b|i32::from(u16::from_le_bytes([b[0],b[1]]))-512).collect();
            assert!(samples.iter().any(|v|*v<0) && samples.iter().any(|v|*v>0));
            assert!((samples.iter().map(|v|i64::from(*v)).sum::<i64>() as f64 / n as f64).abs()<2.);
        }
        let out=std::env::temp_dir().join(format!("fgg_chromatic_{}.mov",std::process::id()));
        let mut child=encoder(&out,512,512,24,options.mode).unwrap().spawn().unwrap();
        child.stdin.take().unwrap().write_all(&raw).unwrap();
        assert!(child.wait_with_output().unwrap().status.success());
        let probe=std::process::Command::new("ffprobe").args(["-v","error","-show_entries","stream=codec_tag_string,pix_fmt,color_space,color_transfer,color_primaries","-of","json"]).arg(&out).output().unwrap();
        assert!(probe.status.success());
        let info:serde_json::Value=serde_json::from_slice(&probe.stdout).unwrap();
        let stream=&info["streams"][0];
        assert_eq!(stream["codec_tag_string"],"ap4h");
        assert_eq!(stream["pix_fmt"],"yuv444p12le");
        for field in ["color_space","color_transfer","color_primaries"] {assert_eq!(stream[field],"bt709");}
        let decoded=std::process::Command::new("ffmpeg").args(["-v","error","-i"]).arg(&out).args(["-frames:v","1","-pix_fmt","p010le","-f","rawvideo","pipe:1"]).output().unwrap();
        std::fs::remove_file(out).unwrap();
        assert!(decoded.status.success());
        assert_eq!(decoded.stdout.len(),n*3);
        let uv=decoded.stdout[n*2..].chunks_exact(2).map(|b|(u16::from_le_bytes([b[0],b[1]])>>6) as i32-512).collect::<Vec<_>>();
        let rms=(uv.iter().map(|v|f64::from(*v).powi(2)).sum::<f64>() / uv.len() as f64).sqrt();
        println!("Chromatic ProRes 4444 -> P010 chroma RMS: {rms:.3} code values");
        assert!(rms>0.25);
        p.film_stock="Ilford HP5 Plus".into();
        let mono=neutral_with_backend(&p,&scan,Engine::Simulation,options.mode,4.,true,&||false).unwrap().0;
        assert!(mono[n*2..].chunks_exact(2).all(|b|b==512u16.to_le_bytes()));
    }
    #[test]
    fn overlay_modes_and_4k_limits() {
        let mut p: GrainParams=serde_json::from_value(serde_json::json!({"seed":35,"film_stock":"Kodak Vision3 250D","exposure_compensation":0,"size_multiplier":1,"contrast":100,"grain_density":1000,"width":512,"height":512})).unwrap();
        let scan:Scan=serde_json::from_value(serde_json::json!({"layered":true,"rms_reference":true,"dye_clouds":true,"developer":null,"exposure":0,"softness":0,"halo":0,"dpi":4000})).unwrap();
        let rgba=overlay(&p,&||false).unwrap();
        let gray=neutral(&p,&scan,Engine::Overlay,MovMode::NeutralGray,1.0,&||false).unwrap();
        assert_eq!(gray,gray_texture(&rgba,MovMode::NeutralGray));
        for (mode,tag,data) in [(MovMode::NeutralGray,"apch",gray), (MovMode::NeutralGray4444,"ap4h",gray_texture(&rgba,MovMode::NeutralGray4444)), (MovMode::Transparent,"ap4h",rgba)] {
            let path=std::env::temp_dir().join(format!("fgg_u120_overlay_{}_{:?}.mov",std::process::id(),matches!(mode,MovMode::Transparent)));
            let mut child=encoder(&path,p.width,p.height,24,mode).unwrap().spawn().unwrap();
            child.stdin.take().unwrap().write_all(&data).unwrap();
            assert!(child.wait_with_output().unwrap().status.success());
            let result=std::process::Command::new("ffprobe").args(["-v","error","-show_entries","stream=codec_tag_string,pix_fmt","-of","json"]).arg(&path).output().unwrap();
            assert!(result.status.success());
            let info:serde_json::Value=serde_json::from_slice(&result.stdout).unwrap();
            assert_eq!(info["streams"][0]["codec_tag_string"],tag);
            if matches!(mode,MovMode::Transparent) {assert!(info["streams"][0]["pix_fmt"].as_str().unwrap().starts_with("yuva444p"));}
            std::fs::remove_file(path).unwrap();
        }
        let o=Options{fps:24,seconds:1,mode:MovMode::NeutralGray,chromatic:false,gain:1.0};
        for (w,h) in [(1920,1080),(3840,2160),(4096,2160)] {
            p.width=w;p.height=h;
            assert_eq!(validate(&p,&scan,Engine::Simulation,&o).unwrap(),24);
        }
        p.height=4096;
        assert!(validate(&p,&scan,Engine::Overlay,&o).is_err());
        p.width=512;p.height=512;
        assert!(validate(&p,&scan,Engine::Simulation,&Options{fps:24,seconds:1,mode:MovMode::Transparent,chromatic:false,gain:1.0}).is_err());
    }
    #[test]
    fn simulation_neutral_video_frame() {
        let p: GrainParams=serde_json::from_value(serde_json::json!({"seed":35,"film_stock":"Kodak Vision3 250D","exposure_compensation":0,"size_multiplier":1,"contrast":100,"grain_density":5000,"width":512,"height":512})).unwrap();
        let scan:Scan=serde_json::from_value(serde_json::json!({"layered":true,"rms_reference":true,"dye_clouds":true,"developer":null,"exposure":0,"softness":0,"halo":0,"dpi":4000})).unwrap();
        let bytes=neutral(&p,&scan,Engine::Simulation,MovMode::NeutralGray,1.0,&||false).unwrap();
        assert_eq!(bytes.len(),512*512*4);
        let y:Vec<_>=bytes.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect();
        assert!(y[..512*512].iter().any(|v|*v<512));
        assert!(y[512*512..].iter().all(|v|*v==512));
        let mut next=p.clone(); next.seed+=1;
        assert_ne!(bytes,neutral(&next,&scan,Engine::Simulation,MovMode::NeutralGray,1.0,&||false).unwrap());
        let out=std::env::temp_dir().join(format!("fgg_u120_{}.mov",std::process::id()));
        let mut child=encoder(&out,512,512,24,MovMode::NeutralGray).unwrap().spawn().unwrap();
        child.stdin.take().unwrap().write_all(&bytes).unwrap();
        assert!(child.wait_with_output().unwrap().status.success());
        let probe=std::process::Command::new("ffprobe").args(["-v","error","-show_entries","stream=codec_tag_string,nb_frames","-of","json"]).arg(&out).output().unwrap();
        assert!(probe.status.success());
        let info:serde_json::Value=serde_json::from_slice(&probe.stdout).unwrap();
        assert_eq!(info["streams"][0]["codec_tag_string"],"apch");
        assert_eq!(info["streams"][0]["nb_frames"],"1");
        std::fs::remove_file(out).unwrap();
    }
}
