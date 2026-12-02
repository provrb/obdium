# Evaluate a format prerequisite for the desktop CI matrix (F01.03)

Status: candidate in [PR #77](https://github.com/croquete1/obdium/pull/77), based on main ddc48a2. Not integrated. See [F01.03 issue #27](https://github.com/croquete1/obdium/issues/27) and [macOS incident #71](https://github.com/croquete1/obdium/issues/71).

## Cause and design

On migration revision 873901b, desktop CI 46489885793 continued compilation after Linux Rustfmt failed: Clippy/tests/release consumed 299 runner-seconds on Linux (79/55/165), 440 on Windows (120/91/229), 144 on macOS (36/28/80), totaling 883 runner-seconds. This was useful independent diagnostic evidence, not measured avoidable billing or elapsed time.

Move the desktop format check and official patch recovery into a small Linux prerequisite job, retaining the standalone preflight workflow, read-only permissions, pinned toolchain/actions, independent frontend job and all three existing matrix build/test commands. A format failure must fail the workflow and prevent expensive matrix dispatch. Require a nonempty/applicable patch before upload. Slint-only formatting remains covered by the native workflow. Additional startup/queue overhead on valid revisions and loss of early compilation evidence on invalid revisions are tradeoffs.

## Hosted controls

- Positive control dd5a40db2db71a9a61ee65d1249da65c3b7ea9ce: [CI 46501916170](https://github.com/croquete1/obdium/actions/runs/46501916170), format 19s, frontend 8s, Linux 282s, Windows 577s, macOS 401s; all passed. These are individual observed job durations, not a paired benchmark.
- Isolated whitespace-only negative control ea78d8cd8053fc0688a64e8e63a500d6c83cfc46: [CI 46504685301](https://github.com/croquete1/obdium/actions/runs/46504685301), Rustfmt failed as intended, capture and upload succeeded after nonempty and git apply --check checks; desktop matrix skipped, frontend passed. Standalone preflight 46504685489 and core probe 46504685918 also rejected the malformed source. No full matrix retry.
- Artifact recovery: downloaded desktop artifact 15418199882 and preflight artifact 15420455615; detailed inspection and original/restored source comparison recorded in [issue #27 evidence](https://github.com/croquete1/obdium/issues/27#issuecomment-7291361222).
- Restored the original engine.rs verbatim in a9a6f400135f813eb988dba2201002c2118b574a (blob 5ce539c097b0d6ee6a8160ddfa5f43dbf7f4a267). Final functional diff is confined to CI; the intentional fixture is absent. [CI 46506409413](https://github.com/croquete1/obdium/actions/runs/46506409413): format, Linux, Windows and frontend passed; macOS 142157954175 cancelled without steps. Standalone preflight, House Rules and Main push evidence succeeded. This does not establish a passing final three-platform CI.

## Reusable prevention

Check formatting before publishing a functional change whenever the pinned toolchain is available. If unavailable, keep the draft, use verified official formatter output from the exact failed revision and inspect its diff before restoring/revalidating. Validate both positive and negative paths for any new CI prerequisite, including independent jobs and recovery artifacts. Distinguish skipped-by-design jobs from infrastructure cancellation and source failures. Do not retry expected failures, hide required checks, or claim savings from a single historical comparison. Record exact SHA, run, platform and outcome; a green older SHA is not final-head evidence.

## Remaining acceptance

Fresh exact-head CI after this documentation update, current-base audit, rule 33 review and required macOS validation. No measured net cost savings, production deployment, paid service, permissions change or vehicle operation. Rollback: discard the candidate or revert its isolated change. Keep the existing standalone preflight and all three platform gates.
