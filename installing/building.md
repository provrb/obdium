# Building from Source

You only need this page if there is no installer for your system, an installer does not work for you, or you want to change OBDium yourself. Otherwise, the installers for [Windows](windows.md), [macOS](macos.md), and [Linux](linux.md) are quicker.

## What you need

- **Git**, to download the code.
- **Rust**, installed from [rust-lang.org](https://www.rust-lang.org/tools/install).
- **Tauri's system dependencies** for your operating system. Follow the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) page. On Linux this is where the WebKitGTK packages come from, and skipping it is the most common reason a build fails.

## Build OBDium

First, install the Tauri command-line tool:

```
cargo install tauri-cli --version "^2.0.0"
```

Next, download the code:

```
git clone https://github.com/provrb/obdium.git
cd obdium
```

Then build it:

```
cargo tauri build
```

The first build downloads and compiles every dependency, so it can take several minutes.

## Where the app ends up

| What | Location |
| --- | --- |
| The app itself | `backend/target/release` |
| Windows installers (MSI and NSIS) | `backend/target/release/bundle` |
| Linux `.deb` | `backend/target/release/bundle/deb` |
| Linux `.rpm` | `backend/target/release/bundle/rpm` |
| Linux AppImage | `backend/target/release/bundle/appimage` |

## Run without building an installer

To run OBDium straight from the code, which is what you want while making changes:

```
cargo tauri dev --no-watch
```

Anything OBDium prints, such as the serial ports it found, appears in that terminal. This output is useful to include when you report a connection problem.

## Common problems

**The build prints warnings.** Warnings such as `field is never read` are safe to ignore. Only lines starting with `error` stop a build.

**`could not find Cargo.toml`.** The Rust project lives in the `backend` folder. `cargo tauri` commands work from the top folder, but plain `cargo` commands need `cd backend` first.

**Errors mentioning `webkit2gtk` or `javascriptcoregtk` on Linux.** OBDium uses Tauri 2, which needs WebKitGTK 4.1. Install the packages listed on the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) page for your distribution, and make sure your copy of the code is up to date with `git pull`.

**Git LFS errors.** Git LFS is no longer needed. If you see one, your copy of the code is old. Run `git pull` or clone again.

If your build still fails, open an [issue](https://github.com/provrb/obdium/issues) with your operating system and the full error, and we will take a look.

## Contributing

If you are building OBDium to change it, read the [contributing guidelines](https://github.com/provrb/obdium/blob/main/CONTRIBUTING.md) first.
