# AUTO-022 — Fail-closed OEM oil measurements (2026-12-03)

Status: IN_PROGRESS / draft #136. Part of #21/#24/#26/#33,
F03.07/F05.01/F10.01–03. Base main b661da9930f1db7d139c3de1d0a53bee8aa0ff92.
See [AUTO-022 evidence](../lessons-learned/2026-12-03-oem-did-provenance.md).

The three legacy fixed OEM oil methods returned guessed measurements
without verified ECU profiles. Disable only their automatic requests
and retain the legacy API/event shape with unavailable scalars.
NoData here means an unavailable measurement, not proof of ECU non-support.
Keep the standard 01/5C oil-temperature path, now validated for exact
positive header and single-byte payload. No new vehicle commands,
dependencies, profile data, permissions or transport behavior.
The existing UI still uses the legacy unavailable representation;
a typed unverified-profile presentation and OEM registry are separate work.

Regressions authored in the existing fake serial fixture:
- unverified_oem_oil_methods_do_not_dispatch_or_consume_replies:
  checks all three public OEM paths, no writes/consumed responses,
  and a subsequent legitimate standard oil reading.
- standard_oil_temperature_requires_exact_positive_payload:
  valid zero, wrong PID, short/excess payload, explicit no data
  and exact standard command bytes.
Existing dual-sensor provenance regression retained.

Verification: inspected exact main and PR #136 base, previous #80 scope,
existing fixture and checked_pid_data API. Local environment lacks pinned
Rust 1.100.0, rustfmt and Docker; authorized alternate existing hosted
format preflight and CI must validate the exact candidate. Rule 22
exception: manually formatted candidate only, remain draft/blocked.
Rust RED/GREEN, Clippy, Windows/Linux build and hardware not executed
locally. No independent review, merge or roadmap closure claimed.
The source is the current main-side core; the shared native extraction
must carry this fix forward before integration. No Codex branch edited.
Native typed live registry has no OEM oil measurement activation.
No automatic fallback or reactivation until reviewed OEM profile evidence.

Rollback: revert the runtime commit; this would restore the unsafe
legacy mappings, so prefer a reviewed corrected replacement rather
than re-enabling those mappings. The knowledge note is retained.
