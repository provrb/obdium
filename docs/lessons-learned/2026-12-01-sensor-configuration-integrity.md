# Sensor configuration and pedal reading integrity — 2026-12-01

Part of #21/#33, AUTO-013 precursor, F03.08/F05.01. Baseline 4ba62051.
- PID 4F reported maxima and PIDs 47–4B throttle/pedal positions formerly used unchecked component getters. Require exact positive service, PID and data length. Preserve existing formulas and units; zero configuration is reported evidence, not missing data or an effective scale.
- Five synthetic regression functions cover configuration field units, malformed/truncated/excess/wrong replies, position boundaries and parser integration. No dependency, vehicle command or transport change.
- Dynamic scaling requires verified per-ECU/session evidence and edition-specific formulas; this change does not implement that or prove current legacy parser provenance. No physical acceptance or claim of freeze-frame support. Official pinned formatter, compilation, CI and review pending.
