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
