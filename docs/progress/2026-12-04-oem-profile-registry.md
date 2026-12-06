# OEM profile registry (F23.04, #161)

Status: IN_PROGRESS. Offline only; no profiles or OEM data are distributed.

- `backend/src/oem_registry.rs` matches VIN pattern, ECU address, software version and, when restricted, model year to exactly one definition file.
- Each profile records source, revision, licence and SHA-256. Changed content is rejected.
- Missing evidence, several matches and brand-wide VIN patterns fail closed. Order and similarity never decide.
- `sha2` 0.10.9 (MIT OR Apache-2.0) was already pinned transitively in the desktop lockfile; it is now a direct dependency of both manifests.

Reading the VIN and software version from a vehicle, and the interface, belong to F23.01, F23.02 and F23.06. Tests are synthetic. Roll back by reverting this branch.

## Follow-up — registry input robustness

Invalid profile identifiers are rejected with a constant error before cloning or displaying them. Valid identifiers remain available for other profile validation errors. The shared OBDb signalset byte limit is checked before SHA-256, with no change to the hash or importer semantics. Direct profile selection revalidates the complete VIN; a truncated prefix cannot match via zip. Three synthetic regressions added. Callers must still obtain a unique registry match for the same evidence. Hash equality and licence metadata do not establish authenticity, redistribution rights or vehicle support; a software wildcard is a source assertion only. No transport, persistence, dependency or lockfile change. Rule 22: hosted exact-head format/CI required; no local Rust or RED/GREEN evidence.
