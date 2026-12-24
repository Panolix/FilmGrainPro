# Film Grain Generator v2.4.0

**Two independent engines in one portable application.**

- **Classic:** preserve the established UHD-calibrated grain appearance, film catalog, preview and existing export workflows.
- **Simulation:** integrate FilmGrainPro v1.2.0 with 50 film stocks, layered Film Simulation, transparent Grain Overlay, updated measured/modelled data, 1:1 viewing and proof comparison.
- Switch windows from the Classic / Simulation header. Both engines keep separate parameters and placement, remember the last-focused engine, and share FFmpeg and output directories.
- Simulation supports Full HD, 4K UHD and 4K DCI canvases; neutral-gray ProRes 422 HQ / 4444 MOV and transparent ProRes 4444 (Overlay workflow). Residual gain (1×–4×) has live, same-seed 50% gray preview.
- Restore dedicated Save Grain Only, Save Photo and Save Grain MOV actions, with a vertical Output layout. Simulation grain-only PNG stores the neutral MOV luma plate in a 16-bit PNG container; photo export supports 8/16-bit PNG and 16-bit TIFF.

**Maintenance policy:** Classic is now maintained for bug fixes in principle. Upstream feature, model and film-data updates will be integrated into Simulation; common infrastructure remains shared. See [AGENTS.md](https://github.com/rampageX/FilmGrain-Generator/blob/v2.4.0/AGENTS.md) and [UPSTREAM_120.md](https://github.com/rampageX/FilmGrain-Generator/blob/v2.4.0/UPSTREAM_120.md).

Windows x64 portable package, with external FFmpeg. Extract and replace the executable while retaining your existing `settings.json`. Windows automated tests and real FFmpeg MOV encoding checks run before publication. Other platforms have not been validated.

Upstream credit: [Panolix/FilmGrainPro v1.2.0](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.2.0). Original license and attribution included in the package.
