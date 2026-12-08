# F22 registry licence recovery — 2026-12-06

Status: REVIEW, partial evidence; not release approval. Source HEAD `bf754b27c6c364fb3fba6a2a421f136322ec947f`. Native workflow [47658363521](https://github.com/croquete1/obdium/actions/runs/47658363521), Linux job 146110082292 and Windows job 146110082312, both successful, 22 inventory tests per platform. All seven workflows passed. 553/553 locked packages resolved with declared licences; 64 were flagged by the root-level licence search. For the 62 registry packages, actual cached archive SHA-256 matched Cargo.lock on both platforms. 59 have clean VCS hints, one dirty/unknown VCS (skia-bindings), two missing VCS (winapi GNU support crates). The two local packages use the repository root GPLv3 LICENSE. See [provenance.json](provenance.json) for the 64 flagged rows, extracted from the two matching job outputs (target graph roles may differ). No original registry archive is copied here.

## Eleven priority external packages

These were observed in the prior successful Compiling/Checking logs (run 47656258956). We inspected the public upstream tree and Cargo.toml at each exact VCS commit, not the current default branch. Each package name/version and declared licence agrees with the registry inventory. A verified archive with a clean VCS hint plus matching upstream manifest is provenance evidence, not proof that all files exactly match upstream or that all notices are present.

| Package | Source repository / exact commit | Manifest path and Git blob | Declared licence |
| --- | --- | --- | --- |
| accesskit 0.25.2 | [AccessKit/accesskit](https://github.com/AccessKit/accesskit/tree/f3026222559c7f5f46d8f25cb7404de68eb149f0) | accesskit/Cargo.toml `d8f39ef635650d2b563c8d6397b08b776618950a` | MIT OR Apache-2.0 (workspace) |
| accesskit_consumer 0.39.2 | same AccessKit commit | accesskit_consumer/Cargo.toml `faeb46c097ec69b0fe8b2a0c12fe48b7ab6a112c` | MIT OR Apache-2.0 (workspace) |
| accesskit_windows 0.35.2 | same AccessKit commit | adapters/windows/Cargo.toml `1d6e8a036a1213e715669a92435b75c517faaed3` | MIT OR Apache-2.0 (workspace) |
| accesskit_winit 0.34.2 | same AccessKit commit | adapters/winit/Cargo.toml `0a8f296ebfd620f24088be1ba0ad6c8ddd643f09` | Apache-2.0 |
| clipboard-win 5.4.3 | [DoumanAsh/clipboard-win](https://github.com/DoumanAsh/clipboard-win/tree/ed27008ae5d1f10cfbb266de039f0fb35fd05a56) | Cargo.toml `3963175b9ce365b689f87ee60e0f447685f82780` | BSL-1.0 |
| lyon_algorithms 1.0.22 | [nical/lyon](https://github.com/nical/lyon/tree/db98d26a1a90076a7a894262dcb51117eef643c8) | crates/algorithms/Cargo.toml `e13af128224dab62716a1c1f183e093e37c0e5d3` | MIT OR Apache-2.0 |
| lyon_geom 1.0.20 | same lyon commit | crates/geom/Cargo.toml `e5e573351044a5223fd0d992c6b032ff3e2c41c1` | MIT OR Apache-2.0 |
| lyon_extra 1.1.0 | [nical/lyon](https://github.com/nical/lyon/tree/56219c95c658d4f39de7b190d98e57d5773ba241) | crates/extra/Cargo.toml `9069e3f14d2e0ea657d7be201d42fee46787dac1` | MIT OR Apache-2.0 |
| lyon_path 1.0.19 | same second lyon commit | crates/path/Cargo.toml `3668b11c6e64affcb0186f798774259f79b80279` | MIT OR Apache-2.0 |
| rspolib 0.1.2 | [mondeja/rspolib](https://github.com/mondeja/rspolib/tree/8170d99ebad29d894712ccb3dc6d0be2198d3055) | rust/Cargo.toml `cbd71a82b65a1cb5a792567bbb68bb78328029a6` | MIT |
| taffy 0.15.1 | [DioxusLabs/taffy](https://github.com/DioxusLabs/taffy/tree/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a) | Cargo.toml `b39182794fd3d4203254faf67277269a4f500618` | MIT |

## Original upstream licence materials

Git blob identities confirmed against the complete upstream trees at the commits above, and against the copies created for this record. Keep original copyright notices and text; do not relabel or replace these files. AccessKit root licence files already exist in [the prior record](../f22-accesskit-license-files/README.md), so do not duplicate them. The two Lyon commits have identical licence blobs. The Lyon Apache file is a copyright/licence notice referring to Apache-2.0, not the entire licence text; preserve both the notice and the applicable full licence in any distribution. The AccessKit Chromium notice exists; determine actual file-level applicability.

| File | Exact upstream Git blob |
| --- | --- |
| [AccessKit LICENSE-APACHE](../f22-accesskit-license-files/LICENSE-APACHE) | `1b5ec8b78e237b5c3b3d812a7c0a6589d0f7161d` |
| [AccessKit LICENSE-MIT](../f22-accesskit-license-files/LICENSE-MIT) | `31aa79387f27e730e33d871925e152e35e428031` |
| [AccessKit LICENSE.chromium](../f22-accesskit-license-files/LICENSE.chromium) | `a32e00ce6be3620adca152e53734f7de8fda38cf` |
| [clipboard-win LICENSE](clipboard-win/LICENSE) | `36b7cd93cdfbac762f5be4c6ce276df2ea6305c2` |
| [lyon LICENSE-APACHE](lyon/LICENSE-APACHE) | `47f4fd0e8982271e9b7662380fae36a1ac007cf1` |
| [lyon LICENSE-MIT](lyon/LICENSE-MIT) | `e6d4b179949c58d7a4143d661ccdfecabcebcf54` |
| [rspolib LICENSE](rspolib/LICENSE) | `4d8bcb91a6e404cfb3b421744c6edf5e934bfe3c` |
| [taffy LICENSE](taffy/LICENSE) | `f6b3d8f95569d0dfca076b6b24901b2a4a89aca8` |

## Remaining acceptance

- Review remaining 51 flagged registry packages (48 clean VCS hints and three missing/dirty hints); absence from build logs does not prove exclusion. In initial follow-up, profiling, skia-safe and spirv upstream trees expose candidate licence files; drm-fourcc and the two gl-rs tree requests did not return usable trees. Do not mark any of these verified without manifest and content review.
- For every distributed package and embedded asset, determine exact compiled and packaged scope, preserve copyright/licence/notice obligations and corresponding source. Keep original licence choices; no commercial licences assumed or acquired. GPL/AGPL section 13 compatibility does not waive AGPL terms; MPL file obligations, font/Chromium notices, Slint compiler CC-BY-ND assets, SQLite and OEM data must be checked as applicable. A manifest expression is not an all-files licence review.
- These files are audit evidence only, not a completed distribution notice bundle or a legal opinion. No change to Rust code, dependency lock, vendor sources, workflows, installer or vehicle operations. F22.08 remains REVIEW/IN_PROGRESS, F22.09 remains blocked. Installation/upgrade, recovery, offline startup, Wayland/accessibility, performance, physical acceptance and human review remain separate mandatory gates. No publication or cutover.
