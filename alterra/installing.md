# Installing Alterra

Alterra has installers for Windows, macOS and Linux. They are on the same GitHub page as OBDium 1.x.

> [!WARNING]
> **It replaces OBDium 1.x**
> You cannot have both installed. Alterra is an experimental test, so expect bugs. You can [go back to 1.x](#go-back-to-1-x) at any time.

## Install it

1. Open the [releases page](https://github.com/provrb/obdium/releases) and find the newest release named **OBDium Alterra**.
2. Under **Assets**, download the file for your computer.
3. Install it the same way as OBDium 1.x. The pages below have the steps, and what to do if your computer warns you about it.

| Your computer | File ending in | Steps |
| --- | --- | --- |
| Windows 10 or 11 | `x64-setup.exe` | [Windows](../installing/windows.md) |
| Mac with Apple Silicon | `aarch64.dmg` | [macOS](../installing/macos.md) |
| Mac with Intel | `x64.dmg` | [macOS](../installing/macos.md) |
| Debian, Ubuntu, Mint | `amd64.deb` | [Linux](../installing/linux.md) |
| Fedora, openSUSE | `x86_64.rpm` | [Linux](../installing/linux.md) |
| Other Linux | `amd64.AppImage` | [Linux](../installing/linux.md) |

Those pages link to the latest release of 1.x, so get the file from the [releases page](https://github.com/provrb/obdium/releases) instead.

On macOS, Alterra should say that the developer cannot be verified, not that the app is damaged. Try to open it once, then go to **System Settings → Privacy & Security** and click **Open Anyway**.

You do not need a car to look around. On the **Connection** page, click **Start demo**. See [Demo mode](connecting.md#demo-mode).

## Go back to 1.x

1. Export any [Spaces](sharing_spaces.md#export-a-space) you want to keep.
2. Uninstall OBDium.
3. Install [OBDium 1.6.0](https://github.com/provrb/obdium/releases/tag/v1.6.0).

## Build it from source

You only need this if no installer works for you, or you want to change Alterra yourself. It is on the `generation/alterra` branch.

### What you need

- **Git**, to download the code.
- **Rust**, installed from [rust-lang.org](https://www.rust-lang.org/tools/install).
- **Node.js**, version 20.19 or newer, from [nodejs.org](https://nodejs.org). It builds Alterra's interface.
- **Tauri's system dependencies** for your operating system, listed on the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) page.

On Linux you also need the development packages for udev, D-Bus and liblzma. On Debian and Ubuntu this installs everything:

```
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libudev-dev libdbus-1-dev liblzma-dev pkg-config
```

### Get the code

Install the Tauri command-line tool:

```
cargo install tauri-cli --version "^2.0.0"
```

Download the Alterra branch:

```
git clone --branch generation/alterra https://github.com/provrb/obdium.git
cd obdium
```

If you already have the repository, run `git fetch`, then `git switch generation/alterra`.

### Run it

Install the interface's packages once:

```
cd frontend
npm install
cd ../backend
```

Then start the app from the `backend` folder:

```
cargo tauri dev --no-watch
```

The first run compiles every dependency, so it can take several minutes. Later runs are quicker.

You do not need a car to look around. On the **Connection** page, click **Start demo**. See [Demo mode](connecting.md#demo-mode).

### Build it as an app

From the `backend` folder:

```
cargo tauri build
```

This installs the interface's packages by itself. The app ends up in `backend/target/release`, and the installers in `backend/target/release/bundle`.

### Update your copy

From the top folder of the repository:

```
git pull
cd frontend
npm install
cd ../backend
```

Then run or build it again.

### If it does not build

The fixes in [Building from Source](../installing/building.md#common-problems) apply here too. If they do not help, open an [issue](https://github.com/provrb/obdium/issues) with your operating system and the full error, and say it is the Alterra branch.
