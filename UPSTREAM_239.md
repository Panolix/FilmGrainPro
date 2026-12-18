# FGG selective upstream port — FilmGrainPro v2.3.9

Based on FGG v2.3.5 (388ff347) and Panolix/FilmGrainPro v2.3.9.
Upstream: https://github.com/Panolix/FilmGrainPro/compare/v2.3.8...v2.3.9
Original copyright Panagiotis Smponias; adapted under CC BY-NC-SA 4.0.

- Binary RGBA IPC, bounded native frame cache, blocking preview worker, superseded request checks.
- Bounded batches of flat pixel indices; preserve existing parallel optical softening switch and MOV pipeline.
- Updated sourced data/model and data validation tools; explicit motion-picture RMS scale, push latitude and halation.
- Deterministic base film tints, independent grain color variation.
- Composite PNG handles alpha, orientation, optional background response and unique filenames in configured output directory.
- Upload chooses Original and Current Canvas, sets exact slider values, generates once. MOV export still independently enforces even dimensions and its existing resolution limits.
- No packaging, OS targets, dependency versions or portable settings changes.

Windows CI and manual acceptance passed for the selective port. FGG additionally uses a fixed UHD native-pixel grain scale, area-proportional particle count, and dark scrollbars. Performance gains have not been benchmarked on the user's hardware.
