# Control & menu review against the plan (25 December 2026)

Source: [simulation-validation-plan.md](../simulation-validation-plan.md) — "Recommended controls" (lines 27–43) and
"Comparison experience" (lines 45–52). This pass did **not** remove capabilities; it applied the plan's recommendations to the
existing controls. The earlier evidence/dataset additions to the film-info popover and an active-evidence panel were removed:
the popover is film info only.

## What the plan actually says

- Put **Stock, development and strength first**; start at normal development and 100% strength. Development changes the modelled
  process; strength is a creative adjustment.
- Keep **size, exposure, halation and seed** accessible (start 100% size, 0 EV, stock-specific halation); link seeds for
  comparisons and permit an explicit new seed; exposure stays independent of development.
- **Developer**: choose the best available reference automatically; show the actual process in film info; keep developer
  measurements and internal selection for reproduction and research.
- **Scanner DPI and extra softness**: handle internally in ordinary use; keep 4000 DPI (6.35 µm) as computational reference;
  preserve alternate paths for testing.
- **Strength reference and colour texture**: resolve automatically; keep alternatives for diagnostics; explain the current
  choice using the same data that drives rendering.
- **Grain density and contrast**: *test* whether one strength control can reproduce existing outputs; check other callers, limits,
  rounding and saved values before merging anything; Grain Overlay may need distinct particle controls.
- **Age and storage temperature**: keep aging optional and visibly creative; consider grouping storage assumptions with it.
- Interface changes belong **after** automatic choices have been checked across the catalogue; the plan itself says the roadmap
  describes proposals and does not change current controls. Removing a selector alone adds no accuracy.

## Verdict table (current controls)

| Control (element) | Plan recommendation | Verdict | What this pass does |
|---|---|---|---|
| Workflow: Film Simulation / Grain Overlay (`workflow`) | Keep Grain Overlay as a separate editing convenience | **Keep** | Unchanged |
| Film Stock + info popover (`filmStock`, `filmInfoBtn`) | First, with evidence explained | **Keep** | Already first; popover left as the film's own info (no model/dataset tables added) |
| Development · push/pull (`grainIntensity`) | Next to stock; independent of exposure; 0 = normal | **Keep** | Already next to stock; Compare development added to the comparison menu |
| Grain density (`grainDensity`) + Grain strength (`contrast`) | Test merging into one strength control for Film Simulation; check callers/limits/rounding; Overlay may need distinct controls | **Merge for Film Simulation only; keep distinct for Overlay** | Film Simulation now shows one **Strength** slider (14–224%, default 100%, 0.1% steps) that maps to `contrast`/`grain_density` reproducing the gain `contrast/100 × sqrt(grain_density/1000)` exactly (range 0.141–2.236). Grain Overlay keeps both controls as **Particle density** and **Particle opacity** (the overlay renderer uses `grain_density` for particle count and `contrast` for opacity, not the same gain product). No saved settings exist to migrate; defaults map to the identical (contrast 100, grain_density 1000). |
| Grain size (`grainSize`) | Keep accessible; start 100% | **Keep** | Unchanged |
| Exposure (EV) (`exposure`) | Keep accessible; independent of development | **Keep** | Moved to top of Advanced with an explicit independence hint |
| Halation (`halo`) | Keep accessible; stock-specific where applicable | **Keep** | Moved next to Exposure; still disabled unless a CineStill colour stock is active; remains an estimated model (no measured PSF) |
| Pattern seed + lock + New pattern (`seed`, `lockSeed`, `regenerateBtn`) | Keep accessible; link seeds for comparison; allow explicit new seed | **Keep** | Unchanged |
| Strength reference (`grainBasis`) | Resolve automatically; keep alternatives for diagnostics | **Keep as collapsed diagnostic override** | Default option relabelled `Automatic · best available evidence` (same value `rms`); moved inside a collapsed "Strength reference override · diagnostic" disclosure. The active selection logic is unchanged (`rms` = measured profile → H1 curves → 48 µm RMS/developer study → PGI → relative scale). |
| B&W developer reference (`developer`) | Automatic best reference; keep measurements/internal selection | **Keep as collapsed research override** | Default option `Automatic · best available reference` (same `""` value); moved into a collapsed "Developer study override · research" disclosure; still only shown where the 6-film study applies (RMS mode, development 0); the selected developer's target stays visible through the existing provenance/coverage strings |
| Colour texture (`colorTexture`) | Resolve automatically; keep alternatives for diagnostics | **Keep as collapsed diagnostic override** | Default `Automatic · dye clouds and clusters` (same `clouds` value); hidden for non-colour-negative selections; only shown inside a collapsed "Colour texture override · diagnostic" disclosure |
| Scanner sampling (`dpi`) | Handle internally in ordinary use; keep 4000 DPI reference; preserve alternate paths | **Keep as collapsed research option** | Moved into collapsed "Scanner emulation · research" disclosure; default 4000 dpi unchanged |
| Extra scan softness (`softness`) | Same as above | **Keep as collapsed research option** | Moved into the same scanner disclosure; default 0 unchanged |
| Aged Film Look (`filmAge`) + Storage (`storageType`) | Optional, visibly creative; group storage with aging | **Group as one creative disclosure** | Both grouped inside a collapsed "Aged-film look · creative" disclosure, labelled as a creative model that cannot be inferred from a photo. Storage option values unchanged. |
| Canvas Width / Height (`canvasWidth`, `canvasHeight`) | Not in table (layout/size control) | **Keep** | Unchanged; still disabled for uploaded photos (native resolution) |
| Preview Background + Open photograph (`previewMode`, `uploadBtn`) | Session needs to work without a photo | **Keep** | Unchanged (18% Gray / wedge guidance intact) |
| Overlay blending (`previewBlend`) | Grain Overlay separate workflow | **Keep** | Unchanged |
| Comparison menu (`comparison`) | Representative appearance, matched strength, development comparison | **Extend** | Adds **Compare development** (same stock: left normal development 0, right current slider; EV and every other control stay linked) alongside Single view / Before-after / Compare stocks |
| Match strength (new checkbox, only for stock/development comparisons) | Optional matched-strength view; measure luminance residual SD against clean baseline on same uniform midtone at same pitch; scale to weaker nonzero target; one factor across image; recheck clipping; report chromatic energy; disabled when clipped/insufficient variance; show tone/factor/target; keep calibrated defaults on leaving | **Implemented as optional view** | Uses 18% gray sRGB 118. Backend renders a uniform patch at the main image dimensions/pitch per side, measures luminance σ and opponent-chroma RMS; target = min(σA, σB); factor per side = target/σ (≤1) applied through a private `render_proof_scaled` gain multiplier (does not change `GrainParams` or calibrated rendering); disabled with reason when either patch clips >0.1% or σ < 0.02 codes. Factors, target and chroma σ are shown next to the compare bar; unchecked by default, leaving the mode uses calibrated defaults. |
| Output format + save buttons | Preserve 16-bit export / separate overlay export | **Keep** | Unchanged |

