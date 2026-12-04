# Mode 09 CAN calibration evidence — 2026-12-01

AUTO-016 / F05.05, part of #33. Baseline 4ba62051.
References: [obd-diag services](https://phprell.github.io/obd-diag/en/technik/dienste.html), [I CAN Hack OBD-II](https://icanhack.nl/knowledge-base/diagnostics/obd-ii/), [py-obdii Mode 09](https://py-obdii.readthedocs.io/en/latest/api/modes/mode_09.html).

- CAN Mode 09 InfoType 04 and 06: positive service 49, count, fixed 16-byte CALID or 4-byte CVN words. Validate exact count/length and preserve source ECU, record order, duplicate words and leading zeroes. Reject negative, wrong-type or incomplete replies; no partial success.
- Keep CALID raw bytes rather than guessing padding/text convention; CVN hex display fixed at eight digits. A reported CVN is not a trusted signature or proof of authentic calibration.
- Five synthetic regression functions cover reassembly, count/length, leading zeroes, ECU separation, wrong response and incomplete/negative transactions. No new dependencies or I/O.
- Cross-transaction same-session provenance and CALID/CVN association/count consistency, legacy formats, presentation and live acquisition remain pending. No automatic pairing or authenticity claim. Pinned formatter, CI, review and physical acceptance pending.

## Follow-up — cross-response consistency

- Add a detached comparison of two collected CAN replies. Require equal sets of responders (including CAN identifier width) and equal record counts for each ECU; preserve both ordered lists independently. Never infer authenticity or positional pairing. Same vehicle, session and addressing profile are explicit caller preconditions, not proven by this function.
- Five additional synthetic regression functions cover reordered responders, missing/extra ECU, mismatched counts, 11/29-bit identity and typed failure origin. Total ten new regression functions. Live acquisition/session ownership and physical validation remain pending.
