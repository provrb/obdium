# AccessKit license material

The registry archives for `accesskit_unix 0.24.1` and
`accesskit_atspi_common 0.21.1` omit root license files, although their
normalized Cargo manifests declare `MIT OR Apache-2.0`. Both archives identify
the same upstream source commit in `.cargo_vcs_info.json`:

`AccessKit/accesskit` commit `f3026222559c7f5f46d8f25cb7404de68eb149f0`

The files below are copied unchanged from that commit's repository root. Git
blob IDs were checked against GitHub's tree at that commit, and SHA-256 values
are checked by `prepare_f22_migration.py` before the files enter a staged crate.

| File | Applies to | Git blob | SHA-256 |
| --- | --- | --- | --- |
| `LICENSE-APACHE` | Both crates | `1b5ec8b78e237b5c3b3d812a7c0a6589d0f7161d` | `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a` |
| `LICENSE-MIT` | Both crates | `31aa79387f27e730e33d871925e152e35e428031` | `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3` |
| `LICENSE.chromium` | `accesskit_atspi_common` | `a32e00ce6be3620adca152e53734f7de8fda38cf` | `845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308` |

The AT-SPI common sources explicitly refer to `LICENSE.chromium` for Chromium-
derived accessibility code. It is included with that crate so its BSD notice
remains present alongside the crate-level MIT/Apache terms.
