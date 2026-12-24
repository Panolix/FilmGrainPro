# FGG Upstream 1.2 comparison branch

Baseline: FGG v2.3.6, `346349ec15d20772c012dc648ce2c7e07083a16f`.
Upstream: [FilmGrainPro v1.2.0](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.2.0),
`323081f47e19c88fa908a845c70880633604fb45`.

## Architecture

The legacy controls, UHD grain scaling, optical softening, settings, original film
catalog and PNG / neutral-gray ProRes / transparent ProRes MOV paths continue
to use their original implementation. The Basic-page **Open Upstream 1.2 Lab**
button opens a separate Tauri window in the same application. The lab uses its
own state, namespaced IPC commands, film data and JavaScript. It can be closed
without changing the legacy settings or MOV parameters. No dependencies or
version identifiers have been deliberately upgraded.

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
- This is a test branch, not a release. No final selection of algorithm.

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
