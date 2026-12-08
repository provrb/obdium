# AUTO-032 — Multi-frame exhaust temperature evidence

2026-12-03. IN_PROGRESS. F03.08/F05.01, #21/#23/#26/#33.
Base main b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

The existing exhaust_gas_temp() is a no-data placeholder. Add a detached
Mode 01 PID 78/79 decoder, without enabling it or changing polling.
Historical nine-data-byte profile: A support bits 0..3, B/C through H/I
four separate unsigned big-endian words. Temperature in tenths Celsius
is raw word minus 400. Preserve exact fixed-point value, support mask,
original bytes, bank PID and CAN identifier width. Reject unknown flags,
wrong header/PID/length, transport failures and incomplete batches.
Reuse strict normal-addressed classic CAN ISO-TP reassembly. An 11-byte
application payload needs multiple classic CAN frames. Do not mix ECUs,
double-reassemble adapter/kernel payloads, infer physical sensor location,
or assume that every arithmetic endpoint is physically plausible.

References: https://obd2pid.com/pids/01-78
https://obd2pid.com/pids/01-79
https://phprell.github.io/obd-diag/en/technik/pids.html
https://github.com/preobd/preOBD/blob/main/docs/reference/OBD2_PID_REFERENCE.md
Compare independent descriptions and emulator framing; no external code
or data imported, no full current normative claim. No automatic probe,
Mode 02 fallback, new dependency or change to vehicle safety operations.

Three authored regression functions: interleaved 11/29-bit sources,
supported zero, missing slots, signed tenths, arithmetic endpoints,
padding, wrong PID/service/length, reserved support flags, incomplete
frames and wrong sequence. Existing #96 EGR/catalyst/boost and #132
turbo RPM changes are distinct and must survive integration.
No local pinned Rust/rustfmt/Docker available. Rule 22 alternative:
hosted preflight and full CI, keep draft pending review. No local
RED/GREEN, physical tests or merge. Native carry-forward and session/
source correlation remain pending. PID 73 exhaust pressure separate.
Rollback: revert functional commit.
