# 🎬 Film Grain Generator

A desktop application for generating film grain overlays and simulating the texture of photographic film. Two independent engines share a single Windows portable application.

![Platform Support](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![License](https://img.shields.io/badge/License-CC_BY--NC--SA_4.0-blue)
![Built with](https://img.shields.io/badge/Built%20with-Rust%20%7C%20Tauri%20%7C%20JavaScript-orange)

Windows portable fork release: [Film Grain Generator v2.5.1](https://github.com/rampageX/FilmGrain-Generator/releases/tag/v2.5.1). See [Changelog](CHANGELOG.md) and [MOV Export](MOV_EXPORT.md). New fork features are validated on Windows only.

## Dual Engines

- **Classic**: the established 37-stock FGG grain generator, with native-pixel UHD-calibrated grain and the existing PNG/MOV workflows.
- **Simulation**: the 57-stock FilmGrainPro v1.4.0 model (CPU and optional GPU compute), including film simulation, transparent grain overlay, 1:1 preview, proof comparison, PNG/TIFF still export and MOV plates up to 4K DCI.
- Switch freely using the header buttons. Engine parameters and window placement are independent, while FFmpeg and output directories are shared.
- For neutral-gray MOV from Film Simulation, adjust residual gain from 1× to 4×; the preview updates at the same seed.

Simulation has a persistent GPU Acceleration On (automatic) / Off (CPU) setting and reports the actual preview backend. GPU compute is workload-dependent; it may not accelerate every preview. Both engines show elapsed time and average FPS for MOV export and use the same output preset order: Full HD, UHD, DCI, Current Canvas.

Keep the existing `settings.json` when upgrading. FFmpeg is external. See [MOV export](MOV_EXPORT.md), [Simulation integration notes](UPSTREAM_140.md) and [maintenance policy](AGENTS.md).

## 📸 **Classic App Overview**

![Film Grain Generator Interface](Images%20Readme/Overview.png)

*Professional interface featuring: **Left** - Film stock info panel with technical specifications, **Center** - Live grain generation canvas, **Right** - Precision toolbox with sliders and selectors, **Bottom** - Real-time performance metrics showing grain count and generation speed*

## ✨ Classic Features

### 🎞️ **Authentic Film Simulation**
- **37 Real Film Stocks**: Complete database including Kodak, Fuji, Ilford, Agfa, and CineStill films
- **Scientifically Accurate**: Based on actual film stock technical specifications
- **Realistic Grain Characteristics**: Authentic sizes, shapes, densities, and clustering patterns
- **Film-Specific Colors**: Each stock has its unique grain color signature

### ⚡ **High Performance**
- **Multi-threaded Rendering**: Utilizes all CPU cores for fast generation
- **Adjustable Density**: 0.5x–5.0x multiplier, with grain count proportional to output pixel area
- **Instant Preview**: Real-time slider updates with optimized rendering
- **Professional Quality**: Up to 4K DCI output; consistent grain at native pixel scale

### 🎨 **Professional Controls**
- **Exposure Compensation**: -2 to +2 stops (simulates over/under exposure)
- **Grain Size**: 0.2x-5.0x size multiplier  
- **Grain Opacity**: 20-100% visibility control
- **Grain Density**: 0.5x-5.0x multiplier (film stock dependent)
- **Canvas Size**: Flexible canvas plus Full HD, 4K UHD and 4K DCI MOV presets

### 💾 **Export Options**
- **Transparent PNG**: Perfect for overlay use in photo/video editing
- **Grain MOV**: Export randomized grain sequences as neutral-gray ProRes 422 HQ / 4444 or transparent ProRes 4444 video
- **Portable Settings**: Remember all parameter pages in settings.json beside the executable, with per-page Restore Defaults
- **Directory Settings**: Configure FFmpeg and output locations; FFmpeg is not bundled
- **High Resolution**: Up to 4096 × 2160 MOV output
- **Professional Quality**: Ready for commercial design work

See [MOV Export](MOV_EXPORT.md) for video export, gray preview, and configuration details.

## 🎯 **Classic Grain Model**

This isn't just random noise - it's **scientifically accurate film grain simulation**:

### **Complete Film Authenticity (35+ Film Stocks):**
- **Shape-Based Rendering**: Authentic crystal structures - Sigma (Fuji), Tabular (T-Max), Irregular (Tri-X), Cubic (HP5)
- **ISO-Based Behavior**: High ISO films (Delta 3200) show chaotic grain; low ISO films (Ektar 100) are ultra-uniform
- **Real Size Variation**: Uses actual min/max grain sizes from film specifications (0.3-2.0 micrometers)
- **Calibrated Density**: Grain count derived from the sourced grain-size model and output pixel area
- **Multi-Layer Color Simulation**: Separate cyan, magenta, yellow emulsion layers for color films
- **Pattern Distribution**: Clustered vs random grain placement based on film chemistry
- **Edge Type Rendering**: Soft, sharp, hard, crystalline edges matching real film characteristics
- **Authentic Clustering**: JSON-based cluster sizes (2-5 grains) and spatial patterns
- **Contrast Characteristics**: Film-specific opacity based on actual contrast levels
- **Color Accuracy**: Authentic color casts per film stock (CineStill 800T warm, Fuji green bias, etc.)
- **Aging Simulation**: Realistic film aging with storage temperature effects (fridge vs room temp)
- **Exposure Effects**: Authentic push/pull processing effects on grain structure and visibility

### **35 Film Stocks Included:**

**Black & White Films (12):**
- **Kodak**: Tri-X 400, T-Max 100/400
- **Ilford**: HP5 Plus, Delta 100/400/3200, FP4 Plus, Pan F Plus 50
- **Fuji**: Acros 100, Neopan 400/1600

**Color Negative Films (15):**
- **Kodak**: Portra 160/400/800, Ektar 100, Gold 200, UltraMax 400, Vision3 50D/500T
- **Fuji**: Pro 160S/400H, C200, Superia 400, Natura 1600
- **Agfa**: Vista 200/400
- **CineStill**: 50D, 800T (with authentic halation effects)

**Color Slide Films (5):**
- **Fuji**: Velvia 50/100, Provia 100F/400X
- **Kodak**: Ektachrome E100

**Specialty Films (3):**
- **Agfa**: CT Precisa 100
- **Motion Picture**: Authentic cinema characteristics

### **Authentic Grain Differences**

Each film stock produces distinctly different grain characteristics:

| Fuji Acros 100 (B&W) | Fuji Pro 400H (Color) |
|:---------------------:|:----------------------:|
| ![Fuji Acros 100](Images%20Readme/Fuji%20Acros%20100.png) | ![Fuji Pro 400H](Images%20Readme/Fuji%20Pro%20400H.png) |
| *Fine, sharp tabular grains with tight clustering* | *Larger, softer color grains with organic distribution* |

Notice the differences in **grain size**, **shape**, **color**, **density**, and **clustering patterns** - exactly as they appear in real film stocks!

*Note: Density multiplier set to 5x for demonstration purposes to clearly show grain characteristics*

## 🚀 **Quick Start**

### **One-Click Installation:**

**macOS:**
```bash
# Double-click this file in Finder:
🎬 SIMPLE INSTALLER.command
```

**Windows:**
```cmd
# Double-click this file in Explorer:
🎬 INSTALL FILM GRAIN GENERATOR.py
```

**Or use the cross-platform installer:**
```bash
python3 "🎬 INSTALL FILM GRAIN GENERATOR.py"
```

### **Prerequisites:**
- **Python 3.6+** (usually pre-installed on macOS)
- **Node.js 20+** ([Download](https://nodejs.org/))
- **Rust & Cargo** ([Install](https://rustup.rs/))

The installer will check for these and guide you through any missing requirements.

## 📱 **How to Use**

1. **Launch** Film Grain Generator
2. **Select a film stock** (e.g., "Kodak Tri-X 400")
3. **Adjust settings**:
   - **Density**: Choose grain count (10K-50K)
   - **Intensity**: Control grain visibility
   - **Size**: Scale grain size
   - **Opacity**: Fine-tune transparency
4. **Click "Regenerate Grain"** to see results
5. **Export as PNG** for use in your projects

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
- **Multi-core**: Uses all available CPU threads
- **High-Density Generation**: Up to 1M+ grains with optimized algorithms
- **Real-time**: Instant preview updates (5,000-15,000 grains/ms)
- **Memory Efficient**: Optimized grain rendering with 2.5x density increase
- **Advanced Clustering**: Authentic grain grouping based on film chemistry

## 📊 **System Requirements**

### **Minimum:**
- **macOS**: 10.15+ (Catalina) or **Windows**: 10/11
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

## 📄 **License**

This project is licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) - free for personal and educational use. Commercial use requires permission.

See the [LICENSE](LICENSE) file for complete terms.

## 🙏 **Acknowledgments**

- Film stock data compiled from technical specifications and community research
- Grain simulation algorithms based on photographic science literature
- UI design inspired by professional photo editing software

## 📞 **Support**

- **Issues**: [GitHub Issues](../../issues)
- **Discussions**: [GitHub Discussions](../../discussions)

---

**Made with ❤️ for film photography enthusiasts and digital artists**

*Create authentic film grain overlays that actually look like real film - because your art deserves better than generic noise.*

### v2.3.4 — Upstream Rendering And Layout Adaptation

This release adds a three-column layout, clearer film-data provenance and diagnostic preview backgrounds. Optical Softening in Advanced is enabled by default and can be switched off; it applies to preview, PNG and MOV generation. Small-grain rendering and cluster spread are adapted from [FilmGrainPro v2.3.4](https://github.com/Panolix/FilmGrainPro/commit/c18c0112aca936f3ec5ed5c56c2a6b40253ee52b) by Panagiotis Smponias. Our video export, executable name, portable settings and window memory are retained. See [MOV Export](MOV_EXPORT.md) for the distinction between diagnostic backgrounds and neutral-gray video output.
