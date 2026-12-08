# AUTO-019 — Turbocharger speed correction (2026-12-03)

IN_PROGRESS, draft #132; F03.08/F05.01, #21/#26/#33.
Base main b661da9930f1db7d139c3de1d0a53bee8aa0ff92.
See [AUTO-019 evidence](../lessons-learned/2026-12-02-turbocharger-rpm-pid74.md).

Replace first-two-byte arithmetic with exact five-byte PID 74
validation, independent support bits and big-endian words x10 rpm.
Fail closed for unknown support bits under the documented profile.
Legacy scalar channel returns A only, never substitutes B.
New pair accessor preserves independent supported zero versus unavailable.
Legacy card name is retained for compatibility; explicit A/B labels
and per-ECU source/session provenance remain open for native integration.
No new physical request, dependency or automatic probe.

Authored fake serial regression exercises A/B values, supported zero,
B-only legacy scalar absence, arithmetic upper endpoint, reserved flags,
truncation, NO DATA and command sequence. No local execution.
Rule 22: pinned Rust/rustfmt/Docker unavailable, use existing hosted
format and CI gates; retain draft pending results and review.
Coordinate with #96 (different exhaust methods) and native #26.
No active branch edits, no merge or roadmap closure.
Rollback: revert functional commit; evidence retained.
