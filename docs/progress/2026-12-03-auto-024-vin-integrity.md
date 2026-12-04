# AUTO-024 — VIN resolution integrity

IN_PROGRESS, F10/F14/F22.06, #24/#26/#33. Base b661da99.
Replaced premature percent success with bounded ASCII full matching,
validated bracket grammar, detected conflicting attribute/schema
matches, restricted same-organization fallback to the resolved year.
Expose two historical model-year candidates (1980–2039) independent
of current UTC year; resolve only a unique candidate covered by local
WMI year ranges. This deliberately fails closed on ambiguity and may
reduce decoded attributes for incomplete or overlapping catalogues.
It is not a universal regional VIN decoder: future cycles, regulatory
applicability, vehicle category, actual catalogue collisions and
explicit user year selection remain open. No network or database changes.
Four regression functions: wildcard/class bounds, conflict under
reverse row order, year candidates and catalog unique/ambiguous/missing.
The old clock-window regression is replaced by the intended new contract,
not skipped. Pinned formatter/Rust/Docker unavailable locally; hosted
preflight/CI required under rule 22, no local tests/hardware/merge.
Coordinate native carry-forward with #82/#86/#113; no active head edits.
Rollback: revert functional commit.

Follow-up 04/12: organization lookup now filters the resolved model year,
rejects conflicting organization IDs and accepts identical duplicates.
VehicleSpecPattern attribute selection rejects conflicts and keeps the
lowest row ID only for equal attributes. Model pattern scan fails closed
on SQLite iteration error. Two synthetic SQLite regressions exercise
both row orders, historical ranges and duplicate/conflicting values.
No claim that all vPIC ambiguity paths are solved: WMI/make selection,
VSpec schema/pattern selection and regional applicability remain open.
No local Rust execution; exact-head hosted validation required.

Follow-up 04/12: reject conflicting WMI fields, makes and VSpec schemas;
compare every key of each VSpec pattern, reject unresolved or multiple
candidates, preserve the single unkeyed candidate only when unique.
Cache successful results for these paths; no failure cache added.
VIN constructor rejects forbidden ASCII as well as non-ASCII. Sources:
EU 2021/535 Annex II (consolidation 2024-04-11) and 49 CFR 565.13/.15.
US position-7 cycle rule is category/market-specific, not a universal
VIN year guarantee. Existing two-cycle catalogue heuristic remains
limited; explicit market/category and independently verified year are
needed for regional support. Three new synthetic regressions authored;
no local Rust, hardware or regional conformance claim. Hosted CI pending.

Follow-up 04/12: restrict schema candidate query to WMI and resolved year
before reading Pattern rows; reject conflicts with typed errors and cache
only successful resolution. Resolve lookup-table and display-name rows
without arbitrary first-row selection; quote table identifiers and share
one name lookup implementation. Two offline SQLite regressions cover
reversed row order, duplicate/conflicting candidates, unrelated rows,
retry after failure, and quoted identifiers. No catalogue or regional
acceptance claimed; exact-head hosted tests pending.
