# AUTO-034 — NOx, SCR history, DEF sensor and OEM particulate evidence

2026-12-03. IN_PROGRESS. F03.08/F05.01, #21/#23/#24/#26/#33.
Continuation of AUTO-033 on existing #149, parent 6da16e0a.
No new PR or dependency. Existing six decoder regressions retained.

## Standard-profile additions

- 83: nine bytes; low four bits are support, four unsigned BE ppm
  words in B1S1/B1S2/B2S1/B2S2 order. The upper nibble is reserved
  in older descriptions, no-result flags in later descriptions.
  Require explicit NoxLayout; never infer profile from a frame.
  Preserve no-result, unsupported and measured zero separately.
- 88: thirteen bytes, A bit 7 active, low nibble current reasons.
  B/C low and high nibbles give four consecutive history blocks.
  D/E current active distance, F/G current block total, H/I,
  J/K, L/M previous active distances. Preserve out-of-profile
  words without presenting them as valid distances. No history
  reset or claim that a bit proves a presently active fault.
- 94: twelve bytes, A bit 0 warning supported, bits 1..5 support
  five hour counters. B bit 0 warning; bit pairs 1..2, 3..4,
  5..6 levels 1..3 with inactive/enabled/active/unsupported.
  C/D through K/L are the respective quality, consumption,
  dosing interruption, EGR and monitoring counters. FFFF is not
  65535 operating hours; preserve unavailable encoding, and
  distinguish a missing support bit from a supported value of zero.
  FFFE is the historical upper numerical encoding; saturation
  meaning depends on profile and applicable regulation.
- 9B: four bytes; lower A bits 0..3 support fluid type,
  concentration, temperature and level; upper nibble fluid-type
  code. B quarter-percent concentration, C minus 40 Celsius,
  D level raw/255 x100%. Unknown type codes remain raw typed
  encodings; do not publish concentration as a valid reading
  when the supported fluid-type field explicitly reports a fault.

Sources: DashLogic and Pelican HTML technical tables, including
https://www.dashlogic.com/docs/technical/obdii_pids
https://pelican.clutch.engineering/cars/saej1979/parameters
https://pelican.clutch.engineering/cars/saej1979
https://diagprof.com/diagnostic_user/diagnostic-carb_obdii/diagnostic-function/diagnostic-mode01
Historical SAE J1979-DA OCT2011 indexed definitions for 94 report
FFFE upper counter encoding and FFFF unsupported. Public historical
descriptions do not establish current licensed standard or vehicle
acceptance. The SCR distance description in DashLogic repeats B/C
in multiple formulas; independent Pelican bit positions confirm
separate D/E, F/G, H/I, J/K and L/M. No copy of third-party code.

## OEM soot and ash — blocked for wire decoding, not guessed

VW technical tip TT 26-11-01 (NHTSA communication 10238581, July
2023) distinguishes measured and calculated soot, oil ash and
distance since regeneration. Public field logs show the same
display identifier IDE00433 associated with litres for ECU
7P0 907 401 K and grams on a different ECU family. Examples:
https://oemdtc.com/tsb/10238581/
https://forums.ross-tech.com/index.php?threads%2F48813%2F=
https://forums.ross-tech.com/index.php?threads%2F29466%2F=
These logs are semantic evidence only, not a UDS DID mapping.
IDE00433/434/435/436 are display identifiers, not guaranteed wire
addresses. No fixed manufacturer command, guessed conversion,
universal soot threshold, automatic query or derived ash mass.
Do not convert volume to mass without a verified density model.
Keep calculated soot, ECU-reported measured/estimated soot,
ash mass, ash volume and percentage distinct; particulate
concentration in exhaust is not accumulated filter mass.

Acceptance before enabling an OEM definition: verify manufacturer,
engine, ECU HW/SW and calibration, source revision/licence,
request/positive reply identity and length, exact offset,
endianness, signedness, scale, unit and invalid encodings; capture
authorized matching raw fixtures and independent reference
values. Include tests for wrong ECU/profile, malformed payload,
unsupported/invalid/zero, and unit mismatch. Store provenance
per observation, never infer an OEM profile from VIN alone.
No profile mapping currently meets all criteria in this batch.
Coordinate with #24 OEM catalogue and existing #13 DDT4All research.

Five additional regression functions test layout selection, independent
history words, levels and sentinels, DEF sensor fault/precision,
and malformed multi-frame responses. Old tests retained, with 88
removed from unsupported-PID fixture because it is now implemented.
No live acquisition, OEM activation, UI changes, reset, forced
regeneration, service routines or physical test. Pinned local
Rustfmt/Rust/Docker unavailable: rule 22 hosted format/CI alternative.
Draft, exact-head CI and independent review required. Native
carry-forward only through coordinated integration. Rollback
revert AUTO-034 commit, preserving AUTO-033.
