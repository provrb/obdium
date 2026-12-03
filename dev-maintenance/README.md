# Local development maintenance

Shared v1 engine, profile: obdium. Requires Python 3.10+ already available locally; no pip packages. Windows entrypoint uses the Python launcher from PowerShell. No service, scheduled task, CI workflow or global tool configuration is installed.

From the repository root in PowerShell:

    .\dev-maintenance\maintenance.ps1 audit
    .\dev-maintenance\maintenance.ps1 preflight --heavy
    .\dev-maintenance\maintenance.ps1 cleanup
    .\dev-maintenance\maintenance.ps1 cleanup --apply
    .\dev-maintenance\maintenance.ps1 run -- py -3 -c "import os; print(os.environ['DEV_MAINT_TASK_DIR'])"
    .\dev-maintenance\maintenance.ps1 postflight

Run foreground commands only. They must wait for all descendants and close all handles before returning; do not wrap servers, detached/background workers or tasks that must keep outputs. Put only disposable outputs in DEV_MAINT_TASK_DIR. TEMP/TMP/TMPDIR are scoped to the command. The wrapper removes its managed temporary directory after the foreground command exits, including nonzero exits, after checking ownership scope and links. Required evidence and outputs must be saved elsewhere before the command exits. If termination is unconfirmed or cleanup was interrupted while claimed, the directory is preserved for manual reconciliation; never infer abandonment from age.

Audit reports logical bytes for known project paths, not allocated disk blocks, plus free space for both checkout and managed temporary volumes. Preflight exits nonzero below 15 decimal GB, or below 25 GB with --heavy; below 50 GB is an audit warning. Cleanup defaults to preview; postflight applies cleanup only to confirmed managed jobs. A retained job is not proof of safe deletion. A blocked cleanup returns nonzero. No recursive deletion of arbitrary project paths, caches, Git worktrees, Docker objects, databases or historical artifacts. Existing unregistered resources require separate ownership/consumer checks under AGENTS.md. Managed scopes are separated by project and absolute checkout path; reconcile prior scopes before removing worktrees. This is a trusted local development helper, not a sandbox for malicious commands or concurrent filesystem mutation.

Tests:

    py -3 -B -m unittest discover -s dev-maintenance -p "test_maintenance.py" -v

For Linux use python3 dev-maintenance/maintenance.py --profile obdium ACTION. Eight core unit tests were run on Linux before publication; Windows PowerShell, junction handling and actual laptop storage remain to be validated. No application, deployment, dependency, or CI changes. Policy PR #157 must be reviewed independently. Do not make this mandatory until Windows verification and applicable repository gates pass.

## Extended resource inventory

From the repository root:

    py -3 -B dev-maintenance/inventory.py
    py -3 -B dev-maintenance/inventory.py --docker
    py -3 -B -m unittest discover -s dev-maintenance -p "test_*.py" -v

The inventory reports Git worktree identities and flags, checkout free space and logical CPU count. Docker is optional and queries the configured context read-only (images, containers, volumes and build cache totals as reported by Docker). An unavailable or malformed response is not an empty inventory. The inventory never authorizes removal, infers task ownership or checks other worktrees for activity. Do not equate Docker reclaimable space with safe deletion. The additional seven Linux tests passed, including a real temporary Git repository and linked worktree; Docker outputs and failure paths were simulated. Windows execution and real Docker validation remain pending.

## Cooperative heavy-build coordination

For an eligible foreground command:

    py -3 -B dev-maintenance/build_guard.py --profile obdium -- <command> <arguments>

All three repositories use the same per-user lock location. Exit 75 means another cooperating heavy build holds the lock or less than 25 decimal GB is free on an affected volume. Do not retry in a busy loop; proceed with independent light work. Commands must wait for their own children, close handles and preserve required outputs. This is opt-in cooperation, not a global process scheduler; unwrapped commands and orphaned descendants are not controlled. Never delete the shared lock file. Four Linux tests passed, including real contention between independent processes; Windows locking and actual resource savings remain unverified. No global setting or scheduled task is installed.

## Disposable worktree lifecycle

For trusted, read-only foreground checks on an exact commit:

    py -3 -B dev-maintenance/worktree_job.py <full-commit-SHA> -- <command> <arguments>

Creates a new detached worktree in the system temporary directory. After the foreground command finishes (including nonzero exit), removes only the newly created worktree using Git's normal non-forced removal if HEAD, detached state, reflog and status including ignored and untracked files confirm unchanged state. New commits, reset commits recorded in the reflog, changed files, ignored outputs, interrupted or uncertain runs are retained and reported for reconciliation. Commands must wait for descendants and close all handles; this is not a security sandbox or an orphan-worktree collector. Do not use for edits, builds that leave artifacts inside the checkout, or concurrent mutation. Required evidence must be stored outside the disposable worktree. Existing worktrees are never removed by this command. Seven Linux tests passed against actual temporary Git repositories, including commit/reset preservation. Windows verification is pending.

## Fast preflight and bounded cache audit

Preflight now checks free space only, without traversing build directories or shared caches. Run `audit` separately when detailed inventory is needed. The read-only audit includes conventional Cargo registry/Git and npm cache paths (or the CARGO_HOME/npm_config_cache overrides), labels shared resources separately and never deletes them. It reports logical file bytes, not reclaimed or allocated disk bytes. Each path is scanned with a two-second cooperative traversal budget and a 100,000-entry cap; an individual filesystem operation may exceed the time budget. Links/reparse points, cross-device entries and unsupported entries are skipped; access errors, skipped entries and exhausted budgets are reported as partial. Do not treat partial totals as complete or sum overlapping paths. Twelve core tests passed in Linux, including the original eight and four added regressions covering bounded traversal, skipped links, fast preflight and shared-cache preservation. Windows verification remains pending.

## Disposable build outputs

For one-off foreground checks whose build outputs are not needed afterwards, use:

    py -3 -B dev-maintenance/maintenance.py --profile obdium run --disposable-build -- <command> <arguments>

The child receives a task-owned CARGO_TARGET_DIR and PYTHONPYCACHEPREFIX, in addition to the temporary-directory variables. Existing shared caches and the parent's configuration remain unchanged. The managed outputs are removed after the foreground command finishes, including a nonzero exit; interrupted/unconfirmed runs remain protected. Do not select this mode for iterative builds or release artifacts that must be retained. Explicit tool arguments/configuration that override these environment variables, detached children, and tools that write outside them are not managed by this option. Normal run now checks for 15 decimal GB free, or 25 GB with --heavy or --disposable-build, and returns 75 if deferred. Cleanup also rejects detected mount/device boundaries; this is not protection against arbitrary concurrent mount changes or all same-device bind mounts. Sixteen core tests passed on Linux, including four added regressions for environment redirection, preservation of existing target, admission and a simulated mount boundary. No Cargo compilation, Windows execution or actual mount operation was performed in this test batch.
