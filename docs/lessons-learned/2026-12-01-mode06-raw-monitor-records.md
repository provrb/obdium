# Mode 06 raw CAN monitor records — 2026-12-01

AUTO-014 / F05.04 / BUG-007, part of #33. Baseline 4ba62051.
Layout cross-checked against [obd-diag protocol documentation](https://phprell.github.io/obd-diag/en/api/protocol.html) and [I CAN Hack OBD-II reference](https://icanhack.nl/knowledge-base/diagnostics/obd-ii/). Independently authored code and synthetic frames.

- Positive CAN service 46 contains nine-byte records: MID, TID, UASID, raw value, raw minimum, raw maximum. Reassemble through existing ISO-TP parser; retain ECU identity, all records, unknown scaling and repeated identifiers.
- Reject support-bitmap requests, wrong service/MID, incomplete or malformed records, and negative responses. Preserve raw bit patterns; no assumptions about signedness, scaling or monitor completion. No false pass/fail.
- Six new regressions test parser integration, raw data, repeated identifiers, multiple ECUs, truncation, negative responses and support-bitmap separation.
- Offline CAN decoder only; existing live monitor methods remain explicitly unavailable. Legacy formats, MID discovery, verified unit/scaling table, session ownership, hardware and presentation are pending.
- No new dependencies, writes or transport changes. Official pinned formatter, Windows/Linux CI/Clippy, compiled RED/GREEN and independent review pending.

## Follow-up — capability pages and initial scaling subset

- Four support-page regression functions were added in 23ef7a55: ECU-specific bitmaps, continuation, final-page boundaries, wrong service/page, short data and negative response.
- Initial scaling subset: 0A (0.122 mV/bit), 0C (0.01 V/bit), 10 (1 ms/bit unsigned), 16 (0.1 °C/bit minus 40 °C), 24 (counts), 90 (1 ms/bit signed). Values and both limits retain their raw evidence. Facts cross-checked against [GM GMLAN Mode 06 definitions, page 1](https://gsi.ext.gm.com/gmspo/mode6/pdf/GM%20CAN%20mode%20%2406%20data%20final_dm.pdf#page=1) and [obd2-rs UAS documentation](https://docs.rs/obd2-rs/latest/src/obd2_rs/units.rs.html). No third-party code or catalogue imported. This subset is not a full SAE J1979-DA table.
- Numerical relation is explicitly not pass/fail: it cannot establish applicable limits, monitor completion, or an active session. Unknown or not-yet-implemented scales return None. Inverted limits are reported separately. Five added regression functions cover units, offsets, signedness of all three words, inclusive bounds, unimplemented scales and parser-to-scaling evidence. Total 15 new test functions in this PR.
- Still offline only; sequential discovery, verified complete scaling table, monitor-specific completion/limit semantics, live I/O, Slint, and physical validation remain pending. New exact-head CI and review pending.

## Clippy 1.100.0 regression

Headless run 46741468252, Linux job 142979721528: chunks_exact_to_as_chunks blocked the previous head at a constant nine-byte record width. Replace dynamic chunk iteration with as_chunks::<9>(), explicitly reject nonempty remainder and empty record array, destructure fixed-size records directly. Existing invalid-length and multi-record fixtures retained. No lint suppression; exact new-head validation pending. Existing unrelated manifest warnings were not modified.

## Follow-up — bounded sequential discovery

- Add an offline monitor inventory: start with MID 00, accept only the next reported page and exactly the ECUs that advertised continuation. Missing/extra responders and wrong pages fail without mutating earlier evidence; unqueried monitors remain unknown. At most eight pages, no wrap at E0. Same-session provenance remains an explicit caller precondition; no automatic dispatch or live connection claim.
- Three regression functions cover independent ECU continuation, atomic failure/retry, and final-page bounds. Total 18 new tests in #98. Reuse existing PID inventory design principles rather than importing another implementation. Prior 846fb9ec head passed Headless Core on Windows/Linux; new revision needs fresh evidence.
