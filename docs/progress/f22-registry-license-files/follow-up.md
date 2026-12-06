# F22.08 — remaining flagged registry material (2026-12-06)

Status: partial REVIEW, not legal or release approval. Source evidence: [provenance.json](provenance.json), previous [review](README.md), source candidate `aa079e99d694a7e67c64ace250e0e52763be831e` (all seven hosted workflows passed, including Slint run 47660040903). No new runtime or dependency changes.

Of the remaining 51 registry rows, 45 exact upstream manifests were read, with matching name, version and declared licence. Together with the preceding 11 external manifests and two local OBDium packages, this gives 58/64 identities supported by upstream/local manifest evidence. Six remain unresolved at this level. All 62 external archives previously matched their locked checksums; this does not prove equivalence of all source files or redistribution rights.

44 of the 51 remaining rows have neither Linux nor Windows roles in the recorded filtered metadata graphs; retain in the lock and review separately, do not package their sources/binaries merely because they occur in Cargo.lock. The conservative metadata graph is not proof of actual binary composition. Seven remain in at least one active target graph: drm-fourcc, gl_generator, khronos_api, profiling, skia-bindings, skia-safe, spirv. Three of these now have exact upstream manifest and licence material; four remain unresolved. No additional target support is enabled.

## Exact upstream manifest evidence

The links resolve to the original commit and manifest path. Blob identifiers were obtained from the upstream file reads, not from HEAD/default branches. “Graph” means presence in either recorded filtered graph, not observed compilation or distribution.

