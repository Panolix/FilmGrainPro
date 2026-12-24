# FGG Upstream 1.2 integration record

Baseline: FGG v2.3.6, `346349ec15d20772c012dc648ce2c7e07083a16f`.
Upstream: [FilmGrainPro v1.2.0](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.2.0),
`323081f47e19c88fa908a845c70880633604fb45`.

## Release and maintenance policy

FGG v2.4.0 retains both engines after manual acceptance. Classic is stable,
bug-fix-only in principle; future upstream features, rendering-model changes
and film-data updates follow Simulation. Shared fixes and infrastructure
remain shared where appropriate. See [AGENTS.md](AGENTS.md).

Phases 1–3 below document the historical integration path, not current
feature restrictions. Phase 3 describes the shipping dual-engine shell.

## Architecture (Phase 1)

The legacy controls, UHD grain scaling, optical softening, settings, original film
catalog and PNG / neutral-gray ProRes / transparent ProRes MOV paths continue
to use their original implementation. The Basic-page **Open Upstream 1.2 Lab**
button opens a separate Tauri window in the same application. The lab uses its
own state, namespaced IPC commands, film data and JavaScript. It can be closed
without changing the legacy settings or MOV parameters. No dependencies or
version identifiers have been deliberately upgraded.

Phase 1 (historical baseline, superseded for canvas and MOV by Phase 2 below):
The lab imports the 50-film catalog, measured profiles, scanner kernels,
developer RMS, dye and C-41 response, 35 mm layered Film Simulation,
transparent black/alpha Grain Overlay and proof comparison including native
crop and 16-bit PNG/TIFF exports. The new overlay remains upstream's 2048 px
canvas limit and PNG output; it is NOT routed through the legacy MOV emitter.
The legacy 4K overlay and MOV modes are unchanged. The first A/B is at 1080p;
4K overlay cap and a new MOV mode require a separate validated change.

## Integration modifications

- Upstream source snapshot under `film-grain-generator/upstream-120/`.
- Rust entry point converted to a module, with namespaced Tauri commands and
  separate managed state; original main startup remains.
- Separate Vite page, fork-labelled window, independent controls.
- Node test runner adaptation without a new frontend dependency.
- Upstream license, notice and data attribution retained; portable artifact
  includes them. Reference photo is unchanged, renamed for path isolation.
- At this historical stage, this was a test branch with neither engine selected as a replacement.

## Acceptance

1. Old 1080p and UHD previews, PNG and all three MOV modes; verify 1:1 and
   portable settings/window placement regressions.
2. Open both windows; compare Tri-X 400, Portra 400 and Vision3 500T at
   1920×1080 under matching controls. Compare black/alpha PNG in a compositor,
   rather than judging transparency on an arbitrary background.
3. Test Grain Overlay seed repeatability, matte, alpha, and bounds; test the
   layered workflow source and two-stock proof, native crop, 16-bit stills.
4. Check 50-film selector and attribution. Verify close/reopen, repeated
   generation, and concurrent old MOV/new preview.
5. Only after Windows CI and manual acceptance discuss which models to keep,
   enabling 4K new overlay and implementing new MOV export if desired.

