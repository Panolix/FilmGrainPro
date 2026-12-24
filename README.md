# FilmGrainPro

<p align="center">
  <img src="film-grain-generator/src-tauri/icons/128x128@2x.png" width="120" alt="FilmGrainPro icon">
</p>

Explore the grain of 50 film stocks on a simulated 35 mm frame. Compare two stocks side by side, push or pull development, and see how the texture changes across shadows, midtones and highlights. Start with the built-in chart, grey field or exposure wedge. A photograph is optional. Published scan statistics, manufacturer information and labelled estimates ship with the app.

Everything runs locally on your machine.

[![CI](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml/badge.svg)](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml)
[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)
![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)

**[Download the latest release](https://github.com/Panolix/FilmGrainPro/releases/latest)**

## Screenshots

![Photographic test chart with HP5 Plus grain](Images%20Readme/hp5-test-chart.png)

**35 mm simulation, HP5 Plus EI 1600 (+2)** — the native app's fitted preview of the default chart. B&W grain preserves the underlying colours for judging texture. The chart includes an eleven-step wedge, smooth ramp, 18% grey, skin tones, sky, fine detail and highlight targets.

![VISION3 grain comparison on gray, blue and warm patches](Images%20Readme/vision3-comparison.png)

**VISION3 50D (left) and 500T (right)** — a 100% crop from a 5669-pixel-wide synthetic target. The divider separates two renderings of the same patches. Open the image at full size to see the difference in colour grain.

<details>
<summary>Earlier overlay interface and samples</summary>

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

These earlier overlay examples use 5× grain density for demonstration.
</details>

## Features

- **50 film stocks.** Black-and-white, colour negative and slide films, including verified 48 µm diffuse-RMS references for Kodak T-Max P3200, Aerocolor IV 2460, Agfapan APX 400, original pre-2005 Agfacolor Vista 100/200/400/800, Agfachrome CTprecisa 100/200, Agfa Aviphot Color X100 PE1, and Fujicolor NPC 160, Superia X-TRA 800 and Fujichrome Provia 400F. Measured scan profiles apply automatically to HP5 Plus at +2 (EI 1600) and CineStill BwXX at 0 (EI 250) or +2 (EI 1000).
- **Provenance in the app.** The film panel shows the active strength reference, texture, colour and test conditions for each side of a comparison. The stock catalogue below covers other available settings.
- **Grain controls.** Separate exposure and push/pull controls, grain size, strength, density, film age and storage, scanner sampling, optical softness, halation on supported stocks and repeatable seeds.
- **Live preview.** Test chart, 11-step wedge, 18% grey, gradients, a reference photograph and your own image. Compare the original or another stock with a draggable divider. Fit, 100% and 200% share pan and zoom across both sides.
- **Export.** Simulation saves the native primary result as 8/16-bit PNG or 16-bit TIFF. Overlay mode saves a transparent 8-bit PNG or an 8-bit composite.
- **Fast native rendering.** Multi-threaded Rust generation with stale renders discarded when settings change.

## How the grain model works

The simulator estimates film density from the finished positive, generates spatially correlated grain at the 35 mm scale, and maps the fluctuations back to the positive. Three scan profiles include density-dependent noise spectra. Manufacturer RMS or Print Grain Index (PGI) values are available for 35 of the 50 stocks. Aerocolor IV additionally follows its measured C-41 extended-development RMS series when the development slider is pushed positive. The original particle renderer powers the transparent overlay workflow.

### Which workflow should I use?

| Workflow | What it does | When to use it |
| --- | --- | --- |
| **Film Simulation** (default) | Adapts grain strength and texture to the tones and colour channels in your photo. Uses measured scan profiles where available. | Save a finished photograph as an 8-bit or 16-bit PNG or a 16-bit TIFF. |
| **Grain Overlay** | Generates grain on a clear background independently of the photo. | Save a separate 8-bit PNG to mask or adjust in an editor. Normal and Overlay blending affect the composite only. The grey Alpha preview shows opacity. |

To inspect grain without image detail, select **Preview Background → 18% Gray** and **100%** zoom. Choose **11-step exposure wedge** to see the same grain model across shadows, midtones and highlights. **Black** and **Alpha** switch to overlay inspection.

### Grain settings

**Development** changes grain size and strength. Outside the measured scan profiles, the simulator uses each film’s published push range where available and otherwise estimates it from the film class. Pulling applies the same estimated reduction to each stock’s own grain.

**Advanced → Grain strength reference** defaults to **48 µm RMS when available**. For 14 stocks, including Fujicolor Natura 1600, the renderer models the circular measuring aperture and sets grain strength at the published density. Scan profiles take priority. PGI stays on its own scale.

**B&W developer reference** lets you compare D-76, XTOL and Rodinal on Kodak Tri-X 400, T-Max 100/400, Ilford Delta 100/400 and Pan F Plus 50. Set development to 0, use the RMS setting and keep the seed locked. The optional references change strength using [Bernhard W. Schmidt’s microscope study](https://www.bernhard-w-schmidt.de/en/methodgrain). Texture and tone response remain modelled. In comparisons, each eligible film uses the selected developer; other films retain their own reference.

**Colour negatives.** VISION3 50D, 250D and 500T use digitized Kodak RGB curves and calculated dye overlap. CineStill 50D, 400D and 800T use those ECN-2 stocks as proxies, respectively; C-41 results can differ. **Relative stock scale** switches these films to relative curve ratios and estimated RGB mixing. **Color negative texture** independently selects modelled dye clouds and clusters or a single scale per layer. The RGB correlations and cloud sizes are predictions.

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

1. In **Basic**, choose **Film Stock** and set **Development · push/pull** from −2 to +2 in half stops. Start at 0 for normal development. For HP5 Plus at EI 1600, choose **Ilford HP5 Plus** and set **+2**. Switching stocks keeps your adjustments.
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
- [Simulation model](film-grain-generator/tools/SIMULATION_MODEL.md) · [Data requirements](film-grain-generator/tools/DATA_REQUIREMENTS.md) · [Estimation](film-grain-generator/tools/ESTIMATION.md) · [Sources](film-grain-generator/tools/SOURCES.md)
- [Third-party licenses](THIRD_PARTY_LICENSES.md)

## Contributing

Bug reports and pull requests are welcome via [GitHub Issues](https://github.com/Panolix/FilmGrainPro/issues). Run `npm run lint`, `npm test`, `cargo fmt --check`, `cargo clippy --all-targets --workspace --locked -- -D warnings`, and `cargo test --locked` before opening a PR; contributions are accepted under [CLA.md](CLA.md).

## License

FilmGrainPro is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) — see [LICENSE](LICENSE). It is source-available, not open source: you may use, modify and share it for non-commercial purposes with attribution to **Panagiotis Smponias**, a link back to this repository, a note of your changes and the same license. Commercial use requires a paid license — see [COMMERCIAL.md](COMMERCIAL.md). See [NOTICE](NOTICE) for attribution and trademark terms.

Made by Panagiotis Smponias · [@Panolix](https://github.com/Panolix) · [cityframe-photography.com](https://cityframe-photography.com)
