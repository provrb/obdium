# OEM profile registry (F23.04, #161)

Status: IN_PROGRESS. Offline only; no profiles or OEM data are distributed.

- `backend/src/oem_registry.rs` matches VIN pattern, ECU address, software version and, when restricted, model year to exactly one definition file.
- Each profile records source, revision, licence and SHA-256. Changed content is rejected.
- Missing evidence, several matches and brand-wide VIN patterns fail closed. Order and similarity never decide.
- `sha2` 0.10.9 (MIT OR Apache-2.0) was already pinned transitively in the desktop lockfile; it is now a direct dependency of both manifests.

Reading the VIN and software version from a vehicle, and the interface, belong to F23.01, F23.02 and F23.06. Tests are synthetic. Roll back by reverting this branch.
