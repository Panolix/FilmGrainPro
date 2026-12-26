# Film Grain Generator v2.5.1

- **Simulation — Chromatic Grain:** optional ProRes 4444 MOV export retaining spatial color residuals in BT.709 limited-range 10-bit YCbCr 4:4:4 (no alpha). Black-and-white stocks retain neutral chroma.
- 50% gray preview displays the pre-encode color residual; filenames identify the new mode with `Color4444`.
- Existing neutral-gray and alpha MOV modes, PNG output, gain and Classic remain unchanged.

Windows x64 portable package. Extract and replace the executable, retaining your existing `settings.json`. FFmpeg remains external. The output is a reusable grain residual rather than a scene-dependent film scan.

See [Changelog](https://github.com/rampageX/FilmGrain-Generator/blob/v2.5.1/CHANGELOG.md) and [MOV export](https://github.com/rampageX/FilmGrain-Generator/blob/v2.5.1/MOV_EXPORT.md).
