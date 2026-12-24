# Research archive

This folder gathers the research reports, audits, external-research briefs and
decision notes used while building FilmGrainPro. They are kept for provenance
and historical context; they are **not** the current model specification and
may contain ideas that were rejected, superseded or only partially adopted.

For the current implementation and data coverage, use:

- [README.md](../../README.md) — features, screenshots, usage and downloads.
- [Simulation model](../../film-grain-generator/tools/SIMULATION_MODEL.md) — formulas, calibration, provenance, performance and validation.
- [Data requirements](../../film-grain-generator/tools/DATA_REQUIREMENTS.md) · [Estimation notes](../../film-grain-generator/tools/ESTIMATION.md) · [Sources](../../film-grain-generator/tools/SOURCES.md).
- [HANDOFF.md](../../HANDOFF.md) — current checkpoint, decisions and remaining gaps.
- [Release notes](../../RELEASE_NOTES.md) and [docs/releases](../releases/).

## Contents

| Document | Origin / date | Purpose |
|---|---|---|
| [35mm-film-grain-and-optics.md](35mm-film-grain-and-optics.md) and [35mm-film-grain-and-optics.pdf](35mm-film-grain-and-optics.pdf) | User-supplied research report (PDF + extracted Markdown) | Literature review of dye-cloud covariance, reversal granularity, emulsion optics, real-time synthesis and halation physics. Retained as supplied. |
| [realism-roadmap-and-audit.md](realism-roadmap-and-audit.md) | User-supplied roadmap and codebase audit for the v1.2.0 baseline | Prioritised realism ideas, math reference and gap list. Implementation status is tracked in `HANDOFF.md` and `SIMULATION_MODEL.md`. |
| [grain-research-review.md](grain-research-review.md) | Project evidence review, 2026-12-23/24 | Accepted/rejected recommendations, primary-source links, development sweep, native-pitch investigation and diagnostic decisions. |
| [gemini-deep-research-brief.md](gemini-deep-research-brief.md) | Project research prompt, 2026-12-23 | Self-contained external-research brief used to look for matched development series, colour covariation, spatial spectra, missing stock data and halation measurements. |
| [audit-report-2026-12-18.md](audit-report-2026-12-18.md) | Project audit, 2026-12-18 | Historical audit of the v2.3.x material before the native 1.x rewrite; superseded by later releases. |

## How research informed the model

Current implementation notes, accepted/rejected data and remaining uncertainty
live in:

- [SIMULATION_MODEL.md](../../film-grain-generator/tools/SIMULATION_MODEL.md) — how measured, derived and estimated inputs are used.
- [SOURCES.md](../../film-grain-generator/tools/SOURCES.md) — manufacturer sheets and measured scan references.
- [HANDOFF.md](../../HANDOFF.md) — dated evidence-search findings and open gaps (matched push/pull series, colour-negative covariance, CineStill halation PSF, Fomapan aperture/basis, per-stock spatial spectra).
- [THIRD_PARTY_ATTRIBUTION.md](../../film-grain-generator/THIRD_PARTY_ATTRIBUTION.md) — licence and attribution details for third-party data.

No research document in this folder should be read as a claim that the app
implements every recommendation it contains.
