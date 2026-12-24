# FilmGrainPro

<p align="center">
  <img src="film-grain-generator/src-tauri/icons/128x128@2x.png" width="120" alt="FilmGrainPro icon">
</p>

Explore the grain of 57 film stocks on a simulated 35 mm frame. Compare two stocks side by side, push or pull development, and see how the texture changes across shadows, midtones and highlights. Start with the built-in chart, grey field or exposure wedge. A photograph is optional. Published scan statistics, manufacturer information and labelled estimates ship with the app.

Everything runs locally on your machine.

[![CI](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml/badge.svg)](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml)
[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)
![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)

**[Download the latest release](https://github.com/Panolix/FilmGrainPro/releases/latest)** · **Current release:** [FilmGrainPro v1.3.2](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.3.2) — [patch notes](docs/releases/v1.3.2.md)

## Screenshots

![FilmGrainPro current workspace with Portra 400 on the reference photograph](Images%20Readme/overview-2026.png)

**Current workspace (v1.3.2)** — live 35 mm preview with the built-in reference photograph, minimalist film-info popover, and the unified amber precision toolbox.

![FilmGrainPro stock comparison: Kodak Portra 400 vs CineStill 800T](Images%20Readme/comparison-2026.png)

**Compare stocks** — Kodak Portra 400 (left) and CineStill 800T (right) on the same reference photograph. The draggable divider moves across the shared preview, while the active model panel explains both sides.

![Film panel showing measured developer fits for Ilford Delta 400](Images%20Readme/provenance-2026.png)

**Provenance in the film panel** — expandable coverage notes plus the measured developer-fits row. Here Ilford Delta 400 is shown at 18% Gray / 100% with the D-76 study baseline and XTOL/Rodinal references visible.

![Photographic test chart with HP5 Plus grain](Images%20Readme/hp5-test-chart.png)

**Film Simulation test chart, HP5 Plus EI 1600 (+2)** — built-in chart including the eleven-step wedge, smooth ramp, 18% grey, skin tones, sky/detail and highlight targets. B&W grain keeps the underlying colours for judging texture.

![VISION3 grain comparison on gray, blue and warm patches](Images%20Readme/vision3-comparison.png)

**VISION3 50D (left) and 500T (right)** — a 100% crop showing the colour-channel grain difference. Open at full size to inspect the fine grain.

<details>
<summary>Earlier interface and overlay samples (archive)</summary>

![Earlier FilmGrainPro interface](Images%20Readme/legacy/Overview.png)

**Earlier interface** — film stock info panel, grain canvas, toolbox and performance metrics from an older three-column layout.

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="Images%20Readme/legacy/Fuji%20Acros%20100.png" alt="Fuji Acros 100 grain sample" width="100%"><br>
      <b>Fuji Acros 100 (B&amp;W)</b><br>
      <sub>Fine, sharp sigma-crystal grains with tight clustering.</sub>
    </td>
    <td align="center" width="50%">
      <img src="Images%20Readme/legacy/Fuji%20Pro%20400H.png" alt="Fuji Pro 400H grain sample" width="100%"><br>
      <b>Fuji Pro 400H (Colour)</b><br>
      <sub>Larger, softer colour grains with organic distribution.</sub>
    </td>
  </tr>
</table>

These earlier overlay examples use 5× grain density for demonstration.
</details>

## Features

- **57 film stocks.** Black-and-white, colour negative and slide films with **42/57** manufacturer-datasheet granularity values, including verified 48 µm diffuse-RMS references for Kodak T-Max P3200, Aerocolor IV 2460, Ektachrome E100VS/E200, Agfapan APX 400, original pre-2005 Agfacolor Vista 100/200/400/800, Agfachrome CTprecisa 100/200, Agfa Aviphot Color X100 PE1, and Fujicolor NPC 160, Superia 200/800/1600, Pro 800Z, Fujichrome Provia 400F, Sensia 400 and Astia 100F. Measured scan profiles apply automatically to HP5 Plus at +2 (EI 1600) and CineStill BwXX at 0 (EI 250) or +2 (EI 1000).
- **Provenance in the app.** The film panel shows the active strength reference, texture, colour and test conditions for each side of a comparison, with expandable coverage details. It also shows measured developer fits, measured development series, scan-profile roll uncertainty for HP5 Plus/BwXX and AF3-207U corroboration of existing Fujifilm values.
- **Grain controls.** Separate exposure and push/pull controls, grain size, strength, density, film age and storage, scanner sampling, optical softness (0–8 µm; covers the measured 3-pass scan blur), halation on supported stocks and repeatable seeds.
- **Live preview.** Test chart, 11-step wedge, 18% grey, gradients, a reference photograph and your own image. Compare the original or another stock with a draggable divider. Fit, 100% and 200% share pan and zoom across both sides.
- **Export.** Simulation saves the native primary result as 8/16-bit PNG or 16-bit TIFF. Overlay mode saves a transparent 8-bit PNG or an 8-bit composite.
- **Fast native rendering.** Multi-threaded Rust generation with stale renders discarded when settings change, exact low-rank separable convolution on CPU and optional `wgpu` GPU acceleration (Vulkan/Direct3D 12/Metal with automatic CPU fallback).

## How the grain model works

The simulator estimates film density from the finished positive, generates spatially correlated grain at the 35 mm scale, and maps the fluctuations back to the positive. Three single-pass 4000 dpi scan profiles include density-dependent noise spectra and per-roll uncertainty records for HP5 Plus and BwXX; combined 1-/3-pass profiles are kept as validation only and are not used for calibration. Manufacturer RMS or Print Grain Index (PGI) values are available for 42 of the 57 stocks. Aerocolor IV additionally follows its measured C-41 extended-development RMS series when the development slider is pushed positive. The original particle renderer powers the transparent overlay workflow.

### Which workflow should I use?

| Workflow | What it does | When to use it |
| --- | --- | --- |
| **Film Simulation** (default) | Adapts grain strength and texture to the tones and colour channels in your photo. Uses measured scan profiles where available. | Save a finished photograph as an 8-bit or 16-bit PNG or a 16-bit TIFF. |
| **Grain Overlay** | Generates grain on a clear background independently of the photo. | Save a separate 8-bit PNG to mask or adjust in an editor. Normal and Overlay blending affect the composite only. The grey Alpha preview shows opacity. |

To inspect grain without image detail, select **Preview Background → 18% Gray** and **100%** zoom. Choose **11-step exposure wedge** to see the same grain model across shadows, midtones and highlights. **Black** and **Alpha** switch to overlay inspection.

### Grain settings

**Development** changes grain size and strength. Outside the measured scan profiles, the simulator uses each film's published push range where available and otherwise estimates it from the film class. Pulling applies the same estimated reduction to each stock's own grain. The measured Aerocolor IV push series is shown in the film panel when active.

**Advanced → Grain strength reference** defaults to **48 µm RMS when available**. For the 35 stocks with a 48 µm diffuse-RMS reference, the renderer models the circular measuring aperture and sets grain strength at the published density. Scan profiles take priority. PGI stays on its own scale.

**B&W developer reference** lets you compare D-76, XTOL and Rodinal on Kodak Tri-X 400, T-Max 100/400, Ilford Delta 100/400 and Pan F Plus 50. Set development to 0, use the RMS setting and keep the seed locked. For the estimated-catalogue stocks Delta 100, Delta 400 and Pan F Plus 50, the D-76 fit anchors the default Film Simulation RMS baseline; explicit developer choices override it at development 0. The optional references use [Bernhard W. Schmidt's microscope study](https://www.bernhard-w-schmidt.de/en/methodgrain); texture and tone response remain modelled. In comparisons, each eligible film uses the selected developer; other films retain their own reference.

**Colour negatives.** VISION3 50D, 250D and 500T use digitized Kodak RGB curves and calculated dye overlap. CineStill 50D, 400D and 800T use those ECN-2 stocks as proxies, respectively; C-41 results can differ. The six Kodak C-41 print stocks also use digitized characteristic curves to modulate layered RGB grain response around the existing PGI anchor. **Relative stock scale** switches supported films to relative curve ratios and estimated RGB mixing. **Color negative texture** independently selects modelled dye clouds and clusters or a single scale per layer. The RGB correlations and cloud sizes are predictions; no current-stock RGB covariance matrix or CineStill halation PSF measurement is publicly available, so those parts remain explicitly estimated.

**Colour slides** use a dedicated reversal spatial trend: fine grain in highlights, coarser grain in shadows and bounded finite-dye turnover. Non-curve negatives use a labelled class-level H&D toe/shoulder fallback. Morphology family (tabular, core-shell, sigma, cubic) scales the estimated coarse/fine layer spread and mild skew damping; these are class-level estimates, not per-film size spectra. See the model notes for exact formulas and caveats.

See the model documentation under [`film-grain-generator/tools/`](film-grain-generator/tools/) for details, provenance and validation.

## Installation

Installers for **v1.3.2** are available on the [Releases](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.3.2) page:

| Platform | Installer |
| --- | --- |
| Windows x64 | `FilmGrainPro-1.3.2-windows-x64-setup.exe` — per-user Inno Setup wizard; includes the WebView2 offline runtime |
| macOS (Apple Silicon) | `FilmGrainPro-1.3.2-macos-arm64.dmg` |
| Linux x64 (Debian/Ubuntu) | `FilmGrainPro-1.3.2-linux-amd64.deb` |

On Linux, install the package with:

```bash
sudo apt install ./FilmGrainPro-1.3.2-linux-amd64.deb
```

> **macOS support:** FilmGrainPro releases target **Apple Silicon (arm64) only**. Intel Macs are not supported.

> **Self-contained builds.** The app ships as a native binary with its Rust dependencies, film data, UI and Inter font embedded — no Node.js, Python, ImageMagick or model downloads are needed at runtime. The Windows installer includes Microsoft's WebView2 offline installer so a clean Windows 10/11 x64 machine can install without an internet connection. Linux packages declare their WebKitGTK/GTK runtime dependencies; macOS uses the built-in system WebKit.

> **Unsigned builds.** Windows SmartScreen may warn about an unknown publisher; choose **More info → Run anyway** if you downloaded the installer from this repository. The macOS app is ad-hoc signed (not notarized), so Gatekeeper will ask you to confirm first launch: move `FilmGrainPro.app` to `/Applications`, then approve it in **System Settings → Privacy & Security → Open Anyway** (or right-click → **Open**). If macOS reports the bundle as damaged, run `xattr -cr /Applications/FilmGrainPro.app` once and open it normally.

## Usage

1. In **Basic**, choose **Film Stock** and set **Development · push/pull** from −2 to +2 in half stops. Start at 0 for normal development. For HP5 Plus at EI 1600, choose **Ilford HP5 Plus** and set +2. Switching stocks keeps your adjustments.
2. Use the test chart or **Open photograph**. Select **Before / after** or **Compare stocks** and inspect at 100%. Keep the default seed lock for comparisons. **New pattern** changes the seed deliberately.
3. Use **Advanced → Exposure (EV)** to adjust the brightness of the photograph separately. The film panel identifies the active grain reference.
4. **Output** saves the primary result to Downloads (the right side in comparisons). Select **Grain Overlay** to save a separate transparent PNG. Black and Alpha switch to that workflow automatically.

Use finished sRGB images. PNG, TIFF, JPEG, WebP, GIF (first frame) and BMP are supported, subject to decoder limits, 192 MiB per input file, 100 megapixels and 16384 pixels per edge. No RAW development, ICC conversion, or metadata round-trip is performed. B&W stocks add neutral texture and preserve the input colour. The 16–2048 px canvas controls apply to targets and transparent plates.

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

After `npm run build` and `cargo build --locked --offline --manifest-path src-tauri/Cargo.toml`, `python3 scripts/native_smoke.py` drives the debug app through a local smoke test (workflows, loading bar, chart circles, catalogue panels, zoom, saves; needs a display and port 1420 free) and writes only to a temporary HOME/Downloads folder.

## Documentation

- [Release notes](RELEASE_NOTES.md) · [all releases](https://github.com/Panolix/FilmGrainPro/releases)
- [Simulation model](film-grain-generator/tools/SIMULATION_MODEL.md) · [Data requirements](film-grain-generator/tools/DATA_REQUIREMENTS.md) · [Estimation notes](film-grain-generator/tools/ESTIMATION.md) · [Sources](film-grain-generator/tools/SOURCES.md)
- [Research archive](docs/research/README.md) — reports, audits and evidence reviews kept for provenance
- [Third-party licenses](THIRD_PARTY_LICENSES.md) · [Data attribution](film-grain-generator/THIRD_PARTY_ATTRIBUTION.md)

## Contributing

Bug reports and pull requests are welcome via [GitHub Issues](https://github.com/Panolix/FilmGrainPro/issues). Run `npm run lint`, `npm test`, `cargo fmt --check`, `cargo clippy --all-targets --workspace --locked -- -D warnings`, and `cargo test --locked` before opening a PR; contributions are accepted under [CLA.md](CLA.md).

## License

FilmGrainPro is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) — see [LICENSE](LICENSE). It is source-available, not open source: you may use, modify and share it for non-commercial purposes with attribution to **Panagiotis Smponias**, a link back to this repository, a note of your changes and the same license. Commercial use requires a paid license — see [COMMERCIAL.md](COMMERCIAL.md). See [NOTICE](NOTICE) for attribution and trademark terms.

Made by Panagiotis Smponias · [@Panolix](https://github.com/Panolix) · [cityframe-photography.com](https://cityframe-photography.com)
