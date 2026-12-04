# Local `spin_on` maintenance patch

This package is based on the published `spin_on` 0.1.1 source at upstream revision `1605b63506316d89722c650e3fac6fdb643c3ef9` (crates.io archive checksum `076e103ed41b9864aa838287efe5f4e3a7a0362dd00671ae62a212e5e4612da2`). It retains the upstream Apache-2.0 OR MIT license texts.

The patch replaces `spin_on`'s only use of `pin-utils`: it uses `core::pin::pin!` instead of `pin_utils::pin_mut!`, and `core::task::Waker::noop()` instead of constructing the same no-op waker with `RawWaker` and `unsafe`. It also replaces the deprecated `core::sync::atomic::spin_loop_hint` alias with its equivalent `core::hint::spin_loop`. The executor still polls continuously and discards wake notifications, preserving the upstream execution behavior. This is valid for this executor because it continues polling until `Poll::Ready`; it does not rely on wake notifications to make progress.

The `pin!` macro is stable since Rust 1.68 and `Waker::noop()` since Rust 1.85. This patch crate declares Rust 1.85 MSRV. OBDium's preview pins Rust 1.100.0. No new dependency or unsafe block is introduced. Remove this patch when a reviewed maintained upstream release removes the `pin-utils` dependency.
