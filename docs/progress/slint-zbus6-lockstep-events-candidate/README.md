# F22.08 — AT-SPI remaining event paths and Lockstep 0.8.0 (05/12)
Uncompiled source candidate against odilia-app/atspi v0.29.0; original Apache-2.0 OR MIT notices retained. Apply git apply --check against exact upstream source. Original blobs:
- Cargo.toml bcb96a68f88a3067b5ac1e6cafd8f1efa3547696
- atspi-common/Cargo.toml bce427aee936a40936a542f08e06ded3b31da030
- atspi-proxies/Cargo.toml 6d17979cd4a41970fadbf243a3ea9f831a886fd4
- atspi-common/src/lib.rs 4d5c4be3c94ace8673b621344f3b7a795a01e3e5
- atspi-common/src/events/cache.rs 08ce24f728e824ba51d0db9ffbfa2e28a4aab647
- atspi-common/src/events/event_wrappers.rs bbb7f06695ea2e535ec09ca09596741802cd93e2
- atspi-common/src/events/keyboard.rs ee10afde6eb36bd33a4f7371298ffd180ab25b43
- atspi-common/src/events/mouse.rs 78b25c80b2e4b11a74d8601f64006d1510d8da70
- atspi-common/src/events/object.rs de8bef1801ed6548486f8d8e03ea6873159e36b6
- atspi-common/src/events/registry.rs 85109d2f658c1c0cd6e651ce1e586cc014818827
- atspi-common/src/events/window.rs a1cb805fef428fcad9c4268ea288361b709dd6b5
- atspi-common/tests/tests.rs c86272326b8774a376ae646e066e620b89aeaf0b
## Corrected dependency route
Do NOT vendor the Debian 0.7.0 backport; upstream 0.8.0 released 2026-11-16 is available, both crates non-yanked in official rust-lang/crates.io-index (zb/us/zbus-lockstep and zb/us/zbus-lockstep-macros). Tag v0.8.0 resolves to 88ea1086808a94894ec8e5fc36f2815261450b3d; upstream change #10 migrated zbus 6. Main and macro both use zbus ^6.0 (no defaults), zbus_xml ^6.0. Macro retains generated signature tests with zbus::Type. zbus_xml 6.1.0 published 2026-11-30, normal deps winnow and zbus ^6.0.0 only. Registry SHA256 (do not hand edit lock):
- zbus-lockstep 0.8.0: 74b7114716dbdd1f40493049c4efb0079ef17ba659d294051a7c9af3e66fc2f6
- zbus-lockstep-macros 0.8.0: aa9062bd5eb46895500875a571d7859905ea777fddf5aab7da71964228b881fa
- zbus_xml 6.1.0: c8599bfc7bac4950ed381837e6116769590609fdc6941f2a80ff6a1111e04170
- zbus 6.6.0: 1e0ea2f1a9da0558d47969ca08a4bb5397aa0a2d1e700e599c72f2064b2c0abe
- Jiff 1.1.0: 379ed44bd4e16d3926160e2b3a78b79ca0952ef5c037f124f554842ba272ef92
Macro now needs syn ^3.0; registry 3.0.10 non-yanked MSRV 1.71. Do not remove syn 2 if other crates need it; re-audit both. These are registry-index checksums, not verified downloaded archive bytes.
## Migration details
Patch workspace manifests (NOT normalized registry manifests: adapt corresponding standalone declarations when vendoring) to use zbus 6.6.0, lockstep/macros 0.8.0, XML 6.1.0, no standalone zvariant or zbus_names. Preserve historical zbus feature on atspi-common for message APIs via zbus/core; wire-only no default features. Proxies use default-rt+proxy for the active Slint Linux configuration; full tokio/connection feature combinations are NOT yet ported. atspi-connection 0.13 is absent in exact preview lock; it is not required for active OBDium but is a dev dependency of common integration tests. Port it separately before claiming upstream full-suite or default feature support. Keep actual app feature contracts and do not disable tests to close advisories.
Remaining event names/wrappers, cache/mouse/keyboard/window/registry/object event source adapted to unified types and renamed body decoding API (same prior signature checking responsibility, do not bypass checked conversion); integration message builder expects deferred validation. New tests: valid/mismatching/missing/invalid XML signature, malformed builder path/name rejected at build. Existing tests not removed. Preserve upstream XML files, validate macro expansion and generated tests (0.8 does signature equality in test, not compile time). Test exact manifest with Cargo, both endian orders, real D-Bus service and Qt compatibility, property/cache/keyboard and screen reader. No compiler, registry archive download or test execution available here; no claim resolved advisories. Related candidates db31faa3, 3a02f9e8, 13484302, 36d85ce8 and 20469f0c. 
