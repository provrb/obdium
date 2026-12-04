# AUTO-028 — Preserve fractional measurement publication

2026-12-03. IN_PROGRESS. F03.08/F05.01/F07.04, #21/#26/#33.
Main base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

The legacy stats producer rounded every scalar before emitting update-card;
the frontend forwards that same value to graphs. This destroys valid
fractional voltage, lambda, signed current, fuel rate and engine speed.
Keep finite f32 values, normalize nonfinite and unavailable inputs to the
existing NO DATA representation. Genuine zero retains its actual unit.
The event schema and existing card identifiers are unchanged; no new
Tauri feature, frontend change, dependency or vehicle request. This does
not recover precision already lost in f32 decoding or old recordings.
The native Slint path already uses a different presentation boundary.

Two production-constructor/JSON regressions cover fractions, negative
current, zero, NaN and infinities. No local pinned Rust/rustfmt/Docker;
rule 22 alternate hosted preflight and full CI required. Headless core
does not exercise the legacy stats binary; require full Windows/Linux
test logs for these functions. No local RED/GREEN, hardware or merge.

Knowledge: J1979 profile 24–2B provides lambda/voltage, 34–3B provides
lambda/current (see https://www.dashlogic.com/docs/technical/obdii_pids).
Bosch explains stoichiometric lambda and fuel-specific mass ratio:
https://www.bosch-mobility.com/en/solutions/exhaust-gas-treatment/switching-type-lambda-sensor/
and https://www.bosch-mobility.com/en/solutions/sensors/wideband-lambda-sensor/ .
Legacy AFR card IDs actually contain a dimensionless ratio; leave keys
unchanged here to avoid breaking graph selection and historical data.
Migrate semantic labels separately, preserve stable IDs and mark old
rounded samples as historical rather than reconstructing them.
Do not infer AFR from lambda without fuel-specific stoichiometry.
#104 already implements detached profile-specific ratio/voltage/current
scaling; #124 adds scale-evidence contracts for MAP/MAF. No duplicate
decoder or new automatic probes. Physical sensor topology and native
live activation remain gated.

Rollback: revert functional commit; evidence retained in #33.
