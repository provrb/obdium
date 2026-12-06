# AUTO-035 — normalized offline field decoder (F10.01/F10.03)

2026-12-03. REVIEW candidate; stacked on #152, base a090dae914b04f2eca0b2cff75cde9fcce525af2.

Original Rust implementation with existing serde/thiserror. Bounded strict JSON profile, one UDS read DID, exact normalized application payload length, positive 62/DID correlation, negative NRC/pending distinction, one-based byte position, unsigned 1–4 byte and signed 1–2 byte fields, endian per field, raw and explicit unit retained, finite (raw * step + offset) / divisor, atomic multi-field result. Seven synthetic regression functions. No command construction, transport, automatic ECU selection or activation. No copied source or proprietary definitions.

Source: pinned cedricp/ddt4all@09a39795725b7e510041436cdde3b1d65609142c, ecu_data.py and prior AUTO-035 evidence. Normalized schema is deliberately not the DDT individual JSON/XML format; exact length is not DDT minbytes. Bit offsets, shiftbytescount, enumerations, arbitrary formulas, non-byte-aligned fields, other protocols and archive loading remain unsupported. Session/source correlation, source rights and actual definition verification must precede any live integration. Unknown unit text retained without guessing a physical quantity. Synthetic DID is not a vehicle profile.

Rule 22: no local Rust 1.100.0 or Docker. Hosted formatter/CI required; no RED/GREEN or hardware claim. No new dependencies. #13 remains frozen. Rollback: revert this functional commit. Slint port follows reviewed shared-core integration; no duplicate implementation.

## Explicit normalized bit windows

Follow-up to #153 after exact candidate 9737a284 passed hosted format, House Rules, headless core and CI (runs 47120383212, 47120383136, 47120383161, 47120383263). Optional bit_window has lsb_offset and bit_count, applied to the numeric container after its explicit byte order. Checked nonzero width and end position, 1–32 unsigned bits, signed within existing 1–2 byte container gate; two's complement sign is relative to the selected window. Omitted window preserves existing full-byte semantics. Four additional synthetic regression functions cover crossing byte boundaries, differing endian, signed bounds, single bit, full 32-bit unsigned and hostile definitions.

Pinned DDT4All ecu_data.py getHexValue selects big-endian bits from the MSB side of the wire string. Its little-endian branch shifts/masks the big-endian slice then reverses the selected value bytes; partial multi-byte fields cannot be assumed equivalent to conventional little-endian numeric assembly. Do not silently map DDT bitoffset into lsb_offset; signed partial DDT field semantics also remain unverified. No raw schema support, source mapping, session activation or new dependency. New exact-head CI and review required; no local RED/GREEN.
