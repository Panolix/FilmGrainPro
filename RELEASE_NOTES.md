# Film Grain Generator v2.3.6

- Preserve the existing 4K UHD native-pixel grain character at every output resolution: particle size and optical softening stay fixed, while particle count scales with pixel area. Full HD grain is no longer automatically weakened or miniaturized. Existing settings remain compatible, but lower-resolution plates can look stronger; adjust opacity or blending strength to taste.
- Selectively integrate FilmGrainPro v2.3.9 improvements: binary preview IPC, background rendering with obsolete-request cancellation, bounded rendering batches and native frame saving.
- Update the 37-film grain model and provenance data, including independent per-grain tint variation and halation. Improve image import, EXIF orientation, alpha-safe resizing and compositing.
- Use dark scrollbars across all settings tabs and film information.
- Retain native-pixel panning, Optical Softening, all three MOV export modes, 4K DCI/UHD support, portable settings and window placement.

Windows automated tests and real FFmpeg MOV encoding checks run before publication. Windows x64 portable package; FFmpeg is external. Retain settings.json when replacing the executable. Other platforms have not been validated.

Upstream credit: [Panolix/FilmGrainPro v2.3.9](https://github.com/Panolix/FilmGrainPro/releases/tag/v2.3.9). Original attribution and license retained. See UPSTREAM_239.md for the selective port scope.