## Attribution
This is a non-commercial fork of FilmGrainPro by Panagiotis Smponias
(https://github.com/Panolix/FilmGrainPro), modified by rampageX with the
integration listed above. CC BY-NC-SA 4.0:
https://creativecommons.org/licenses/by-nc-sa/4.0/. See the upstream NOTICE
and THIRD_PARTY_ATTRIBUTION.md for individual source terms.

## Phase 2 — Native canvas and MOV lab

The original window is unchanged. The lab now has a 4096-pixel per-axis cap
and a 4096×2160 pixel-area cap; Full HD, UHD and DCI presets select the
actual canvas dimensions. Preview crops retain the upstream bounded 1:1 proof
viewer. No grain is generated at a smaller size and then enlarged to the MOV.

- Grain Overlay: original upstream RGBA (ProRes 4444 alpha), or mean-centred
  dark luma (422 HQ / 4444), with the same conversion as legacy FGG.
- Film Simulation: render a uniform sRGB 118/255 (18% photographic gray)
  positive through the actual 16-bit layered model and extract signed luma
  deviations from its spatial mean. Encode at Y=512, neutral U/V=512,
  limited-range BT.709. No picture content, no scene halation, no 8-bit
  intermediate or grain-size retuning. This is a **mid-tone texture plate**,
  not a scene-dependent full simulation; color grain is intentionally removed.
  Alpha is only available in Grain Overlay, not the signed simulation.
- In Basic choose 50% gray or alpha inspection. Editing the Simulation residual
  gain switches to the live 50% gray preview without changing its seed.
- Output has separate **Save Grain Only**, **Save Photo**, and **Save Grain MOV**
  actions. Grain-only saves transparent PNG in Overlay or the neutral MOV luma
  plate in a full-range 16-bit PNG container in Simulation. Save Photo requires
  a rendered photograph or test target; it remains visible in isolated previews.
  First exported frame uses the selected seed; subsequent frames increment
  the seed. Export uses a separate job state, progress and cancellation.
  Frame pixels are streamed to the same FFmpeg/ProRes encoder as old FGG.
- Exported MOV names identify U120, engine, resolution, frame rate and format.
  PNG, TIFF and MOV use the output directory already configured in the old
  window's Settings. FFmpeg is shared; no new installation required.
- Upstream's physical gate/size and density/strength rules are unchanged;
  comparing dimensions is not a promise of identical pixel-size texture.
  Preview is 8-bit; neutral simulation export uses 16-bit source arithmetic
  and 10-bit YUV. ProRes compression can change the weakest grains.

Acceptance: compare both workflows at Full HD, UHD and DCI. Examine native
pixels, preview versus decoded MOV, three overlay modes, simulation 422 HQ
and 4444; confirm mid-gray mean, seed variation, cancellation and path
handling. The full-frame layered render is CPU-heavy, so start with 1 second
at 24 fps before exporting long 4K sequences.

## Phase 3 — dual-engine application shell

Classic and Simulation are now peer engines in one executable. The header
switch opens/focuses the other native window without discarding the current
one. Closing either window leaves the other running; an active MOV export
must finish or be cancelled before its window can close. On next launch only
the last focused engine is opened. The original Classic generator and
upstream algorithms remain independently maintained.

The portable `settings.json` retains existing Classic keys for compatibility,
adds a `simulation` namespace for its parameters and window state, and stores
`last_engine`. Both Settings pages edit the same FFmpeg/output directories.
Backend read/merge/write is serialized; only explicitly edited shared fields
are patched. The other window refreshes clean shared fields on focus.
The Simulation engine restores validated controls, including seed, workflow,
output format, canvas and zoom. Uploaded photos/caches are session-local.
Classic page defaults and Simulation Reset All do not overwrite the other
engine. The shared window/switch/settings adapter lives in `src/engine-shell.js`
and `src/engine-shell.css`, outside the upstream snapshot.

Simulation neutral-gray preview/export offers **MOV residual gain** from 1.0×
(default, previous appearance) to 4.0×, with 0.1× increments. Gain multiplies
the mean-subtracted 16-bit luma before 10-bit quantization. Grain geometry,
seed, physical model, photo simulation, Overlay and Classic are unchanged.
At extreme strength, limited-range saturation can clip residual peaks.
Gain other than 1.0× is identified in new MOV filenames.

Manual acceptance: launch with existing portable settings (Classic default),
open both windows, adjust independent parameters and window placement, change
different shared paths in both windows, close/reopen individual windows,
restart from Classic and Simulation, verify shared folders and separate
settings, and compare same-seed 1.0×/2.0×/4.0× neutral preview and decoded MOV.
