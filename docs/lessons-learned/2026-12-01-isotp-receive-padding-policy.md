# ISO-TP receive-padding policy — 2026-12-01

AUTO-015, F02.04/F03, part of #19/#33. Baseline 4ba62051. Source: [Linux kernel ISO-TP documentation](https://docs.kernel.org/networking/iso15765-2.html), receive padding length/content checks. Independently authored classic CAN normal-addressing policy, not a Linux implementation port or general ISO compliance claim.

- Existing callers retain permissive padding behavior; no assumed pad byte, profile, or ELM capability. Explicit FullLength and FullLengthWithByte policies distinguish wrong length from wrong content; only unused bytes checked. Same contract for already tokenized frames and ELM text.
- A strict policy applies to the whole transaction and must only be selected after profile/adapter evidence; no live profile selection wired in this slice. No CAN FD, extended/mixed addressing or flow-control changes.
- Six new synthetic regression functions cover compact vs padded, real zero payload, incorrect byte/length, final consecutive frame, fully occupied frames, two ECUs and malformed payload precedence. Whole batch fails on a bad responder.
- No dependency, vehicle I/O, or sensitive command changes. Pinned formatter, headless/desktop Windows/Linux, Clippy, compiled RED/GREEN and independent review pending; no hardware acceptance.
