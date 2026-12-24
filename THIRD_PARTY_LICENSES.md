# Third-Party Licenses

FilmGrainPro itself is licensed under CC BY-NC-SA 4.0 (see [LICENSE](LICENSE)
and [NOTICE](NOTICE)). This file lists third-party components and the license
documents bundled with the application.

## Bundled fonts

### Inter

- Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)
- License: SIL Open Font License 1.1
- Source license text: `film-grain-generator/public/fonts/LICENSE.txt`
- Bundled with the app as `resources/licenses/fonts-LICENSE.txt` (and used by
  the UI via `InterVariable.woff2`).
- The OFL permits bundling and redistribution with the application provided the
  copyright notice and license accompany the font; the font itself is not sold
  separately.

## Rust / JavaScript dependencies

All Rust crates are pinned in `film-grain-generator/src-tauri/Cargo.lock` and
all npm packages are pinned in `film-grain-generator/package-lock.json`. Their
licenses are listed in their respective package metadata and source
repositories. FilmGrainPro statically links the Rust crates it uses; it does
not bundle or spawn an external inference engine or sidecar binary.

## Film data sources

See [data and photograph attribution](film-grain-generator/THIRD_PARTY_ATTRIBUTION.md) for the CC BY 4.0 grainifier profiles by Pontus Fyhr, derived scan kernels, Bernhard W. Schmidt's developer measurements, Kodak dye curves, python-colormath Status M weights (BSD-3-Clause), and the public domain SpaceX photograph. The app packages `THIRD_PARTY_ATTRIBUTION.md` and `SOURCES.md` together under `resources/licenses/`.

The sourced film granularity and datasheet references used by the grain model
are catalogued in
[`film-grain-generator/tools/SOURCES.md`](film-grain-generator/tools/SOURCES.md).
Film stock names and technical specifications remain the property of their
respective manufacturers and are referenced for identification and
interoperability.

## Microsoft WebView2 runtime (Windows installer)

The Windows installer bundles Microsoft's WebView2 Evergreen Standalone
Installer so the app can be installed offline. The WebView2 runtime is a
Microsoft component distributed under Microsoft's own license terms and is not
part of FilmGrainPro's source code.

## Bundled license files

The Windows installer places these documents under
`<install dir>\resources\licenses\`:

- `LICENSE`
- `NOTICE`
- `COMMERCIAL.md`
- `CLA.md`
- `THIRD_PARTY_LICENSES.md`
- `fonts-LICENSE.txt`
