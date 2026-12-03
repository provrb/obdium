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
