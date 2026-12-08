# AUTO-025/026 — Diagnostic evidence batch (2026-12-03)

IN_PROGRESS, F04.01/F04.03/F03.07/F05.01, #20/#21/#23/#26/#33.
Base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.
Evidence: #33 comments 7373631130 and 7373745433.

Freeze-frame: exact historical 41 02 and indexed 42 02 classic CAN
decoder, per-source original payload, explicit zero sentinel, mismatch
and transport errors. Legacy 0102 caller uses that decoder for a
single observed reply, no implicit indexed request or replay fallback.
The existing UI remains disabled; full typed acquisition, protocol
applicability, snapshot data and native Slint presentation are open.
Confirmed DTC read no longer skips based on unchecked PID 01 count.
Legacy list decoding/error flattening is not fully repaired; #20/#122
remain required. No vehicle writes or new diagnostic commands.

Capabilities: replace legacy text splitter with existing validated
collect_pid_inventory and per-source projection. No unconditional
continuation, no 29-bit truncation or embedded header splitting.
Only Mode 01 live is verified here; other services and demo inventory
return empty compatibility map without dispatch. This is a conservative
behavior change: legacy demo catalog no longer advertises capabilities,
and legacy bool UI still cannot represent unknown vs unsupported.
Typed service 05/06/09 discovery and demo-specific evidence remain open.
Existing typed collection issues/protocol confirmation preserved.

Five new regression functions: two freeze identity tests, two legacy
capability projection tests and explicit DTC dispatch. Tests authored,
not executed locally. Pinned Rust 1.100.0/rustfmt/Docker unavailable;
existing hosted preflight/CI is alternate rule 22 validation. Keep
draft until exact-head checks/review; no hardware or merge claim.
Native extraction carry-forward required; no edits to active #122/#133.
Rollback: revert functional commit; evidence retained in #33.
