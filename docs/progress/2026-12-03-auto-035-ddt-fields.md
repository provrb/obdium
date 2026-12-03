# AUTO-035 — normalized offline field decoder (F10.01/F10.03)

2026-12-03. REVIEW candidate; stacked on #152, base a090dae914b04f2eca0b2cff75cde9fcce525af2.

Original Rust implementation with existing serde/thiserror. Bounded strict JSON profile, one UDS read DID, exact normalized application payload length, positive 62/DID correlation, negative NRC/pending distinction, one-based byte position, unsigned 1–4 byte and signed 1–2 byte fields, endian per field, raw and explicit unit retained, finite (raw * step + offset) / divisor, atomic multi-field result. Seven synthetic regression functions. No command construction, transport, automatic ECU selection or activation. No copied source or proprietary definitions.

Source: pinned cedricp/ddt4all@09a39795725b7e510041436cdde3b1d65609142c, ecu_data.py and prior AUTO-035 evidence. Normalized schema is deliberately not the DDT individual JSON/XML format; exact length is not DDT minbytes. Bit offsets, shiftbytescount, enumerations, arbitrary formulas, non-byte-aligned fields, other protocols and archive loading remain unsupported. Session/source correlation, source rights and actual definition verification must precede any live integration. Unknown unit text retained without guessing a physical quantity. Synthetic DID is not a vehicle profile.

Rule 22: no local Rust 1.100.0 or Docker. Hosted formatter/CI required; no RED/GREEN or hardware claim. No new dependencies. #13 remains frozen. Rollback: revert this functional commit. Slint port follows reviewed shared-core integration; no duplicate implementation.
