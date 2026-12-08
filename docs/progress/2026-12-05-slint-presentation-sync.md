# PR #88: Slint presentation synchronization

**Date:** 5 December 2026; **State:** IN_PROGRESS, not integrated into `main`.

PR #88 branch `feat/native-diagnostic-presentation` was synchronized with the current PR #83 head `6ea9f848a3495353a351344ade9fecd65ee36dbf` by normal merge `4ded9ffea8f9c8585adee6d53c99334d66c33bd3`. Its diff against that parent remains ten presentation, accessibility and offline worker-smoke paths. No hardware or vehicle was used.

On exact HEAD `4ded9ffea8f9c8585adee6d53c99334d66c33bd3`, CI `47450353092`, House Rules `47450353060` and Rust format preflight `47450353053` passed. The Slint preview run `47450353050` passed Linux dependency checks, Clippy, tests and release build; its Windows native window smoke passed. Linux AT-SPI failed immediately in `wait_for_window()` because `application.clear_cache()` referenced `application` before that value exists. The later Linux X11 smoke was skipped after this failure.

The fix candidate removes that out-of-scope cache call. Local Python compilation, the repository Python suite (11/11), House Rules and `git diff --check` pass. Exact-head CI for the fix candidate remains pending.

F22.04/F22.05 remain partial. Fresh Linux AT-SPI and X11 smoke, independent review, visual focus and full screen-reader acceptance, application parity, data migration, installer and rollback evidence remain outstanding. PR #88 stays draft; Tauri remains operational.
