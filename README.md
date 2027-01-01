# FilmGrainPro

<p align="center">
  <img src="film-grain-generator/src-tauri/icons/128x128@2x.png" width="120" alt="FilmGrainPro icon">
</p>

Explore the grain of 57 film stocks on a simulated 35 mm frame. Compare two stocks side by side, push or pull development, and see how the texture changes across shadows, midtones and highlights. Start with the built-in chart, grey field or exposure wedge. A photograph is optional. Published scan statistics, manufacturer information and labelled estimates ship with the app.

Everything runs locally on your machine.

**Read the full write-up and technical background:** [Building a Film Grain Simulator](https://cityframe-photography.com/blog/building-a-film-grain-simulator) on City Frame Photography.

[![CI](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml/badge.svg)](https://github.com/Panolix/FilmGrainPro/actions/workflows/ci.yml)
[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)
![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)

**[Download the latest release](https://github.com/Panolix/FilmGrainPro/releases/latest)** · **Current release:** [FilmGrainPro v1.6.1](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.6.1) — [patch notes](docs/releases/v1.6.1.md)

## Screenshots

![FilmGrainPro current workspace with Kodak Portra 400 on the reference photograph](docs/screenshots/overview-2026.png)

**Current workspace** — live 35 mm preview at Fit (208%) with Kodak Portra 400 on the built-in dusk-launch reference photograph, development/strength/grain-size controls and the unified amber precision toolbox.

![FilmGrainPro stock comparison: CineStill BwXX vs Kodak Portra 400](docs/screenshots/comparison-2026.png)

**Compare stocks** — CineStill BwXX (left) and Kodak Portra 400 (right) on the shared reference photograph at Fit (208%). Drag the divider across the shared preview; the controls on the right edit the active stock (Kodak Portra 400).

![Film information popover for Kodak Portra 400](docs/screenshots/provenance-2026.png)

**Film information popover** — click the circled `i` beside Film Stock to view the stock summary, graininess (Print Grain Index), push range, era, price, characteristics, users, grain structure, grain size and quick tags. Shown for Kodak Portra 400 at Fit preview.

![Photographic test chart with Ilford HP5 Plus grain](docs/screenshots/hp5-test-chart.png)

**Film Simulation test chart, Ilford HP5 Plus with +2 development** — built-in chart at Fit (87%) including the eleven-step wedge, smooth ramp, 18% grey, skin tones, sky/detail and highlight targets. B&amp;W grain keeps the underlying colours for judging texture.

![VISION3 grain comparison on gray, blue and warm patches](docs/screenshots/vision3-comparison.png)

**VISION3 50D (left) and 500T (right)** — a 100% crop showing the colour-channel grain difference. Open at full size to inspect the fine grain.

<details>
<summary>Earlier interface and overlay samples (archive)</summary>

![Earlier FilmGrainPro interface](docs/screenshots/legacy/Overview.png)

**Earlier interface** — film stock info panel, grain canvas, toolbox and performance metrics from an older three-column layout.

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/legacy/Fuji%20Acros%20100.png" alt="Fuji Acros 100 grain sample" width="100%"><br>
      <b>Fuji Acros 100 (B&amp;W)</b><br>
      <sub>Fine, sharp sigma-crystal grains with tight clustering.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/legacy/Fuji%20Pro%20400H.png" alt="Fuji Pro 400H grain sample" width="100%"><br>
      <b>Fuji Pro 400H (Colour)</b><br>
      <sub>Larger, softer colour grains with organic distribution.</sub>
    </td>
  </tr>
</table>

Earlier interface and grain samples are kept for historical comparison.
</details>

## Features

- **57 film stocks.** Black-and-white, colour negative and slide films with **42/57** manufacturer-datasheet granularity values, including verified 48 µm diffuse-RMS references for Kodak T-Max P3200, Aerocolor IV 2460, Ektachrome E100VS/E200, Agfapan APX 400, original pre-2005 Agfacolor Vista 100/200/400/800, Agfa CT Precisa 100 and Agfachrome CTprecisa 200, Agfa Aviphot Color X100 PE1, and Fujicolor NPC 160, Superia 200/800/1600, Pro 800Z, Fujichrome Provia 400F, Sensia 400 and Astia 100F. Measured scan profiles apply automatically to HP5 Plus at +2 (EI 1600) and CineStill BwXX at 0 (EI 250) or +2 (EI 1000); intermediate BwXX pushes 0–2 stop blend those two measured profiles as a labelled interpolation, and other HP5/BwXX developments use a tone-dependent normalized-kernel shape prior from the single-pass scan with estimated amplitude/development. Digitized mean-density characteristic curves cover 15 C-41 stocks (six Kodak print stocks, eight Fujifilm stocks and CineStill 800T's official Cs41 chart). A further 26 primary-source reversal and B&W curves (12 reversal stocks, 14 B&W stocks; 16 vector-traced, 10 raster-traced) guide local H&D slope in Layered, while measured scan profiles, Classic and the C-41/H1 paths bypass them.
- **Provenance in the app.** The film-info popover beside **Film Stock** shows each stock's graininess (published RMS/PGI with its conditions, or a clearly labelled derived/estimated value), push range, era, price, characteristics, users, grain structure, grain size and resolving power. For HP5 Plus and BwXX it also shows the **Measured Profile** section, including per-roll spread, three-pass blur and the HP5 scanner-noise limit above D≈2.3. AF3-207U corroboration of existing Fujifilm values is appended to the grain label where it applies.
- **Grain controls.** Stock and development (push/pull) come first, followed by one creative **Strength** slider (100% is the calibrated reference; it reproduces the old grain-density × grain-strength gain). Size, exposure, halation on supported stocks and repeatable seeds stay accessible. Strength-reference, colour-texture, scanner-sampling/optical-softness (0–8 µm; covers the measured 3-pass blur), developer-study and aged-film controls remain available under collapsed diagnostic, research and creative disclosures. Grain Overlay keeps its own particle-density and opacity controls.
- **Calm studio workspace.** Unified Film Suite layout with **Basic** and collapsed **Advanced** groups, custom dark dropdowns, resettable sliders with typed numeric entry, and the film-info popover beside **Film Stock**.
- **Live preview.** Test chart, 11-step wedge, 18% grey, gradients, a reference photograph and your own image. Compare the original or another stock with a draggable divider, or compare development (normal vs current push); an optional **Match strength** view equalises both sides at 18% gray (sRGB 118) and reports the factor, target and chroma residual. Fit, 100% and 200% share pan and zoom across all comparison modes.
- **Export.** Simulation saves the native primary result as opaque RGB 8/16-bit PNG or 16-bit TIFF. Overlay mode saves a transparent 8-bit PNG or an 8-bit composite.
- **Fast native rendering.** Multi-threaded Rust generation with stale renders discarded when settings change, exact low-rank separable convolution on CPU and optional `wgpu` GPU acceleration (Vulkan/Direct3D 12/Metal) with automatic CPU fallback on unsupported hardware or GPU errors; on Apple Silicon the automatic path is CPU, with `FGP_GPU=1` to opt into Metal.

## How the grain model works

The simulator estimates film density from the finished positive, generates spatially correlated grain at the 35 mm scale, and maps the fluctuations back to the positive. Three 4000 dpi scan profiles are fitted from published grainifier scans: single-pass HP5 Plus EI 1600 (+2) and BwXX EI 250, plus a three-pass BwXX EI 1000 (+2) reference used only at that exact setting. They include density-dependent noise spectra and per-roll uncertainty records; combined 1-/3-pass profiles are kept as validation only and are not used for calibration. Outside the exact measured settings, HP5 Plus and BwXX fallback use the same single-pass profiles as a tone-dependent normalized-kernel shape prior with estimated amplitude and development. VISION3 50D/250D/500T additionally use digitized H-1 RGB mean-density curves to index density and per-channel local slopes by tone. Manufacturer RMS or Print Grain Index (PGI) values are available for 42 of the 57 stocks. Aerocolor IV additionally follows its measured C-41 extended-development RMS series when the development slider is pushed positive. The original particle renderer powers the transparent overlay workflow.

### Which workflow should I use?

| Workflow | What it does | When to use it |
| --- | --- | --- |
| **Film Simulation** (default) | Adapts grain strength and texture to the tones and colour channels in your photo. Uses measured scan profiles where available. | Save a finished photograph as an 8-bit or 16-bit PNG or a 16-bit TIFF. |
| **Grain Overlay** | Generates grain on a clear background independently of the photo. | Save a separate 8-bit PNG to mask or adjust in an editor. Normal and Overlay blending affect the composite only. The grey Alpha preview shows opacity. |

To inspect grain without image detail, select **Preview Background → 18% Gray** and **100%** zoom. Choose **11-step exposure wedge** to see the same grain model across shadows, midtones and highlights. **Black** and **Alpha** switch to overlay inspection.

### Grain settings

**Development** changes grain size and strength. Outside the measured scan profiles, the simulator uses each film's published push range where available and otherwise estimates it from the film class. Pulling applies the same estimated reduction to each stock's own grain. Aerocolor IV also follows its measured C-41 extended-development RMS series when the development slider is pushed positive. For CineStill BwXX, intermediate pushes 0–2 stops linearly blend the two measured EI 250 and EI 1000 scan profiles and are labelled `bwxx-interpolated`; the endpoints remain the exact measured profiles, and outside 0–2 stops the parent-film estimate is used. For other HP5 Plus and BwXX settings, the fallback uses the stock's **tone-dependent normalized 7×7 scan-kernel shape prior** (kernels and skew/kurtosis by density) while preserving the existing 48 µm amplitude envelope and estimating development; measured-profile settings, Classic and other stocks bypass the prior.

**Strength** (in **Basic**) scales Film Simulation grain from the 100% calibrated reference and reproduces the previous grain-density × grain-strength gain. **Advanced → Strength reference override · diagnostic** defaults to **48 µm RMS when available**: for the 35 stocks with a 48 µm diffuse-RMS reference, the renderer models the circular measuring aperture and sets grain strength at the published density. Scan profiles take priority and PGI stays on its own scale. Scanner sampling/optical softness, colour texture and developer-study controls remain available under collapsed **Scanner emulation · research**, **Colour texture override · diagnostic** and **Developer study override · research** disclosures.

**B&W developer reference** (Advanced → Developer study override · research) lets you compare D-76, XTOL, Rodinal, FX-39 II, Wehner/Jobo Alpha and SPUR SD2525 on Kodak Tri-X 400, T-Max 100/400, Ilford Delta 100/400 and Pan F Plus 50. Set development to 0, use the RMS setting and keep the seed locked. For the estimated-catalogue stocks Delta 100, Delta 400 and Pan F Plus 50, the D-76 fit anchors the default Film Simulation RMS baseline; explicit developer choices override it at development 0. The optional 36 references (6 films × 6 developers) use [Bernhard W. Schmidt's microscope study](https://www.bernhard-w-schmidt.de/en/methodgrain); texture and tone response remain modelled. In comparisons, each eligible film uses the selected developer; other films retain their own reference. **Advanced → Aged-film look · creative** groups optional film age and storage assumptions; they are not inferred from an uploaded image.

**Colour negatives.** VISION3 50D, 250D and 500T use digitized Kodak H-1 RGB granularity curves, calculated dye overlap, and digitized H-1 RGB sensitometric curves for density indexing, per-channel local inverse slopes and a bounded highlight residual in Layered RMS. CineStill 800T's official digitized Cs41 21-step characteristic curve drives its density indexing, local inverse slopes and layer fill (tone/slope in Relative), with the VISION3 500T ECN-2 H-1 granularity/dye table as its labelled proxy and the same highlight bound; CineStill 50D and 400D still use the Vision3 50D/250D ECN-2 proxies for curves, grain and dye because no official Cs41 curves were found. C-41 processing gives a steeper negative than ECN-2 (CineStill quotes ~1.6 vs ~2.2 density range and target gamma ~0.45–0.55 vs ~0.60–0.65), so C-41 tone and grain results may differ. Eight Fujifilm C-41 stocks (Pro 400H, Pro 160S, Superia 400, Natura 1600, Pro 800Z, Superia 1600, Superia X-TRA 800 and C200) also have digitized characteristic curves; together with the six Kodak print stocks and CineStill 800T there are 15 mean-density curve sets to modulate layered RGB grain response around each stock's own anchor. For Kodak Portra 800 at positive push, Layered tone response follows the digitized E-4040 Push 1/2 curves (normal at ≤0, linear interpolation at half stops), while PGI keeps grain strength unchanged. **Relative stock scale** switches supported films to relative curve ratios and estimated RGB mixing. **Advanced → Colour texture override · diagnostic** selects modelled dye clouds and clusters or a single scale per layer. The RGB correlations and cloud sizes are predictions; no current-stock RGB covariance matrix or CineStill halation PSF measurement is publicly available, so those parts remain explicitly estimated.

**Colour slides and B&W.** Layered uses a dedicated reversal spatial trend (fine grain in highlights, coarser grain in shadows, bounded finite-dye turnover) cross-checked against digitized E-6 characteristic curves for all 12 reversal stocks. For Kodak Ektachrome E100 only, Layered texture above D≈1.4 additionally follows approximate Ektachrome 5294/7294 RGB granularity curves as a **labelled sibling proxy** (identity at/below 1.4; E100's RMS 8 anchor at D=1.0 is unchanged; Kodak does not declare the two emulsions identical). For B&W stocks with digitized D-76/ID-11/ILFOTEC DD-X/ILFOTEC HC/Agfa curves, Layered uses their local H&D slope in place of the class fallback with the same variance-preserving blend; measured scan profiles still take priority. Slides multiply the finite-dye amplitude directly by the clamped slope ratio, normalized at the stock's RMS reference tone. These charts are mean-density curves only (raster readings ±0.03–0.05 D) and do not measure noise covariance. Non-curve negatives keep a labelled class-level H&D toe/shoulder fallback. Morphology family (tabular, core-shell, sigma, cubic) scales the estimated coarse/fine layer spread and mild skew damping; these are class-level estimates, not per-film size spectra. See the model notes for exact formulas and caveats.

### Data groups and per-stock coverage

Every stock shares one renderer and one catalogue schema, but the evidence behind each record varies. For each render the model uses the strongest applicable evidence for the active stock and setting:

1. **Measured scan profile** — HP5 Plus +2 (EI 1600) and BwXX 0 (EI 250) / +2 (EI 1000); intermediate 0–2 BwXX pushes are a labelled linear blend of the two measured profiles.
2. **VISION3 H-1 RGB curves and dye response** — VISION3 50D/250D/500T; CineStill 50D/400D use the matching ECN-2 proxies for curves, grain and dye, and CineStill 800T uses the ECN-2 proxy for grain/dye plus its digitized Cs41 curve for density indexing/local slopes and layer fill.
3. **48 µm RMS aperture calibration** — published diffuse RMS at a published density (35 stocks), or **Print Grain Index** on its own scale (6 Kodak stocks).
4. **Estimated fallback** — family-relative strength, class/ISO grain size and class-level tone response, labelled `estimated`.

Additional layers refine specific stocks: the measured Aerocolor IV push series, six-developer fits, 15 digitized C-41/ECN-2 curve sets, 26 reversal/B&W characteristic curves (H&D slope only), modelled CineStill halation and morphology-family spread. Full-spectrum validation of the bundled 7×7 kernels against the measured 32×32 NPS and a Monte Carlo/Sobol uncertainty analysis are recorded in `tools/spectral_validation.json`: the 7×7 crop captures 99.57% of kernel variance (median interior), reproduces normalized NPS shape with ~10% relative L2 error, and 48 µm RMS is dominated by per-roll amplitude spread (HP5 29.2 ± 2.1; BwXX EI 250 27.4 ± 5.4; BwXX EI 1000 28.8 ± 5.7 in ×1000 D units). Outside the exact measured settings, HP5 Plus and BwXX fallback use the single-pass profile's tone-dependent normalized 7×7 kernel shape prior and moments, keeping the existing 48 µm amplitude envelope while amplitude and development remain estimated; measured-profile settings, Classic, Grain Overlay and all other stocks bypass it.

| Data group | Coverage | How it is used |
| --- | --- | --- |
| Graininess record | 57/57 | 42 datasheets (36 diffuse RMS, 6 PGI), 6 derived, 3 digitized from VISION3 curves, 6 estimated |
| 48 µm RMS with published density | 35/57 | Aperture-calibrated strength (34 datasheets + BwXX from the Double-X reference) |
| Measured scan profiles | 2 stocks, 3 settings | Spatial spectrum and amplitude; per-roll uncertainty records. Outside those settings, the same single-pass profiles supply the normalized-kernel shape prior for HP5/BwXX fallback |
| VISION3 H-1 curves + dye matrix | 3 stocks + 3 CineStill grain proxies (CineStill 800T also uses its own Cs41 curve) | Per-channel grain variance and covariance in layered colour; H-1/Cs41 sensitometric density indexing, local slopes and bounded highlight residual |
| C-41 / ECN-2 characteristic curves | 15 stocks (6 Kodak print, 8 Fujifilm C-41, CineStill 800T Cs41) | Toe/shoulder slope modulation of layered grain (mean density only); Portra 800 Push 1/2 curves drive positive-push Layered response; 5294 granularity is an E100 high-density sibling proxy; Cs2 panel is reference-only |
| Reversal / B&W characteristic curves | 26 stocks (12 reversal, 14 B&W; 16 vector, 10 raster) | Local H&D slope only in Layered; normalized at each stock's RMS reference tone; bypassed by measured profiles, Classic, C-41/H1 paths and Grain Overlay |
| Spectral kernel validation / MC | 3 bundled scan profiles + 2 validation-only profiles | Reference report `tools/spectral_validation.json`: full 32×32 NPS check of 7×7 kernels, 9×9/11×11 and parametric alternatives, density holdout, per-roll check, Sobol uncertainty |
| Developer study fits (6 developers) | 6 films × 6 developers (36 values) | Optional development-0 anchors; D-76 is the default RMS baseline for Delta 100/400 and Pan F Plus 50 |
| Measured development series | 1 stock (Aerocolor IV 2460) | Measured positive-push RMS response |
| Push / EI latitude | 28 stocks | Documented push latitude or EI range (20 datasheet, 8 derived/vendor/guide); class-based response otherwise |
| Morphology + grain size | 57/57 | Family (tabular 27, cubic 15, sigma 12, core-shell 3) and estimated ISO-scaled lognormal size; clustering is an unverified baseline |
| Halation | 3 CineStill stocks | Modelled red scatter around highlights (estimated) |
| Resolving power / reciprocity | 19 / 17 | Film-info context only; neither drives the grain renderer |

**Grain Overlay** uses the original particle renderer. It combines the sourced graininess, size range, morphology and push response with legacy per-stock baseline fields (`fixed.json`, `more.json`, `variation.json`, `color.json`) for clustering, tint and opacity; those baseline fields are unverified.

See the model documentation under [`film-grain-generator/tools/`](film-grain-generator/tools/) for the full equations, source list and validation notes.

## Installation

Installers for **v1.6.1** are available on the [Releases](https://github.com/Panolix/FilmGrainPro/releases/tag/v1.6.1) page:

| Platform | Installer |
| --- | --- |
| Windows x64 | `FilmGrainPro-1.6.1-windows-x64-setup.exe` — per-user Inno Setup wizard; includes the WebView2 offline runtime |
| macOS (Apple Silicon) | `FilmGrainPro-1.6.1-macos-arm64.dmg` |
| Linux x64 (Debian/Ubuntu) | `FilmGrainPro-1.6.1-linux-amd64.deb` |

On Linux, install the package with:

```bash
sudo apt install ./FilmGrainPro-1.6.1-linux-amd64.deb
```

> **macOS support:** FilmGrainPro releases target **Apple Silicon (arm64) only**. Intel Macs are not supported.

> **Self-contained builds.** The app ships as a native binary with its Rust dependencies, film data, UI and Inter font embedded — no Node.js, Python, ImageMagick or model downloads are needed at runtime. The Windows installer includes Microsoft's WebView2 offline installer so a clean Windows 10/11 x64 machine can install without an internet connection. Linux packages declare their WebKitGTK/GTK runtime dependencies; macOS uses the built-in system WebKit.

> **Unsigned builds.** Windows SmartScreen may warn about an unknown publisher; choose **More info → Run anyway** if you downloaded the installer from this repository. The macOS app is ad-hoc signed (not notarized), so Gatekeeper will ask you to confirm first launch: move `FilmGrainPro.app` to `/Applications`, then approve it in **System Settings → Privacy & Security → Open Anyway** (or right-click → **Open**). If macOS reports the bundle as damaged, run `xattr -cr /Applications/FilmGrainPro.app` once and open it normally.

## Usage

1. In **Basic**, choose **Film Stock** and set **Development · push/pull** from −2 to +2 in half stops. Start at 0 for normal development. For HP5 Plus at EI 1600, choose **Ilford HP5 Plus** and set +2. Switching stocks keeps your adjustments.
2. Use the test chart or **Open photograph**. Select **Before / after**, **Compare stocks** or **Compare development** and inspect at 100%. Keep the default seed lock for comparisons. **New pattern** changes the seed deliberately. An optional **Match strength** view for stock/development comparisons scales both sides to the weaker luminance residual SD at 18% gray and reports the factor, target and chroma residual.
3. Use **Advanced → Exposure (EV)** to adjust the brightness of the photograph separately, and **Halation** beside it. Collapsed groups hold the strength-reference/colour-texture/scanner/developer-study diagnostics and research options plus the creative aged-film controls. **Strength** in **Basic** adjusts the calibrated Film Simulation grain amplitude.
4. **Output** saves the primary result to Downloads (the right side in comparisons) as 8-bit/16-bit PNG or 16-bit TIFF. With **Workflow → Grain Overlay** (in **Basic**) you can also save a composite or use **Save transparent PNG** for the separate 8-bit grain layer. **Black** and **Alpha** preview backgrounds switch to Grain Overlay automatically.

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

After `npm run build` and `cargo build --locked --offline --manifest-path src-tauri/Cargo.toml`, `python3 scripts/native_smoke.py` (macOS/Linux, stdlib only) drives the debug app through a local smoke test (workflows, loading bar, chart circles, film-info popover, catalogue panels, zoom, saves; needs a display and port 1420 free) and writes only to a temporary HOME/Downloads folder.

## Documentation

- [Release notes](RELEASE_NOTES.md) · [all releases](https://github.com/Panolix/FilmGrainPro/releases)
- [Simulation model](film-grain-generator/tools/SIMULATION_MODEL.md) · [Data requirements](film-grain-generator/tools/DATA_REQUIREMENTS.md) · [Estimation notes](film-grain-generator/tools/ESTIMATION.md) · [Sources](film-grain-generator/tools/SOURCES.md)
- [Research archive](docs/research/README.md) — reports, audits and evidence reviews kept for provenance; [simulation validation archive](docs/research/validation/README.md) — baseline, comparisons, experiments and [honest assessment](docs/research/validation/honest-assessment.md)
- [Third-party licenses](THIRD_PARTY_LICENSES.md) · [Data attribution](film-grain-generator/THIRD_PARTY_ATTRIBUTION.md)

## Contributing

Bug reports and pull requests are welcome via [GitHub Issues](https://github.com/Panolix/FilmGrainPro/issues). From `film-grain-generator` run `npm run lint`, `npm test`, and `npm run build`; from `film-grain-generator/src-tauri` run `cargo fmt --check`, `cargo clippy --all-targets --workspace --locked -- -D warnings`, and `cargo test --locked`. Python data checks (stdlib only) run from `film-grain-generator` with `python tools/validate_data.py`. Contributions are accepted under [CLA.md](CLA.md).

## License

FilmGrainPro is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) — see [LICENSE](LICENSE). It is source-available, not open source: you may use, modify and share it for non-commercial purposes with attribution to **Panagiotis Smponias**, a link back to this repository, a note of your changes and the same license. Commercial use requires a paid license — see [COMMERCIAL.md](COMMERCIAL.md). See [NOTICE](NOTICE) for attribution and trademark terms.

Made by Panagiotis Smponias · [@Panolix](https://github.com/Panolix) · [cityframe-photography.com](https://cityframe-photography.com)
