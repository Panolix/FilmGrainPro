# FilmGrainPro v1.3.2

Minimalist darkroom UI overhaul, film-info popover, preview fixes, and Apple Silicon performance optimizations (since `v1.3.1`):

## UI & Workflow
- Replaced the permanent 300 px left info sidebar with a clean circled **`i`** icon button next to **Film Stock** that toggles a frosted, film-only info popover (ISO/category, description, Grain/Push/Era/Price cards, characteristics, users, structure, size, resolving power, and use chips; closes with `Esc` or click outside).
- Kept the familiar **Basic / Advanced / Output** right sidebar (`304 px`, `276 px` at `<=980 px`) and consolidated the stylesheet into one clean token-based theme with darkroom scrollbars, proper ARIA tab/landmark semantics, and keyboard tab navigation (`ArrowLeft` / `ArrowRight`).
- Unified button, close SVG (`15×15` `X` inside `28×28` / `6 px` button), `<kbd>Esc</kbd>` chip, and surface/border tokens to match **DarkroomPro** and **FilmLogPro**.
- Unified amber-filled range sliders (centered bipolar track for **Development · push/pull** and **Exposure (EV)**), fixed **Lock on edits** alignment, improved `.density-labels` contrast, and added consistent numeric units (`1.0×`, `0.0 µm`, `1536 px`).
- Removed the duplicate **Open photograph…** button from **Output**, restored sharp `0 px` canvas corners, fixed clipped `.loading-text`, removed the empty footer grid row gap, added a `Left:` label and moved the comparison stock picker **left** of **Compare stocks** so controls stay put, synced `#compareBar` width to the rendered canvas, added `ew-resize` divider hover cursor, and replaced blocking `alert()` calls with non-blocking toast notifications.
- Added `minWidth: 900` / `minHeight: 640` window bounds in `tauri.conf.json`.

## Fixes
- Stopped the built-in **Reference photo · dusk launch** (`640 × 427`) from overwriting `canvasWidth` / `canvasHeight` to `767 × 512`, preserving the `1536 × 1024` default test chart size.
- Changed random seed generation to readable 1–5 digit numbers (`1`–`99999`) while continuing to accept full `u32` manual seeds.
- Added `requestAnimationFrame` coalescing during native-zoom panning.
- Subtracted `#previewViewport` padding from `Fit` / `100%` / `200%` sizing so canvas borders never clip, made `Fit` fill the viewport smoothly on Retina / small images (while keeping `100%` strict physical 1:1 and `200%` pixelated 2:1), and only enabled the `grab` cursor / `Drag to pan` label when the image actually overflows.

## Performance (included from `06ac4b1`)
- Apple Silicon NEON convolution optimizations, faster mono profile sampling, and automatic CPU backend preference on macOS/AArch64 (Metal remains opt-in via `FGP_GPU=1`).

## Testing
- Updated `scripts/native_smoke.py` for the new `#filmInfoBtn` / `#filmInfoPopover`, `.top-bar`, and toast save notifications.