## No control was removed outright

The plan says "Removing a selector by itself adds no accuracy" and makes interface simplification conditional on verified
automatic choices. Every original capability is still reachable:

- Film Simulation gain: via **Strength** (old grain-density × grain-strength combinations are mathematically reproducible; test in
  `tests/utils.test.js` covers every legacy contrast × density grid and all slider values).
- Grain Overlay keeps its own particle density/opacity controls (used differently by the overlay renderer).
- Strength reference, colour texture, scanner sampling/softness, developer study and aging all remain available under collapsed
  disclosures; defaults are unchanged (automatic, 4000 dpi, 0 softness, fresh film).
- No settings persistence exists in the frontend, so there are no saved values to migrate; Reset All restores the same defaults.

## Info panel — unchanged

The film-info popover stays what it was: film summary, grain, push range, era, price, characteristics, users, grain
structure, grain size, resolving power, measured profile and uses. The resolved-property explanation
(`Provenance.evidence`, `resolve_evidence`) stays a backend read-only output used by the validation diagnostics, not a
new UI surface.

## Verification

- Rust: `evidence_rows_describe_the_active_sources_for_every_stock` (all 57 stocks have the 9 rows; HP5 +2 measured, BwXX
  interpolation and negative fallback, Portra 800 push curves, 800T Cs41 branch, E100 5294 note, Tri-X curve, Classic flat mapping),
  `neutral_strength_measurement_matches_scale_and_separates_chroma`.
- JS: `tests/utils.test.js` covers `strengthParamsFromGain` (limits, default, every 0.1% step, every legacy contrast × density pair)
  and `proofLabels` for development comparisons.
- Mocked-browser walkthrough (Chrome + canned Tauri IPC, not the real native backend) after the final UI state: Basic shows
  Strength and hides overlay controls in Film Simulation; Grain Overlay shows density/opacity and hides Strength; Compare
  stocks/development expose Match strength; film-info popover unchanged; no console errors. (The black canvas in my screenshots
  was the mock returning empty preview tiles, not the app.)
- Not run: native Windows Tauri WebView walkthrough of these UI changes (the mocked DOM test exercises the frontend only).
