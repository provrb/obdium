# Rust format preflight — F01.03

Run the pinned formatter before pushing Rust changes:

```sh
cd backend
rustup toolchain install 1.100.0 --profile minimal --component rustfmt
cargo +1.100.0 fmt --all -- --check
```

If the check fails, use `cargo +1.100.0 fmt --all`, inspect the diff and rerun the check. For contributors without local Rust, the separate preflight workflow checks the backend without GUI/apt prerequisites and uploads an official patch on formatting failure. It has read-only repository permissions and no publishing step.

Evidence: PR #13 at `1006331` failed only Rustfmt in [CI 46046536544](https://github.com/croquete1/obdium/actions/runs/46046536544); 25 lookup tests passed. The exact formatter correction `fc674ca` passed [CI 46051272324](https://github.com/croquete1/obdium/actions/runs/46051272324). PR #15 at `3ff47ca` passed its existing separate Slint format and test workflow; both macOS cancellations in other workflows passed on targeted reruns.

The new check is additive: existing CI, check names, formatting gate, Clippy, tests and builds are unchanged. The workflows run concurrently, so this does not yet prevent the matrix from starting or demonstrate savings. Deliberate temporary duplication avoids touching the shared CI file modified by PRs #8/#10/#9. Once those changes are consolidated, evaluate sequencing the matrix after formatting, preserving mandatory check outcomes and failure evidence. Do not mark F01.03 complete or claim performance gains solely on this proposal.

## Verified evidence and remaining acceptance

- At `7b47f3ac9cc844febe1a2712ecb93ffeff2e0842`, [preflight 46084285826, job 140790104248](https://github.com/croquete1/obdium/actions/runs/46084285826/job/140790104248) succeeded. The pinned formatter installation, isolated intentionally unformatted fixture (expected check failure, nonempty patch, restoration, patch application and final clean check), and repository Rustfmt check all completed successfully.
- Existing [CI 46084285835](https://github.com/croquete1/obdium/actions/runs/46084285835) and [House Rules 46058134193](https://github.com/croquete1/obdium/actions/runs/46058134193) also succeeded at that same source revision.
- The repository failure-capture and artifact-upload steps were skipped because its formatting was already clean. The fixture demonstrates patch recovery, not a hosted failing repository run or actual artifact upload. No local Rust execution or performance gain is claimed.

## Hosted negative control — 2026-11-29

The unchanged workflow at candidate `3c38cebfdd36bf3b40562b99357d66a104786311` passed preflight [46285183015](https://github.com/croquete1/obdium/actions/runs/46285183015), CI 46285183052, House Rules 46285183137 and Main push evidence 46285183087 (attempt 2). A separate draft [#46](https://github.com/croquete1/obdium/pull/46), exact SHA `7593bb8aef628acdddc1e65b07602d9961f755af`, deliberately misformatted only a synthetic test module. [Preflight 46285988530](https://github.com/croquete1/obdium/actions/runs/46285988530), job 141418622458, failed at the actual Rustfmt gate as intended; patch capture, restore, apply-check and artifact upload passed. Artifact 15319234061 was downloaded and opened; its 449-byte ZIP SHA-256 `663dde38dee468673f13b394961feac35ee681bdeea3a1aa8d9f964700900587` matched GitHub metadata. The sole member rustfmt-preflight.patch contained only the expected formatting diff in backend/src/lib.rs. Draft #46 was closed without merge. This verifies hosted failure recovery, not an automatic source modification or passing intentionally broken CI.

Remaining: final-diff review, exact-head checks and current-base validation on this evidence update. Keep the existing matrix and format gate unchanged. F01.03 remains partial until sequencing and acceptance criteria are met; no performance improvement is claimed.

Reusable lesson: distinguish a negative control inside a successful CI job from a failing workflow and an actually uploaded artifact. Preserve the exact checked revision and step outcomes instead of inferring coverage from the overall green status.
