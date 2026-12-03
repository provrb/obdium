# AUTO-013 — Native sensor scaling and ECU provenance

Date: 2026-12-01. Priority: P0 for publishing reliable MAP/MAF measurements.
Status: IN_PROGRESS — documented integration finding; runtime mitigation and
full session integration not yet validated. Related: F03.08, F05.01, F22.05,
[#21](https://github.com/croquete1/obdium/issues/21),
[#26](https://github.com/croquete1/obdium/issues/26),
[#33](https://github.com/croquete1/obdium/issues/33).

## Evidence and scope

- Main inspected at `4ba62051fd3014df2704b3db1517ff71dba164b1`.
- Native candidate [#106](https://github.com/croquete1/obdium/pull/106),
  head `0ef1973958c5f5e2787594471ff7e373d555d2c0`:
  `backend/core/src/live_data.rs::LivePid::decode_data` uses default
  MAP/MAF scales; `adapter_connection.rs::read_live` requests a measurement
  without same-session configuration evidence. Support for 0B/10 does not
  establish which scale applies.
- Detached configured decoder [#104](https://github.com/croquete1/obdium/pull/104),
  head `7db9e7e68c710671bb10c583979a135b93460758`, provides historical
  profile arithmetic and per-ECU matching, not live session provenance.
  Precursor [#103](https://github.com/croquete1/obdium/pull/103) validates
  configuration payloads. These are candidates, not merged acceptance.
- Prior technical sources recorded in #33: SAE J1979 MAY2007,
  tables B60/B61 ([historical copy](https://www.autonerdz.com/yabbfiles/Attachments/1979v3.pdf#page=145));
  [ISO 15031-5:2006 text](https://studylib.net/doc/27478766/iso-15031-5%255b1%255d)
  corroborates the MAP/MAF relationship. These are historical references,
  not a current J1979-DA compliance claim; verify the applicable edition
  and redistribution rights before extending support. No third-party
  source code or specification tables imported.

## Prevention contract

1. Reuse `backend/core/src/pid_support.rs::PidInventory` (or its
   CAN wrapper) for sequential discovery 00, 20, 40. Follow each ECU's
   continuation evidence, never a union of ECUs. Reject missing,
   duplicate, unexpected, malformed or wrong-service replies.
2. Keep the existing inventory's Unknown semantics for unqueried ranges.
   Any inference from a terminal continuation chain requires a separately
   justified contract and regression; do not silently treat an unknown
   PID as unsupported.
3. For the applicable historical profile, 4F provides configurable
   MAP and wideband oxygen/equivalence-ratio maxima; 50 provides the
   MAF maximum. Distinguish verified explicit zero/default, positively
   established non-support, supported configuration, unknown support,
   and failed/missing/malformed configuration.
4. Bind configuration to the exact ECU (including CAN identifier width),
   vehicle, protocol, session generation and applicable profile. Clear
   configuration and associated histories on reset, reconnect, re-probe,
   disconnect or session replacement. Reject late responses.
5. Reuse the validated #104 decoder when compatible; do not duplicate
   scaling formulas in Slint. Preserve raw payload, configuration
   evidence, canonical units and source. No numeric publication, chart
   sample or false success when the applicable scale remains unresolved.
6. Immediate proposed mitigation: reject 0B/10 native acquisition before
   dispatch with a typed unresolved-scale error and expose the limitation
   in selection/session UI. Preserve the six unaffected candidate PIDs
   and default arithmetic unit tests. Do not silently hide the failure
   or mark the affected sensors as unsupported by the vehicle.
7. No automatic retries, write commands, extra dependencies or mandatory
   online services. Any additional read-only capability/configuration
   acquisition must be explicit, bounded and session-owned.

## Synthetic regression matrix (proposed, not executed here)

| Case | Expected contract |
| --- | --- |
| 7E8: MAP 41 0B 7F; 41 4F 00 00 00 4D | Historical configured value 383.490196 kPa, not default 127 kPa |
| 7E8: MAF 41 10 E2 90; 41 50 64 00 00 00 | Historical configured value 885.023270 g/s, not default 580 g/s |
| Explicit zero configuration | Original PID scale only with verified valid same-session evidence |
| Missing configuration or unknown support | Unresolved; no numerical publication or history insertion |
| 41 40 00 03 00 00 | PID 4F and 50 support bits set for that responding ECU |
| 41 40 00 02 00 00 | PID 4F set, PID 50 clear for that responding ECU |
| Failed continuation, duplicate source, wrong service or wrong PID | Reject; do not infer default |
| 7E8 and 7E9 report distinct maxima | Each measurement uses its own ECU evidence |
| Standard and extended CAN identifier of the same numeric value | Do not cross-match address widths |
| Reset/reconnect/re-probe; stale configuration reply | Invalidate old evidence; never publish against new session |
| Temporary guard for both 0B and 10 | No transport request; typed error; no graph sample |
| Six unaffected live PIDs | Existing explicit dispatch and correct scaling remain available |

All payloads above are synthetic; use proper framing for transport fixtures.
Test production acquisition, selector and history boundaries as well as
the detached decoder. Compare RED/GREEN where practical and run official
pinned rustfmt, strict Clippy, core/preview tests and Windows/Linux CI on
the actual integration head. Physical validation remains separate.

## Related prevention finding

The native live decoder currently matches uppercase NO DATA/NODATA only,
whereas readiness uses ASCII case-insensitive comparison. Verify actual
transport normalization before unifying error classification; add exact,
mixed-case and malformed-text controls. Never equate arbitrary malformed
data with explicit NO DATA. This is a separate regression candidate.

## Coordination and verification

See [initial finding](https://github.com/croquete1/obdium/pull/106#issuecomment-7329622168)
and [proposed mitigation](https://github.com/croquete1/obdium/pull/106#issuecomment-7329673632).
This documentation-only slice leaves active protocol/Slint claims intact.
No runtime edits, application builds, hardware tests, independent review
or merge are claimed. Candidate test results are not transferred to a
future integration head. Full correction remains open.
