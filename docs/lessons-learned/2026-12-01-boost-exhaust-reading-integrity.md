# Boost and exhaust reading integrity — 2026-12-01

Part of #21/#33, F03.08/F05.01. Baseline 4ba62051. Independent read-only correction alongside #95.

- Boost gauge pressure previously subtracted barometric pressure even when it was unavailable (NoData has numeric zero), and same-unit PSI conversion returned None. Both operands must be valid absolute pressure measurements; normalize kPa, Pa and PSI separately; preserve vacuum, real zero and existing PSI output. No automatic claim of common ECU or freshness.
- EGR PIDs 2C/2D and catalyst temperature PIDs 3C–3F used unchecked legacy component getters. Preserve existing formulas, demand exact positive service/PID/length, return NoData for malformed or missing input. Preserve existing temperature preferences.
- Seven new regression functions: missing/invalid pressure, vacuum/zero/boost, mixed units, EGR boundaries, EGR malformed input, all catalyst slots and parser control/truncation. Synthetic data only.
- No new dependencies, write commands or changes to transport/UI. Local rustfmt/cargo/rustc unavailable; compiled RED/GREEN, pinned formatting, Windows/Linux CI, independent review and vehicle acceptance pending. ECU/session identity remains #21; no exhaust-gas temperature or turbo RPM feature claim.
