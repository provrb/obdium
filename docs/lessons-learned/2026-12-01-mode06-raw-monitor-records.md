# Mode 06 raw CAN monitor records — 2026-12-01

AUTO-014 / F05.04 / BUG-007, part of #33. Baseline 4ba62051.
Layout cross-checked against [obd-diag protocol documentation](https://phprell.github.io/obd-diag/en/api/protocol.html) and [I CAN Hack OBD-II reference](https://icanhack.nl/knowledge-base/diagnostics/obd-ii/). Independently authored code and synthetic frames.

- Positive CAN service 46 contains nine-byte records: MID, TID, UASID, raw value, raw minimum, raw maximum. Reassemble through existing ISO-TP parser; retain ECU identity, all records, unknown scaling and repeated identifiers.
- Reject support-bitmap requests, wrong service/MID, incomplete or malformed records, and negative responses. Preserve raw bit patterns; no assumptions about signedness, scaling or monitor completion. No false pass/fail.
- Six new regressions test parser integration, raw data, repeated identifiers, multiple ECUs, truncation, negative responses and support-bitmap separation.
- Offline CAN decoder only; existing live monitor methods remain explicitly unavailable. Legacy formats, MID discovery, verified unit/scaling table, session ownership, hardware and presentation are pending.
- No new dependencies, writes or transport changes. Official pinned formatter, Windows/Linux CI/Clippy, compiled RED/GREEN and independent review pending.
