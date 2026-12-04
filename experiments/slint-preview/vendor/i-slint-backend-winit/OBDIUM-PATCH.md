# OBDium patch: `i-slint-backend-winit` 1.19.1

Source: the published Slint 1.19.1 crates.io archive, SHA-256 `2d170c0918bd38f3afd3dcced2056f8741b8652867ab2554d58a47ad870eab09`. Upstream package: <https://github.com/slint-ui/slint/tree/v1.19.1/internal/backends/winit>.

The only source change is in the `wayland` feature: select Winit's `wayland-csd-adwaita-crossfont` decoration backend instead of the `ab_glyph` backend. Slint 1.19.1's mapping and Winit 0.30.13's feature definitions were checked against their tagged upstream manifests. This removes the `ab_glyph -> owned_ttf_parser -> ttf-parser` edge while retaining Wayland and client-side decorations; it adds `crossfont` 0.9.0 on Linux Wayland. A paired local `sctk-adwaita` patch raises its optional crossfont requirement from 0.8.0 to 0.9.0 so both paths use `yeslogic-fontconfig-sys` 6, avoiding Cargo's duplicate native `links = "fontconfig"` conflict. No Rust source or protocol behavior is modified.

The upstream license expression is preserved in `Cargo.toml`; this GPL-3.0-only project redistributes the source under its GPL-3.0 option and retains upstream notices. The Linux Slint workflow already installs `libfontconfig1-dev`; the FreeType/Fontconfig build and window behavior still require exact-head Linux CI and accessibility validation. Remove this local patch when an upstream Slint release provides a reviewed equivalent.

Only upstream package files required by Cargo, the README, license texts, and runtime/source files are vendored. Cargo cache markers, crate-local lockfiles, and unused SCTK examples/CI/release logs are omitted. Retained Rust sources are byte-identical to the checksum-verified crates.io archive; only the described Cargo manifest lines differ.
