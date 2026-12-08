# AUTO-030 — Compound temperature measurement integrity

2026-12-03. IN_PROGRESS. F03.08/F05.01, #21/#26/#33.
Base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

PID 67 coolant temperature: three application data bytes, support
bits 0 and 1, independent B and C temperatures with offset -40.
The old getters could synthesize -40 C from an absent component.
Require exact SID/PID/length, reject unknown support flags in this
documented profile and preserve valid zero, -40, 215 and independent
unsupported sensors. Legacy method/API and existing request unchanged.
No oil-temperature fallback or new vehicle commands.
Three authored regression functions cover support, independent slots,
boundaries, malformed data and Fahrenheit conversion of available data.
Existing oil provenance regression retained. No local execution.

Source comparison:
- https://www.dashlogic.com/docs/technical/obdii_pids
  PID 67 lists C as sensor 2 but repeats B in its formula; this is
  internally inconsistent. Do not copy that expression.
- https://pelican.clutch.engineering/cars/saej1979/parameters
  ECT_2 occupies bits 16–23 of the data.
- https://phprell.github.io/obd-diag/en/technik/pids.html
  Independently specifies C - 40 for sensor 2. PID 68 has six IAT
  positions, three per bank, with support bits 0..5 and data B..G.
- https://obd2pid.com/pids calls PID 68 dual sensor/same as 67;
  conflicting simplification, not a basis for a universal decoder.
- https://www.csselectronics.com/pages/obd2-pid-table-on-board-diagnostics-j1979
  compare independent byte locations.

Future explicit profile-specific support: 68 seven data bytes; 77
four charge-air cooler temperatures plus flags; 78/79 four independent
16-bit EGT fields per bank plus support mask, nine data bytes each.
These are secondary-source profile descriptions, not normative or
hardware acceptance. In particular 68 and 78/79 require complete
transport reassembly; do not truncate to a single CAN frame. Distinguish
IAT, ECT, EOT, CACT and EGT; do not infer sensor position from values.
No automatic activation or extra probe in this correction.

Rule 22: local pinned Rust/rustfmt/Docker unavailable, alternate hosted
preflight and full CI required; keep draft. No local RED/GREEN, physical
test or merge. Coordinate engine.rs with #135/#136/#142, native #143 and
oil provenance #80; no active head edits. Rollback by reverting commit.
