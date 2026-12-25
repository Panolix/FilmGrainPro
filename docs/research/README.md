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

**Start here** — [Product vision, simulation roadmap and validation guide](simulation-validation-plan.md) explains the comparison experience, evidence selection, proposed controls, developer pilot and ordered experiments. Begin with the [existing data audit](simulation-validation-plan.md#existing-data-audit) and [baseline runs](simulation-validation-plan.md#first-session).

**Validation outputs** - [validation/README.md](validation/README.md) indexes the validation archive (start with [honest-assessment.md](validation/honest-assessment.md) and [work-order-status.md](validation/work-order-status.md)): existing-data audit, baseline, extra-curve verification, developer cross-validation, HP5/BwXX transfer, catalogue comparison, multi-aperture/clustering/spatial-prior experiments (including the adopted normalized-kernel shape prior), VISION3 H-1 + CineStill 800T Cs41 sensitometric density-indexing/local-slope and bounded-highlight adoption, unused-data review, CineStill 800T branch, VISION3 colour covariance, Aerocolor/PGI/Portra 800 development checks and dense-ramp tone/clipping diagnostics.

| Document | Origin / date | Purpose |
|---|---|---|
| [35mm-film-grain-and-optics.md](35mm-film-grain-and-optics.md) and [35mm-film-grain-and-optics.pdf](35mm-film-grain-and-optics.pdf) | User-supplied research report (PDF + extracted Markdown) | Literature review of dye-cloud covariance, reversal granularity, emulsion optics, real-time synthesis and halation physics. Retained as supplied. |
| [Native audit and realism roadmap](codebase-audits-and-realism-roadmap.md#native-roadmap) | User-supplied roadmap and codebase audit for the v1.2.0 baseline | Prioritised realism ideas, math reference and gap list. Implementation status is tracked in `HANDOFF.md` and `SIMULATION_MODEL.md`. |
| [grain-research-review.md](grain-research-review.md) | Project evidence review, 2026-12-23/24 | Accepted/rejected recommendations, primary-source links, development sweep, native-pitch investigation and diagnostic decisions. |
| [Original Gemini research brief](grain-research-review.md#original-research-brief) | Project research prompt, 2026-12-23 | Self-contained external-research brief used to look for matched development series, colour covariation, spatial spectra, missing stock data and halation measurements. |
| [Legacy audit and remediation](codebase-audits-and-realism-roadmap.md#legacy-remediation) | Project audit, 2026-12-18 | Historical audit of the v2.3.x material before the native 1.x rewrite; superseded by later releases. |

## Film stock data research

The December 2026 study starts with a coverage snapshot for v1.3.2. The two review links open separate parts of the same document. The calibration audit records the subsequent changes.

| Document or section | Origin / date | Purpose |
|---|---|---|
| [57-stock coverage gaps and research brief](stock-data/coverage-gaps-brief.md) | Project research prompt, 2026-12-24 (v1.3.2, 57 stocks) | Self-contained Deep Research brief with a per-stock coverage table, exact gap lists and JSON schemas to collect every remaining missing data group (spatial statistics, colour covariance, push/pull response, granularity anchors, developer fits, halation). Ready to paste into Gemini Deep Research. |
| [Report verification](stock-data/evidence-review.md#report-verification) | Verification memo, 2026-12-24 | Checks the Deep Research output ("FilmGrainPro Per-Stock Grain Data") against primary manufacturer PDFs and official/independent sources. Records verified findings, one rejected claim (Pro 800Z RMS), caveats on Agfa Vista lineage, CineStill 400D/800T and Ektachrome 5294, spektrafilm licensing, halation TIR geometry and follow-up actions. |
| [Independent cross-checks](stock-data/evidence-review.md#independent-cross-checks) | Cross-check memo, 2026-12-24 | Tests external projects as cross-checks: our C-41/Vision3/T-Max curves vs Fotufilm, Negs and Yuuichu primary-vector traces; Fuji external curve agreement; CineStill halation vs Fotufilm's inferred layered transport; push/pull condition-set sanity check; Gold 200 real-scan density/colour test; second repository search. Records the UltraMax E-7023 curve fix and official EI-range additions. |
| [Curve calibration and uncertainty](stock-data/curve-calibration-and-uncertainty.md) | Research memo, 2026-12-25 | Follow-up pass: Fujifilm C-41 vector curves, C200 and CineStill 800T Cs41 raster curves, Vision3 H-1 raster curves, 6-developer Schmidt digitization, BwXX blend, HP5 Plus profile audit, residual/uncertainty numbers, Selwyn/RMS grain-size constraint, further patent/scanner/CineStill-halation/public-scan research, then integration of Portra 800 Push 1/2 tone response, the labelled E100 5294 high-density sibling proxy, automated C200/CineStill scripts, Cs2 vs Vision3 comparison, film-info HP5 caveat and reference validation. §§13–14 add the 26 reversal/B&W characteristic curves (with integration/bypass checks) and the full-spectrum kernel validation plus Monte Carlo/Sobol uncertainty analysis. |

## How research informed the model

Current implementation notes, accepted/rejected data and remaining uncertainty
live in:

- [SIMULATION_MODEL.md](../../film-grain-generator/tools/SIMULATION_MODEL.md) — how measured, derived and estimated inputs are used.
- [SOURCES.md](../../film-grain-generator/tools/SOURCES.md) — manufacturer sheets and measured scan references.
- [HANDOFF.md](../../HANDOFF.md) — dated evidence-search findings and open gaps (matched push/pull series, colour-negative covariance, CineStill halation PSF, Fomapan aperture/basis, per-stock spatial spectra).
- [THIRD_PARTY_ATTRIBUTION.md](../../film-grain-generator/THIRD_PARTY_ATTRIBUTION.md) — licence and attribution details for third-party data.

No research document in this folder should be read as a claim that the app
implements every recommendation it contains.
