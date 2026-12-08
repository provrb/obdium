# Use one timestamp for native worker admission

F22.04 / issue #26. The prior candidate tested Instant::now() against the deadline and then sampled again to record the operation start. A scheduling gap between the two could admit an operation with a recorded start at or beyond its exclusive deadline. This is a source-level boundary defect, not an observed physical transaction failure.

Use one timestamp for both the admission comparison and the recorded start. Retain the shutdown flag check, result deadline, receipt checks and existing expired-envelope and revoked-queue tests. Add a deterministic admission boundary regression for before/equal/after and revoked state. Scheduling after admission can still delay actual I/O; this is not a hard real-time or OS cancellation guarantee.

No runtime dependency or new vehicle command. Official Rustfmt and compiled tests are unavailable locally; hosted validation is required. Keep draft. Coordinate stacked descendants without changing their own functional diffs.
