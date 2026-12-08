# AUTO-019 — PID 74 turbocharger RPM and field support

Date: 2026-12-02. Status: REVIEW (knowledge only); runtime correction remains
IN_PROGRESS under F03.08/F05.01, #21/#33, coordinate #96 and #26/#122.
Priority P0 for diagnostic integrity; not a claim of vehicle safety or coverage.

## Confirmed source discrepancy

- [Main b661da99, exhaust.rs:59–67](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/pid/exhaust.rs#L59-L67) requests 0174 and computes 256*A+B. This consumes the support byte as speed and omits the scale.
- [Native candidate c2672480, exhaust.rs:59–67](https://github.com/croquete1/obdium/blob/c26724803bc8d517cc03ed9ac46956fe0597eac2/backend/core/src/pid/exhaust.rs#L59-L67) retains the same implementation. This is a migration regression risk, not proof the Slint preview exposes the reading.
- [Main stats.rs:60–69](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/stats.rs#L60-L69) consumes the legacy result under the generic label Turbocharger RPM.
- #96 also retains this method; its existing exhaust/boost validation scope
  is the appropriate coordination point, not a second stacked runtime PR.

## Evidence and corrected contract

Consulted 2026-12-02: [DashLogic J1979 PID listing, PID 74](https://www.dashlogic.com/docs/technical/obdii_pids), [Pelican J1979 parameters TCA_RPM and TCB_RPM](https://pelican.clutch.engineering/cars/saej1979/parameters), and the [SAE J1979 MAY2007 edition metadata](https://saemobilus.sae.org/standards/j1979_200705-e-e-diagnostic-test-modes).
The two independently maintained HTML references agree on the speed fields
and factor. The historical profile must be checked against the applicable
edition before claiming current compliance; no specification tables or
third-party implementation are redistributed here.

For a positive Mode 01 response to PID 74, require exactly five data bytes
after 41 74. In the documented layout, bit masks 0x01 and 0x02 in A denote
support for turbo A and B respectively; B/C and D/E are their respective
unsigned big-endian words, each scaled by 10 rpm. Preserve real zero,
do not compute speed from support flags, and do not publish unsupported
fields even if their bytes are nonzero. Upper bits are reserved in this
profile: reject unexpected bits or explicitly report unsupported profile,
rather than inventing semantics. Verify profile-specific reserved-bit
policy before enabling broader editions.

Use checked_pid_data::<5> only after positive service/PID correlation
and transport validation. A detached decoder can return two optional
typed measurements; do not silently select turbo B when A is unsupported.
Existing single-scalar consumer may be narrowed to explicitly labelled
turbo A (NoData for unsupported A) pending review; do not expand requests
or advertise dual-turbo support until presentation and session ownership
are implemented. Preserve ECU identity, CAN address width, generation,
age and raw evidence through any multi-ECU publication. The old checked
payload helper alone does not establish those properties. Freeze-frame
Mode 02 remains a distinct contract, not accepted as a live Mode 01 reply.

## Independent synthetic regression vectors

These are independently calculated payloads, not vehicle captures.
Use valid transport framing separately; expected values are exact integers.

| Positive payload (hex) | A rpm | B rpm |
| --- | ---: | ---: |
| 41 74 03 27 10 4E 20 | 100000 | 200000 |
| 41 74 01 00 00 FF FF | 0 | unavailable |
| 41 74 02 FF FF 00 01 | unavailable | 10 |
| 41 74 03 FF FF FF FF | 655350 | 655350 |
| 41 74 00 27 10 4E 20 | unavailable | unavailable |

Negative controls: truncated 41 74 03 27 10 4E, extra data after the
five bytes, wrong service 42, wrong PID 75, non-hex text, explicit NO DATA,
and flags 04 under the documented reserved-bit contract. Reject malformed
input; distinguish missing/unsupported from zero. Add distinct ECUs with
different A/B support, stale generation and disconnected results, and
verify the actual stats/UI consumer never displays a fabricated speed.
For the first vector the legacy arithmetic gives 807, not either speed.

## Related lessons / boundaries

- A support bitmap inside a PID is independent of the PID discovery
  bitmap. A supported PID does not imply every measurement field exists.
  Audit other compound PIDs (73, 75, 76 and related fields) individually;
  do not apply the PID 74 layout or scale universally.
- Keep host serial timing, ISO-TP transport errors and diagnostic
  application waiting distinct. The [Linux ISO-TP documentation](https://kernel.org/doc/html/latest/networking/iso15765-2.html)
  distinguishes receive timeout, sequence mismatch, padding error,
  flow-control timeout and overflow. A SocketCAN ISO-TP socket delivers
  reassembled payloads, unlike raw CAN frames; avoid double reassembly.
  Its documented limitations are implementation-specific, not universal
  standard rules. This complements AUTO-010/ADV-07, not a new driver
  implementation or requirement to change #97/#123/#125.

## Verification and handoff

Static inspection of exact revisions and independent arithmetic only.
No Rust changes, new dependencies, test execution, hardware access,
licence import, or production acceptance. The proposed vectors must
be implemented and run against the actual corrected legacy/native
consumers with pinned rustfmt, Clippy, tests and Windows/Linux CI.
Coordinate with #96 and #21/#26 before runtime edits; leave canonical
roadmap criteria open. This separate note avoids conflicts with active
roadmap editing. Rollback: revert documentation only.
