# Targeted research update — 25 December 2026

Question: before implementing the per-stock "best available evidence" UI and priorities, is there newer or more accurate
public data than what the working tree already carries? Checks were limited to specific gaps (no broad new stock campaign).

## Checked sources and findings

| Lead | What was checked | Finding | Decision |
|---|---|---|---|
| **grainifier profiles** | GitHub `grainifier/grainifier` `profiles/` directory and latest commits; Zenodo record DOI 10.5281/zenodo.22170495 | Repository head is still commit `671c52f5…` (2026-08-30) — exactly the pinned revision. Profiles still only `hp5-plus-ei1600-1pass`, `hp5-plus-ei1600` (mixed passes), `bwxx-1pass`, `bwxx-push2`, `bwxx` (mixed). Zenodo record is version `2026.08`, one 658.5 MB archive, modified 2026-08-30. No colour-negative profiles, no box-speed HP5, no new rolls | No update available; pinned data remain current |
| **Kodak Portra 400 E-4050** | Newer sheet edition (January 2025, kodakprofessional.com) vs our 2016 edition; secondary fact sheets | PGI unchanged: 37 (4×6) / 59 (8×10) / 89 (16×20); Kodak states PGI replaces rms granularity and cannot be compared to it; no RMS number published | Our PGI 37 with 8×10=59 and 16×20=89 remains correct; no new anchor |
| **Kodak Gold 200 E-7022 / Ektar 100 E-4046** | Newer E-7022 (June 2023) PGI table; third-party summaries | Gold 200 PGI 44 unchanged; Ektar `<25` bound unchanged | Matches existing data; no change |
| **Ilford Delta 100/400, Pan F Plus 50, HP5 Plus** | Ilford technical data sheets and The Grain Archive summaries | No diffuse RMS granularity or PGI published for the still films ("fine grain"/"extremely fine" only); our Delta/Pan F values remain labelled estimates, HP5 numeric RMS 16 remains only from the motion-picture fact sheet | Estimates stay; do not import guessed values |
| **Fuji Neopan 400 / Neopan 1600** | The Grain Archive / Fuji datasheets | No numeric RMS published in the datasheets (descriptive text only) | Existing estimates (12 / 18) stay labelled estimated |
| **Kodak Ektachrome 100D 5294/7294** | H-1-5294 (March 2026) and 7294 sell sheet | H-1-5294 still describes its granularity curve as modified measuring technique; the 7294 sell sheet labels diffuse RMS granularity curves too. Still a separate motion-picture stock; no E100 (E-4000) granularity-vs-density curve exists in public Kodak sheets | Keep the 5294 sibling proxy labelled; no E100 curve to replace it |
| **CineStill 800T halation** | CineStill FAQ/product page, Open Camera Color Studio releases (`halation V5.2`, v3.2.2), OFFWHITE color article, Filmic Texture white paper, SpektraLab test notes | All available figures are third-party empirical estimates without raw scans or documented method: halation-v5.2 reports 50% half-max radius 0.65–1.85 %W, <10% by 2.8–4.1 %W, ≈0 by 5 %W (for a 36 mm frame 1 %W = 360 µm → 50% radius ≈230–670 µm); OFFWHITE derives a ring start ≈0.24 mm from a 0.13 mm acetate base (≈0.7 %W); Filmic Texture says its default radius is "chosen by eye"; SpektraLab notes cite red/green half-height radius ratios 1.49–2.65 from five lights (no raw data). Current model uses radius 120 µm → core blur σ≈50 µm, spread σ≈192 µm (half-max reach roughly 0.1–0.2 mm) which is on the tight side of those estimates | No calibrated PSF exists; keep the estimated default. Recorded as a lead: a sensitivity run with a wider core/spread is the next legitimate experiment *if* the user wants a wider-looking halo; do not treat third-party numbers as measurements |
| **Vision3 datasheet revision (3-26)** | Evidence review already recorded H-1-5219/H-1-5207 March 2026 AHU revision; `pdcgomes/redlamp` mirror cites the same | Vision3 datasheets now state an anti-halation undercoat (AHU) replaces rem-jet; no source states which construction current CineStill stock uses | Keep the existing caveat; no numeric change |
| **Open emulator data (spektrafilm / spectral_film_lut / mfilm notes)** | Secondary summary of their repo data | They use guessed RMS values (e.g. Portra 400 4.5 "guessed") for Kodak still stocks and copy curves from other stocks; not measurement sources | Rejected for calibration, as before |

## Verdict

No newer or more accurate measurement data was found to replace the bundled catalogue, the pinned grainifier profiles or the
calibrated relationships. The only changes made from this pass are internal data consistency (sync of sourced `contrast` and
clustering level into the runtime mirror; see audit) and UI/evidence transparency. The remaining evidence gaps in
[work-order-status.md](work-order-status.md) stand unchanged.
