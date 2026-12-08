# AUTO-031 — Fuel measurement integrity

2026-12-03. IN_PROGRESS. F03.08/F05.01, #21/#26/#33.
Base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

Validate primary fuel trims 06–09 in documented one- and two-byte
layouts. A is the primary bank; B can represent bank 3 or 4 in
applicable profiles. Validate B if present but do not expose it
without verified topology/session evidence (PID 1D where applicable).
Reject any other length, wrong service/PID or malformed byte.
Use signed offset arithmetic, preserve true zero and FF as +99.21875%
for primary trim (not the FF sentinel of narrowband O2 trim).
A zero correction alone does not establish a healthy fuel system.

52 is alcohol percentage (ethanol or methanol), not necessarily
measured ethanol. New accurate accessor with compatibility alias;
legacy card keys retained pending label migration. 51 reports current
fuel-use state, not the complete list of supported fuels; distinguish
unavailable response from unknown code. No new enum assignments.
5D main injection start angle relative to TDC, positive before,
negative after; do not confuse with PID 0E spark advance.
2E commanded purge, not actual valve feedback or pressure.
A2 mass per stroke, not engine-wide g/s or L/h. Do not derive fuel
consumption without verified cylinder/stroke/time/fuel context.
Preserve existing unit/API and requests. No new dependency or probe.

Sources: https://www.dashlogic.com/docs/technical/obdii_pids
https://pelican.clutch.engineering/cars/saej1979
https://pelican.clutch.engineering/cars/saej1979/parameters
https://pelican.clutch.engineering/cars/honda/civic/parameters
https://www.csselectronics.com/pages/obd2-pid-table-on-board-diagnostics-j1979
Secondary source profile evidence, not universal normative acceptance.
Five authored production-helper regression functions; no local execution.
Rule 22: pinned Rust/rustfmt/Docker unavailable locally; hosted
preflight and full CI required, draft pending review. Coordinate
same-file distinct changes #95 (32 signed pressure) and #134 (03 status),
native carry-forward #26. No active head edits, physical test or merge.
Rollback by reverting functional commit.
