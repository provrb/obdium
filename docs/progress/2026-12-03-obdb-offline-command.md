# F10.01–03 / F23.04 — OBDb offline command importer

Status: IN_PROGRESS (partial; #161, #24, #33). Stacked on #153, not live support. No change to canonical roadmap state until coordinated integration.

## Source review (2026-12-03)

- OBDb signals schema: https://github.com/OBDb/.schemas/blob/main/signals.json (Git blob b6e845beb8eca05106d01bb1c24467f971072bb1). Selected command fields: hdr, rax, cmd, freq, signals. Numeric format fields include bix, len, blsb, sign, min/max, mul/div/add, unit. Extra routing/session/filters, enums, null thresholds and synthetic values are NOT implemented here.
- Pelican format documentation: https://pelican.clutch.engineering/handbook/obd/extended-pids/format — scale order is raw * mul / div + add, different from DDT. Unlike display clamping described there, reject out-of-range values so diagnostic evidence is not fabricated.
- OBDb SAEJ1979 README blob 235a77052741419d6956cc430480375759b8b06f: data indexing starts at the parameter data (standard RPM example); no redistribution in this slice. Confirm each OEM offset/byte order with independently verified fixture before live use.
- Observed Ford Mustang signalset (https://github.com/OBDb/Ford-Mustang/blob/main/signalsets/v3/default.json, blob ef01bc7be940340d4c35106a4675390af5981614): 297 Mode 22 command objects, including filters, session/flow-control and enum/null semantics. Toyota bZ4X (https://github.com/OBDb/Toyota-bZ4X/blob/main/signalsets/v3/default.json, blob 52fe7731b2544c0150dadbc8cd49697704f00160): 69 Mode 22 objects, including extended addressing and synthetic metadata. Counts describe source files, not supported commands or vehicles. OBDb requests product distributors contact the project; review per-repository rights, attribution, compatibility and source provenance before any distribution. No copied definitions, licenses or data files shipped here, no outreach.

## Scope and next integration

Strict selected-command JSON only, explicit 11-bit source/target identifiers, one read-only UDS DID, byte-aligned 8/16/24/32-bit fields (signed width limited by #153 to 8/16 bits), independent exact response length, bounded metadata and source-correlated decode. Reuse ReadProfile for raw integer, identity, response length and negative status. Preserve source-specific scale order and unit token; no clamping. Unsupported fields including year filters, extra session commands, polling options and partial bitfields fail closed. No extraction from full signalset yet, no claim of license or exact identity, no transport or scheduling. CAN identifier is supplied by caller, not proof of actual source. Synthetic fixtures only. Next: whole-file context and version/filter validation, source provenance and exact ECU variant match, further bit/signed/null/enum semantics only with verified fixtures, then port to canonical native core as F22 integration permits.

No local official Rust toolchain or vehicle used, no RED/GREEN claimed. Hosted Rustfmt/Clippy/tests and independent review required. No merge to main or bypass of #153/#155. Rollback by reverting the isolated importer and registration commits.


## Follow-up — bounded full signalset envelope and multibrand survey

Initial importer HEAD 016ec9ee702228d8d3dce170a309582c7f1980eb: hosted core probe [47226090490](https://github.com/croquete1/obdium/actions/runs/47226090490), Rustfmt [47226090432](https://github.com/croquete1/obdium/actions/runs/47226090432) and House Rules [47226090462](https://github.com/croquete1/obdium/actions/runs/47226090462) passed. Full CI 47226090545 was still in progress at observation. New source commit c934cb1b9e8a7fa93855001db5ec29c824eb9692 requires fresh exact-head checks.

The new offline envelope selector enforces 4 MiB and 4096-command limits; validates JSON object key uniqueness before conversion to Value (including nested/unselected objects); requires explicit CAN11 request ID, response ID, DID and independently established response length. It rejects root diagnosticLevel and unknown root keys; ignores only non-executed notice/ECU descriptions/signal groups/synthetics (no computation or UI integration). Duplicate request-header/DID candidates are ambiguous even if one has a different reply address or a filter. Do not select first or infer a vehicle from a catalog filename. The selected object goes through the previous strict importer, so unsupported selected routing/session/enum/filter semantics still fail closed. Explicitly exclude F190 per OBDb schema's privacy restriction; standardized VIN reading is a separate existing path. Seven further synthetic regression functions (14 total), no local execution.

Additional OBDb v3 default.json source inspection (counts of command objects, not supported measurements):

| Repository under https://github.com/OBDb/ | Commands | Mode 22 | Git blob | Semantics observed requiring future validation |
| --- | ---: | ---: | --- | --- |
| Volkswagen-ID.4 | 251 | 251 | 6fb2097a4f556760bf42ba7861494f32489c9a8b | priority/tester addresses, filters, enums |
| BMW-i3 | 43 | 43 | 14ec8aea7421a512eaa4ccd95fe223ec97a33ba5 | extended addressing, null thresholds |
| Hyundai-IONIQ-5 | 39 | 38 | b6a4aab934d8508dbfa9908fb0eff1d452456ee5 | flow control, filters, null thresholds |
| Kia-EV6 | 39 | 38 | 654c427413d76a7918bd47e1ee4c2d35adec9aea | flow control, filters, null thresholds |
| Chevrolet-Bolt-EV | 294 | 294 | 8cdcae30ebda5683ee41d8717cae1e7a2ff2cbd3 | filters, enums |
| Nissan-LEAF | 43 | 34 | 839237052a45d7e656275d23909eef67f37e888f | root diagnosticLevel, other services |
| Honda-Civic | 266 | 266 | 9f92d7725ec1861f96d0ccaa5176dda61392e7bc | filters, null thresholds, enums |
| Tesla-Model-3 | 0 | 0 | 6c87afd4224c8ad52552e9e21bf99585dfb47903 | empty source; no coverage claim |

Source path for each: signalsets/v3/default.json. Combined with earlier Ford Mustang and Toyota bZ4X survey: 10 repositories, 1341 command objects (1330 Mode 22). No data imported into repository; no vehicle compatibility proved. OBDb requests product distributors contact them before launch; rights and source obligations remain to be reviewed per dataset. Future: versioned source/vehicle/ECU evidence, documented filter semantics, independent unit/scale/endianness fixtures, then supported 29-bit and extended addressing paths. No automatic live read, no new dependency, no merge. Retain draft pending official CI and review.

## Follow-up — command metadata found in published signalsets

A structural check of 33 public OBDb model repositories (rules replicated in a throwaway script, Rust importer not executed) found that all 5980 Mode 22 command objects were rejected, almost always because of `dbg` or `dbgfilter`. Synthetic fixtures did not contain these keys. The importer now accepts `fcm1`, `dbg` and `dbgfilter` and preserves them in the profile. The [command documentation](https://pelican.clutch.engineering/handbook/obd/extended-pids/command) describes `fcm1` as enabling flow control and `dbg` only as debugging responses; `dbgfilter` has no documented meaning. Neither debug key is interpreted as vehicle support.

Excluding Nissan-Leaf (root diagnosticLevel), 3199 of 5946 objects across 21 models are estimated to fit structurally. This is not OBDium coverage. Model-year `filter`, extended/29-bit addressing, bit fields, enumerations and null thresholds still fail closed. OBDb does not supply the exact response length the importer requires, so automatic use remains blocked on another verified source.

## Follow-up — addressing, bit fields, null markers and year selection

Behaviour was checked against the OBDb reference decoder and its tests (`python/can/signals.py`, `test_receive_address.py`, `test_null_bounds.py` in OBDb/.schemas, CC-BY-SA-4.0). No code or data was copied.

- 29-bit request/reply identifiers and ISO-TP extended addressing. 11-bit and 29-bit identifiers never compare equal; the extension byte is part of the ECU address.
- MSB-first bit fields up to four bytes, reusing the `ReadProfile` bit window.
- `nullmin`/`nullmax` produce an explicit "no value", distinct from zero and from range errors. An omitted `min` is now zero, as in the source format.
- `select_reads` lists the reads for one ECU address and model year, with a reason for each rejected definition. An unknown year never selects a filtered variant.

Two deliberate differences from the reference: out-of-range values are errors instead of being limited, and a filter with equal `from` and `to` matches only that year.

The same 33-repository structural check now estimates 5306 of 5980 Mode 22 objects across 29 models. This is not validated vehicle support. Still rejected: missing reply address, session changes, enumerations, signed fields over two bytes and custom timeouts.

Automatic selection remains partial: choosing the signalset from a verified VIN/ECU identity belongs to F23.02, and the exact response length still needs a verified source. ODX/PDX import and DoIP are not implemented here.

## Follow-up — observed response length

OBDb does not publish exact response lengths. `ObdbRead::bind_observed` uses the length of the complete payload reassembled by the transport and still rejects anything shorter than the declared fields. This removes the length blocker for automatic reads, but is weaker variant evidence than a verified exact length; `bind` remains available for that.
