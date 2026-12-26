# MOV Export

This guide describes the established Classic workflow. In v2.4.0 the Simulation engine also supports MOV: select **Film Simulation** for a signed neutral-gray mid-tone residual (422 HQ or 4444), or **Grain Overlay** for neutral gray or transparent 4444 Alpha. Simulation has separate canvas and MOV parameters, live residual gain (1×–4×), same-seed 50% gray preview, and shared FFmpeg/output paths. See [integration notes](UPSTREAM_120.md#phase-2--native-canvas-and-mov-lab) for technical details.

In **Output**, click **Save Grain MOV** to generate a sequence of independently
randomized grain frames. The default is 3840 × 2160, 24 fps, 10 seconds,
encoded as 10-bit ProRes 422 HQ for neutral-gray overlay. Resolution, frame rate and duration are configurable.
The selected film and grain parameters are captured when export starts.
Uploaded images are not included.

## Output Types

- **Overlay — Neutral Gray**: dark monochrome particles on a gray background,
  intended for overlay blending. The texture is centered on 10-bit Y=512,
  with neutral chroma and per-frame mean correction to avoid brightness drift.
  Overall fog and color tint are removed. This is the recommended output for
  monochrome overlay: neutral chroma is written directly as 4:2:2, without alpha.
- **Overlay — Neutral Gray (ProRes 4444)**: retains the previous gray export
  format for workflows requiring 4:4:4. It uses the same luma conversion.
- **Transparent — Alpha Overlay**: preserves the generator's RGBA appearance
  for normal alpha compositing.

In **Basic**, **Preview Background** switches between the original view and
**50% Gray + Dark Grain**. The gray preview uses the same conversion as gray
MOV export. Switching reuses the current grain frame. Final appearance
depends on the source footage and blending strength.

## Choosing A Resolution

Choose **Full HD** for 1920 × 1080 footage or **4K UHD** for 3840 × 2160 footage.
Use **4K DCI** for 4096 × 2160 projects. Frames are generated at that resolution,
not generated at 4K and then resized. Grain size and optical softening are fixed
in output pixels using the established 4K UHD look; particle count scales with
pixel area. Changing resolution no longer weakens or enlarges the visible grain.
Older Full HD settings can look stronger; reduce Opacity or blend strength as needed.
Choose the intended frame rate to minimize later frame duplication or dropping.

The saved MOV is ready to select as an overlay plate; no HEVC cache or separate
transcoding step is required. ProRes 422 HQ is an intraframe, lossy codec, not a
lossless archive. Neutral chroma means chroma subsampling does not discard
colored grain, because this mode deliberately generates monochrome grain.
The compositor may still convert decoded pixels to its own working format
(e.g. P010) and scale when its output dimensions differ. This export does not
remove those necessary processing steps or guarantee a speedup on every system.
Transparent compositing still uses ProRes 4444 with alpha.

## Directories And FFmpeg

In **Settings**, choose the directory containing FFmpeg and an output directory,
and they are saved automatically. **Save Settings** also saves immediately. Paths can be entered manually. Folder browsing
is available on Windows; other platforms use manual path entry.

The output directory applies to PNG and MOV exports. Leave it empty to use
Downloads. Leave the FFmpeg directory empty to search beside the executable,
then PATH. An explicitly configured FFmpeg path takes precedence.

Settings are stored in `settings.json` beside the executable. Keep the application in a writable folder. On first use, existing user-directory settings are imported if no portable settings file exists. The original file is retained as a backup.

Basic, Advanced, Settings and Output values are remembered automatically, including the selected film, preview view and MOV options. Changes are saved shortly after editing and flushed before normal window close. Each page has its own **Restore Defaults** button that resets only that page. Uploaded images, generated frames and temporary export progress are not persisted. Invalid saved menu or numeric values fall back to defaults. Save errors are reported; normal close stays open if the final save fails.
Saved changes apply to subsequent exports.

FFmpeg is required for MOV export and is not bundled. PNG export does not
require FFmpeg. Files are streamed one frame at a time to limit memory use.
Cancellation removes the partial MOV. The final saved path is displayed
after the encoder finishes writing the container.

## Preview Resolution And Actual Pixels

The preview and MOV export now generate grain at the same selected MOV resolution using the same grain parameters. Choose Current Canvas to use Canvas Width / Height. Changing the MOV resolution regenerates the preview; changing MOV type selects the matching preview background. Preview Background can still be changed for comparison.

Fit scales the image for viewing and can smooth fine grain. Use 100% — Actual Pixels and drag the image to inspect grain at one image pixel per physical display pixel, including on high-DPI displays. The preview reports its generated dimensions and display scale. PNG saves the generated preview at its actual dimensions, preserving transparent grain data.

Frames are independently randomized, so preview and MOV share grain characteristics rather than identical particles. The preview is displayed in 8-bit RGBA and does not simulate ProRes compression or another application's compositing. At 100% the texture has comparable strength and size across output resolutions; random particles are not identical.

At 100%, hold the primary mouse button and drag to pan in any direction. Scrollbars are hidden. Releasing the button ends the drag, including outside the preview.

The main window also remembers its normal size, desktop position and maximized state in the portable settings file. Minimized bounds are ignored. On a changed display layout, saved bounds are constrained to an available monitor. Parameter-page Restore Defaults does not reset window placement.

## Optical Softening And Preview Backgrounds

Advanced now has an Optical Softening On / Off selector (On by default). It is saved with the other parameters and reset by Advanced Restore Defaults. The same backend setting is used for preview generation, PNG and every MOV frame. Off bypasses only the full-frame optical Gaussian; the improved small-grain rasterizer and wider cluster distribution remain active. This is a rendering change: softening can reduce visible grain peaks even though opacity, density and size controls are unchanged.

The Gaussian is fixed at the established 4K UHD sigma (approximately 1.266 output pixels), independent of resolution. It operates on premultiplied RGBA, then returns straight RGBA, avoiding dark fringes around transparency. The two passes run on the existing Rayon CPU thread pool. This does not use the GPU.

The default 50% Gray + Dark Grain view still matches the mean-centered neutral-gray MOV conversion. Additional 18% Gray, luminance and skin ramps, and Alpha Matte are diagnostic views. Background Response uses browser overlay compositing only, does not change PNG/MOV data and is disabled for the neutral-gray reference and Alpha Matte. It is not a preview of another application's video compositing pipeline.

The film panel distinguishes manufacturer measurements, derived values and model estimates. The relative grain index is not a physical measurement. Layout and rendering changes are adapted from upstream FilmGrainPro v2.3.4 by Panagiotis Smponias: https://github.com/Panolix/FilmGrainPro/commit/c18c0112aca936f3ec5ed5c56c2a6b40253ee52b .

MOV filenames use `Film_Stock_3840x2160_24fps.mov`, or `Film_Stock_3840x2160_24fps_Soft.mov` with Optical Softening enabled. The `grain_` prefix and timestamp suffix are removed. Existing or in-progress names are preserved by using `_2`, `_3`, etc., before `_Soft` where applicable. PNG filenames retain their previous format.

## Simulation: optional chromatic grain plate

**Chromatic Grain · ProRes 4444** exports the same simulated mid-tone grain
as the neutral-gray format, retaining the spatially varying RGB residuals as
BT.709 limited-range 10-bit Y'CbCr 4:4:4 (no alpha). Each component is centered
on code 512 before quantization/clipping; the existing luma and 1×–4× gain are
unchanged. B&W stocks retain neutral chroma. The 50% gray preview shows the
pre-encode color residual, not the final overlay result. Save Grain Only still
exports neutral-gray PNG. Classic and existing MOV modes remain unchanged.

The filename includes `_Color4444` (and the existing gain suffix when applicable).
This is a reusable uniform-target residual, not a scene-dependent physical
film scan. Video compositors using 4:2:0/P010 can attenuate fine chroma detail.
