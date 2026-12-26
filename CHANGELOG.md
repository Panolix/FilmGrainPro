# Changelog

## v2.5.1 — 2026-12-26

- Add optional Chromatic Grain · ProRes 4444 MOV export to Simulation: preserve spatial RGB residuals using centered BT.709 limited-range 10-bit YCbCr 4:4:4 without alpha; B&W stocks retain neutral chroma.
- Display the chromatic pre-encode residual on the 50% gray preview; retain existing gray/alpha MOV and PNG workflows, residual gain and Classic behavior.
- Windows rendering and real MOV encoding regression tests passed on the accepted ece2dd64 candidate (CI 51935380179); maintainer accepted visual and export behavior.

## v2.5.0 — 2026-12-26

- Update Simulation only to FilmGrainPro v1.4.0: 57 film stocks, updated film models and data, optimized CPU convolution and optional GPU compute.
- Add persistent GPU Acceleration On/Off with actual preview backend reporting and per-export backend selection. Preserve CPU fallback for unavailable or ineligible GPU workloads.
- Add elapsed wall time and average FPS to both engines’ MOV export, including final encoder drain.
- Standardize both output resolution menus: Full HD, UHD, DCI, Current Canvas; retain existing defaults.
- Resolve Windows D3D12 dependency compatibility; retain Classic rendering, portable settings and existing export workflows.

## v2.4.0 — 2026-12-24

- Add the independent Simulation engine based on FilmGrainPro v1.2.0: 50 film stocks, updated data and layered film simulation, transparent Grain Overlay and native-pixel proof comparisons.
- Keep Classic rendering, model and output behavior unchanged; switch between two windows in one executable. Restore the last-used engine, persist each engine separately, and share FFmpeg/output paths.
- Extend Simulation canvas and output to Full HD, UHD and DCI 4K; add neutral-gray ProRes 422 HQ/4444 and Overlay alpha ProRes 4444 MOV output, progress and cancellation.
- Add live 1×–4× residual gain, stable-seed 50% gray preview, transparent Overlay PNG and neutral Simulation grain PNG; preserve photo/target PNG/TIFF export. Restore the vertical Output layout.
- Adopt the maintenance policy: Classic is bug-fix-only in principle; follow upstream features, algorithms and data in Simulation. Shared infrastructure remains shared.

## v2.3.6 — 2026-12-18

- Keep grain size, native-pixel texture and optical blur fixed to the established 4K UHD look; scale grain count by pixel area. Full HD plates may be visibly stronger than older versions.
- Selectively port FilmGrainPro v2.3.9 binary preview IPC, background generation, cancellation, compact pixel batches, native frame saving, film model updates and image import/compositing improvements.
- Darken scrollbars throughout the interface.
- Retain all three MOV modes, 4K export, portable settings, Soft toggle and native-pixel panning. Add regression tests for resolution-independent texture and alpha contrast.

## v2.3.5 — 2026-11-03

- Fix MOV export refusing its own reserved temporary file after the filename change.
- Test real FFmpeg encoding into reserved files for all three MOV modes with softening on and off.
- Keep existing-export protection, short collision suffixes and PNG filenames unchanged.

## v2.3.4 — 2026-11-03

- Explain why Background Response is disabled in neutral-gray and Alpha Matte previews.
- Simplify MOV filenames and append _Soft when optical softening is enabled; keep existing files using short numbered suffixes on collision. PNG naming is unchanged.

- Adapt upstream v2.3.4 three-column layout, film-data provenance, diagnostic backgrounds, small-grain splatting and wider clump spread.
- Add a saved Optical Softening On / Off control shared by preview, PNG and MOV (default On). Parallelize the upstream premultiplied-alpha Gaussian on the existing CPU pool.
- Retain portable settings, window placement, actual-pixel drag panning, MOV resolution alignment and neutral-gray export.
- Add renderer/reference, settings and neutral-gray softening checks plus a 4K CPU timing check.


## v2.3.3 — 2026-10-27

- Align preview generation with MOV resolution and add actual-pixel inspection with drag panning.
- Save PNG at the generated resolution and follow MOV type when selecting the preview background.
- Save all parameter pages to portable settings.json, with per-page Restore Defaults.
- Remember window geometry and maximized state, with recovery after display changes.
- Add automated settings and window-state checks. Windows validation only.

## v2.3.2 — 2026-10-27

- Add randomized MOV export, neutral-gray preview, ProRes 422 HQ / 4444 and transparent-alpha output.
- Add external FFmpeg and output directory settings. Windows portable build; FFmpeg not bundled.
