# AUTO-020 — Distinguish valid PID values, unavailable fields and missing replies

Date: 2026-12-03. Status: REVIEW (knowledge only). Runtime corrections remain
open under F03.08/F05.01/F05.02 and #21/#26/#33. Coordinate with existing
native extraction and PID validation branches; no parallel runtime fork.

## Source evidence

Main at [b661da99](https://github.com/croquete1/obdium/tree/b661da9930f1db7d139c3de1d0a53bee8aa0ff92)
and native replay candidate #133 at
[b1c45092](https://github.com/croquete1/obdium/tree/b1c45092dcb82300a2e6fe4eb332e014e262cb6e)
were inspected on 2026-12-03. Findings concern retained core methods, not
a claim that the native preview already presents these PIDs.

- [Main diagnostics.rs:452–455](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/pid/diagnostics.rs#L452-L455)
  and [native diagnostics.rs:442–445](https://github.com/croquete1/obdium/blob/b1c45092dcb82300a2e6fe4eb332e014e262cb6e/backend/core/src/pid/diagnostics.rs#L442-L445):
  `warm_ups_since_codes_cleared` assigns Unit::NoData to valid measurements.
  [Scalar Display](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/scalar.rs#L128-L135)
  renders that unit as NO DATA; the legacy stats card separately emits
  the unit string and rounded numeric value (stats.rs:29–39, 582–596).
  Therefore the count is misclassified even if a particular UI renders
  its numeric field. Do not equate a valid count with Unit::Unknown either.
- [Main fuel.rs:59–69, 105–119](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/pid/fuel.rs#L59-L119)
  and [native fuel.rs](https://github.com/croquete1/obdium/blob/b1c45092dcb82300a2e6fe4eb332e014e262cb6e/backend/core/src/pid/fuel.rs#L59-L119):
  FuelSystemStatus maps 0 to a definite engine-off statement and uses
  unchecked A/B extraction after checking only nonzero payload size.
- [Main air.rs:147–175](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/pid/air.rs#L147-L175)
  and [native air.rs:147–175](https://github.com/croquete1/obdium/blob/b1c45092dcb82300a2e6fe4eb332e014e262cb6e/backend/core/src/pid/air.rs#L147-L175):
  compound MAF arithmetic is correct but byte extraction is unchecked;
  the comment incorrectly describes unsupported sensors as returning zero
  even though the implementation initializes their values to NoData.
- [Response::get_component](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/response.rs#L275-L293)
  substitutes numeric zero for a missing component and can panic on
  invalid conversion. This is a risk for retained unchecked consumers;
  no claim that every malformed wire reply reaches the helper.

## Sources and edition boundaries

Consulted 2026-12-03:
[DashLogic PID listing](https://www.dashlogic.com/docs/technical/obdii_pids),
[Pelican J1979 parameters](https://pelican.clutch.engineering/cars/saej1979/parameters),
[CSS Electronics PID overview](https://www.csselectronics.com/pages/obd2-pid-table-on-board-diagnostics-j1979),
[python-OBD command reference](https://python-obd.readthedocs.io/en/latest/Command%20Tables/).
For historical context only, [ISO 15031-5:2006 metadata](https://www.iso.org/standard/38271.html)
and the publicly indexed historical B.36 definition provide the saturating
counter contract; modern applicability requires edition/profile verification.
No third-party source, tables, databases or vehicle logs are imported.

PID 03 references differ in coverage of reserved/extended status values:
do not silently extend the historical five-state decoder to modern
bank-specific codes without an applicable definition. The broader
reference explains zero as no state reported (system not running or
absent), whereas the narrower listing does not enumerate zero as a
normal loop state. Both support avoiding a definite engine-off inference.

## A. PID 30 — warm-up count

Exact positive Mode 01 payload: 41 30 followed by one unsigned byte.
Represent a valid count with an explicit count unit or typed integer
measurement, distinct from NoData and Unknown. No unit preference
conversion; preserve the integer and ECU. The wire counter saturates
at 255; at that value the actual count can be greater. Never infer a
rollover or exact elapsed time. The count is not evidence that a
particular person cleared a DTC, or that a specific DTC was cleared.
Audit related counters 21/31/4D/4E separately for their own units,
reset/saturation semantics and lengths.

Synthetic independent expected outputs:

| Payload | Outcome |
| --- | --- |
| 41 30 00 | valid 0 |
| 41 30 0A | valid 10 |
| 41 30 FE | valid 254 |
| 41 30 FF | valid saturated 255 (255 or more) |
| 41 30 | invalid length |
| 41 30 01 00 | invalid length |
| 41 31 01 / 42 30 01 / 41 30 GG | invalid header or hex |
| NO DATA | unavailable, not zero |

Acceptance: assert decoded type, value, display, emitted card/native
observation, serialization roundtrip and absence handling. If adding a
Unit enum variant, inspect exhaustive matches, preference conversions,
custom PID configuration, replay/recording and old serialized settings.
Prefer a narrow backward-compatible representation and no new dependency.

## B. PID 03 — fuel system status

Under the documented two-byte layout, require 41 03 plus two complete
status bytes; verify the profile before allowing other lengths. Decode
each independently. Zero means no active status reported, not evidence
that the engine is off; retain raw zero. Historical 01/02/04/08/10 are
distinct defined loop states. Unknown/reserved or newer profile-specific
values are typed as such, with raw byte preserved; do not guess a state
from an arbitrary bit pattern. Missing data, malformed input, unsupported
PID and a valid zero field must remain distinct. Do not infer bank
assignment from the system index without profile evidence.

Synthetic acceptance:
- 41 03 02 00 -> system 1 closed loop; system 2 no active status reported.
- 41 03 00 04 -> system 1 no active status; system 2 driving-condition
  open loop.
- 41 03 00 00 -> two zero states, engine running status unknown.
- 41 03 01 / 41 03 02 GG / 41 04 02 00 / NO DATA -> typed failure/absence,
  never a manufactured zero field.
- 41 03 20 80 -> preserve bytes as unknown under the historical profile;
  implement newer semantics only under an independently verified profile.

## C. PID 66 — compound MAF sensor values

The documented payload is 41 66 plus five bytes. Byte A masks 01 and 02
indicate support for MAF A/B; B/C and D/E are unsigned big-endian
words, each divided by 32 g/s. Under this profile the upper six bits
are reserved; verify profile-specific handling and fail closed on
unrecognized layout rather than inventing support semantics.
This scale is distinct from PID 10 and its PID 50 configuration
contract (AUTO-013, #104/#124); do not apply that configuration to 66
without specific evidence. Do not select or combine sensors silently.

| Payload | MAF A (g/s) | MAF B (g/s) |
| --- | ---: | ---: |
| 41 66 03 04 00 08 00 | 32 | 64 |
| 41 66 01 00 00 FF FF | 0 | unavailable |
| 41 66 02 FF FF 00 20 | unavailable | 1 |
| 41 66 03 FF FF FF FF | 2047.96875 | 2047.96875 |
| 41 66 00 04 00 08 00 | unavailable | unavailable |

Reject truncated 41 66 03 04, excess bytes, wrong service/PID, invalid
hex and reserved-mask input under this profile. Unsupported field bytes
are not measurements even if nonzero. Use checked_pid_data::<5> only
after transport/session validation. Verify each ECU independently,
including CAN identifier width and freshness; do not infer source
from a flattened payload. Unit tests must cover the real acquisition
path with a fake transport, not only detached helpers.

## Handoff and limits

Coordinate runtime changes through #21/#26, with F05.02 counters and
F05.01 PID validation. Existing #124 is an independent PID 0B/10 scale
candidate; #132 addresses the analogous PID 74 field-layout error.
Search open/closed work again before editing. Audit similar unchecked
accessors, but do not assume every caller is affected identically.
No automatic retries, additional vehicle operations or new dependencies.
The old scalar fallback is not proof of actual malformed-frame
acceptance without a production-path reproduction.

Static inspection and independent arithmetic only; the listed tests
are proposed and not executed. No application compilation, hardware
validation, merge, or roadmap closure claimed. Review and exact-head
CI remain required. Rollback: revert this documentation only.
