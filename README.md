# 🎬 FilmGrainPro

A professional desktop application for generating **authentic film grain overlays** with scientifically informed characteristics based on 37 real film stocks.

![Platform Support](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)
[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)
![Built with](https://img.shields.io/badge/Built%20with-Rust%20%7C%20Tauri%20%7C%20JavaScript-orange)

## 📸 **App Overview**

![FilmGrainPro Interface](Images%20Readme/Overview.png)

*Professional interface featuring: **Left** - Film stock info panel with technical specifications, **Center** - Live grain generation canvas, **Right** - Precision toolbox with sliders and selectors, **Bottom** - Real-time performance metrics showing grain count and generation speed. (Screenshots predate the 2.3.4 interface refresh; the current build uses a three-column layout with a persistent action bar, and renders different grain.)*

## ✨ Features

### 🎞️ **Authentic Film Simulation**
- **37 Real Film Stocks**: Complete database including Kodak, Fuji, Ilford, Agfa, and CineStill films
- **Scientifically Informed**: Grain amplitude driven by manufacturer-published RMS/PGI granularity for 21 of the 37 stocks; the rest are derived or literature-based and labelled accordingly
- **Realistic Grain Characteristics**: Film-specific sizes, shapes, densities, and clustering patterns
- **Film-Specific Colors**: Each stock has its own grain color signature

### ⚡ **High Performance**
- **Multi-threaded Rendering**: Utilizes all CPU cores for fast generation
- **Adjustable Density**: 0.5x-5.0x multiplier (roughly 10K-1M grains depending on film and density; grain scales with canvas resolution)
- **Fast Preview**: Grain regenerates on release and shortly after you pause dragging, with live value readouts
- **High-Resolution Canvas**: 512-2048 px per side for transparent grain output

### 🎨 **Professional Controls**
- **Exposure Compensation**: -2 to +2 stops (simulates over/under exposure)
- **Grain Size**: 0.2x-5.0x size multiplier  
- **Grain Opacity**: 20-100% visibility control
- **Grain Density**: 0.5x-5.0x multiplier (film stock dependent)
- **Film Age & Storage**: 0-10 years of simulated aging, fridge or room temperature
- **Canvas Size**: 512-2048px output resolution

### 🔍 **Preview & Inspection**
- **Preview Backgrounds**: None (black), 18% gray, luminance ramp, skin tone ramp, alpha matte, or the uploaded image
- **Background Response**: optionally let preview grain follow the brightness underneath it — weakest in deep shadow and pure white, strongest in the midtones. Preview compositing only; the exported PNG stays neutral
- **1:1 Inspection**: switch between Fit and 100% actual pixels, then drag to pan across the grain
- **Data Provenance**: the film panel states whether each stock's granularity is **Measured**, **Derived** or **Modelled**, and shows the graininess value with its measurement or estimate basis and conditions

### 💾 **Export Options**
- **Transparent PNG**: Perfect for overlay use in photo/video editing
- **Composite Export**: Upload your own image and save image + grain together
- **High Resolution**: Canvas 512-2048 px per side for the grain PNG; composite export saves at the uploaded image's native resolution
- **Professional Quality**: Studio-grade output

## 🎯 **What Makes It Realistic?**

This isn't just random noise - it's a **grain model grounded in published film data**:

### **Film Model (37 Film Stocks):**
- **Shape-Based Rendering**: Authentic crystal structures - Sigma (Fuji), Tabular (T-Max and Delta core-shell), and Irregular (cubic and sigma emulsions such as Tri-X and HP5)
- **ISO-Based Behavior**: High ISO films (Delta 3200) show chaotic grain; low ISO films (Ektar 100) are ultra-uniform
- **Grain Size Model**: Log-normal distribution (~0.16-3.56 µm range; per-film estimates labelled as such in the data). Manufacturer datasheets do not publish per-film grain size, so these are documented estimates (see `film-grain-generator/tools/ESTIMATION.md`)
- **Density From Grain Size**: Grain count is derived from each film's grain size instead of an invented grains-per-mm² figure, so finer emulsions place more, smaller grains
- **Per-Channel Colour**: Independent cyan/magenta/yellow variation for colour negative and slide films
- **Pattern Distribution**: Clustered vs random grain placement based on film chemistry
- **Edge Type Rendering**: Soft, sharp, hard, crystalline edges matching real film characteristics
- **Authentic Clustering**: Per-film cluster sizes (mostly 2-6 grains) and spatial patterns
- **Contrast Characteristics**: Film-specific opacity based on actual contrast levels
- **Color Accuracy**: Authentic color casts per film stock (CineStill 800T warm, Fuji green bias, etc.)
- **Aging Simulation**: Q10-based fog/colour-shift model with storage temperature effects (fridge vs room temp)
- **Exposure Effects**: Published push/pull data where available, otherwise class-based grain growth
- **Optical Softening**: the rendered plate is low-pass filtered at output scale, the way lens, emulsion MTF and a scanner soften real grain
- **Sub-Pixel Grains**: grains smaller than a pixel are splatted with a soft 3×3 kernel instead of a single hard pixel, which removes the plus-shaped artefacts visible at high zoom

### **37 Film Stocks Included:**

**Black & White Films (12):**
- **Kodak**: Tri-X 400, T-Max 100/400
- **Ilford**: HP5 Plus, Delta 100/400/3200, FP4 Plus, Pan F Plus 50
- **Fuji**: Acros 100, Neopan 400/1600

**Color Negative Films (19):**
- **Kodak**: Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400, Vision3 50D/250D/500T
- **Fuji**: Pro 160S/400H, C200, Superia 400, Natura 1600
- **Agfa**: Vista 200/400
- **CineStill**: 50D, 400D, 800T (with authentic halation effects)

**Color Slide Films (6):**
- **Fuji**: Velvia 50/100, Provia 100F/400X
- **Kodak**: Ektachrome E100
- **Agfa**: CT Precisa 100

### **Authentic Grain Differences**

Each film stock produces distinctly different grain characteristics:

| Fuji Acros 100 (B&W) | Fuji Pro 400H (Color) |
|:---------------------:|:----------------------:|
| ![Fuji Acros 100](Images%20Readme/Fuji%20Acros%20100.png) | ![Fuji Pro 400H](Images%20Readme/Fuji%20Pro%20400H.png) |
| *Fine, sharp sigma-crystal grains with tight clustering* | *Larger, softer color grains with organic distribution* |

Notice the differences in **grain size**, **shape**, **color**, **density**, and **clustering patterns** - the same cues that distinguish these stocks on real film.

*Note: Density multiplier set to 5x for demonstration purposes to clearly show grain characteristics. Images are from an earlier build; the 2.2 model renders different (finer, less opaque) grain.*

## Installation

Ready-to-run installers are on the
[Releases](https://github.com/Panolix/FilmGrainPro/releases) page. Asset
availability varies by release — check the assets list for that release before
downloading. Windows releases ship a per-user NSIS `.exe` installer; releases
that include macOS provide a `.dmg`, and releases that include Linux provide
`.deb`, `.rpm`, and `.AppImage` packages. Linux release builds use Ubuntu 24.04
as the compatibility baseline so they remain usable on newer Ubuntu releases
that provide WebKitGTK 4.1.

### Windows: SmartScreen warning

Windows installers are not code-signed, so SmartScreen may warn about an
unknown publisher. Download only from this repository's Releases page and
compare the installer's SHA-256 hash with the release's `SHA256SUMS.txt`.

### macOS: "App is damaged"

The macOS build is not signed with a paid Apple Developer certificate, so
Gatekeeper sometimes refuses to open it. If that happens:

1. Move `FilmGrainPro.app` from the `.dmg` into `/Applications`.
2. Open Terminal and run:

   ```bash
   xattr -cr /Applications/FilmGrainPro.app
   ```

3. Open the app normally.

Without signing there isn't a nicer workaround; the command only removes the
"downloaded from the internet" flag.

## Building from source

You need Node.js 20.19+ and a recent stable Rust toolchain. On Linux you also need
the usual Tauri system packages (webkit2gtk, gtk3, etc.) — see the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/Panolix/FilmGrainPro.git
cd FilmGrainPro/film-grain-generator
npm install

npm run tauri dev     # development with hot reload
npm run tauri build   # installer in src-tauri/target/release/bundle/
```

Optional helper installers build from source and install the app locally:

- **macOS:** double-click `🎬 SIMPLE INSTALLER.command` in Finder.
- **Windows / cross-platform:** double-click `🎬 INSTALL FILM GRAIN GENERATOR.py` in Explorer, or run `python "🎬 INSTALL FILM GRAIN GENERATOR.py"`.
  These helpers require Python 3.8+ (not pre-installed on modern macOS) and guide you through any missing requirements.

## Releases

Releases are tag-driven. From `film-grain-generator/`, sync versions across
manifests with `npm run sync:version <X.Y.Z>`, update `RELEASE_NOTES.md`, then
push a matching annotated tag:

```bash
git tag -a vX.Y.Z -m "FilmGrainPro vX.Y.Z"
git push origin vX.Y.Z
```

The "Build Installers" workflow builds the Windows, macOS and Linux installers
and attaches them to the release. The "Auto Release" workflow can bump the
version, push the tag/release and start the installer build from the Actions
tab; "Build Installers" can also rebuild an existing tag manually from the
Actions tab.

To build and package the canonical Windows installer locally:

```bash
cd film-grain-generator
npm run release:windows
```

This builds the per-user NSIS installer only and writes
`release-assets/FilmGrainPro-<version>-windows-x64-setup.exe` together with
`release-assets/SHA256SUMS.txt` for uploading to a GitHub release. The
installer detects and migrates existing per-user installs from earlier
publisher/product names and legacy MSI installs, keeps a Start Menu folder
with app and Uninstall shortcuts, and does not produce an MSI so duplicate
per-machine/per-user installs cannot occur.

## Documentation

- [RELEASE_NOTES.md](RELEASE_NOTES.md) — release notes for the current version
  (full history on the [Releases](https://github.com/Panolix/FilmGrainPro/releases) page)
- [film-grain-generator/tools/SIMULATION_MODEL.md](film-grain-generator/tools/SIMULATION_MODEL.md) — how the sourced data drives rendering
- [film-grain-generator/tools/DATA_REQUIREMENTS.md](film-grain-generator/tools/DATA_REQUIREMENTS.md) — which fields are datasheet, derived, or estimated
- [film-grain-generator/tools/ESTIMATION.md](film-grain-generator/tools/ESTIMATION.md) — the ISO/morphology model for unmeasurable fields
- [film-grain-generator/tools/MEASUREMENT.md](film-grain-generator/tools/MEASUREMENT.md) — how to measure the unpublished fields
- [film-grain-generator/tools/SOURCES.md](film-grain-generator/tools/SOURCES.md) — source list and confidence levels
- [docs/HISTORY.md](docs/HISTORY.md) — historical archive of superseded data audits, resolved issues and legacy installer notes
- [film-grain-generator/tools/extracted/README.md](film-grain-generator/tools/extracted/README.md) — datasheet curve reference reads
- [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) — third-party licenses and bundled license files

## 📱 **How to Use**

1. **Launch** FilmGrainPro
2. **Select a film stock** (e.g., "Kodak Tri-X 400")
3. **Adjust settings** on the Basic tab:
   - **Grain Density Multiplier**: 0.5x-5.0x grain count
   - **Grain Size Multiplier**: 0.2x-5.0x grain size
   - **Grain Opacity**: 20-100% visibility
   - **Preview Background**: inspect the grain over black, 18% gray, a luminance ramp, a skin tone ramp, an alpha matte, or your own image
   - **Background Response**: optionally let preview grain follow the brightness underneath it
   - **Preview View**: Fit, or 100% actual pixels with drag to pan
4. **Optional** — Advanced tab: exposure compensation (-2 to +2 stops), film age (0-10 years), storage temperature, canvas size (512-2048px)
5. **Click "Regenerate Grain"** — it stays at the bottom of the panel on every tab. Double-click a slider to reset it, or click its value to type an exact number. **Reset All** restores every control to its startup value.
6. **Export**: "Save Grain Only" writes a transparent PNG at the canvas resolution; upload an image on the Output tab to composite it with the grain instead

The left-hand info panel shows the selected stock's metrics with provenance — whether its granularity is **Measured**, **Derived** or **Modelled**, with the value's measurement or estimate basis and conditions — alongside ISO, morphology, grain size, clustering and push range.

## 🎨 **Usage Examples**

### **Photography:**
- Add authentic film look to digital photos
- Match grain to specific film stocks you've used
- Create consistent grain across photo series

### **Video/Cinema:**
- Add film grain to digital footage
- Match specific cinema film stocks (Vision3, etc.)
- Create vintage or artistic effects

### **Design:**
- Texture overlays for graphic design
- Authentic film aesthetic for branding
- Print design with realistic film grain

## 🔧 **Technical Details**

### **Built With:**
- **Backend**: Rust (high-performance grain generation)
- **Frontend**: JavaScript + HTML/CSS
- **Framework**: Tauri (cross-platform desktop)
- **Rendering**: Multi-threaded parallel processing
- **Data**: JSON-based film stock database

### **Performance:**
- **Multi-core**: Uses all available CPU threads (Rayon)
- **High-Density Generation**: Up to ~1M grains at the top density multiplier on fine-grained stocks
- **Fast Preview**: Rendering runs off the UI thread, and stale results are discarded if settings change mid-render
- **Memory Efficient**: Tiled compositing into a single RGBA buffer
- **Advanced Clustering**: Per-film grain grouping based on film chemistry

### **Data & Model Documentation:**
See [Documentation](#documentation) for the simulation model, data requirements, estimation, measurement and sources documents under `film-grain-generator/tools/`.

## 📊 **System Requirements**

### **Minimum:**
- **macOS**: 10.15+ (Catalina), **Windows**: 10/11, or **Linux**: any modern distro with WebKitGTK
- **Memory**: 4GB RAM
- **Storage**: 100MB free space
- **CPU**: Any modern multi-core processor

### **Recommended:**
- **Memory**: 8GB+ RAM (for high grain densities)
- **CPU**: 4+ cores (for faster rendering)

## 🤝 **Contributing**

Contributions are welcome! Areas for improvement:
- Additional film stock data
- New grain algorithms
- UI/UX enhancements
- Performance optimizations

## License

This project is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/).

**License text:** [human-readable summary](https://creativecommons.org/licenses/by-nc-sa/4.0/) · [full legal code](https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode.en) · [SPDX entry](https://spdx.org/licenses/CC-BY-NC-SA-4.0.html) · [LICENSE](LICENSE)

**Source-available, not open source.** You may download, use, fork, modify and
share it for non-commercial purposes, provided you credit **Panagiotis
Smponias**, link back to this repository, state what you changed, and license
your version under the same terms.

**Commercial use requires a paid license** — see [COMMERCIAL.md](COMMERCIAL.md).
Attribution, share-alike and trademark terms: [NOTICE](NOTICE).

See the [LICENSE](LICENSE) file for complete terms.

Third-party components (including the bundled Inter font under the SIL Open Font
License 1.1) and the license files bundled with the installer are documented in
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## 🙏 **Acknowledgments**

- Film stock data compiled from technical specifications and community research
- Grain simulation algorithms based on photographic science literature
- UI design inspired by professional photo editing software

## 📞 **Support**

- **Issues**: [GitHub Issues](https://github.com/Panolix/FilmGrainPro/issues)
- **Releases & changelog history**: [GitHub Releases](https://github.com/Panolix/FilmGrainPro/releases)
- **Current release notes**: [RELEASE_NOTES.md](RELEASE_NOTES.md)

---

**Made with ❤️ for film photography enthusiasts and digital artists**

*Create authentic film grain overlays that actually look like real film - because your art deserves better than generic noise.*