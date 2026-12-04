# Multibrand diagnostic knowledge — source audit, 2026-12-03

Status: research and acceptance plan only. Related to #24/#33 (AUTO-035) and #26 (F22.05). No vehicle compatibility, data redistribution permission or transport authorization established.

## Shared architecture

Keep Rust and Slint, offline-first. Distinguish standardized emissions OBD-II services from manufacturer-specific diagnostic services. The same DID can mean different things across ECUs and firmware; never choose a definition based solely on a brand, WMI/VIN, logical address, or a responding CAN ID. A generic read profile cannot authorize live access. Preserve source, units, raw bytes, exact session/ECU identity, and uncertainty. A missing unit is not evidence that a quantity is dimensionless. Use an explicit verified dimensionless unit (e.g. "1") in normalized metadata, never fabricate a physical unit.

A future neutral importer must bind source/version/hash, redistribution rights, vehicle/market/platform and ECU hardware/software/calibration identifiers, request/response service and identifier, addressing type, bus/protocol, supported adapter capabilities, exact payload constraints, scale/offset/signedness/byte order and unit. Only explicit selected read operations, with verified session correlation. Keep unidentified, ambiguous, unsupported and unvalidated definitions unavailable for live reads. No automatic discovery via arbitrary DID enumeration, gateway bypass, coding, reset, actuator tests or writes. No source-specific Python runtime.

## Candidate sources (behavior references, not bundled databases)

- DDT4All: https://github.com/cedricp/ddt4all — Renault/Dacia and selected alliance vehicles; XML/JSON schema and identity concepts. Code license does not grant OEM database rights. Already using restricted importer.
- OBDb: https://github.com/obdb ; schema https://github.com/OBDb/.schemas — community vehicle/model signalsets for many brands. Inspect exact schema version, source data provenance and license for each repository; respect attribution and share-alike terms where applicable and verify compatibility with GPL distribution before shipping. OBDb asks product distributors to contact the project. No bundled data or outreach here. A potential offline local adapter needs safe JSON bounds, strict read service validation and a deliberately narrow formula/bit grammar; unsupported commands/formulas must be rejected, not approximated.
- ODXTools: https://github.com/mercedes-benz/odxtools — ODX/PDX diagnostic descriptions can encode service and variant semantics, parameter conversions and communication parameters. Study only legally obtained descriptions; Rust implementation separate from Python tool. XML limits, entity handling and archive validation precede any import.
- EDIABASLib: https://github.com/uholeschak/ediabaslib — BMW/VAG protocol behavior; do not assume BMW job files or manufacturer data are redistributable.
- KW1281Test: https://github.com/gmenounos/kw1281test — legacy VAG K-line behavior; KW1281 block handshake is not generic ISO 9141-2 emissions OBD. Require protocol-specific simulator and appropriate adapter before supporting.

## Coverage worklist (all OEM coverage unvalidated here)

| Candidate families | Research/acceptance focus |
| --- | --- |
| Renault, Dacia, Nissan, Infiniti | DDT variants where applicable; independent OEM identity, CAN/KWP/UDS; do not infer Nissan support from Renault |
| VW, Audi, SEAT, Skoda, CUPRA | KW1281/TP2.0 legacy, UDS/ODX modern, platform-specific hardware |
| BMW, MINI | K-line/D-CAN and Ethernet/DoIP variants, actual adapter and ECU identity |
| Mercedes-Benz, Smart | ODX/UDS and DoIP variants |
| Peugeot, Citroen, DS, Opel/Vauxhall | KWP/UDS variants; distinguish legacy GM and later PSA platforms |
| Fiat, Alfa Romeo, Abarth, Jeep, Chrysler | platform-specific profiles and gateway restrictions; no bypass |
| Ford, Lincoln | HS-CAN/MS-CAN, adapter capability, exact vehicle region and ECU |
| Toyota, Lexus | hybrid/EV and powertrain profiles; no assumptions based on generic OBD |
| Hyundai, Kia, Genesis | per-generation hybrid/EV/powertrain identities |
| Honda, Acura, Mazda, Mitsubishi, Subaru, Suzuki | per-platform address/response and scale evidence |
| Chevrolet, GMC, Cadillac | GM platform-specific identities |
| Volvo, Polestar, Tesla | platform-specific EV data and diagnostic access, no implied OBD-II support |

Start with offline synthetic fixtures and a common normalized model; require unique exact identity match, positive and negative controls, malformed/oversized inputs, explicit missing versus unitless values, non-finite scale rejection, raw bytes, and source-specific provenance. Record actual observed compatibility only per vehicle/market/ECU/protocol/adapter/OS with lawful traces and authorized human hardware testing. These are candidates, not promises. No new runtime dependency or release in this follow-up.
