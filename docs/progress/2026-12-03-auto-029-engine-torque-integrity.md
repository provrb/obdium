# AUTO-029 — Engine torque integrity

2026-12-03. IN_PROGRESS. F03.08/F05.01, #21/#26/#33.
Base main b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

PID 61/62: one unsigned byte minus 125, percentage of reference
indicated torque. PID 63: unsigned big-endian word in Nm. PID 64:
five independent percent torque points in order, not a time series.
The previous getters accepted missing components as zero; subtraction
then created apparent -125% readings. Require exact positive SID/PID
and length for all four methods, preserve legitimate zero and signed
values. Reject a malformed five-point set entirely. Arithmetic endpoints
are not proof every vehicle/profile uses every encoded value.
No new physical request, dependency, API shape or UI activation.

References (secondary public profile descriptions):
https://www.dashlogic.com/docs/technical/obdii_pids
https://www.csselectronics.com/pages/obd2-pid-table-on-board-diagnostics-j1979
https://obd2pid.com/pids
https://pelican.clutch.engineering/cars/saej1979/parameters

Do not treat percent torque as measured wheel torque, accelerator
position or calculated load PID 04. Absolute load PID 43 is distinct
and may exceed 100% in applicable profiles. Do not clamp signed torque
to 0..100. Any future Nm derivation needs correlated same-ECU/session
reference torque and compatible profile, freshness, and canonical units.
No inferred wheel power or dynamometer results. Existing PID 04 checked
decoder retained. Modern edition and reserved-value policy require
additional normative evidence.

Three regression functions exercise the actual shared decoder helpers
called by legacy methods: signed endpoints, zero, unsigned reference
word, malformed/short/excess/wrong service or PID and five-point order.
No local pinned Rust/rustfmt/Docker; alternate hosted preflight and CI
required under rule 22, keep draft. No local RED/GREEN or hardware.
No duplicate #135/#136 engine methods; coordinate same-file integration
and carry-forward into #73 native core. No active head edits or merge.
Rollback: revert functional commit; evidence retained.