| Package | Commit / manifest | Manifest Git blob | Declared licence | Graph |
| --- | --- | --- | --- | --- |
| block2 0.5.1 | [`4fc083f1c6d6`](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/crates/block2/Cargo.toml) | `f37b8febd9e680ff1cbe070397d8cf066d6ec68a` | MIT | No |
| block2 0.6.2 | [`b4167b582b2f`](https://github.com/madsmtm/objc2/blob/b4167b582b2f75f9a1be75495c41b765344fd03c/crates/block2/Cargo.toml) | `cc3f58295a573cc74849a638fe1c129afd88bf18` | MIT | No |
| dispatch2 0.3.1 | [`8852b424193c`](https://github.com/madsmtm/objc2/blob/8852b424193ca41602281b3d7540d7c8ed51e49a/crates/dispatch2/Cargo.toml) | `7400adc40a9873a5fc987fa240ddd18ea281bc3c` | Zlib OR Apache-2.0 OR MIT | No |
| objc-sys 0.3.5 | [`4fc083f1c6d6`](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/crates/objc-sys/Cargo.toml) | `6c276c8e405a57069e11c0e235ae7d74109f7110` | MIT | No |
| objc2 0.5.3 | [`5237cbf081d0`](https://github.com/madsmtm/objc2/blob/5237cbf081d04ef75a1f6a207b4018e7c1ae7438/crates/objc2/Cargo.toml) | `075dc5c9582a4268e2c6818297f1de07b41b3011` | MIT | No |
| objc2 0.6.5 | [`d7d2fa23ceaa`](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/crates/objc2/Cargo.toml) | `d6ea622d9c0067f40ca92e54d5db5b0f51f05ce7` | MIT | No |
| objc2-app-kit 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-app-kit/Cargo.toml) | `13a8093a72a3bf8674b6dfc3a3dd4d649e6f528d` | MIT | No |
| objc2-app-kit 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-app-kit/Cargo.toml) | `04bdb6c20dcec3392a64f8595edb7f93e8d2837e` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-cloud-kit 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-cloud-kit/Cargo.toml) | `b1060af9120b6fcc08def4f293fb022f779a0b26` | MIT | No |
| objc2-contacts 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-contacts/Cargo.toml) | `a8a30e31a52efc4616337e39bb9a1251fb9a236f` | MIT | No |
| objc2-core-data 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-core-data/Cargo.toml) | `03337329e977867c8603cbffde45ce2c546c4d61` | MIT | No |
| objc2-core-foundation 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-core-foundation/Cargo.toml) | `f235f792d5a173d2eec988d3860b275586bc512a` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-core-graphics 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-core-graphics/Cargo.toml) | `7383b6d2ee946101e93508ab57da77b9a2595427` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-core-image 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-core-image/Cargo.toml) | `946d1cdf4551287bbe6d883c367bbd6008da9606` | MIT | No |
| objc2-core-location 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-core-location/Cargo.toml) | `353861c70ff6873c94212b9735d28f417f6094ea` | MIT | No |
| objc2-core-text 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-core-text/Cargo.toml) | `47344d5232daeaa7eba1f1147126e9ca93443fc3` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-encode 4.1.0 | [`8d214f547736`](https://github.com/madsmtm/objc2/blob/8d214f5477365ffcbcbb7de058c86ed9a518efb7/crates/objc2-encode/Cargo.toml) | `23b775fc8c647005b853e1aa48c5452d776a2cde` | MIT | No |
| objc2-foundation 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-foundation/Cargo.toml) | `b67c0ca67f4efb3d3e094cdab42a9632a4c18438` | MIT | No |
| objc2-foundation 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-foundation/Cargo.toml) | `da0eca22f23d4cb8724c1e888830176b2fd2f5d2` | MIT | No |
| objc2-io-surface 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-io-surface/Cargo.toml) | `e221babac366df58e6c3f53088aec1eb6ff110a3` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-link-presentation 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-link-presentation/Cargo.toml) | `69544664383abf2c4d75cb3bdd1f0e58717797e8` | MIT | No |
| objc2-metal 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-metal/Cargo.toml) | `ae58d092be07fb06a02d86c040e8d68b77e36947` | MIT | No |
| objc2-metal 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-metal/Cargo.toml) | `595142580c7bb7712a196bf45e55ec456a52454d` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-quartz-core 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-quartz-core/Cargo.toml) | `e5374dca9c2059ab7db2d2d7ba87d2da2cefe0cc` | MIT | No |
| objc2-quartz-core 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-quartz-core/Cargo.toml) | `b00cdfe2806d5ff8c2e4975544ee7da37747c869` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-symbols 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-symbols/Cargo.toml) | `f7ec0c1e734e9db6de488c8a8043eb7efd4703b8` | MIT | No |
| objc2-ui-kit 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-ui-kit/Cargo.toml) | `714cd03a421ea80c45289e9149e8556a1eb733b9` | MIT | No |
| objc2-ui-kit 0.3.2 | [`7b1abfd750a2`](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-ui-kit/Cargo.toml) | `a6551788374a9e98cb23df1b9b9f7862d49ff4a3` | Zlib OR Apache-2.0 OR MIT | No |
| objc2-uniform-type-identifiers 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-uniform-type-identifiers/Cargo.toml) | `fc88916c532fa31a4f187165a75512f53de341fa` | MIT | No |
| objc2-user-notifications 0.2.2 | [`e282618be4c3`](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-user-notifications/Cargo.toml) | `78c48933ebb37464dbf605e32027925dfc66d5cb` | MIT | No |
| accesskit_ios 0.2.2 | [`f3026222559c`](https://github.com/AccessKit/accesskit/blob/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/ios/Cargo.toml) | `6ed6601baffe97bbc6a42fd60cf88147eb9f7e3c` | MIT OR Apache-2.0 | No |
| accesskit_macos 0.27.2 | [`f3026222559c`](https://github.com/AccessKit/accesskit/blob/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/macos/Cargo.toml) | `4153793477242a1ba1ea695a907fbb07e2c21809` | MIT OR Apache-2.0 | No |
| profiling 1.0.18 | [`8271551172eb`](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/profiling/Cargo.toml) | `f1a1a97cfa6e3b1bcafc6f53c91671cecf319f43` | MIT OR Apache-2.0 | Yes |
| skia-safe 0.157.0 | [`30669978c3f3`](https://github.com/rust-skia/rust-skia/blob/30669978c3f39a73e8a7ac74eead8d414eb1891d/skia-safe/Cargo.toml) | `cc8c2832765b3cdc6f02eba9ea3a5591ceeffcbd` | MIT | Yes |
| spirv 0.4.0+sdk-1.4.341.0 | [`8afc3d0ac8e1`](https://github.com/gfx-rs/rspirv/blob/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/spirv/Cargo.toml) | `d625405b9fefc9db73adaaa5389092cfb6ef27af` | Apache-2.0 | Yes |
| jni 0.22.4 | [`5ae9458a4ec4`](https://github.com/jni-rs/jni-rs/blob/5ae9458a4ec44c5318f37ddc7569c1d4ae8a69e7/crates/jni/Cargo.toml) | `a5950bfb0e20135b15fffba2804a02842a684d3f` | MIT OR Apache-2.0 | No |
| jni-macros 0.22.4 | [`33045a124105`](https://github.com/jni-rs/jni-rs/blob/33045a124105c939d1e2cbdcb5a39e5d868ffa03/crates/jni-macros/Cargo.toml) | `ff519515832e4efed672eaf8c6789c9fe69b69c1` | MIT OR Apache-2.0 | No |
| jni-sys-macros 0.4.1 | [`64d77b7a5f11`](https://github.com/jni-rs/jni-sys/blob/64d77b7a5f119d7b55b4e2c169a4668067ff59e6/jni-sys-macros/Cargo.toml) | `66b0a800f19b3d6923bff335b45e4aad0141be11` | MIT OR Apache-2.0 | No |
| ndk 0.9.0 | [`49bbbba16c58`](https://github.com/rust-mobile/ndk/blob/49bbbba16c58ff63cb8a0ad0eca5a9fb7ecaec25/ndk/Cargo.toml) | `553c13555bb61cad82acd27564c3e1be02a21753` | MIT OR Apache-2.0 | No |
| ndk-sys 0.6.0+11769913 | [`49bbbba16c58`](https://github.com/rust-mobile/ndk/blob/49bbbba16c58ff63cb8a0ad0eca5a9fb7ecaec25/ndk-sys/Cargo.toml) | `40e6344383603aa21d51bed4dbd13897e02efe61` | MIT OR Apache-2.0 | No |
| ndk-context 0.1.1 | [`10f2ba388fca`](https://github.com/rust-mobile/ndk/blob/10f2ba388fca20f7349996ebae26ccda7a6fda5c/ndk-context/Cargo.toml) | `79d1c3078ef9514c236d5ebf16971a352d9c7335` | MIT OR Apache-2.0 | No |
| dwrote 0.11.5 | [`5bbe910f7156`](https://github.com/servo/dwrote-rs/blob/5bbe910f7156213cdbaca4e1addfe85ea8b421ef/Cargo.toml) | `ecd4bd7d74c724ab57c00e500de696bc546067bd` | MPL-2.0 | No |
| r-efi 5.3.0 | [`97b55bed1c2c`](https://github.com/r-efi/r-efi/blob/97b55bed1c2c91dcbf787674849f05337ff80b33/Cargo.toml) | `c09e2aa302d96e51f4a49f505820cd6715e0bd3d` | MIT OR Apache-2.0 OR LGPL-2.1-or-later | No |
| r-efi 6.0.0 | [`7e1b0322d31d`](https://github.com/r-efi/r-efi/blob/7e1b0322d31d625f81a5656096330934f9cd835d/Cargo.toml) | `128d8beaa5b5c5d24d50c26e11997e16b036eb99` | MIT OR Apache-2.0 OR LGPL-2.1-or-later | No |
| dispatch 0.2.0 | [`82d6c7a5b75d`](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/Cargo.toml) | `8cc82a81526484217820b15c59af4bae8fb924fd` | MIT | No |

Workspace inheritance was checked against AccessKit root manifest at f3026222559c7f5f46d8f25cb7404de68eb149f0 (MIT OR Apache-2.0), JNI root manifest blob 2eaa2b24ddd6aaf81d2a42b920b73eefb27096be (MIT OR Apache-2.0), objc2 root manifests 2ebd2c878fc38565ec58ee7593352319344d3c37 (version 0.3.2 and Zlib OR Apache-2.0 OR MIT) and 4fce8731a845ac67f629d19c6160e1b0772c85ad (dispatch2 licence). objc2-foundation 0.3.2 explicitly retains MIT. The dispatch repository hint was recovered from the published crate page https://docs.rs/crate/dispatch/0.2.0 and the exact archive VCS commit was then verified in SSheldon/rust-dispatch. The older ndk-context repository moved; its exact manifest was recovered from rust-mobile/ndk, not from a guessed latest tag.

## Licence material for active-graph candidates

The following four files are copied unchanged from the exact upstream commits in the table; their Git blobs match the upstream trees and fetched contents. Do not equate root-level notices with full file-level review.

| File | Original blob |
| --- | --- |
| [profiling/LICENSE-APACHE](profiling/LICENSE-APACHE) | `139dce95d473c201a8561ef17536314d8b8cda65` |
| [profiling/LICENSE-MIT](profiling/LICENSE-MIT) | `6a84e059ad8b43e03c2b06bc2af4dc1d8442808d` |
| [skia-safe/LICENSE](skia-safe/LICENSE) | `837d5bec443f55b54936748712ce8255f97331bd` |
| [spirv/LICENSE](spirv/LICENSE) | `d645695673349e3947e8e5ae42332d0ac3164cd7` |

Skia's root MIT text is not evidence that the bundled native Skia libraries, their dependencies or any generated files have all required notices. No activation of Skia or change of renderer is authorized by this review. `skia-bindings` still has a dirty/unknown VCS hint.

## Deferred-platform findings (no distribution approval)

- AccessKit iOS/macOS uses the same source commit and root licence blobs already preserved in the prior AccessKit record.
- All 30 objc2-family rows are absent from both recorded active target graphs. Eight exact upstream trees were inspected. Older source commits 4fc083f1c6d6784577e38b0ee8dbd344481e2fd2, 5237cbf081d04ef75a1f6a207b4018e7c1ae7438 and e282618be4c3a3b9542957e0c8540e9588472ce8 contain root [LICENSE.txt](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt), blob e9ab3babc0d8602b83dccde8a462f8f3dc1e52ad (MIT copyright notice). The five newer commits b4167b582b2f75f9a1be75495c41b765344fd03c, 8852b424193ca41602281b3d7540d7c8ed51e49a, d7d2fa23ceaa5e6096c923b081040e5d81b3b9df, 7b1abfd750a2cacaea71d6a56ecfb83cb7de560b and 8d214f5477365ffcbcbb7de058c86ed9a518efb7 contain root [LICENSE.md](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md), blob 540ae4c81adb5f64a9f61e222b688880da24300e. The latter distinguishes MIT-only and triple-licensed crates and expressly raises uncertainty about redistribution of Apple SDK-derived material. Do not treat SPDX as a rights grant for generated SDK-derived files. This is a risk for any future Apple distribution; preserve existing platform deferral and require human review of actual redistributed files.
- JNI/JNI macros root trees at their exact commits contain LICENSE-APACHE (16fe87b06e802f094b3fbb0894b137bca2b16ef1) and LICENSE-MIT (74323882c4eeb6ce9f75f1f3269d212038f394d2); jni-sys-macros source root contains LICENSE-APACHE (8f71f43fee3f78649d238238cbde51e6d7055c82) and LICENSE-MIT (2008402b8a1299cf118ea38e02116bfcc72e53c3). Both NDK source commits expose LICENSE-APACHE (261eeb9e9f8b2b4b0d119366dda99c6fd7d35c64) and LICENSE-MIT (9cf106272ac3b56b0c4c80218e8fc10a664ca5f4). These are tree-level evidence, not copied into a distribution bundle.
- r-efi 5.3.0 and 6.0.0 contain original [AUTHORS 5.3.0](https://github.com/r-efi/r-efi/blob/97b55bed1c2c91dcbf787674849f05337ff80b33/AUTHORS) blob 7397b2bd6a8580d51fe7b23783f8f1a05fa70291 and [AUTHORS 6.0.0](https://github.com/r-efi/r-efi/blob/7e1b0322d31d625f81a5656096330934f9cd835d/AUTHORS) blob 79c8b7c4a1dabcfbc718b7fe6d43b1892f9850cd; both contain licence and author notices. README.md blob b5b8f8757693ddeeda3e45e2a8a6488cb9bb6a82 corroborates the triple declaration. Preserve authors and applicable full licence if distributed.
- dwrote and dispatch manifests match but no licence/notice file was found in their exact upstream trees. File-level notices still need review; do not mark recovered from manifest alone.

## Open items

- Exact upstream manifests unavailable for drm-fourcc 2.2.0 and gl_generator 0.14.0 / khronos_api 3.1.0 at the archive-indicated commits. Android's upstream mirror https://android.googlesource.com/platform/external/rust/crates/drm-fourcc/%2B/refs/tags/android-15.0.0_r11/.cargo_vcs_info.json corroborates the drm-fourcc VCS hint but does not prove the complete source or copyright notices. Continue with checksum-verified crate contents and verified upstream origins; no inferred replacement licence text.
- skia-bindings 0.157.0 archive VCS metadata dirty/unknown; winapi-i686-pc-windows-gnu and winapi-x86_64-pc-windows-gnu 0.4.0 lack VCS metadata. All three archived hashes matched the lock. No guessed tags or inherited source claims.
- Full exact-file review, notices and corresponding source, actual distribution composition (including native libraries, embedded fonts/assets and licensed datasets), legal/human acceptance, installation/update/recovery, Wayland and physical acceptance remain unresolved. No F22.08 or F22.09 completion. No release or cutover. 
