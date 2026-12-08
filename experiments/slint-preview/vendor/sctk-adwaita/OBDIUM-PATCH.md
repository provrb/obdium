# OBDium patch: `sctk-adwaita` 0.10.1

Source: the published `sctk-adwaita` 0.10.1 crates.io archive, SHA-256 `b6277f0217056f77f1d8f49f2950ac6c278c0d607c45f5ee99328d792ede24ec`. Upstream package: <https://github.com/PolyMeilex/sctk-adwaita/tree/0.10.1>.

The dependency change raises the optional `crossfont` requirement from 0.8.0 to 0.9.0. This pairs with the OBDium `i-slint-backend-winit` feature patch. `crossfont` 0.8.0 pulls `yeslogic-fontconfig-sys` 5, which conflicts with version 6 already required by Slint's `fontique`; `crossfont` 0.9.0 moves to version 6. Six source signatures now spell out elided lifetimes (`parts` and five `Paint` returns) to remove current Rust compiler warnings without changing behavior. The crate API is unchanged according to the upstream 0.9 changelog; exact-head Linux compile and Wayland runtime validation remain required.

The upstream MIT license and notices are retained. The Linux preview workflow already installs `libfontconfig1-dev`; exact-head Linux CI must verify the FreeType build. Remove both local patches when upstream Slint/Winit/SCTK releases provide an equivalent compatible dependency graph.

The upstream package also bundles `src/title/Cantarell-Regular.ttf` (SHA-256 `D15F25BCDABA2E25F54C32D4E29E68FEDEB1B7A1D8FBC83F7C4475916E93B55F`). The GNOME Cantarell source identifies this font software as SIL Open Font License 1.1; the license text is retained in `LICENSES/Cantarell-OFL-1.1.txt` from <https://github.com/GNOME/cantarell-fonts/blob/master/COPYING>.

Only upstream package files required by Cargo, the README, license texts, and runtime/source files are vendored. Cargo cache markers, crate-local lockfiles, and unused SCTK examples/CI/release logs are omitted. Retained Rust sources are byte-identical to the checksum-verified crates.io archive except for the six explicit lifetime annotations described above; the Cargo manifest change is limited to the `crossfont` version.
