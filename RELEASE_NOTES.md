# Film Grain Generator v2.5.0

- **Simulation:** upgrade to [FilmGrainPro v1.4.0](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.4.0) with 57 film stocks, updated models and data, optimized CPU convolution and optional GPU compute.
- **GPU Acceleration:** persistent On (automatic) / Off (CPU) selection, actual preview backend reporting and CPU fallback for unsupported workloads. GPU performance varies with the workload; it is not always faster for preview.
- **MOV export:** both engines now show elapsed time and average FPS through final file completion.
- **Output presets:** Full HD, UHD, DCI, Current Canvas in both engines, with existing defaults retained.
- **Classic:** existing grain rendering, catalog and export behavior preserved.

Windows x64 portable package. Extract and replace the executable, retaining your existing `settings.json`. FFmpeg remains external. Windows automated rendering and real MOV encoding tests are required before publication; other platforms are not validated.

See [Changelog](https://github.com/rampageX/FilmGrain-Generator/blob/v2.5.0/CHANGELOG.md) and [technical integration notes](https://github.com/rampageX/FilmGrain-Generator/blob/v2.5.0/UPSTREAM_140.md). Upstream license and attribution are included in the package.
