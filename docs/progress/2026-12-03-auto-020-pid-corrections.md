# AUTO-020 — Compound measurement and count integrity (2026-12-03)

IN_PROGRESS, draft #134. F03.08/F05.01/F05.02, #21/#26/#33.
Base main b661da9930f1db7d139c3de1d0a53bee8aa0ff92.
Evidence: [AUTO-020](../lessons-learned/2026-12-03-pid-value-state-integrity.md).

PID 66 exact five-byte layout and independent supported values; reject
unknown flag bits under this profile. PID 03 exact two-byte layout,
zero means no active status reported, malformed/absent is unavailable.
Legacy string API preserved; raw reserved-state byte and typed outcomes
remain future work. PID 30 exact one-byte count with explicit Unit::Count;
zero is valid and 255 is the saturating reported value. Existing legacy
display does not yet label saturation as 255+; do not claim that parity.
No new physical request, dependency or automatic probe. Count is a new
serde enum variant, added at end; native exhaustive consumers need review
during carry-forward. No broad Scalar precision change.

Three fake serial regressions cover compound MAF, warm-up counter, fuel
status, missing/truncated/unknown inputs and exact request sequences.
No local Rust RED/GREEN. Rule 22: pinned Rust/rustfmt/Docker unavailable;
existing hosted preflight/CI is alternate validation; retain draft.
Coordinate separate air/fuel methods with #95, engine/test files with
#132/#135/#136, and native extraction #26. No active Codex branch edits.
Rollback: revert functional commit; evidence retained. No merge or
roadmap completion.
