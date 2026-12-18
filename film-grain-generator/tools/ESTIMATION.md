# Estimating the un-lookupable grain fields

Most of these stocks are discontinued and cannot be scanned, so the fields no
manufacturer publishes - grain size, clustering, per-channel colour and
halation - are estimated from emulsion class and ISO. Current values and their
provenance live in `grain_data.json` and the app-facing `grain_model.json`;
current coverage is summarised in `DATA_REQUIREMENTS.md`. Historical old-value
audits are archived in [`docs/HISTORY.md`](../../docs/HISTORY.md).

## Why educated estimation is fine

- These properties are **strongly constrained by class + ISO + morphology**: a
  tabular ISO 100 film is fine-grained and lightly clustered; a cubic/push
  ISO 1600 film is coarse and heavily clustered. The ordering is what a viewer
  perceives.
- Absolute µm accuracy barely changes the look; the realistic **range** and the
  **relative ordering** between stocks do. Class/ISO rules get both right.
- Manufacturer datasheets already pin the dominant cue (graininess/RMS-PGI) for
  21 of 37 stocks, which the app uses directly. Size, clustering and colour are
  secondary modifiers.

## Estimation rules (documented)

**Grain size** - base by ISO, scaled by morphology (tabular/core-shell ×0.9,
sigma ×0.95, cubic ×1.0); tabular class data comes from Kodak's T-Grain paper
(~2.3 µm diameter × 0.12 µm thickness; product aspect 3:1-5:1), cubic reference
grains ~1-1.4 µm. Values are sampled log-normally (σ = 0.35) and span roughly
0.16-3.56 µm across the 37 stocks. All per-film grain-size values are marked
`estimated`.

**Clustering** - retained from the unverified `fixed.json`/`more.json` baseline
rather than derived by a fixed formula. In practice tabular and core-shell films
tend toward none/light clustering, while fast stocks (for example Portra 800,
UltraMax 400, Vision3 500T, CineStill 800T/400D and Delta 3200) are moderate to
heavy; cluster sizes range from 2-4 to 3-6 grains. All clustering entries are
marked `unverified` (`app_baseline`) until measured from scans.

**Per-channel grain colour** - B&W developed silver is neutral grey (~175-185,
near-equal channels, slight warm/cool tone only). Colour negative and slide
grain renders near-neutral with the stock's documented cast (e.g. Fuji green
bias, Kodak Gold warm, CineStill 800T tungsten). Per-grain per-channel jitter
from `color.json` is applied at render time on top of a deterministic film tint.

**Halation** - only the three CineStill stocks (anti-halation layer removed) get
a red-orange glow: soft for 50D/400D and strong for 800T, radius derived from
film class; all other stocks have halation disabled (`assumed`).

## Recommendation

- Keep class/ISO-based estimates for the non-measurable fields; they are within
  realistic ranges and correctly ordered. Keep them marked `estimated` /
  `unverified` with provenance (done for the grain-data fields).
- Graininess uses manufacturer-published values for 21/37 stocks; the remaining
  16 are `derived`, curve-estimated or `estimated` (see `DATA_REQUIREMENTS.md`).
- Push / EI data is available for 16/37 stocks; the rest use documented
  class fallbacks and are marked as such in `grain_model.json`.
- If you later shoot/scan any of these stocks, replace only that film's
  size/clustering/colour with measured values (`MEASUREMENT.md`); the rest stay
  estimated.
