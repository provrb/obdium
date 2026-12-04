# AUTO-022 — OEM DID provenance and false oil-life readings

Date: 2026-12-03. Status: REVIEW (knowledge only). P0 diagnostic-integrity
finding, F03.07/F05.01/F10.01–03; related #21/#24/#26/#33.
Runtime mitigation and applicable vehicle/profile validation remain open.

## Verified source observations

Inspected [main b661da99](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/pid/engine.rs#L195-L259)
and [native #133 345f4966](https://github.com/croquete1/obdium/blob/345f49661c4318695527b56690ceb0ec0a3af811/backend/core/src/pid/engine.rs#L191-L255).
Both retain these methods:

- engine_oil_temp(Mode22): 221154, first data byte minus 40, Celsius.
- engine_oil_pressure(): 221470, first data byte times 3.985, kPa.
- engine_oil_life(): 221940, first data byte directly labelled percent.

The legacy [stats producer](https://github.com/croquete1/obdium/blob/b661da9930f1db7d139c3de1d0a53bee8aa0ff92/backend/src/stats.rs)
calls these methods at lines 108, 317 and 588 and publishes labelled
measurements. The methods do not require a validated OEM profile or
validate the response DID and exact data width before applying the
formula. Command::new_arb constructs an arbitrary message; it does not
establish diagnostic identity or authorization. The retained native
methods are not evidence that the current Slint screens expose them.

This conflicts with roadmap F03.07/F10.03 (no indiscriminate OEM probes,
documented read profiles and addressing). A positive reply alone is not
evidence of the meaning or units of a DID.

## External knowledge and evidence quality

Consulted 2026-12-03:

- [py-uds 5.0.0, DID classification](https://uds.readthedocs.io/en/latest/pages/knowledge_base/did.html):
  the ISO 14229-1:2020 classification identifies 0100–A5FF as OEM-specific.
  All three DIDs are within that range. The service number alone does
  not establish which diagnostic profile or transport the vehicle uses.
- [RealDash GM LS example](https://github.com/janimm/RealDash-extras/blob/master/OBD2/realdash_obd2_gm_ls.xml):
  community configuration associates 1154 and 1470 with oil temperature
  and pressure in a particular GM context. This is a lead, not authoritative
  validation of all ECU variants, formulas, byte widths or redistribution.
- [python-OBD issue #287](https://github.com/brendan-w/python-OBD/issues/287)
  reports 1940 as transmission-fluid temperature on a specific Chevrolet.
  [Independent community implementation](https://github.com/jeffcaldwellca/elm327-obd)
  and [Torque community discussion](https://torque-bhp.com/community/main-forum/transmission-temperature-2/)
  likewise associate 1940 with transmission temperature in GM profiles.
  The latter documents a first-byte-minus-40 temperature formula. These
  are corroborating community leads, not proof of universal OEM semantics.
  The conflict invalidates the universal oil-life interpretation; it
  does not establish a replacement definition for every vehicle.
- [SAE J1979 May 2025 edition metadata](https://saemobilus.sae.org/standards/j1979_202505-e-e-diagnostic-test-modes)
  and [DashLogic J1979 PID index](https://www.dashlogic.com/docs/technical/obdii_pids):
  legacy standardized 01/5C is a separate engine-oil temperature PID.
  Validate its exact one-byte data and positive service/PID under the
  applicable legacy profile; do not infer availability from an OEM DID.
- [udsoncan 1.26.1 service documentation](https://udsoncan.readthedocs.io/en/latest/udsoncan/services.html)
  describes per-DID codec configuration and invalid lengths. Adopt the
  engineering principle, not the Python implementation or fallback
  codec for unknown identifiers. The library's padding tolerance is
  not a universal rule; transport padding must be removed under the
  verified framing contract before application payload validation.

No third-party source, proprietary data or specification tables imported.
No OEM documentation establishing exact applicability was obtained.
Do not activate any OEM definition from these links alone.

## A. Immediate mitigation and profile boundaries

1. For an unidentified vehicle/ECU/profile, prevent automatic dispatch
   of these three OEM requests and return a typed UnverifiedProfile or
   equivalent outcome. If maintaining the legacy scalar API, return
   unavailable and expose the limitation; do not claim ECU non-support.
2. Keep the standard 01/5C path independent; require the actual requested
   service, PID, frame layout and data length. Freeze-frame Mode 02 is
   a separate transaction: query() rewrites some PID requests but not
   arbitrary Mode 22 requests (main obd.rs:1017–1024). Never silently
   publish a live OEM sample as freeze-frame data.
3. Do not automatically replace 1940 with another community DID or
   scan manufacturer identifier ranges. Do not use any arbitrary
   requests for discovery or as a substitute for verified compatibility.
4. Any future OEM decoder requires a lawful versioned profile tied to
   the actual vehicle, ECU hardware/software identity, protocol,
   addressing, session and requested DID. A VIN prefix or CAN ID alone
   is insufficient. Verify exact data layout, byte order, signedness,
   formula, physical quantity, units, validity flags and reserved values.
5. For a profile using the UDS-style single-DID response, require
   positive SID 62, exact two-byte DID echo and exact profile-defined
   data length. Validate transport, source ECU, address width, request
   correlation and generation before decoding. Distinguish negative
   responses and pending replies; do not retransmit automatically.
6. Only a documented read-only profile is in scope. No changes to
   diagnostic sessions, security access, coding, actuators, resets
   or other sensitive operations are authorized by this lesson.
7. For DDT4All/other catalog imports, preserve source/version/hash and
   redistribution rights. Keep unknown/conflicting definitions disabled;
   never choose a definition because a decoded value looks plausible.
   Require explicit and reviewed profile selection, invalidation on
   reconnect or identity change, and independent synthetic fixtures.

## B. Independent synthetic regression proposals

All examples are synthetic application payloads, not vehicle traces.
OEM arithmetic below is illustrative of the cited community profile,
not a new production decoder or verified vehicle support.

| Condition | Expected outcome |
| --- | --- |
| Unknown profile, legacy oil-life method invoked | No OEM dispatch; typed unverified/unavailable result |
| Unknown profile, pressure or extended oil temperature requested | Same guard, no arbitrary command |
| 62 19 40 64, no verified profile | No oil-life percentage or temperature publication |
| 62 19 40 64, hypothetical verified temperature profile using A−40 | 60 °C transmission temperature, never 100% oil life |
| 62 19 40 00, same hypothetical temperature profile | −40 °C arithmetic result if valid in that profile; not a zero-percent oil-life reading |
| 62 19 41 64 in response to a request for 1940 | Reject DID mismatch |
| 62 19 40 or 62 19 40 64 00, hypothetical one-byte profile | Reject truncated/excess application data |
| 7F 22 31 / 7F 22 78 | Preserve correlated NRC; no numerical result or automatic retransmission |
| 41 5C 64, valid standard profile | 60 °C engine oil temperature |
| 41 5C 00, valid standard profile | −40 °C, not automatically unavailable |
| Same DID across two different ECU/profile identities | No cross-profile formula reuse |
| Old-session positive reply after reconnect | Discard; no chart, recording or UI update |
| Freeze-frame view, unavailable OEM profile | No substitution with live OEM value |

Test the actual dispatch and publication paths using fake transport,
including stats card, Slint, recording and replay boundaries where
applicable. Check that the request count does not increase when a
profile is unavailable. Test positive controls for the standard PID
and any separately reviewed OEM profile.

## Handoff and limits

Coordinate runtime mitigation under #21/#26 with the OEM catalogue
work #24; retain F10.01–03 as open. Do not duplicate the active native
migration or introduce automatic OEM probes. This document supplements
AUTO-019/020/021 and ADV-10/11/18, not a new roadmap.

Static source comparison, source-backed interpretation conflict and
synthetic arithmetic only. No Rust changes, application tests, CI
results, physical operations, normative conformance or merge claimed.
Run pinned formatter, Clippy, production-path regressions and active
Windows/Linux CI on the actual correction head. Documentation rollback:
revert this note alone.
