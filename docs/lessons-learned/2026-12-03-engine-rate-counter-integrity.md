# AUTO-021 — Engine fuel mass rate, run-time semantics and counter precision

Date: 2026-12-03. Status: REVIEW (knowledge only). Runtime remediation remains
open, F03.08/F05.01, #21/#26/#33. Coordinate with existing native migration;
no competing runtime branch. No physical vehicle operations or new dependencies.

## Evidence

Inspected [main b661da99](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/pid/engine.rs#L127-L194)
and [native #133 b1c45092](https://github.com/croquete1/obdium/blob/b1c45092dcb82300a2e6fe4eb332e014e262cb6e/backend/core/src/pid/engine.rs#L123-L190).
The three legacy methods remain in both snapshots; this does not establish
that Slint currently exposes them.

- engine_fuel_rate requests 019D but reads only A as g/s; the legacy
  stats producer displays it as Engine Fuel Rate (stats.rs:107–117).
- engine_runtime selects 017F for compression ignition and 011F otherwise;
  stats.rs:397–413 labels both as Engine Runtime (Session).
  The 7F decoder ignores the support byte and remaining two counters.
- odometer and engine_runtime_diesel accumulate 32-bit words in f32;
  Scalar.value is f32 (scalar.rs:123), so exact raw counter evidence
  is lost. Legacy stats.rs:35–38 also rounds all card values.
- The unchecked response accessors can substitute zero for missing
  components; see AUTO-020 (#134). This is a static risk, not a proven
  end-to-end malformed-wire acceptance.

## A. PID 9D — two mass-flow values

References checked 2026-12-03:
[Pelican, SAE J1979 FUEL_RATE_ALT and VFUEL_RATE](https://pelican.clutch.engineering/cars/volvo/s60/parameters)
and [OBD PID formula listing](https://consultadecarro.com/obd2/pids/).
Both document two 16-bit values with scale 1/50 g/s. These secondary
references do not establish current normative edition compliance.
Verify applicable profile, reserved/sentinel semantics and actual ECU
support before production acceptance; do not infer universal support
from the vehicle-specific example.

Require 41 9D followed by exactly four data bytes under this profile.
Engine mass rate = u16::from_be_bytes([A,B]) / 50.
Vehicle mass rate = u16::from_be_bytes([C,D]) / 50.
Keep these as separate named observations and retain raw words.
Do not sum or substitute one for the other. PID 5E has a different
quantity (volume rate, L/h); mass-to-volume conversion needs verified
fuel density and consistent units, not an assumed universal factor.

Synthetic arithmetic controls:

| Payload | Engine g/s | Vehicle g/s | Legacy A-only |
| --- | ---: | ---: | ---: |
| 41 9D 01 F4 03 E8 | 10 | 20 | 1 |
| 41 9D 00 01 00 32 | 0.02 | 1 | 0 |
| 41 9D 00 00 00 00 | 0 | 0 | 0 |
| 41 9D FF FF FF FF | 1310.7* | 1310.7* | 255 |

*Arithmetic endpoint only; verify applicable reserved-value policy
before treating it as a valid physical observation.

Reject short/excess data, wrong service/PID, invalid hex, absent
response; never manufacture a zero observation from missing bytes.
Test actual acquisition and event/recording path, not only helper.

## B. PID 1F and 7F — distinct counter meanings

References: [DashLogic J1979 PID index](https://www.dashlogic.com/docs/technical/obdii_pids)
and [Pelican J1979 PID index](https://pelican.clutch.engineering/cars/saej1979).
PID 1F is elapsed engine run time since start, not a lifetime total.
PID 7F is a compound accumulated counter response with 13 data bytes.
Byte A reports support for the total, idle and PTO-active counters
(bits 0, 1, 2). The three unsigned 32-bit big-endian words B–E,
F–I and J–M are in seconds. Other bits are reserved in this documented
layout; reject unknown layout or retain explicitly unsupported profile
rather than inventing semantics. Do not equate any of these counters
with wall-clock session duration or infer which PID is supported from
ignition family alone. Verify semantics and saturation/reset rules
against the applicable edition.

Proposed detached fixtures (positive payloads, not raw CAN frames):

| Payload | Expected |
| --- | --- |
| 41 1F 00 3C | 60 s since start |
| 41 7F 07 00 00 0E 10 00 00 00 78 00 00 00 1E | total 3600 s; idle 120 s; PTO 30 s |
| 41 7F 02 FF FF FF FF 00 00 00 00 FF FF FF FF | total unavailable; idle valid 0; PTO unavailable |
| 41 7F 01 01 00 00 01 00 00 00 00 00 00 00 00 | total 16777217 s, other fields unavailable |

Negative controls: truncated multi-frame payload, excess bytes,
wrong service/PID, reserved-mask 08 under this profile, explicit
NO DATA, independent ECU support. For 1F and 7F, use separate
labels and typed observations. If 1F is unsupported, report it as
such rather than silently substitute 7F. No extra automatic requests
or support claim introduced by this note. Test transport reassembly
separately, then exact service/length/support and per-ECU/session ownership.
Preserve existing behavior only where semantically correct.

## C. Counter precision

[PID A6 public reference](https://github.com/evrenonur/obd2-elm327-pid-reference/blob/master/OBD2_Complete_PID_Reference_EN.md)
describes the four-byte unsigned odometer value scaled by 0.1 km;
verify edition and reserved values before expanding support.
The raw 32-bit word should be retained, and scaling should be
performed in f64 or exact decimal/fixed-point representation.
IEEE-754 binary32 cannot represent every u32 integer: exact integer
precision is limited to 24 significant binary digits. Do not change
all Scalar values indiscriminately; design a narrow exact-counter
representation and audit serialization, graph, preferences, events,
Slint and backwards-compatible recording/replay.

Independent numerical reproduction using ECMAScript Math.fround
(binary32), not execution of OBDium:

| Raw word | Binary32 integer | Exact odometer km | Binary32 scaled km |
| ---: | ---: | ---: | ---: |
| 16777216 | 16777216 | 1677721.6 | 1677721.625 |
| 16777217 | 16777216 | 1677721.7 | 1677721.625 |
| 4294967295 | 4294967296 | 429496729.5 | 429496736 |

For example 41 A6 00 12 D6 87 = 123456.7 km; do not round the
stored value to an integer just to fit a card. Presentation formatting
may round intentionally if it does not overwrite canonical evidence.
Test adjacent words across the precision boundary, zero, exact maximum
raw word (arithmetic only), wrong length/service and display/export
roundtrip. Do not infer odometer fraud or physical condition from
a single ECU measurement or a discrepancy between counters.

## Handoff and acceptance

Coordinate with #21/#26 and the existing PID integrity work
(#132/#134). Search active branches before editing. Regression tests
must use independent expected values, production acquisition fixtures,
typed absence vs real zero, independent ECU identity and generation,
and recording/presentation behavior. Pinned rustfmt, Clippy, Rust
tests and Windows/Linux CI must pass on the actual correction head.
No claim of a runtime fix, physical validation, merge or completed
roadmap criterion. Documentation rollback: revert this note alone.
