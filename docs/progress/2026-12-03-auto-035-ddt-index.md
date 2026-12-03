# AUTO-035 — Offline DDT catalogue identity index

2026-12-03. IN_PROGRESS. F10.01–03/F10.05, #24/#26/#33.
Base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

Research source pinned cedricp/ddt4all@09a39795725b7e510041436cdde3b1d65609142c:
- src/ddt4all/core/ecu/ecu_database.py: db.json is a map keyed by
  member reference; autoidents is an array, fields diagnostic_version,
  supplier_code, soft_version, version. ZIP path appends the final
  identity twice, including empty identity case.
- ecu_ident.py: approximate and prefix comparisons can match nonidentical
  versions; concatenated identity strings are not collision-proof keys.
- tests/unit/core/ecu/test_ecu_database.py: full project codes retained,
  logical addresses encoded in hex strings, missing archive nonfatal.
- ecu_file.py: individual JSON definitions use different autoident field
  names (diagversion/supplier/soft/version). Do not interchange schemas.
- data_item.py / ecu_data.py: firstbyte is one-based, bitoffset, item
  endian override and signed scaling require independent fixture tests.
  Upstream v3.1.5 release records a little-endian 16-bit fix (#1919).
  Do not assume DBC Motorola bit numbering or use arbitrary formulas.

Official releases https://github.com/cedricp/ddt4all/releases identify
ecu.zip as separately distributed; GPL-3.0-or-later code does not establish
redistribution rights for the OEM database. #13 staged catalog remains frozen.
No OEM data, external code or translations copied by this change.

Implemented original Rust importer of already extracted db.json bytes,
with existing serde dependencies. Bound input size, target count, field
length and per-target list sizes. Duplicate JSON map keys/known fields,
case-colliding member names and unsafe references reject the whole index.
Strict flat JSON member subset, explicit logical hex address, exact
project/protocol/identity tuples. Deduplicate identical identities within
one member; retain ambiguity across different members. Empty identities
are inventory only. No selection by VIN alone or prefix fallback.
No filesystem/archive/XML reader, executable requests, profile activation,
network/adapter I/O, persistence or hardware support. A unique candidate
is not a verified definition or permission to query.

Six synthetic regression functions. Rule22 local pinned formatter and
Rust/Docker unavailable: hosted format/CI required, draft pending review.
No local execution, new dependencies or merge. Native carry-forward after
checks. Next independent slices: rights-cleared user-supplied archive
inventory with traversal/size bounds; strict individual JSON read-only
field decoder and synthetic signed/endian/scale fixtures; XML parser
review; exact session/ECU identity gates; then specific verified diesel
measurements. No arbitrary Python expressions or service routines.
Rollback by reverting functional commit.
