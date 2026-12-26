# Assumptions behind the grain estimates

Published evidence varies by stock and development. Catalogue values and their
provenance live in `grain_data.json` and the app-facing `grain_model.json`;
current coverage is summarised in `DATA_REQUIREMENTS.md`. Historical old-value
audits are archived in [`docs/HISTORY.md`](../../docs/HISTORY.md).

## Limits of stock comparisons

- ISO and morphology give starting estimates. Developer choice can change the order
  of stocks by granularity. Optional six-developer microscope fits (36 values) in
  `developer_rms.json` illustrate this variation at a single optical density.
- Published RMS, Print Grain Index and scan statistics have different measurement
  conditions. See [SIMULATION_MODEL.md](SIMULATION_MODEL.md) for how each is used.

## Estimation rules (documented)

**Grain size** - base by ISO, scaled by morphology (tabular/core-shell ×0.9,
sigma ×0.95, cubic ×1.0); tabular class data comes from Kodak's T-Grain paper
(~2.3 µm diameter × 0.12 µm thickness; product aspect 3:1-5:1), cubic reference
grains ~1-1.4 µm. Values are sampled log-normally (σ = 0.35) and span roughly
0.16-3.56 µm across the 57 stocks. All per-film grain-size values are marked
`estimated`.

**Clustering** - retained from the unverified `fixed.json`/`more.json` baseline
rather than derived by a fixed formula. In practice tabular and core-shell films
tend toward none/light clustering, while fast stocks (for example Portra 800,
UltraMax 400, Vision3 500T, CineStill 800T/400D and Delta 3200) are moderate to
heavy; cluster sizes range from 2-4 to 3-6 grains. All clustering entries are
marked `unverified` (`app_baseline`) until measured from scans.

**Per-channel grain colour** - Overlay particles use `color.json` for tint and
variation. The 35 mm simulation uses a neutral B&W residual, calculated dye
overlap on supported ECN-2 curves and proxies, or fixed RGB correlation.

**Characteristic-curve and proxy layers** - 15 C-41/ECN-2 mean-density curve sets
guide Layered layer balance and local H&D slope (six Kodak print stocks, eight
Fujifilm C-41 stocks including C200, and CineStill 800T Cs41); three VISION3 H-1
RGB sensitometric curves drive density indexing, per-channel local inverse
slopes and a bounded highlight residual for exact VISION3 50D/250D/500T in
Layered RMS, and CineStill 800T's own Cs41 curve does the same for 800T (with
the VISION3 500T H-1 granularity/dye table as a labelled proxy). E-4040 Portra 800
Push 1/2 curves are selected at positive push and linearly interpolated at half
stops. Ektachrome 5294 granularity is an explicitly labelled sibling proxy for
Ektachrome E100 Layered texture above D≈1.4 (identity at/below 1.4; RMS 8 anchor
at D=1.0 unchanged). A further 26 primary-source curves (12 reversal, 14 B&W; 16
vector, 10 raster) guide only the local H&D slope in Layered: B&W replaces the
class slope and uses the same variance-preserving blend; reversal multiplies the
finite-dye amplitude directly; measured profiles, Classic, C-41/H1 paths and Grain
Overlay bypass them. These curves measure mean density or granularity shape; they
do not supply measured RGB noise covariance.

**Halation** - the three CineStill colour stocks (made without an anti-halation/rem-jet
layer) get a red-orange glow: soft for 50D/400D and strong for 800T, radius derived
from film class; all other stocks have halation disabled (`assumed`).

## Recommendation

- Keep model assumptions marked `estimated` or `unverified` until supported
  by measurements under documented conditions.
- Graininess uses manufacturer-published values for 42/57 stocks; the remaining
  15 are `derived`, curve-estimated or `estimated` (see `DATA_REQUIREMENTS.md`).
- Push / EI data is available for 28/57 stocks; the rest use documented
  class fallbacks and are marked as such in `grain_model.json`.
- Treat published scan statistics as specific to the stock, exposure, processing
  and scan setup. The bundled data require no user calibration.
