# Film stock evidence review

On 24 December 2026 the project checked the findings from the report commissioned with the [57-stock research brief](coverage-gaps-brief.md) in two passes.

1. [Report verification](#report-verification) checks individual claims against manufacturer publications and other sources.
2. [Independent cross-checks](#independent-cross-checks) compare curves, halation and push/pull behaviour with external models and a Gold 200 scan dataset.

Each pass preserves its own coverage counts and decisions. For the next day's measurements and integration results, see [Curve calibration and uncertainty](curve-calibration-and-uncertainty.md).

## Report verification

**Verification notes: Gemini "FilmGrainPro Per-Stock Grain Data" report (2026-12-24, updated deeper pass)**

Source reviewed: `FilmGrainPro Per-Stock Grain Data.pdf` / `.md` (212-page Deep Research output for v1.3.2, 57 stocks). This memo records independent checks against primary PDFs, official company pages and trade/community sources before importing anything into `grain_data.json` / `grain_model.json`. It does not change the model or data.

Status labels: **verified**, **corroborated** (primary/official source found), **reported only** (secondary/community, no official confirmation), **needs primary check**, **rejected**.

### Applied in this pass (2026-12-24)

- `tools/build_grain_data.py`, regenerated `grain_data.json`, `grain_model.json`, `fixed.json`, `SOURCES.md`: CineStill 400D/50D/800T wording corrected (400D never had rem-jet; 50D/800T premoval), Agfa Vista 200/400 switched from the Optima II class value to derived trade-rebrand RMS 4.0 with edition caveat, added verified push/EI metadata for CineStill 800T, CineStill 50D, Fujichrome Provia 400F, Agfa Aviphot X100 PE1 and Fuji Acros 100 (EI/push coverage 22 → 27), expanded Aerocolor IV, Aviphot X100, Provia 400F and Acros notes/source descriptions.
- `README.md`: Push/EI coverage row updated to 27 stocks.
- Still pending: digitized C-41/characteristic and Ektachrome 5294 RGB granularity curves, more developer study fits, CineStill C-41-specific response, any halation change. Info-only resolving-power/reciprocity additions were not imported.

**Follow-up cross-check pass (same day):** see [Independent cross-checks](#independent-cross-checks). That pass found and fixed an edition mismatch in the UltraMax 400 C-41 curve (E-7019 2007 -> E-7023 2016; independently verified against Yuuichu primary-vector extraction), added official EI ranges for Kodak Aerocolor IV (EI 80-125, AS-2652) and Fuji Provia 100F / Velvia 50 / Astia 100F (AF3-207U), taking push/EI coverage from 27 to **28/57**, and verified our other five C-41 curves against primary-vector traces to 0.0006-0.0045 D RMSE. No further measured grain statistics were found.

**Second follow-up (2026-12-25):** implemented several suggested items in [Curve calibration and uncertainty](curve-calibration-and-uncertainty.md): Fujifilm C-41 vector curves (7 stocks), C200 and CineStill 800T Cs41 raster curves, Vision3 50D/500T/250D raster curves, 36 Schmidt developer fits across six developers, plus HP5 audit, residual analysis, Selwyn/RMS constraint and further patent/scanner/CineStill research. A final integration pass wired E-4040 Portra 800 Push 1/2 curves into Layered tone response, applied 5294 granularity only as a labelled sibling proxy for E100 above D≈1.4, automated C200/CineStill raster extraction, compared the Cs2 panel with Vision3 500T, surfaced the HP5 scanner-limit caveat in the film-info panel, and added validation for the extracted references. Remaining gaps (per-stock spatial spectra, RGB noise covariance, pushed/pulled RMS series, calibrated CineStill PSF, etc.) are unchanged.

### Findings at a glance

| Claim in report | Verdict | What we found | Action |
|---|---|---|---|
| Fujicolor Pro 800Z RMS granularity is 7; RMS 5 is rejected | **Rejected — report is wrong** | Fujifilm Professional Data Guide AF3-207U, PDF p. 31 / printed p. 62 explicitly: `DIFFUSE RMS GRANULARITY VALUE........5` (48 µm, 12×, 1.0 above minimum density). Superia X-TRA 800 is also 5 (p. 68). | Keep Pro 800Z = 5. Secondary evidence in the report is unreliable; primary-check other numbers. |
| CineStill 400D is not VISION3 250D with rem-jet removed | **Corroborated (official)** | CineStill Help/FAQ/launch: 400D is a new still-photography film made with manufacturing partners from components across films; "never had a rem-jet layer"; not a repackaged motion-picture stock. CineStill also says 400D can still show halation at overexposed highlights; it has a process-surviving anti-static lubricant coating. | Correct `SOURCES.md` and `build_grain_data.py`: 400D was not "250D with anti-halation layer removed". Keep VISION3 250D H-1 curves strictly as a labelled proxy; reword the 400D `anti_halation` note. |
| CineStill 50D/800T are Kodak Vision3 emulsions adapted with a "premoval" process | **Corroborated (official)** | CineStill Help: 50D and 800T are made from Kodak Vision3 motion-picture emulsions with CineStill's proprietary "premoval" for C-41 compatibility; FAQ: CineStill colour films are made without an anti-halation layer and are more halation-prone than other colour films. | Existing 50D/800T notes are broadly right; can cite CineStill FAQ/help instead of generic Wikipedia source. |
| CineStill 800T push table: no push EI 200–1000; +1 EI 800–2000; +2 EI 1250–3200; +3 EI 1600–3200 (added contrast) | **Verified (official)** | CineStill help article "When should I push CineStill 800Tungsten?" and 800T product pages give exactly this table. | Safe to add as official push data for 800T (keep EI range semantics separate from bulk push latitude if needed). |
| CineStill 50D: EI 12–100 normal; push up to +2 stops to EI 200 | **Corroborated (official + blog demo)** | CineStill 50D product page: rate EI 12–100 without push; can be push/pull processed. CineStill blog "Go Slow" and Dev Days post demonstrate +2 push to EI 200; no formal push-limit table beyond that. | Can record normal EI range 12–100 and an explicit `+2` example with source notes; do not overstate as a full published push table. |
| CineStill C-41 has higher density range / gamma than ECN-2 | **Corroborated (official)** | CineStill Cs2 kit page / instructions: ECN-2 density range ≈1.6 (6 stops), C-41 ≈2.2 (8 stops), 30%+ more tonal range; target C-41 gamma 0.60–0.65 vs ECN-2 0.45–0.55. | Direction and values are solid; model already flags CineStill as ECN-2 proxy. Still no C-41 RMS/noise curves. |
| CineStill 800T midtone layer contrast +28% R, +8% G, +18% B vs VISION3 500T | **Reported only (vendor analysis)** | OffWhite Color article (Dec 2, 2026) states these figures from its own digitization of "CineStill's published C-41 curves" vs Kodak ECN-2 curves. CineStill's own pages show 21-step sensitometric plots for Cs41 vs Cs2 but the exact curves/digitization could not be independently confirmed. | Do not hard-code per-layer multipliers without locating/digitizing the curves; use as a validation hypothesis. |
| AgfaPhoto Vista Plus 200/400 (2010–2018) = Fujicolor C200/Superia 200 & Superia X-TRA 400, 48 µm RMS 4; 2006–2010 = Ferrania | **Reported only; trade table supports eras, specific parent disputed** | fotointern.ch trade table (2016): `AgfaPhoto Vista 100,200 und 400` (2006–2010) = `Solaris FG` (Ferrania); `AgfaPhoto Vista plus 100, 200, 400` (seit 2010) = `Fujicolor Superia` (Fujifilm). It does not name a specific Fuji stock. Community reports name Fuji C200/Superia 200 for Vista Plus 200 and Superia X-TRA 400 (or Superia 400) for Vista Plus 400; no official Fuji/Lupus statement; some sources say Fuji supply started earlier (~2005/2013). | Record edition ambiguity. Current Agfa Vista 200/400 entries use Agfa Optima II class RMS 4.5, which fits neither later edition; a later-edition value RMS 4.0 should be `derived_trade_rebrand` with an explicit caveat, or leave + document. |
| Agfa CT Precisa 100 = RMS 10 | **Verified for original Leverkusen (2002)** | Our data note explicitly targets original Agfa-Gevaert Leverkusen F-AF-E5 (10/2002), RMS 10 at visual diffuse D=1.0. fotointern table: AgfaPhoto CTprecisa 100 2006–2010 = AgfaPhoto, since 2010 = Fujichrome Sensia 100. | No change; our note already says later AgfaPhoto-era rolls came from other manufacturers. |
| Kodak Ektachrome 100D (5294) has RGB 48 µm granularity curves; could proxy E100 | **Curves verified; equivalence strong hints, not official** | Kodak H-1-5294 (March 2026, 4 pages) page 3: `rms Granularity` section plots RGB granularity vs density (curves only cover roughly D≈1.4–3.4) plus sensitometric, spectral sensitivity and dye curves. E100 E-4000 (Aug 2018) gives only scalar RMS 8 at gross diffuse visual D=1.0, 48 µm. Community and a quoted Kodak contact say E100 and 5294 are the same or nearly identical emulsion for processing; Kodak does not explicitly state identity; formats/edge markings differ. | 5294 curves cannot replace E100's D=1.0 scalar anchor (curves start ~1.4); usable as a labelled sibling proxy for density-dependent shape above ~1.4 if digitized/validated. |
| spektrafilm profiles usable under CC BY-SA + no-resale preamble; 7 matching stocks | **Partly right; undercounts stock matches; licence needs isolation** | Repo README: code GPL-3.0; JSON profiles CC BY-SA 4.0; LUTs custom no-resale. `SPEKTRAFILM_LICENSE.txt` applies CC BY-SA 4.0 to profiles/LUTs with attribution/share-alike preamble; no-resale is a LUT ask, not the profile licence. Profile files exist for **15 of our stocks** (17 profiles incl. Portra 800 Push 1/2): Kodak Ektachrome 100, Ektar 100, Gold 200, Portra 160/400/800 (+push profiles), UltraMax 400, Vision3 50D/250D/500T; Fujifilm C200, Pro 400H, Xtra 400, Provia 100F, Velvia 100. Each profile has 81-wavelength spectra + 256-point density curves. | Not a clean drop-in for the CC BY-NC-SA 4.0 repo (BY-SA share-alike + attribution must follow profile data). Prefer digitizing the primary manufacturer PDFs (available for most); or isolate any spektrafilm-derived data with its own licence/attribution after confirming compatibility. |
| Bernhard W. Schmidt study: 6 films × 6 developers, visual structure size | **Verified page content; numbers are only in plots** | `bernhard-w-schmidt.de/en/grainresults`: 36 film-developer combinations, Fig. 1 RMS granularity, Fig. 2 RMS vs apparent structure size. Text confirms T-Max 400 varies RMS ~1.5–2× across developers while structure size is nearly constant; Tri-X/Delta 400 grow structure size in Rodinal. Values embedded in images. | Digitize Fig. 1/2 or per-film detail pages before extending `developer_rms.json` (adds FX-39 II, Wehner/Jobo Alpha, SPUR SD2525) and adding structure-size context. |
| CineStill TIR halation ring ~221–227 µm (not 120 µm) | **Physics verified; interpretation caveat** | `r_c = 2t·tan(asin(1/n))`: t=122–127 µm, n=1.49–1.50 → 218–230 µm (report's 220.9–227.2 combination range). OffWhite independently states ~0.24 mm for 0.13 mm base. Our `halation.rs` uses `radius_um=120` as a blur scale (core σ≈0.42×, spread σ≈1.6×), not a hard cutoff, so it is not directly contradicted. | No calibrated public PSF exists; keep 120 µm labelled derived. Record TIR bound as theoretical constraint only. |
| Aerocolor IV AS-2652 push table (Push 0–4; C-41 times 3:15/3:45/4:15/4:45/5:15; contrast 0.63/0.70/0.78/0.84/0.90; ISO A 80/90/100/110/125) | **Verified (primary PDF)** | Kodak AS-2652 p. 4 table confirms all times, contrasts and ISO A equivalents; p. 2 RMS table confirms 8.5 (3:15), 13 (4:15), 15.5 (5:15) at 48 µm net green D=1.0. | Series is exhaustive as reported; add the intermediate times/contrast/ISO A metadata, keep RMS null for Push 1/3. |
| Agfa Aviphot X100 PE1 push: EI 100 (3:15) → EI 160 (5:20); RMS 6 at 3:17 | **Verified (primary PDF)** | Agfa Aviphot X100 technical data p. 2: ISO 100/21 at 3:15, ISO 160/23 at 5:20 in AP 70 at 37.8 °C; push processing explicitly supported; RMS 6 at diffuse visual D=1.0, 48 µm, 3:17; notes "slight increase in grain when pushed to its limit". | Can add ISO/speed/push metadata; no RMS value for 160 exists. |
| Fujichrome Provia 400F push/pull −1/2 stop (EI 280) to +3 (EI 3200), up to +3.5 (EI 4800) | **Verified (primary/secondary)** | Fuji AF3-066E and Professional Data Guide: RHP III push/pull degrees −1/2, N, +1/2, +1, +2, +3, +3.5 at first-developer times 5, 6, 7, 8, 11, 14, 15:30 min; EI 280, 400, 560, 800, 1600, 3200, 4800. | Safe to add push data. |
| Fuji Acros 100 push EI 80–200 (D-76/Perceptol) | **Partially verified; edition matters** | Original Neopan 100 Acros datasheet AF3-095E: RMS 7, Microfine, D-76 table has EI 100 (8.5 min at 20 °C) and EI 200 (12 min); HC-110 row includes EI 80. Fuji B&W Data Guide (likely Acros II-era) lists EI 80–200 with D-76 7.25/10 min (Acros II AF3-0258E per report). | Our catalogue entry is original Acros: do not import Acros II times; push range EI 80–200 is plausible but add with edition-specific source note. |
| Kodak ECN-2 push/pull times: Pull 1 2:30, Normal 3:00, Push 1 3:40, Push 2 4:40 at 41.1 °C; Push 2 grain increase up to 10–12 units; layer contrast mismatch (cyan>magenta>>yellow) | **Verified (official Kodak page)** | <https://www.kodak.com/en/motion/page/push-pull-processing/> states all times at 106 °F (41.1 °C), push increases granularity for all films, push+underexposure additive 10–12 units, contrast build-up largest in bottom cyan/magenta layers, least in top yellow, Push 1/2 true speed gain less than 1/3 and ~1/2 stop. | Good context for why generic push formula underpredicts contrasty pushes; ECN-2 times are class-level (older 5293/5247 data), not stock-specific Vision3 measurements. |
| Kodak PICS 1998 weights r=0.2368, g=0.6579, b=0.1053; blue 2× print noise | **Verified (primary paper)** | PICS 1998 paper "A Color Grain Ruler for the Measurement of Print Graininess" (Kane & Cookingham) gives Eq. 2 with these weights and states blue-channel std dev is twice red/green for typical colour negative prints. | Real, but specifically RA-4 print visual granularity at D_v=0.8, 20 µm pitch image simulation; not raw scanned negative covariance. Keep print-only; Eq. 4 extraction ambiguous. |
| Kodak Portra 400 has no push table in E-4050 | **Verified** | Downloaded E-4050 (4 pages): only PGI table and normal curves, no push/pull data. | Our data has no push/EI for Portra 400; correct. |
| Agfapan APX 400 RMS 14 (not 11) | **Verified (primary PDF)** | apx400s.pdf: `RMS (x 1000): 14.0 (REFINAL, 6 min, 20 °C)`; 11 belongs to Scala 200x. | Existing value 14 is correct. |
| 7 slide stocks unnamed; per-stock matrix covers 50 named + 7 slots | **Report input limitation** | Report says the prompt's per-stock table placeholder was unexpanded. Our library has all 12 slides named; candidate supplement covers E100/100D, E100G/GX, Provia 100F, Velvia 50, Velvia 100/100F, Astia 100F, Provia 400X, not Ektachrome E200. | Map candidate rows to our actual slide names manually; do not assume E200 is covered. |
| Remaining spatial statistics, RGB noise covariance, pushed RMS, per-roll spread, halation PSF, 9 B&W developer fits | **Confirmed absent publicly** | Report found no public 4000 dpi flat-field corpus beyond grainifier, no 3×3 RGB noise covariance for the 36 uncovered colour stocks, no pushed RMS beyond Aerocolor IV, no roll-spread beyond HP5/BwXX, no calibrated CineStill PSF. | Keep current fallbacks/confidence labels; `DATA_REQUIREMENTS.md` gap list stands. |

### Additional details uncovered in the deeper pass

- **Vision3 anti-halation layers:** Kodak H-1-5219 (March 2026) now states an anti-halation undercoat (AHU) replaces the traditional rem-jet backing on 500T; 250D H-1-5207 (March 2026 AHU revision) likewise. H-1-5203 (50D) still says acetate base with rem-jet backing. So the report's "50D/250D/500T carry rem-jet" is outdated for 250D/500T; the no-halation conclusion is unchanged (all have an anti-halation layer; CineStill removes/omits it).
- **CineStill 400D/base:** CineStill 50D/800T use proprietary "premoval" of rem-jet/anti-halation from Kodak Vision3 emulsions; 400D is a distinct still film manufactured without rem-jet and never had it. Keep 400D halation enabled (soft) because CineStill says halation can occur at overexposed highlights, but describe it as a still emulsion without anti-halation/rem-jet, not "layer removed".
- **Agfa CT Precisa 100:** Report's RMS 10 applies to original Leverkusen F-AF-E5 (our data's stated edition). Later AgfaPhoto-era (2010+) CTprecisa 100 is listed by fotointern as Fujichrome Sensia 100; not our entry.
- **spektrafilm profile matches (15 stocks):** Kodak Ektachrome 100, Ektar 100, Gold 200, Portra 160, Portra 400, Portra 800 (+ `_push1` / `_push2` profiles), UltraMax 400, Vision3 50D, Vision3 250D, Vision3 500T; Fujifilm C200, Pro 400H, Xtra 400, Provia 100F, Velvia 100. (Report only listed 7.) Each JSON has `metadata.license` CC BY-SA 4.0 with attribution/share-alike terms.
- **Ektachrome 5294 granularity curves:** visually confirmed on PDF page 3 — three RGB curves on a density axis, plotting `Granularity Sigma D` vs density, spanning roughly D≈1.4–3.4, 48 µm aperture, tungsten filtered to 5500 K, E-6. The E100 E-4000 sheet only gives scalar RMS 8 at gross D=1.0.
- **Schmidt developer list:** report names FX-39 II, Wehner/Jobo Alpha, SPUR SD2525 in addition to D-76, XTOL, Rodinal. Page confirms 36 combinations but values remain in Fig. 1/2 images.
- **Report reliability:** One demonstrably false primary-value claim (Pro 800Z = 7) plus an internally inconsistent Agfa Vista 400 parent attribution and an undercount of spektrafilm matches; many matrix cells just restate existing v1.3.2 coverage. Treat numeric values as leads, not imports.

### Other apps / projects checked for missing data (search pass 2026-12-24)

- **Fotufilm engine** (`https://github.com/DhaliwalX/fotufilm-engine`, 257★, updated 2026-12-24; code Apache-2.0, 49 stock profiles CC BY-SA 4.0 with attribution to Fotufilm/MUAStudio):
  - 49 stock JSONs under `Sources/FotufilmCore/Stocks/`, about 25 overlapping our 57 (e.g. acros100, aerocolor2460, astia100f, c200, cinestill400d, cinestill800t, delta3200, doublex5222, ektachromee100, ektar100, fp4plus125, gold200, hp5plus400, portra400, pro400h, provia100f, superia200/400, tmax100, trix400, ultramax400, velvia50, vision250d/500t, phoenix200). Each contains digitized characteristic curves (81-wavelength spectral sensitivity, dye density, density curves), development condition sets, and modelled grain/halation/layered-transport parameters.
  - `docs/film-grain.md`: crystal population/dye-cloud model is anchored to datasheet RMS through the 48 µm aperture but explicitly says crystal/cloud parameters (Jarvis 1.45 µm cloud decay, sublayer shares, silver grain rim etc.) are generic assumptions, not stock measurements; many values are "estimated". It is a modelled grain engine, **not** measured grain-size/clustering/NPS/covariance data. Its `crystalGrainPopulation`, `grainStrength`, `grainDensityProfile` could serve as a comparison model, not as measured ground truth.
  - `docs/layered-transport.md`: all included halation/layered-transport constructions are **inferred**; "No included commercial film is relabeled as measured layered transport." CineStill 800T and 400D use VISION3 500T/250D constructions without the absorber and return ~27% of direct red exposure; 400D uses VISION3 250D dye partition as an explicit rendering proxy. Not empirical PSFs, but useful as an independent physical-halation implementation to compare against our 120 µm model.
  - `development.conditions` include push/pull curve sets for e.g. Portra 400 (Push 1/2 marked `transferred` from E-4040/E-4035 etc., since E-4050 has no push data), CineStill 800T (Push 1/2 `estimated`), HP5 Plus (Push 1/2 `estimated`), Acros 100 II (`measured` from AF3-0258E). Useful for cross-checking our push data and as digitized curve reference, but not official measurements for the `estimated`/`transferred` cases.
  - Licence: profiles are CC BY-SA 4.0 (attribution Fotufilm, https://fotufilm.com, MUAStudio Inc., changes noted). That share-alike term has the same integration caveat as spektrafilm for our CC BY-NC-SA repo; safer as a cross-check or re-derive from the same primary datasheets.
- **Noahhaasis/Negs** (`https://github.com/noahhaasis/negs`, 197★, Rust port of spektrafilm): has `data/profile-sources/` with extracted CSV traces (density curves, log sensitivity, dye density, densitometer responsivity) for Kodak/Fuji/Agfa families, `data/presets/grain.toml` and `couplers.toml`, plus `research/fotufilm/*` and `research/spektralab/NOTES.md`. Derived from spektrafilm/Fotufilm/datasheets (GPL-3.0 + CC BY-SA 4.0), not independent measurements, but useful provenance/extraction references and a grain-parameter cross-check.
- **ComfyUI-Darkroom** (`https://github.com/jeremieLouvaert/ComfyUI-Darkroom`, 144★, MIT): 161 film stocks, `data/c1_film_luts.npz` "real Capture One curve data", ~30 spectral neg×print LUTs, procedural grain/halation/damage. Tone/LUT data only (no per-stock measured spatial/noise statistics); Capture One-derived provenance needs checking if reuse is considered.
- **graineo** (`https://github.com/graineo/graineo`, GPL-3.0): Rust photo editor/Film Lab whose README says film/paper simulation is built with spektrafilm from film dye densities; no independent dataset.
- **RC014/FilmLab** (`https://github.com/RC014/FilmLab`, Python): `filmlab/stocks.py` explicitly states its stocks are generic emulsion-family models ("not copies of any specific commercial product"); values are synthetic, not usable as stock data.
- **nissmar/FilmNoise**: only a few generic grain images (`film_grains/bernouilli.jpg`, `our_noise.jpg`, `white.jpg`), no per-stock data.
- **grainifier** repo: still only the same 5 profile files (`hp5-plus-ei1600-1pass.json`, `hp5-plus-ei1600.json`, `bwxx-1pass.json`, `bwxx.json`, `bwxx-push2.json`); no new profiles beyond what we already use.
- **DhaliwalX/gold200-dataset** (`CC BY-SA 4.0`, 555 MB): three Kodak Gold 200 scenes scanned with RM120 RGB LEDs + matching Sony A7C II RAWs + clear-base scans; not a uniform step-wedge/flat-field corpus for NPS/RGB covariance, but could be a colour/density cross-check dataset.
- **Zenodo/OSF/GitHub searches** for film granularity, film grain power spectrum, raw film scan datasets, NPS/covariance: no relevant per-stock film-grain datasets found; mostly thin-film materials science or synthetic ML grain generators. Confirms the report's negative findings.

Additional second-pass sources checked are tabulated in section 6 of [Independent cross-checks](#independent-cross-checks) (Yuuichu primary-vector traces, grainifier Zenodo frame-statistics dataset, FotoFieber Lightcraft scan corpus, and others). None supplies new measured per-stock grain statistics.

**Novel options suggested by these finds:** (1) use Fotufilm/Negs/spektrafilm pre-digitized curves as an independent cross-check against our own digitizations of primary PDFs; (2) compare our halation response against Fotufilm's inferred layered-transport return for CineStill 800T/400D (27% red return; parent construction); (3) extend push-curve checks using Fotufilm's condition sets while keeping our confidence labels (transferred/estimated vs measured); (4) inspect Gold 200 dataset for density/colour behavior, not grain statistics.

### Suggested follow-ups

1. **Fix documentation/data caveats now:** CineStill 400D description and `anti_halation` note in `tools/build_grain_data.py` / `tools/SOURCES.md`; mention CineStill FAQ/help; keep VISION3 250D H-1 proxy labelled. Regenerate data with the normal build.
2. **Primary-verified push/EI metadata to import (after deciding schema):** CineStill 800T official push table; CineStill 50D normal EI 12–100 + +2/EI 200 example; Provia 400F −0.5..+3.5 stops (EI 280–4800, first-developer times); Aviphot X100 ISO 100→160 (3:15/5:20); Aerocolor IV 5-step table (times/contrast/ISO A, RMS null for steps 1/3); ECN-2 push/pull times as class context; Acros 100 edition-specific push notes. Keep exposure-only latitude separate from push latitude.
3. **Digitize curves:** Ektachrome 100D 5294 RGB granularity (for E100 above D≈1.4 as sibling proxy), Portra 800 Push 1/2 characteristic curves (E-4040 p. 4 confirmed they exist), and the other colour-negative/slide characteristic/spectral curves. Keep mean-density curves separate from noise covariance.
4. **Agfa Vista edition decision:** decide whether catalogue "Agfa Vista 200/400" means 2006–2010 Ferrania Solaris or 2010+ Fuji OEM; document and label `derived_trade_rebrand` if using RMS 4.0.
5. **Schmidt 6-developer expansion:** digitize Fig. 1/2 (or per-film pages) and add only after validating image readings; structure-size behavior could inform future spatial model but not as a direct grain-size measurement.
6. **Halation:** keep 120 µm derived; record TIR bound ~221–227 µm as a theoretical constraint; consider future validation with real PSF data only.
7. **Spektrafilm:** avoid copying profiles into the CC BY-NC-SA repo unless licence compatibility is resolved; deriving independently from manufacturer PDFs is cleaner. If used, keep attribution and CC BY-SA notice on any derived profile data.

### Sources checked (with URLs)

- Fujifilm AF3-207U Professional Data Guide: <https://asset.fujifilm.com/www/us/files/2020-03/3ab271f46f8d71c7e4c91bcedb7de050/ProfessionalFilmDataGuide.pdf> — Pro 800Z RMS 5 (PDF p. 31), Superia X-TRA 800 RMS 5 (p. 68).
- CineStill 400D: help article <https://help.cinestillfilm.com/hc/en-us/articles/5077764900877-What-film-is-400D-based-on>; FAQ <https://cinestillfilm.com/pages/frequently-asked-questions>; product <https://cinestillfilm.com/products/a-new-color-film-400dynamic>; launch <https://cinestillfilm.com/blogs/news/more-color-film-introducing-cinestill-400dynamic>.
- CineStill 800T push: <https://help.cinestillfilm.com/hc/en-us/articles/360028874892-When-should-I-push-CineStill-800Tungsten>; product page <https://cinestillfilm.com/products/800tungsten-c41-36exp-35mm-high-speed-color-negative-135>.
- CineStill 50D: product <https://cinestillfilm.com/products/50daylight-36exp-135-fine-grain-color-film-35mm-roll>; blog <https://cinestillfilm.com/blogs/news/go-slow-cinestill-50d-the-most-underrated-film-on-earth>; Dev Days <https://cinestill.film/blogs/news/cinestill-dev-days-part-3-5-30pm-pst-on-instagram-live-friday-april-3rd>.
- CineStill Cs2/C-41 vs ECN-2: <https://cinestillfilm.com/products/cs2-cine-simplified-ecn-2-bath-kit-low-contrast-motion-picture-color-negatives-for-ecp-scanning>; help <https://help.cinestillfilm.com/hc/en-us/articles/360028874172-Is-C-41-or-ECN-2-process-better-for-CineStill-color-film>; instructions <https://www.digitaltruth.com/products/cinestill_tech/Cs2_Instructions.pdf>.
- CineStill 50D/800T premoval: <https://help.cinestillfilm.com/hc/en-us/articles/360025781571-Is-the-Cs41-kit-for-C-41-or-ECN-2-processing>; primer <https://cinestillfilm.com/blogs/news/cinestill-film-stock-primer>.
- OffWhite Color CineStill 800T article: <https://offwhitecolor.com/blogs/insights/cinestill-800t-look-halation-film-emulation>.
- Kodak Ektachrome 100D 5294/7294 H-1-5294: <https://www.kodak.com/content/products-brochures/motion-picture/KODAK-EKTACHROME-100D-5294-7294-technical-information.pdf> (page 3 curves rendered & inspected); Ektachrome E100 E-4000: <https://business.kodakmoments.com/sites/default/files/files/products/e4000_ektachrome_100.pdf>.
- Kodak Aerocolor IV 2460 AS-2652: <https://www.kodak.com/content/pdfs/amc/KODAK-AEROCOLOR-IV-Negative-Film-2460-datasheet-en.pdf> (p. 2 RMS, p. 4 push table).
- Agfa Aviphot Color X100 PE1: <http://www.agfa.com/docs/sp/aerial/aviphot_x100_2004-06-15_en.pdf> (p. 2).
- Kodak ECN-2 Push/Pull page: <https://www.kodak.com/en/motion/page/push-pull-processing/>.
- Provia 400F AF3-066E: <https://125px.com/docs/film/fuji/PROVIA400FAF3-066E_1.pdf>; Fuji Professional Data Guide 2003 push/pull table: <http://www.tmax100.com/photo/pdf/dataguide.pdf>; filmcolors copy <https://filmcolors.org/wp-content/uploads/2025/12/Fujichrome-Provia-400F-Professional-RHP-III_AF3-066E.pdf>.
- Fuji B&W Data Guide: <https://www.bw-reeltime.com/tech/fuji-FilmNBDataGuide.pdf>; original Acros datasheet: <https://125px.com/docs/film/fuji/NeopanAcros100.pdf>.
- Kodak Portra 400 E-4050: <https://business.kodakmoments.com/sites/default/files/files/resources/e4050_portra_400.pdf>; Portra 800 E-4040: <https://business.kodakmoments.com/sites/default/files/files/products/e4040_portra_800.pdf>; Ektar E-4046 2025: <https://www.kodakprofessional.com/sites/default/files/2025-07/e4046.pdf>.
- Kodak H-1-5219 (March 2026): <https://www.kodak.com/content/products-brochures/motion-picture/KODAK-VISION3-5219-7219-technical-information.pdf>; H-1-5203: <https://www.kodak.com/content/products-brochures/Film/VISION3_50D_5203_TI-2657_Technical-Data_EN.pdf>.
- Kodak H-1-5222 Double-X: <https://www.kodak.com/content/products-brochures/Film/DOUBLEX-Technical-Data-EN.pdf> (RMS 14, 48 µm, D-96 21 °C, resolving power 32/100, reciprocity 1/10,000–1 s).
- Agfapan APX 400 datasheet: <http://babardestcyr.free.fr/apx400s.pdf> (RMS 14 Refinal).
- Kodak PICS 1998 "A Color Grain Ruler for the Measurement of Print Graininess": <https://www.imaging.org/common/uploaded%20files/pdfs/Papers/1998/PICS-0-43/628.pdf>.
- fotointern trade table (2016): <https://www.fotointern.ch/wp-uploads/2016/03/Tabelle_Hausmarkenfilm_200316.pdf> — Vista eras (2006–2010 Ferrania Solaris FG; since 2010 Fujicolor Superia); CTprecisa 100 since 2010 Fujichrome Sensia 100.
- Agfa Vista community sources: Emulsive <https://emulsive.org/reviews/film-reviews/agfa-film-reviews/filmswap-review-02-agfa-vista-plus-200-colin-wilson>; Kosmo Foto <https://kosmofoto.com/2017/05/superia-fujifilm-200-discontinued-film-photography>; The Grain Archive <https://thegrainarchive.com/films/agfa-vista-200>, <https://thegrainarchive.com/films/agfa-vista-400>; DPReview <https://www.dpreview.com/news/9101122401/report-agfa-vista-film-out-of-production-stock-drying-up-world-wide>.
- spektrafilm: <https://github.com/andreavolpato/spektrafilm>; licence <https://github.com/andreavolpato/spektrafilm/blob/main/SPEKTRAFILM_LICENSE.txt>; profile directory <https://github.com/andreavolpato/spektrafilm/tree/main/src/spektrafilm/data/profiles>.
- Bernhard W. Schmidt results page: <https://www.bernhard-w-schmidt.de/en/grainresults>.
- Ektachrome E100 / 100D 5294 equivalence hints: Photrio thread <https://www.photrio.com/forum/threads/kodak-100d-vs-e100.200765/>; Kodak does not explicitly state identity.


## Independent cross-checks

**External data cross-checks and novel tests (2026-12-24)**

This memo records what we could actually test with the external film-simulation
projects and datasets found during the missing-data search, plus a second search
pass. It follows [Report verification](#report-verification) and does not add
any third-party profile data to the repository.

**Short result:** the external projects are useful as independent cross-checks
of digitized curves and as a second implementation for sanity-checking push and
halation behaviour. None supplies an independent measurement of grain-size
distribution, clustering/correlation length, density-binned spatial noise
spectra, RGB noise covariance, pushed-RMS curves for other stocks, per-roll
spread, or a measured halation point-spread function. One concrete data problem
was found and fixed (the UltraMax 400 C-41 curve was from the 2007 E-7019
edition, not the 2016 E-7023 edition), and a few official EI ranges were added.

External assets were downloaded to
`C:\Users\panag\AppData\Local\Temp\opencode\fgp-verify\` for analysis; they are
not committed to the repository.

---

### 1. Curve cross-validation

#### Method

The repository stores four kinds of curve data:

- `c41_response.json`: RGB characteristic curve guides for six Kodak C-41
  stocks, extracted from vector paths in the primary PDFs (`tools/extract_c41.py`).
- `tools/extracted/manual_curves.json`: visually read curves for Vision3 50D,
  Vision3 500T and T-Max 100 (reference only; not used by the grain renderer).
- `grain_data.json` / `measured_profiles.json`: Vision3 H-1 granularity curves
  and calculated dye-response tables.
- No Fuji characteristic curves are stored in the repository, and no Fuji curve
  is consumed by the renderer.

For each comparison, curves were converted to net density (subtract the first
sample/minimum of each channel for negatives, or the minimum for the reversal
references), then allowed one free horizontal log-exposure shift to remove the
different exposure-axis origins used by each project. RMSE and maximum residual
are in Status M density units over the overlapping log-exposure range. Shifts
are reported in log E (1 stop = 0.301 log E); they are not errors.

The three external sources used were:

- **Fotufilm** (`DhaliwalX/fotufilm-engine`, profiles CC BY-SA 4.0). Its stock
  JSONs contain sampled characteristic curves and development-condition sets.
- **Negs** (`noahhaasis/negs`, GPL-3.0 code with spektrafilm CC BY-SA 4.0
  profiles). `data/profiles/*.json` stores `density_curves` on a 256-point log
  exposure grid net of base.
- **Yuuichu/film-scan-calibration** (`github.com/Yuuichu/film-scan-calibration`,
  code MIT, `data/` CC BY 4.0). Its curve JSONs are independently digitized from
  embedded PDF path geometry with published axis/gridline calibration audits.
  This is the closest independent check of our own vector extraction.

#### Kodak C-41 curves (our `c41_response.json` vs external)

| Stock | Our PDF edition | vs Yuuichu primary vector (RMSE / max, shift) | vs Fotufilm (RMSE / max, shift) | vs Negs (RMSE / max, shift) |
|---|---|---|---|---|
| Kodak Ektar 100 | E-4046 (2016) | 0.0014 / 0.0041 D, -1.018 | 0.0559 / 0.1270 D, -0.184 | 0.0494 / 0.1290 D, -0.096 |
| Kodak Gold 200 | E-7022 (2016) | 0.0006 / 0.0022 D, -1.086 | 0.0292 / 0.0829 D, +0.033 | 0.0529 / 0.1622 D, -0.011 |
| Kodak UltraMax 400 (after update) | E-7023 (2016) | 0.0007 / 0.0014 D, -1.548 | 0.0306 / 0.0861 D, -0.129 | 0.0509 / 0.1295 D, -0.116 |
| Kodak Portra 160 | E-4051 (2016) | 0.0040 / 0.0088 D, -1.032 | no profile | 0.0521 / 0.1284 D, -0.067 |
| Kodak Portra 400 | E-4050 (2016) | 0.0008 / 0.0019 D, -1.572 | 0.0394 / 0.0848 D, -0.141 | 0.0465 / 0.1407 D, -0.099 |
| Kodak Portra 800 | E-4040 (2016) | 0.0045 / 0.0061 D, -1.862 | no profile | 0.0614 / 0.1690 D, -0.259 |

**Findings**

- For the five stocks whose source edition matched Yuuichu's, our vector
  extraction and Yuuichu's independent vector extraction agree to **0.0006-0.0045
  D RMSE** (maximum 0.009 D) after only a constant exposure-axis shift. This is
  strong confirmation that our curve digitizations are faithful to the primary
  chart geometry, not merely "close enough".
- **UltraMax 400 had a real edition mismatch.** Our old entry used E-7019
  (February 2007), while Yuuichu used E-7023 (February 2016). The old curve
  differed by RMSE 0.084 D (max 0.168 D). We downloaded the E-7023 PDF
  (`E7023_max_400-2016.pdf`), re-extracted the three vector paths with
  `tools/extract_c41.py`, and replaced the curve. The new extraction matches
  Yuuichu to 0.0007 D and also improves agreement with Fotufilm/Negs (RMSE
  0.031/0.051 D).
- Fotufilm and Negs are digitizations/fits of the same datasheets, not
  independent measurements, and their residuals against our primary-vector
  curves are larger and channel-dependent (RMSE 0.03-0.06 D, max 0.08-0.17 D).
  They are reasonable secondary cross-checks but should not replace the
  primary PDF extraction.

#### Fuji curves

The repository stores no Fuji characteristic curves, so there was nothing of
"ours" to validate directly. Instead we checked the external Fuji curves against
Yuuichu's independent primary-vector traces and against each other.

| Stock | Primary source | Fotufilm vs primary (RMSE / max) | Negs vs primary (RMSE / max) |
|---|---|---|---|
| Fuji Pro 400H | Fuji AF3-176E vector | 0.0660 / 0.1781 D | 0.0979 / 0.2730 D |
| Fuji Provia 100F | Fuji AF3-036E vector | 0.0029 / 0.0228 D | 0.4978 / 1.1725 D |
| Fuji Velvia 50 | Fuji AF3-0221E2 vector | 0.0328 / 0.1644 D | 0.0637 / 0.2105 D |

Fuji negative external-to-external checks (net curves, common log-exposure
grid) were also inconsistent: C200 RMSE 0.262 D (max 0.546), Pro 400H RMSE
0.326 D (max 1.007), Superia X-TRA 400 RMSE 0.245 D (max 0.641). **Superia 200
was identical to 0.0001 D at zero shift**, indicating a shared source/lineage
rather than independent agreement.

**Findings**

- Fotufilm's Provia 100F curve is essentially identical to the primary vector
  trace after alignment (0.003 D RMSE), while the Negs/spektrafilm Provia 100F
  density curve differs strongly (0.50 D RMSE, 1.17 D max). The Negs/spektrafilm
  curve appears smoothed/fit differently and should not be treated as a primary
  digitization for that stock.
- Fotufilm's Velvia 50 curve agrees reasonably with primary (0.033 D); Pro 400H
  is fair (0.066 D); Negs' Pro 400H/Velvia 50 are moderately close (0.06-0.10 D)
  but not as close as a direct vector trace.
- The Superia 200 and Astia 100F near-exact matches confirm that some external
  profiles share lineage. Agreement between two external projects therefore
  does **not** prove independent accuracy.
- If Fuji characteristic curves are ever added to FilmGrainPro, the clean path
  is to vector-extract the Fuji PDFs directly (as Yuuichu did), not to import
  the CC BY-SA profiles from Fotufilm/spektrafilm. Fuji curves would only
  affect tone/slope modelling, not the missing spatial grain statistics.

#### Vision3 and T-Max 100

| Curve | Comparison | Result |
|---|---|---|
| Vision3 50D manual 9-point curve | vs Yuuichu raster-traced H-1-5203 figure (8 overlapping points, net, aligned) | RMSE 0.087 D, max 0.199 D; consistent with a coarse visual read of a chart (README quotes roughly ±0.05 D per point) |
| Vision3 500T manual 9-point curve | vs Fotufilm Vision3 500T profile (net, aligned) | RMSE 0.194 D, max 0.392 D |
| Vision3 500T manual | vs Negs Vision3 500T (net, aligned) | RMSE 0.290 D, max 0.513 D |
| Vision3 250D | no stored characteristic curve; Fotufilm vs Negs net curves | RMSE 0.124 D, max 0.359 D |
| Vision3 H-1 granularity curves | no comparable curve field in Fotufilm/Negs; not testable | no change |

The Vision3 500T profile provenance in Fotufilm says "rendering parameters and
spectral samples only" and its curves are fitted/modelled, so the larger
difference is not automatically evidence that our visual read is worse. The
manual Vision3 500T curve is a coarse 9-point reference and is not consumed by
the grain renderer; the Vision3 50D agreement (0.087 D) is reasonable for that
format. Vision3 250D has no stored characteristic curve, and the two external
datasets disagree moderately on it.

**T-Max 100 manual curve caveat:** the stored manual points use x values 4.0 to
1.0 while the primary F-4016 page-8 chart actually runs from -4.0 to +1.0
(the negative signs are easy to miss; `x_axis` text in `manual_curves.json`
also omits them). The stored T-Max curve is reference-only, not used by the
renderer, but its x coordinates should be treated as approximate/uncorrected
until re-digitized. This is a documentation/data-quality caveat, not a model
input error.

---

### 2. Halation: our model vs Fotufilm inferred layered transport

#### What was compared

Fotufilm's `docs/layered-transport.md` describes an **inferred** optical
construction, not a measured PSF. For CineStill 800T and 400D, its
`LayeredTransport` is the VISION3 parent construction with the absorber removed
(`cinestill800t-parent-without-backing-v1` /
`cinestill400d-parent-without-backing-v1`). We ported the Swift
`LayeredTransportSolver.solve` algorithm to Python and ran it on both profiles
to obtain the actual radial returned-light kernel and captured ratios. The
solver's red captured ratio reproduces the profile's `returnedToDirect` value
(0.270843) to machine precision, confirming the port.

Our halation model is in Rust (`src-tauri/src/simulation/halation.rs` for the
Layered path and the `Glow` path in `simulation.rs` for the legacy path). For a
bright point source at default settings, its layered red scatter kernel is a
two-Gaussian sum: 28% with sigma 50.4 µm and 72% with sigma 192 µm (derived from
`radius_um = 120`), with total returned red gain 0.205 for strong (800T) and
0.085 for soft (400D). Its green/blue returns are 0.18 and 0.038 of red
respectively. The legacy `Glow` path uses 73.5% sigma 120 µm + 26.5% sigma
336 µm, with total red returns 0.258 (strong) / 0.102 (soft).

#### Results

| Quantity | Fotufilm layered transport (800T / 400D red) | Our layered model, strong (800T) | Our layered model, soft (400D) | Our legacy Glow, strong / soft |
|---|---|---|---|---|
| Total returned red / direct red | 0.2708 | 0.205 | 0.085 | 0.258 / 0.102 |
| Total returned green / direct green | 0.00914 (800T), 0.01552 (400D) | 0.0369 (0.18 × red gain) | 0.0153 | ~0.044 / ~0.017 (approx.) |
| Total returned blue / direct blue | 8.5e-6 (800T), 1.32e-5 (400D) | 0.00779 (0.038 × red gain) | 0.00323 | ~0.0066 / ~0.0026 (approx.) |
| Radial 10% / 50% / 90% quantiles (µm) | 252 / 372 / 905 | 42 / 165 / 382 | same shape, lower gain | 63 / 171 / 470 |
| Radius enclosing 95% (µm) | 1175 | 444 | 444 | 613 |
| Mean radius (µm) / RMS radius (µm) | 499 / 618 | 191 / 234 | 191 / 234 | 222 / 285 |
| Fraction within 250 µm | <10% | 69% | 69% | 72% |

The Fotufilm 800T and 400D red kernels are identical (same construction); only
their green/blue ratios differ. The Fotufilm kernel is ring-like (10th
percentile radius 252 µm, peak histogram bin around 280 µm, long tail beyond
1 mm), because it comes from total-internal-reflection rays at the film/air
interface. Our model is a central Gaussian bloom with most energy inside 250 µm
and essentially no energy beyond 1 mm.

#### Findings

- **Total red amount:** for 800T our Layered model returns 20.5% vs Fotufilm's
  inferred 27.1% (about 76%); our legacy model returns 25.8%, almost equal to
  Fotufilm's 27.1%. For 400D our Layered soft model returns only 8.5% (31% of
  Fotufilm's 27.1%). In other words, the 800T amplitude is in the same ballpark,
  but the 400D soft setting is much weaker than the inferred construction.
- **Spatial shape:** our 95% radius is 444 µm vs Fotufilm's 1175 µm; our median
  radius is 165 µm vs 372 µm. Our model has no TIR ring and far too little
  long-range tail if the inferred construction is directionally right. The
  120 µm radius is a blur-scale parameter, not the ring radius from thin-film
  geometry (the TIR geometry estimate is ~220-230 µm for typical 122-127 µm
  base, recorded in the verification memo).
- **Colour:** our Layered channel ratios are R:G:B = 1:0.18:0.038, much less
  red-selective than Fotufilm's layered ratios (800T R:G:B = 1:0.034:0.00003;
  400D = 1:0.057:0.00005). Our halo is therefore more orange/broadband than the
  inferred red-only TIR ring.
- **Important context:** Fotufilm's own **legacy** halation strength for
  CineStill 800T is only 3% red (`halationStrength` [0.03, 0.001, ...]), not
  27%. Our model is much closer to Fotufilm's experimental layered-transport
  result than to its default legacy halation. Neither is measured, and
  Fotufilm explicitly labels the construction inferred.

**Conclusion:** do not replace our 120 µm model with Fotufilm's inferred
construction. Keep 120 µm labelled derived. The comparison gives a concrete
validation target: if real CineStill scans show a TIR ring around 0.25 mm and a
longer red tail, our current Gaussian mixture under-represents both; if real
scans look more like a compact bloom, the opposite. A measured PSF is still
required.

---

### 3. Push/pull sanity check using Fotufilm condition sets

Fotufilm stores development-condition curve sets for the overlapping stocks.
Each condition carries a `basis`: `measured` (curve digitized from a specific
datasheet condition), `estimated` (generic model/curve), or `transferred`
(copied from another stock). We compared them with our push/EI metadata and
primary datasheets.

#### Status summary

- Where our data already carries official push data, Fotufilm's condition sets
  are neutral to positive sanity checks (same EI direction and approximate
  first-developer times) but are often marked `estimated`.
- Where a stock has **no** official push table in its datasheet, Fotufilm's
  conditions are generally generic C-41/E-6 push times applied to the stock, or
  copied from a sibling stock. They must not be promoted to datasheet values.

| Stock | Fotufilm conditions and basis | Our metadata | Assessment |
|---|---|---|---|
| Kodak Portra 400 | Push 1 EI 800 3:45, Push 2 EI 1600 4:15, `transferred` from Portra 800 | none (E-4050 has no push table; verified) | Do not import as official. Useful only as a clearly labelled derived curve if ever wanted. |
| Kodak Gold 200 / Ektar 100 / UltraMax 400 | Push 1 3:45, Push 2 4:15, `estimated` (same generic C-41 times for all three) | none | Generic industry push times, not stock-specific datasheet data. Keep empty. |
| Fuji C200 / Superia 200 / Superia 400 | Push 1 3:45, Push 2 4:15, `estimated` (same generic C-41 times) | none | Same conclusion. |
| Kodak Vision3 250D / 500T | Pull 1 2:30, Push 1 3:40, Push 2 4:40, `estimated`; Push 2 uses generic ECN-2 times with C-41 curves | none (class fallback) | Kodak's ECN-2 page gives class-level times (2:30/3:40/4:40 at 41.1 °C), not a per-stock EI recommendation. Not imported. |
| CineStill 800T | Push 1 EI 1600 3:45, Push 2 EI 3200 4:15, `estimated` (generic C-41) | official CineStill push table: no-push EI 200-1000; +1 EI 800-2000; +2 EI 1250-3200; +3 EI 1600-3200 | Our official table is stronger and includes +3; keep ours. |
| CineStill 400D | Push 1 EI 800 3:45, Push 2 EI 1600 4:15, `estimated` | derived (CineStill normal EI 200-800, push to 3200) | Consistent direction; keep derived label. |
| CineStill 50D | Pull 1 2:30, Push 1 3:40, Push 2 4:40, `estimated` | derived normal EI 12-100, +2 to EI 200 | Keep derived. |
| Fuji Provia 100F | Push 1 EI 200 8:00 estimated; Push 2 EI 400 11:00 measured | datasheet push EI 100-400 (2 stops) | Aligned. Added official EI range 70-400 (AF3-207U). |
| Fuji Velvia 50 | Push 1 EI 100 8:00 estimated | datasheet push EI 50-100 (+1 stop) | Aligned. Added official useable EI range 35-100. |
| Fuji Astia 100F | Push 1 EI 200 8:00, Push 2 EI 400 11:00 estimated | datasheet EI 100-400 (2 stops) | Aligned. Added official EI range 70-400. |
| Kodak Ektachrome E100 | Push 1 EI 200 8:00 estimated | datasheet EI 100-200 (+1 stop) | Aligned. |
| Kodak Aerocolor IV | Push 2 4:15, Push 4 5:15, `measured` | measured `development_series` (3:15/4:15/5:15 RMS points); now EI range 80-125 | Aligned; consistent with AS-2652. |
| Ilford HP5 Plus | Push 1 EI 800 9:30, Push 2 EI 1600 14:00, `estimated` | official EI range 400-3200 | Direction consistent; keep official range. |
| Ilford FP4 Plus | Pull 1-1/3 EI 50 6:00, Push 2/3 EI 200 9:00, `estimated` | official EI range 50-200 | Consistent. |
| Ilford Delta 3200 | Pull 2 EI 800 7 min, Push 1 EI 6400 12 min, Push 2 EI 12500 16 min, `measured` from 2002 datasheet | derived EI range 1000-6400 | Different edition/development assumptions; not a reason to change current derived range. |
| Kodak Tri-X 400 | Push 2 EI 1600 10 min, Push 3 EI 3200 12 min, `measured` from F-4017 | datasheet EI 400-3200 | Consistent. |
| Kodak T-Max 100 | Push 2 EI 400 7.5 min, `measured` from F-4016 | datasheet EI 100-800 | Consistent. |
| Fuji Acros 100 | Pull 1 4 min, Push 1 EI 200 10 min, `measured` from AF3-0258E (Acros II) | original Acros datasheet EI 80-200 | Edition mismatch: profile is Acros II, our stock is original Acros. Do not import times. |

#### Curve-level check

For the C-41 condition sets, the sampled curve maximum slopes rise by roughly
15-25% at Push 1 and 25-35% at Push 2 relative to the normal curve (for example,
Portra 400 red slope about 0.62 -> 0.78 -> 0.84; CineStill 800T red about 0.47
-> 0.54 -> 0.59). Our generic push response increases grain opacity by
`1 + 0.22e` (+22% at +1 stop, +44% at +2 stops within the modelled latitude).
Both show monotonic push response, but slope/contrast and grain amplitude are
different quantities; this is a directional sanity check, not validation of the
0.22 coefficient.

**Decision:** no push/EI entries were copied from Fotufilm's `estimated` or
`transferred` condition sets. The condition sets are useful as independent
curve references and as a check that our existing official rows agree where
both exist.

---

### 4. Gold 200 real-scan dataset test

#### Dataset and method

`DhaliwalX/gold200-dataset` release v1.0 (555 MB zip, CC BY-SA 4.0) contains
three Kodak Gold 200 frames, each scanned through a SmallRig RM120 light with
one raw ARW exposure per LED (`red` ~625 nm, `green` ~522 nm, `blue` ~455 nm),
plus clear-base raw scans of the same roll and matching Sony A7C II digital
captures of the same three scenes. The README warns that exposures differ
between files and that the clear border of each frame must be used for base
level, with `clear-base` only for the shape of the light falloff.

We decoded all ARW files with `rawpy`, extracted the appropriate Bayer
photosites for each LED (red sites for red LED, green sites for green, blue
sites for blue), subtracted black level, and fitted a smooth cubic-in-x/y
log-intensity base surface to each frame's own clear border strips (top, left,
right, bottom). Net density was computed as `-log10(P_frame / base_fit)`.
Bounding boxes were detected from the sharp border-to-picture transition and
checked against the image thumbnails. Border-fit residuals were about 0.02-0.03
in transmittance ratio (MAD), i.e. roughly 0.01-0.015 D near the base, before
allowing for edge/holder effects.

#### Density and colour statistics

| Frame / scene | Channel | Mean net D | p1 | p50 | p99 | Max | Digital linear mean R:G:B (to G) |
|---|---|---|---|---|---|---|---|
| 13 barn/pumpkins | R | 0.523 | 0.050 | 0.553 | 0.907 | 0.976 | 1.271 : 1 : 0.662 |
| | G | 0.634 | 0.028 | 0.634 | 1.232 | 1.317 | |
| | B | 0.615 | 0.011 | 0.526 | 1.358 | 1.474 | |
| 17 sunflowers | R | 0.407 | 0.120 | 0.404 | 0.792 | 0.886 | 1.454 : 1 : 0.310 |
| | G | 0.456 | 0.078 | 0.457 | 0.948 | 1.147 | |
| | B | 0.282 | 0.029 | 0.250 | 0.985 | 1.271 | |
| 18 gladiolus | R | 0.553 | 0.188 | 0.548 | 0.878 | 0.931 | 0.930 : 1 : 1.194 |
| | G | 0.743 | 0.154 | 0.680 | 1.294 | 1.342 | |
| | B | 0.809 | 0.101 | 0.627 | 1.559 | 1.647 | |

Pixelwise channel correlations were high for frames 13 and 18 (R-G 0.90-0.92,
R-B 0.84-0.86, G-B 0.89-0.96), while frame 17 had weaker R-B/G-B correlation
(0.47/0.62) because the yellow sunflower scene suppresses the blue record
(blue mean density only 0.282).

#### Check against our digitized Gold 200 curve

Our `c41_response.json` Gold 200 curve (net of base) gives neutral-exposure
channel differences of G-R about +0.03 to +0.07 D and B-R about -0.02 to
+0.17 D over its exposure range, and net maxima [1.566, 1.632, 1.736] D.

- **99.5-100% of real-scan pixels mapped inside the digitized Gold 200 density
  range for all three channels**; no channel exceeded the curve's Dmax. Observed
  p99/max net densities (R up to 0.98, G up to 1.34, B up to 1.65) fit within
  the curve range.
- Channels are scene-colour dependent: frame 17 (yellow sunflowers, digital
  blue/G ~0.31) has lower blue density than red/green; frame 18 (cooler scene,
  digital B/G ~1.19) has B > G > R densities; frame 13 (warm indoor scene with
  mixed objects) is less straightforward because film and digital exposures and
  white balance differ.
- Inverting each channel's density through our Gold 200 curve gives implied
  exposure offsets with median `E_G - E_R` of +0.08 / +0.01 / +0.19 log E and
  `E_B - E_R` of +0.08 / -0.18 / +0.18 log E for frames 13 / 17 / 18 (roughly
  0.0 to +0.6 stop). The directions make sense for the coloured scenes, but this
  is not a neutral step-wedge calibration and cannot validate absolute speed or
  contrast.
- The dataset is useful for **checking density range, channel coupling and
  curve-domain sanity on real colour-negative scans**. It does **not** provide
  grain statistics: there are only three scenes from one roll, no flat-field
  uniform patches, no repeated exposures per setting, no dark frame or
  scanner-noise separation; scene texture dominates any spatial noise
  measurement. It therefore cannot fill grain-size, NPS, covariance, or
  per-roll-spread gaps. The data were not imported into the repository.

---

### 5. Primary-PDF digitization remains the clean path

The cross-checks reinforce the policy already in the repository:

1. **Primary PDF vector extraction is the clean path.** The six C-41 curves are
   extracted from embedded PDF path geometry with axis anchor checks against
   printed ink; the new E-7023 extraction was verified against an independent
   vector trace to 0.0007 D.
2. **External profile data are cross-checks, not drop-in sources.** Fotufilm
   profiles are CC BY-SA 4.0 and Negs/spektrafilm profiles are GPL-3.0 code +
   CC BY-SA 4.0 data; importing them would add attribution/share-alike
   obligations to the repository's data. Yuuichu's digitized data are CC BY 4.0
   and code MIT, but its data are still derivative traces of the same
   manufacturer PDFs; re-deriving from the PDFs avoids both entanglement and
   edition mismatch.
3. **Edition matters more than project agreement.** UltraMax 400 showed a real
   edition difference (E-7019 2007 vs E-7023 2016) that was only exposed by
   checking another primary-vector extraction. External agreement for a wrong
   edition can look good if both projects used the same old PDF.
4. **External curve agreement does not validate grain/noise.** None of these
   curve projects contains per-stock grain-size, clustering, NPS or RGB
   covariance measurements.

---

### 6. More repositories and datasets checked (second search pass)

| Project / dataset | Licence | What it has | Useful for missing data? |
|---|---|---|---|
| `Yuuichu/film-scan-calibration` | code MIT; `data/` CC BY 4.0 | Independent vector/raster digitization of Kodak and Fuji datasheet curves plus camera spectral sensitivities, MTF, dye densities, scanner SPD; axis/gridline audit fields; 20 film curve files | **Yes, as an independent curve cross-check.** Exposed the UltraMax edition mismatch. No grain measurements. |
| `grainifier/grainifier` Zenodo dataset `10.5281/zenodo.22170495` | code MIT; dataset CC BY 4.0 | 728 frames, 628 MB, per-patch density variance, RGB covariances, spatial spectra for HP5+ EI 1600 and Double-X EI 250/1000; per-roll metadata, no image content | Confirms only the three existing scan settings; useful for per-roll uncertainty of those settings, no new stocks. |
| `FotoFieber/lightcraft-filmscan-corpus` | CC0 1.0 | 109 full-size DNG camera scans (~6 GB) of 35 mm/120 negatives, B&W and slides; `truth.json` gives only negative/bw/slide and crop rectangle | **No.** Built for frame-detection testing; no stock labels, no uniform exposure patches, one scan per image; cannot supply per-stock measurements. |
| `HNGSeries/mfilm-canon-film-simulation` | GPL-2.0 | 79 film stocks, Canon ML film simulation; research docs compare datasheets; no raw measurement dataset | No; another datasheet/model compilation. |
| `Nano-AI/Orion` | Apache-2.0 | RAW editor with film emulation; research notes tabulate datasheet RMS/Print Grain Index curves and a `FilmGrain.h` table | No new measurements; confirms datasheet-derived ecosystem. |
| `emil-e/antitone` | GPL-3.0 | Paper/negative reference assets and source metadata for development/printing comparisons | No per-stock film grain/NPS data. |
| `28allday/omaraw` | GPL-3.0 | Open-source RAW developer; film-data JSON includes datasheet curves/spectral/sensitivity traces | Datasheet compilation; not measured grain data. |
| `pdcgomes/redlamp` (`research/film-data`) | repo GPL-3.0 | JSON traces of Kodak/Ilford film datasheets; notes explicitly mark missing RMS/PGI | Datasheet reference only; confirms no published RMS for Ilford Delta/Pan F etc. |
| `grainbridge` (`foresthpark/grainbridge`) | GPL-3.0 | macOS Capture One/Lightroom wrapper around spektrafilm/Negs; 75 films, 14 papers | No independent data; uses same spektrafilm engine. |
| `spektrafilm-GrainOnly` (`amirm11248`) and `graineo` | GPL-3.0 / wrappers | Ports/subsets of spektrafilm profiles | No new measurements. |
| `InterDigital/DeepFilmGrain`, FilmGrain dataset, FilmGrainStyle740k | research datasets; some synthetic | Paired grainy/grain-free images or Nuke-plugin-generated synthetic grain at five levels | Synthetic/SFX grain, not per-stock real film scans. |
| Foundry scanned grain assets (`5217`, `5218`, `5245`) | proprietary | Scanned grain plates for old Kodak Vision2/EXR stocks | Not current stocks, not open-licensed, not per-stock measurement tables. |
| `dxdatabase/Open-source-film-database` | CC BY-SA 4.0 | Community film metadata/database from The Big Film Database | Metadata only; no measured grain data. |
| `ComfyUI-Darkroom` (`jeremieLouvaert`) | MIT | 161 stocks, Capture One LUT/curve data and procedural grain/halation | Tone/LUT data only; no measured noise statistics. |

This second pass did not uncover any public dataset with the missing measured
per-stock grain statistics, pushed-RMS curves beyond Aerocolor, pull curves,
per-roll spread beyond grainifier's HP5/BwXX, or a measured CineStill PSF.

---

### 7. Data changes made in this pass and remaining gaps

> **Follow-up (2026-12-25):** the digitization and evidence search continued in
> [Curve calibration and uncertainty](curve-calibration-and-uncertainty.md):
> 8 Fujifilm C-41 curves, CineStill 800T Cs41, Vision3 50D/500T/250D raster
> curves, 36 developer fits, BwXX intermediate blend, HP5 audit, Selwyn/RMS
> constraint and further patent/scanner halation research. This section remains
> the record of the earlier pass.

#### Applied

1. **Kodak UltraMax 400 C-41 curve updated from E-7019 (2007) to E-7023
   (2016)**:
   - `tools/extract_c41.py`: chart geometry/path indices updated; E-7023
     extraction produces 40 samples starting at `first_log_h = -1.8`, RGB base
     values [0.286, 0.693, 0.981], and matches Yuuichu's independent E-7023
     vector trace to 0.0007 D RMSE.
   - `tools/build_grain_data.py`: source `kodak_e7019` replaced by `kodak_e7023`
     (E-7023 2016 URL/title), PGI 46 retained, film source reference updated.
   - `c41_response.json`, `grain_data.json`, `grain_model.json`, `fixed.json`,
     `SOURCES.md` regenerated. The UltraMax vs Fotufilm/Negs residuals improved
     to 0.031 / 0.051 D RMSE.
2. **Official EI ranges added** (all datasheet-backed, no estimated values):
   - Kodak Aerocolor IV 2460: EI 80-125 (AS-2652 Push 0-4 table; ISO A
     80/90/100/110/125). This is the 28th stock with documented push/EI
     metadata; push/EI coverage is now 28/57 (20 datasheet, 8 derived/vendor).
   - Fuji Provia 100F: EI 70-400 (AF3-207U useable exposure-index table).
   - Fuji Velvia 50: EI 35-100 (AF3-207U).
   - Fuji Astia 100F: EI 70-400 (AF3-207U).
3. Generated documentation and coverage rows updated to 28/57; no new
   third-party data imported.

#### Not fillable honestly (unchanged)

- Grain-size distribution: **0/57 measured**; all class/ISO estimates remain.
- Clustering/correlation length: **0/57 measured**; baseline tags remain.
- Density-binned spatial spectra beyond HP5+ EI 1600 / BwXX EI 250 & +2: none.
- RGB noise covariance beyond the three VISION3/CineStill dye-model proxies: none.
- Pushed-RMS curves beyond Aerocolor IV: none; pulls are unmeasured for every
  stock.
- Per-roll/batch spread beyond HP5+/BwXX: none.
- Calibrated halation PSF for CineStill or any other stock: none. The 120 µm
  model remains a derived blur scale, now with documented comparison against
  Fotufilm's inferred TIR construction.
- Graininess anchors for six B&W stocks (Fuji Neopan 400/1600, Ilford Delta
  100/400/3200, Pan F Plus 50): manufacturers publish no numeric RMS/PGI in the
  available datasheets (Ilford Delta/Pan F only qualitative "fine/extremely fine
  grain"; Fuji Neopan datasheets no numeric granularity), so they remain
  estimated or D-76-anchored where the developer study supplies a fit.
- Push/EI for the remaining 29 stocks: no official table found; approximate
  "Pushed 1/2" values from other projects are generic/transferred/estimated and
  were deliberately not promoted to datasheet values.

#### Possible future "approximate" fills (not applied)

If the project later decides approximate model fills are preferable to empty
fields, the least misleading candidates would be:

- Use Fotufilm's conditional push curves (explicitly labelled `derived` and
  attributed) for Portra 400 / C-41 stocks, rather than calling them official.
- Use generic Kodak ECN-2 push/pull times for VISION3 stocks, labelled
  `derived/class` and not as per-stock EI tables.

Both would affect the app's grain push response and would need a visible
"estimated/derived" provenance label; this pass kept the stricter data policy.

---

### Reproducibility notes

All external downloads and analysis scripts lived under
`%TEMP%\opencode\fgp-verify\` on the analysis machine (Fotufilm profiles/docs,
Negs profiles, Yuuichu curve JSONs, Gold 200 release zip, transport solver
port). The repository itself only receives the updated primary-derived data
and this memo. Key checks can be reproduced by:

1. Downloading the listed project profiles/PDFs from their public URLs.
2. Running the comparison scripts (alignment in net density, free constant log-E
   shift, RMSE over overlap).
3. Running `python tools/extract_c41.py` with the E-7023 PDF named
   `kodak_e7023.pdf` in the PDF directory.
4. Running `python tools/build_grain_data.py`, `python tools/data_requirements.py`
   and `python tools/validate_data.py`.
