# FilmGrainPro v1.4.0

Validation-driven grain-model updates, comparison workflow additions, and a refreshed evidence/data archive (since `v1.3.2`):

## Film Simulation & grain model
- **Normalized-kernel shape prior for HP5 Plus and CineStill BwXX fallback:** outside the exact measured scan settings, Layered Film Simulation now uses the measured normalized 7x7 kernels, skewness and kurtosis by density while preserving the existing 48 um RMS amplitude envelope (within +/-0.9%). Measured-profile settings (HP5 Plus +2; BwXX 0 / +2 / intermediate blend), Classic, Overlay and all other stocks are unchanged. Details: `docs/research/validation/shape-prior-experiment.md`.
- **VISION3 50D/250D/500T H-1 sensitometric curves:** digitized Kodak H-1 RGB mean-density curves now set relative-log-H density indexing and per-channel local inverse slopes for Layered RMS grain. H-1 granularity readback error falls from 14-19% mean (max 37%) to 0.6-0.9% mean (max <=3.5%) through tone 192.
- **CineStill 800T Cs41 curve extended:** CineStill 800T's own official digitized Cs41 characteristic curve now drives RMS density indexing and local inverse slopes in addition to layer fill; the VISION3 500T H-1 granularity/dye table remains the labelled proxy. Readback error against that proxy falls from ~17% mean to ~0.8% max 4.5% through tone 204.
- **Bounded highlight residual:** a per-channel review found the unbounded VISION3/Cs41 chart path clipped blue highlights by 16-30% at tone 254 with a -1.3 to -5 code mean bias. The new odd bounded residual leaves 0% clipping across all tested tones, channels and seeds, keeps exact 0/255 clean, and leaves <=0.55 code seed-averaged residual mean shift. Through tone 192 the H-1 match is unchanged; tone 204 is boundary-limited (up to -9.7% blue on 500T).
- **Visible grain change:** VISION3 and CineStill 800T midtone/highlight grain is stronger than the old generic mapping (for example 500T green display SD at tone 128 rises from ~3.5 to ~7.1 code). Native visual review of the stronger look is still recommended; clipping itself is fixed numerically.
- **Sourced catalogue sync:** runtime contrast/clustering fields are synchronized with the sourced `grain_data.json` catalogue and enforced by `validate_data.py`. Fallback amplitude changes: CineStill BwXX non-profile 1.06 -> 1.00, Fuji Pro 800Z 0.97 -> 1.00 (+3.1%).
- No calibrated 48 um RMS anchors, measured scan profiles, colour covariance assumptions, developer-transfer rules or halation kernels were changed.

## Controls & comparison
- Film Simulation now presents a single **Strength** control that reproduces the previous contrast x grain-density gain exactly; Grain Overlay keeps distinct Density and Opacity controls.
- Advanced diagnostic, research and creative controls are grouped inside collapsed disclosures; Exposure and Halation are moved up.
- **Compare development** (left normal, right current push/pull) and an optional **Match strength** prototype (matches luminance/chroma SD, one factor per side, disabled near clipping/low variance) are available for comparison.
- The film-info popover remains film-only info; no bottom evidence panel was added.

## Data, provenance & documentation
- Read-only `Provenance.evidence` diagnostics, corrected Classic provenance wording, updated model/data/estimation docs, and a new validation archive under `docs/research/validation/` (honest assessment, work-order status, baseline, catalogue, shape-prior, VISION3/Cs41 sensitometric and unused-data reviews).
- Reviewed unused data: T-Max 100 6/10 min curves, Ektachrome 5294 transfer to E100VS/E200, larger scan kernels and scanner/pass statistics were tested or evaluated and are rejected/deferred for lack of evidence or architecture cost; legacy unverified heuristics remain unused.
- README coverage and current-release links updated.

## Testing
- Rust: 99 unit tests passed (18 manual diagnostics ignored), `cargo clippy --all-targets --workspace --locked -- -D warnings` and `cargo fmt --check` passed.
- Frontend: 23 unit tests passed; `npm run lint` and `npm run build` passed.
- Data/tools: `validate_data.py` passed (57 films, 70 sources, 4 manual curve sets); reproducible data/docs generation checked; Ruff, Bandit, Vulture and Pyright checks passed for `film-grain-generator/tools`.
