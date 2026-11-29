# External engineering knowledge — 2026-11-29

Tracking: [#33](https://github.com/croquete1/obdium/issues/33). This is a dated learning record, not a new agent policy or replacement roadmap. Baseline main: `314fa378b4de35cd9c44a6bc2df2aab9dddefa11`. Related active branches: #4 `39cce23`, #11 `e7cf0f3`, #12 `43b8a5d`, #32 `9a614e1` (validation only); #13–#16 as listed in the roadmap/PRs. Read AGENTS.md and docs/ROADMAP.md before acting. No source code, datasets, binaries, runtime dependency, policy change or physical vehicle operations imported.

## Source selection and evidence rules

The four previously discussed Storytold repositories are interpreted as [pdfcraft](https://github.com/storytold/pdfcraft), [craft-libs](https://github.com/storytold/craft-libs), [craft-contrib](https://github.com/storytold/craft-contrib) and [craft-common-actions](https://github.com/storytold/craft-common-actions). Complement with relevant automotive and authoritative engineering references. Reviewed public issues, documentation and release notes on 2026-11-29; mutable references are dated observations, not immutable specifications. A third-party report is a lead, not proof of an OBDium defect. Status codes: EXTERNAL-REPORT, EXTERNAL-FIX-REPORTED, DOCUMENTED-CONTRACT, PROPOSAL; local status TRACKED/PARTIAL or INVESTIGATE (no new execution claimed). Do not copy implementation blindly, redistribute OEM data, add Python/Craft dependencies or treat LGPL/GPL compatibility as automatic. Prefer independently written Rust, synthetic fixtures and authorized specifications. Link ongoing issues instead of duplicating their work.

## Learning register

### EXT-001 — Recoverable initialization is not a successful startup
- Evidence: [PdfCraft #1046](https://github.com/storytold/pdfcraft/issues/1046), [#1042](https://github.com/storytold/pdfcraft/pull/1042). A contributor confirmed an automatic alternate renderer path after DX12 initialization failure; not a driver fix. Closed report distinguishes main and shipped versions. EXTERNAL-FIX-REPORTED.
- Transfer: native Slint launch failures and adapter setup should surface their cause and safe unavailable state. Only use an explicitly supported fallback; never silently select a different ECU or repeat a sensitive action. #15/#26; #19/#23.
- Regression: inject primary initialization failure; verify no orphan worker/handle, explicit status, successful supported fallback or typed failure; verify both paths fail cleanly. Test real OS launch separately.
- Local: TRACKED/PARTIAL; Slint Linux startup smoke exists; actual Windows/macOS/Wayland launch remains open.

### EXT-002 — Shutdown paths are distinct
- Evidence: [PdfCraft #3058](https://github.com/storytold/pdfcraft/issues/3058), [#2695](https://github.com/storytold/pdfcraft/issues/2695), [#1533](https://github.com/storytold/pdfcraft/pull/1533). Reported repeated macOS quit comparison: 7/10 failures before, 0/10 after on the tested hardware/build; not proof for every machine. EXTERNAL-FIX-REPORTED.
- Transfer: #26, #21. Model shutdown as explicit state transition, stop work before disposing UI, drain/cancel boundedly, release subscriptions and port exactly once.
- Regression: menu quit, window close, repeated disconnect, close during pending worker completion, startup failure, duplicate cancellation; assert worker join, no late event and no extra write. Native platform matrix, not just headless smoke.
- Local: TRACKED/PARTIAL; preview smoke does not cover every exit path.

### EXT-003 — Shared component failures need a shared correction
- Evidence: [craft-libs #3](https://github.com/storytold/craft-libs/issues/3) open at review. Several apps reported similar observer teardown failure; underlying accessibility hypothesis explicitly unproven. EXTERNAL-REPORT.
- Transfer: #19/#21/#26. Consolidate ownership and session invariants in Rust diagnostic core, not separate ad hoc UI fixes; platform adapter stays separate.
- Regression: same failure scenario through headless core and UI consumer; verify stop/dispose exactly once and no post-close callbacks. Investigate actual cause before assigning blame.
- Local: TRACKED/PARTIAL; no evidence Slint shares the same third-party defect.

### EXT-004 — Per-item bounds do not establish a global resource bound
- Evidence: [craft-libs PDF README](https://github.com/storytold/craft-libs/blob/main/crates/pdf/README.md), reader/diagnostics section. Different decoding paths have distinct budgets; documentation explicitly limits guarantees of total memory/time and partial outputs. DOCUMENTED-CONTRACT.
- Transfer: #19/#20/#23, F02.04. Existing OBDium 64 KiB prompt cap and five-second receive cap are not a session/transaction bound. Set independently reviewed total time, frame count, bytes, ECU count, queue/history and import budgets. Avoid guessed numeric thresholds.
- Regression: many individually valid frames/ECUs exceeding aggregate allowance; slow drip, late prompt, incomplete batch; assert bounded memory/work and explicit failure, no partial success.
- Local: TRACKED/PARTIAL; #4 handles receive cap; whole transaction policy remains open.

### EXT-005 — A recovered parser result may be incomplete
- Evidence: same craft-libs reader contract, [PdfCraft gaps](https://github.com/storytold/pdfcraft/blob/main/docs/gaps.md) records a fallback decoder limit error replacing acceptance of a partial stream. DOCUMENTED-CONTRACT / EXTERNAL-FIX-REPORTED.
- Transfer: #20/#23/#24. Preserve validated ECU/service/sequence, reject incomplete ISO-TP and malformed hex instead of filtering; partial diagnostics explicit and not a verified absence of DTC. Clear stale data on failure.
- Regression: truncate final frame, corrupt PCI, wrong source/sequence, valid prefix plus invalid tail, missing response versus genuine zero count; check observable DTC result and raw evidence.
- Local: TRACKED/PARTIAL; #5/#6/#7 standalone pieces; live wiring remains open.

### EXT-006 — Headless and application contract tests complement each other
- Evidence: [craft-libs PDF README](https://github.com/storytold/craft-libs/blob/main/crates/pdf/README.md) documents separate consumer/backend test targets, feature graph and cancellation checks; excluded vendor crates not covered by workspace test alone. DOCUMENTED-CONTRACT.
- Transfer: #26/#27, F02.04. Define shared diagnostic core test matrix with no GUI dependencies, actual application wiring tests and native launch/shutdown. Verify feature/target set and ensure no backend code silently omitted from CI.
- Regression: compare same fixtures through core and actual frontend boundary, negative result, cancellation, stale session; assert test targets present and actual tests counted, no empty test suite interpreted as pass.
- Local: TRACKED/PARTIAL; #15 preview and #16 formatter workflow already cover parts.

### EXT-007 — Reproduce workflow failures independently
- Evidence: [craft-contrib #19](https://github.com/storytold/craft-contrib/issues/19) open proposal and author-reported multi-app trials, mismatched contract assumptions, independent reproduction. PROPOSAL/EXTERNAL-REPORT, not an adopted policy.
- Transfer: #19–#23, #26. Use end-to-end synthetic connect -> protocol report -> valid read -> malformed read -> disconnect -> reconnect flow, with expected/observed typed outcomes and exact version. No live vehicle operation or mandatory agent gateway.
- Regression: fake transport with deterministic ordering, duplicate/late events and fixture mutation; independently review failed-before/passed-after evidence; test actual consumer not only helper.
- Local: TRACKED/PARTIAL; no new tests executed in this documentation batch.

### EXT-008 — Immutable release inputs
- Evidence: [craft-common-actions #6](https://github.com/storytold/craft-common-actions/issues/6), closed proposal about mutable workflow refs; closure is not evidence every caller was migrated. [GitHub secure use reference](https://docs.github.com/en/actions/reference/security/secure-use) recommends full SHA pinning. EXTERNAL-REPORT/DOCUMENTED-CONTRACT.
- Transfer: F01.04/F01.05/F12.03, #27. Audit every external action and reusable workflow, actual runner toolchain, dependency lock, signing boundary; keep reviewable updates and reproduce release inputs. No setting changes.
- Regression: clean checkout at exact candidate SHA, verify workflow/action refs and locked resolution; reject mismatch and unreviewed input; release credentials isolated from untrusted PR code.
- Local: TRACKED; existing CI pins actions; full release path not audited in this batch.

### EXT-009 — Test the actual artifact and exact release commit
- Evidence: [WordCraft #974](https://github.com/storytold/wordcraft/issues/974) reports PR path-filter/test coverage and release gate gaps at the reported revision; current applicability to WordCraft requires fresh audit. EXTERNAL-REPORT. [PdfCraft #1046](https://github.com/storytold/pdfcraft/issues/1046) illustrates release preceding main fix.
- Transfer: F01.03/F01.05/F12.03, #27/#29. Release gate must run for exact commit; document source/build/artifact identity and distinguish successful baseline checks from candidate tests.
- Regression: synthetic release candidate with failed/missing required test must not package/publish; clean installation/upgrade/rollback and checksum verification per OS, authorized separately. No release triggered.
- Local: TRACKED; #30/#31 temporary validation runs proved isolated candidates, not a released binary.

### EXT-010 — ISO-TP error categories and addressing
- Evidence: [Linux ISO-TP documentation](https://docs.kernel.org/networking/iso15765-2.html) separates receive timeout, frame sequence and padding errors, and documents addressing/flow-control semantics. DOCUMENTED-CONTRACT; Linux SocketCAN implementation, not a substitute for SAE/ISO or ELM-specific behavior.
- Transfer: #19/#20/#23. Keep typed categories and ECU/addressing identity; verify configured padding only where applicable. Do not extrapolate classic CAN support to CAN FD/mixed addressing.
- Regression: wrong sequence, orphan CF, truncated payload, padding mismatch under a defined profile, wrong address, concurrent ECU streams, bounded timeout.
- Local: TRACKED/PARTIAL; #6/#7/#12 retain scope limitations.

### EXT-011 — Idle, protocol-response and absolute transaction timers differ
- Evidence: [python-udsoncan #73](https://github.com/pylessard/python-udsoncan/issues/73), [#40](https://github.com/pylessard/python-udsoncan/issues/40), [client contract](https://github.com/pylessard/python-udsoncan/blob/master/doc/source/udsoncan/client.rst). Historical reports concern pending responses/config precedence; documentation distinguishes P2/P2* from whole-request timeout. EXTERNAL-REPORT/DOCUMENTED-CONTRACT.
- Transfer: #19/#23/F10.03. Current typed idle-read and receive deadline work is narrower than whole transaction. Future UDS read-only handling must have protocol-specific P2/P2*, bounded overall deadline, explicit configuration precedence; pending response never grants unlimited wait or triggers automatic sensitive retries. Do not import Python code or assume UDS timings apply to generic OBD.
- Regression: fake monotonic clock for boundary before/at/after deadline, repeated pending responses, response started before deadline but completed after, configuration conflict, cancellation and late frame after reconnect.
- Local: TRACKED/PARTIAL; #31 passed isolated Linux 27 tests; #32 validates stacked branch adaptation; no global timer implementation claimed.

### EXT-012 — Transport-specific timeout behavior
- Evidence: [DDT4All releases](https://github.com/cedricp/ddt4all/releases), [#1900](https://github.com/cedricp/ddt4all/pull/1900) release note describes Wi-Fi timeout handling fix. [ELM adapter docs](https://github.com/cedricp/ddt4all/blob/master/documentation/ddt4all/core/elm/elm.md). EXTERNAL-FIX-REPORTED; code diff not audited here.
- Transfer: #19/#23/#28, F06.02–F06.05. A common transport contract must distinguish serial/TCP/Bluetooth behavior; cap operations and partial I/O without assuming identical driver semantics; no hidden retry.
- Regression: socket partial receive, EOF, timeout, delayed prompt, disconnect mid-write, reconnect and adapter-specific documented capabilities with mocks. Physical results separate.
- Local: TRACKED/PARTIAL; no wireless implementation/compatibility claim.

### EXT-013 — Fuzzing and deterministic regression evidence
- Evidence: [PdfCraft README](https://github.com/storytold/pdfcraft) reports hostile-file hardening with regression tests; [Rust cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), [Rust Fuzz Book](https://rust-fuzz.github.io/book/cargo-fuzz.html). DOCUMENTED-CONTRACT.
- Transfer: F02.04/#20/#21/#23/#24. First review toolchain and licensing; optional isolated dev-only fuzzing, no runtime deps or paid service. Fuzz pure parser entrypoints using synthetic bytes, minimize failures, promote to deterministic standard tests. Expected typed rejection is not a bug; panic, hang, unbounded allocation, incorrect accepted result are.
- Regression: exact fixture seeds plus properties (never panic, bounded output, no false complete result, ECU identity preserved, malformed data cannot become zero), controlled time/CPU and recorded seed. No identifiable vehicle traces.
- Local: INVESTIGATE; existing roadmap covers this; do not create duplicate implementation claims.

## Operational intake and triage

For each newly observed external finding append a dated stable EXT ID; retain source URL/issue/PR/version and observed status; summarize in original wording; distinguish report, reproduced behavior and fixed release. Cross-check current OBDium source and active PRs; record applicability, risk, affected contract, expected regression, ownership, verification SHA/run and status. If reproduced, link an existing issue or open a specific new issue only for uncovered scope. For unconfirmed risks, keep INVESTIGATE and avoid asserting vulnerability. Record rejected lessons with reason rather than copying every pattern. No new rules here: permanent changes require separate governance review. No automatic external code import, no autonomous physical operation, no paid services. A green CI and broad coverage reduce risk but never certify zero errors.

## Prioritized next use

P0: #19 whole-transaction deadline (EXT-004/010/011/012), #20 DTC integration (EXT-005/010), #21 session/measurement identity (EXT-002/003/007), #23 protocols (EXT-004/010/011/012). P1: #26 native lifecycle and core contracts (EXT-001/002/003/006), #27 and F01/F12 release/CI integrity (EXT-008/009), F02.04 bounded fuzz/regression design (EXT-013). #22 safety gates and #28 authorized hardware validation remain mandatory. #29 independent review and sequential merges; no self-approval.

Verification of this batch: source links reviewed and local claims checked against roadmap/current PR metadata; no application code or workflow changed, no Rust/hardware test run. Documentation-only PR review and applicable repository CI remain required.
