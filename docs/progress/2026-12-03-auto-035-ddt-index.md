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

## Follow-up audit — AUTO-035 identity completeness

Pinned ecu_database.py XML path constructs placeholder identity values
00 / ?????? / 0000 / 0000 when no AutoIdent exists. Catalog inventory
must not equate placeholders with observed exact ECU identity. Retain
these entries for inspection, reject question-mark fields and invalid
hex diagnostic versions as incomplete match evidence. Also bound lookup
project/protocol values. Do not blanket reject legitimate zero-version
components. Two new synthetic regressions: placeholder/incomplete lookup,
and concatenation collision between distinct identity tuples.

## Next decoder slice — source behavior and independent acceptance

Pinned ecu_data.py getDisplayValue applies (raw * step + offset) /
divideby, not raw * step / divideby + offset. Signed handling in the
reference only implements byte widths one and two; do not silently
extend to arbitrary signed bitfields without evidence. Validate even
hex length before converting pairs; malformed input must not yield a
partial measurement. Item endian overrides the ECU default, firstbyte
is one-based relative to the application payload, not the CAN frame.
ecu_request.py stores minbytes, shiftbytescount, replybytes,
manualsend, send/receive data items and deny_sds separately. Do not
interpret minbytes as exact payload length or permission to dispatch.
A receive-only decoder must verify the request and positive reply
identity and profile, and reject unsupported shift semantics, writes,
dynamic send fields and arbitrary expressions. The upstream fixture
is structural evidence only, not a licensed production ECU definition.

Independent synthetic controls for the future Rust field decoder:
raw 100, step 2, offset 10, divisor 5 => 42 (not 50);
bytes 34 12 => 4660 little endian and 13330 big endian;
signed two-byte FF FF => -1, 00 80 little endian => -32768;
missing second byte, zero divisor, nonfinite scales and wrong
positive-response header => typed failure. For DPF/SCR, keep measured
vs estimated soot, ash mass vs volume, and reported fluid concentration
as separate physical quantities. No guessed OEM address, copied data,
or real vehicle operation. Signed non-byte-aligned fields, per-request
shift, arbitrary-width text and XML/ZIP loading remain separate gates.

Eight synthetic test functions in this candidate; no local Rust toolchain.
Exact-head hosted formatter and CI still required before ready.

## 2026-12-04 — hostile index robustness

Invalid member names now produce a constant typed error instead of cloning
and displaying untrusted keys. The two per-target lists use a Serde visitor
that retains at most 256 typed items and rejects an additional item before
allocating it as a typed element. The existing 16 MiB input cap remains.
Regression functions: invalid_member_errors_do_not_echo_untrusted_names
(oversize and ESC/LF), target_lists_enforce_limit_during_deserialization
(both lists, exact limit and limit + 1). Existing tests are retained.
No I/O, dispatch, dependencies or OEM data added. Main 08c80ed2 export
mode09 preserved alongside ddt_catalog. Rule 22: local Rust/rustfmt
unavailable; official hosted format and exact-head CI pending; no local
RED/GREEN or independent approval. Keep draft until evidence is complete.
