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

Remaining: independent review of the final diff, exact-head checks and current-base validation; separately exercise the failure-only artifact path before claiming end-to-end evidence. Keep the existing matrix and format gate unchanged. F01.03 remains partial until the sequencing and acceptance criteria are met.

Reusable lesson: distinguish a negative control inside a successful CI job from a failing workflow and an actually uploaded artifact. Preserve the exact checked revision and step outcomes instead of inferring coverage from the overall green status.
