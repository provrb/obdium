# AUTO-021 — Engine rate and runtime correction (2026-12-03)

IN_PROGRESS, draft #135. F03.08/F05.01, #21/#26/#33.
Main base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.
Evidence: [AUTO-021](../lessons-learned/2026-12-03-engine-rate-counter-integrity.md).

Correct the documented four-byte PID 9D profile to two independent
unsigned words /50 g/s. Legacy engine accessor projects only the engine
rate. Exact header/length, malformed data fail closed. No inferred support
for other editions/layouts. Session runtime now always uses 1F; remove
the erroneous substitution with 7F and unnecessary ignition query.
7F accumulated/idle/PTO counters remain unimplemented in the corrected
path; not a claim of full counter parity. Add exact u32 A6 raw accessor,
checked length, and scale in f64 before legacy scalar presentation.
The legacy f32 UI/export still loses precision; exact persistence and
native presentation remain open. No new vehicle commands or dependencies.

Three authored fake serial regressions in obd.rs cover two rates,
valid zero, malformed/wrong PID, exact 1F dispatch/no fallback, and
adjacent raw u32 odometer values. No local Rust RED/GREEN or hardware.
Rule 22: pinned Rust 1.100.0/rustfmt/Docker unavailable in this environment;
use existing hosted formatter/CI, retain draft until verified.
Review and native carry-forward via #26 required; coordinate shared
engine.rs/test-only obd.rs with #136, no edits to Codex heads.
Rollback: revert functional commit; knowledge retained. No merge or
roadmap completion claimed.
