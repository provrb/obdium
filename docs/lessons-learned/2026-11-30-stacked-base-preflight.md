# Verify raw stacked branch ancestry before starting dependent work

F01.03 / integration issue #29. PR #78 original head 439f458 did not contain the corrected #76 head 5e65f1e, although PR validation could pass against a synthetic merge. PR #80 inherited that raw tree and its Linux window smoke failed at WorkerProbe(1). Non-force syncs d5eb7d9 and 3b1fc8f restored the exact upstream UI blobs without changing either functional diff; both Linux smoke jobs subsequently passed (142203946932 and 142204024477). This validates the restored stack, not a guarantee against all UI timing defects.

Before branching from a dependent PR, synchronize its raw head with its intended upstream base. Resolve current immutable base and head SHAs, use a full checkout, and run:

    bash scripts/check-stacked-base.sh <base SHA> <head SHA>

Exit 0: base is an ancestor (or equal). Exit 1: stale/diverged stack. Exit 2: invalid inputs, missing/non-commit objects, shallow history or verification error. Stop on either nonzero result. Re-read remote heads before publishing, compare exact path scope and blobs; this read-only check neither fetches nor locks remote refs and does not prove semantic correctness or review/CI acceptance. It intentionally does not force-update or merge anything.

Local regression: bash -n on both scripts, then bash scripts/tests/test-stacked-base.sh on Git 2.47.3; nine synthetic repository cases passed. No new runtime dependency, no CI gate/workflow change in this candidate. Consider integration into an early stacked-only check after review, including fork checkout and required-check semantics. Do not penalize ordinary PRs solely for being behind main while still in development.

## Follow-up hardening

Reproduced original nine cases locally with Git 2.47.3 and exact published blobs. Added synthetic merge versus raw stale head, true synchronized merge and dirty worktree preservation, replacement refs, legacy grafts and outside-repository rejection. RED: with git replace --graft, the original checker incorrectly accepted a raw divergent head (exit 0 instead of 1). GREEN: disable replacement objects and reject nonempty legacy grafts, then both bash -n checks and all 15 exit-status cases passed locally, including unchanged HEAD and dirty worktree checks. These are isolated synthetic Git repositories, not evidence that arbitrary untrusted environments or refs are safe. Continue resolving immutable raw PR head/base, not a synthetic merge SHA. No workflow/protection changes.

## CI regression integration candidate

Re-ran exact published script and test blobs (7cf61505bd1e14f2cf91d9590d8e29b26167707c / 43cd7aeef9b9ee6e02bb38e3e94827876fe8a662) locally: both bash -n checks and 15/15 cases passed; one observed wall time 0.198s, not hosted CI timing. Add only a regression-test step to the existing House Rules Linux job; no extra runner, fetch-depth change, token permission, workflow trigger, job name, timeout or required-check change. Parsed candidate YAML locally and executed the exact added run command successfully. This exercises the helper on synthetic full repositories, not a mandatory live PR ancestry gate. Keep manual pre-branch check and verify current remote SHAs. Hosted validation and independent review remain pending; no claim of integration into main.
