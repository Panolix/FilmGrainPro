# FilmGrainPro

<p align="center">
  <img src="film-grain-generator/src-tauri/icons/128x128@2x.png" width="120" alt="FilmGrainPro icon">
</p>

FilmGrainPro generates realistic film grain overlays for photos and video. Grain is modelled from 37 real film stocks — including Kodak, Fujifilm, Ilford, Agfa and CineStill — using manufacturer-published granularity data where it exists, with live preview and transparent PNG or composited export.

Everything runs locally on your machine.

[![CI](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml/badge.svg)](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml)
[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)
![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)

**[Download the latest release](https://github.com/Panolix/FilmGrainPro/releases/latest)**

## Screenshots

![FilmGrainPro interface](Images%20Readme/Overview.png)

**App overview** — film stock info panel with technical specifications on the left, live grain generation canvas in the centre, precision toolbox with sliders and selectors on the right, and real-time performance metrics at the bottom. *These screenshots show an earlier interface; the current build uses a three-column layout with a persistent action bar and renders grain differently.*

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

- **37 film stocks.** Black-and-white, colour negative and slide films with per-film grain size, shape (sigma, tabular or irregular), clustering, colour variation and contrast behaviour.
- **Provenance in the app.** The film panel labels each stock's granularity as **Measured**, **Derived** or **Modelled**, and shows the value and its basis.
- **Grain controls.** Exposure compensation (-2 to +2 stops), grain size (0.2×–5×), opacity (20–100%), density (0.5×–5×), film age (0–10 years), storage temperature and canvas size (16–2048 px; image uploads preserve aspect ratio, including panoramas).
- **Live preview.** Inspect grain over black, 18% grey, luminance and skin-tone ramps, an alpha matte or your own image; optional background response, Fit or 100% view with drag-to-pan.
- **Export.** Save a transparent PNG at the chosen canvas size, or composite the grain over an uploaded image at the image's native resolution.
- **Fast native rendering.** Multi-threaded Rust generation with stale renders discarded when settings change.

## How the grain model works

Grain amplitude is driven by manufacturer RMS/PGI granularity for 21 of the 37 stocks; the rest use documented estimates or literature-based values and are labelled accordingly. Grain count is derived from each film's estimated grain size rather than a generic grains-per-area constant, and the rendered plate is low-pass filtered at output scale with sub-pixel splatting to avoid hard pixel artefacts. Exposure response uses published push/pull data where available and class-based growth otherwise; aging uses a Q10-based fog/colour-shift model.

See the model documentation under [`film-grain-generator/tools/`](film-grain-generator/tools/) for details.

## Installation

Installers are available on the [Releases](https://github.com/Panolix/FilmGrainPro/releases/latest) page:

| Platform | Installer |
| --- | --- |
| Windows x64 | `FilmGrainPro-<version>-windows-x64-setup.exe` — per-user Inno Setup wizard; includes the WebView2 offline runtime |
| macOS (Apple Silicon) | `FilmGrainPro-<version>-macos-arm64.dmg` |
| Linux x64 (Debian/Ubuntu) | `FilmGrainPro-<version>-linux-amd64.deb` |

On Linux, install the package with:

```bash
sudo apt install ./FilmGrainPro-<version>-linux-amd64.deb
```

> **macOS support:** FilmGrainPro releases target **Apple Silicon (arm64) only**. Intel Macs are not supported.

> **Self-contained builds.** The app ships as a native binary with its Rust dependencies, film data, UI and Inter font embedded — no Node.js, Python, ImageMagick or model downloads are needed at runtime. The Windows installer includes Microsoft's WebView2 offline installer so a clean Windows 10/11 x64 machine can install without an internet connection. Linux packages declare their WebKitGTK/GTK runtime dependencies; macOS uses the built-in system WebKit.

> **Unsigned builds.** Windows SmartScreen may warn about an unknown publisher; choose **More info → Run anyway** if you downloaded the installer from this repository. The macOS app is ad-hoc signed (not notarized), so Gatekeeper will ask you to confirm first launch: move `FilmGrainPro.app` to `/Applications`, then approve it in **System Settings → Privacy & Security → Open Anyway** (or right-click → **Open**). If macOS reports the bundle as damaged, run `xattr -cr /Applications/FilmGrainPro.app` once and open it normally.

## Usage

1. Select a film stock.
2. Adjust grain density, size and opacity; use the Advanced tab for exposure, age, storage and canvas size.
3. Choose a preview background or load your own image, then click **Regenerate Grain**.
4. Export: **Save Grain Only** writes a transparent PNG; on the Output tab you can upload an image to composite with the grain.

Double-click a slider to reset it, click its value to type a number, and use **Reset All** to restore the starting values.

## Build from source

Requires Node.js 20.19+, 22.13+, or 24+, a recent stable Rust toolchain and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). macOS builds produced by the release workflow target Apple Silicon (`aarch64-apple-darwin`) only.

```bash
git clone https://github.com/Panolix/FilmGrainPro.git
cd FilmGrainPro/film-grain-generator
npm install
npm run tauri dev     # development
npm run tauri build   # platform bundles in src-tauri/target/release/bundle/
```

The canonical Windows installer can be packaged locally with `npm run release:windows`.

## Documentation

- [Release notes](RELEASE_NOTES.md) · [all releases](https://github.com/Panolix/FilmGrainPro/releases)
- [Simulation model](film-grain-generator/tools/SIMULATION_MODEL.md) · [Data requirements](film-grain-generator/tools/DATA_REQUIREMENTS.md) · [Estimation](film-grain-generator/tools/ESTIMATION.md) · [Sources](film-grain-generator/tools/SOURCES.md)
- [Third-party licenses](THIRD_PARTY_LICENSES.md)

## Contributing

Bug reports and pull requests are welcome via [GitHub Issues](https://github.com/Panolix/FilmGrainPro/issues). Run `npm run lint`, `npm test`, `cargo fmt --check`, `cargo clippy --all-targets --workspace --locked -- -D warnings`, and `cargo test --locked` before opening a PR; contributions are accepted under [CLA.md](CLA.md).

## License

FilmGrainPro is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) — see [LICENSE](LICENSE). It is source-available, not open source: you may use, modify and share it for non-commercial purposes with attribution to **Panagiotis Smponias**, a link back to this repository, a note of your changes and the same license. Commercial use requires a paid license — see [COMMERCIAL.md](COMMERCIAL.md). See [NOTICE](NOTICE) for attribution and trademark terms.

Made by Panagiotis Smponias · [@Panolix](https://github.com/Panolix) · [cityframe-photography.com](https://cityframe-photography.com)
