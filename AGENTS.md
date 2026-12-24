# FGG maintenance policy

Effective v2.4.0 (2026-12-24), as approved by the project maintainer.

- **Classic:** stable legacy engine. In principle, accept bug fixes only. Preserve its catalog, grain geometry, strength calibration, algorithms, existing output semantics and saved settings. Do not automatically port upstream feature, algorithm or film-data changes into Classic.
- **Simulation:** active upstream integration engine. Follow new FilmGrainPro features, data, rendering and workflow changes here; keep the imported upstream snapshot isolated and document fork adaptations. Preserve FGG-specific export and preview features when integrating updates.
- **Shared infrastructure:** share application shell, window switching, FFmpeg/output directory settings and encoding infrastructure where appropriate. Shared fixes must be tested against both engines; engine-specific parameters, models, data and render state remain independent.
- Changes affecting Classic appearance or compatibility beyond a genuine bug fix require explicit maintainer approval. Avoid replacing Classic with Simulation or treating the two algorithms as interchangeable.
- Work on a test branch first; verify Windows automated rendering/export and manual acceptance before publication to the established release branch `test/grain-mov`. Retain portable configuration compatibility.
- Keep user-facing README, CHANGELOG, technical integration records and release notes separate. See [UPSTREAM_120.md](UPSTREAM_120.md) and [MOV_EXPORT.md](MOV_EXPORT.md).
