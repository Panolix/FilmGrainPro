# FilmGrainPro

<p align="center">
  <img src="film-grain-generator/src-tauri/icons/128x128@2x.png" width="120" alt="FilmGrainPro icon">
</p>

FilmGrainPro generates realistic film grain overlays for photos and video. Grain is modelled from 37 real film stocks — including Kodak, Fujifilm, Ilford, Agfa and CineStill — using manufacturer-published granularity data where it exists, with live preview and transparent PNG or composited export.

Everything runs locally on your machine.

[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)
![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)

**[Download the latest release](https://github.com/Panolix/FilmGrainPro/releases/latest)**

## Screenshots

![FilmGrainPro interface](Images%20Readme/Overview.png)

**App overview** — film stock info panel with technical specifications on the left, live grain generation canvas in the centre, precision toolbox with sliders and selectors on the right, and real-time performance metrics at the bottom. *These screenshots predate the 2.3.4 interface refresh; the current build uses a three-column layout with a persistent action bar and renders different grain.*

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="Images%20Readme/Fuji%20Acros%20100.png" alt="Fuji Acros 100 grain sample" width="100%"><br>
      <b>Fuji Acros 100 (B&amp;W)</b><br>
      <sub>Fine, sharp sigma-crystal grains with tight clustering.</sub>
    </td>
    <td align="center" width="50%">
      <img src="Images%20Readme/Fuji%20Pro%20400H.png" alt="Fuji Pro 400H grain sample" width="100%"><br>
      <b>Fuji Pro 400H (Colour)</b><br>
      <sub>Larger, softer colour grains with organic distribution.</sub>
    </td>
  </tr>
</table>

Notice the differences in **grain size**, **shape**, **colour**, **density** and **clustering patterns** — the same cues that distinguish these stocks on real film. *Grain density multiplier is set to 5× for demonstration; the sample images are from an earlier build, and the current model renders finer, less opaque grain.*

## Features

- **37 film stocks** — black-and-white, colour negative and slide films with per-film grain size, shape (sigma, tabular or irregular), clustering, colour variation and contrast behaviour.
- **Provenance in the app** — the film panel labels each stock's granularity as **Measured**, **Derived** or **Modelled** and shows the value and its basis.
- **Grain controls** — exposure compensation (-2 to +2 stops), grain size (0.2×–5×), opacity (20–100%), density (0.5×–5×), film age (0–10 years), storage temperature and canvas size (512–2048 px).
- **Live preview** — inspect grain over black, 18% grey, luminance and skin-tone ramps, an alpha matte or your own image; optional background response, Fit or 100% view with drag-to-pan.
- **Export** — transparent PNG at the chosen canvas size, or composite the grain over an uploaded image at the image's native resolution.
- **Fast native rendering** — multi-threaded Rust generation with stale renders discarded when settings change.

## How the grain model works

Grain amplitude is driven by manufacturer RMS/PGI granularity for 21 of the 37 stocks; the rest use documented estimates or literature-based values and are labelled accordingly. Grain count is derived from each film's estimated grain size rather than a generic grains-per-area constant, and the rendered plate is low-pass filtered at output scale with sub-pixel splatting to avoid hard pixel artefacts. Exposure response uses published push/pull data where available and class-based growth otherwise; aging uses a Q10-based fog/colour-shift model.

See the model documentation under [`film-grain-generator/tools/`](film-grain-generator/tools/) for details.

## Installation

Installers are on the [Releases](https://github.com/Panolix/FilmGrainPro/releases/latest) page:

| Platform | Asset |
| --- | --- |
| Windows x64 | `FilmGrainPro-<version>-windows-x64-setup.exe` (per-user NSIS installer) |
| macOS universal | `FilmGrainPro_<version>_universal.dmg` |
| Linux x64 | `FilmGrainPro_<version>_amd64.deb`, `FilmGrainPro-<version>-1.x86_64.rpm`, `FilmGrainPro_<version>_amd64.AppImage` |

> **Unsigned builds.** Windows SmartScreen may warn about an unknown publisher; verify the installer against `SHA256SUMS.txt`. On macOS, if Gatekeeper reports the app as damaged, move `FilmGrainPro.app` to `/Applications` and run `xattr -cr /Applications/FilmGrainPro.app`, then open it normally.

## Usage

1. Select a film stock.
2. Adjust grain density, size and opacity; use the Advanced tab for exposure, age, storage and canvas size.
3. Choose a preview background or load your own image, then click **Regenerate Grain**.
4. Export: **Save Grain Only** writes a transparent PNG; on the Output tab you can upload an image to composite with the grain.

Double-click a slider to reset it, click its value to type a number, and use **Reset All** to restore the starting values.

## Build from source

Requires Node.js 20.19+, a recent stable Rust toolchain and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/Panolix/FilmGrainPro.git
cd FilmGrainPro/film-grain-generator
npm install
npm run tauri dev     # development
npm run tauri build   # platform bundles in src-tauri/target/release/bundle/
```

The canonical Windows installer can be packaged with `npm run release:windows`.

## Documentation

- [Release notes for v2.3.8](RELEASE_NOTES.md) · [all releases](https://github.com/Panolix/FilmGrainPro/releases)
- [Simulation model](film-grain-generator/tools/SIMULATION_MODEL.md) · [Data requirements](film-grain-generator/tools/DATA_REQUIREMENTS.md) · [Estimation](film-grain-generator/tools/ESTIMATION.md) · [Sources](film-grain-generator/tools/SOURCES.md)
- [Third-party licenses](THIRD_PARTY_LICENSES.md)

## License

FilmGrainPro is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) — see [LICENSE](LICENSE). It is source-available, not open source: you may use, modify and share it for non-commercial purposes with attribution to **Panagiotis Smponias**, a link back to this repository, a note of your changes and the same license. Commercial use requires a paid license — see [COMMERCIAL.md](COMMERCIAL.md). See [NOTICE](NOTICE) for attribution and trademark terms.

Made by Panagiotis Smponias · [@Panolix](https://github.com/Panolix) · [cityframe-photography.com](https://cityframe-photography.com)
