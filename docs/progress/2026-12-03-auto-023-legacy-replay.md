# AUTO-023 — Legacy replay input integrity

IN_PROGRESS, F08/F22.04/F22.05, #26/#33. Base b661da99.
No replay-time writes or played-flag resets. Bound legacy recording reads
to 16 MiB plus one sentinel byte. Match exact request and explicit type;
missing legacy type may be inferred from the requested command. Parse
PID replies through the existing PID parser, not the generic text path.
Random demo selection intentionally unchanged. Three authored regressions:
legacy PID, no file mutation/creation, oversized recording.
Native #133 chronological cursor/snapshot/virtual clock remain separate;
recording writes and stronger typed replay errors remain open.
Rule 22: no pinned local Rust/rustfmt/Docker; draft pending hosted checks
and review, no local execution/hardware/merge. Rollback: revert commit.

Follow-up 04/12: align legacy recording/replay exclusion with native #133.
While replay is active, enabling recording must not change the source,
create another file or permit recording. Add deterministic offline tests
for that exclusion and malformed JSON returning NO DATA without writes.
Normal recording outside replay remains available. No transport change,
no native branch change, no new dependency; exact-head hosted tests pending.
