# App Won't Open or Is Blank

OBDium is installed, but it will not start, shows an error, or opens to an empty window. The fix depends on your operating system.

Before anything else, make sure you have the [latest release](https://github.com/provrb/obdium/releases/latest). Several of these problems were caused by how older versions were packaged and are already fixed.

## macOS

### "OBDium is damaged and can't be opened"

OBDium is not damaged. macOS shows this for apps that are not signed through Apple. Open **Terminal** and run:

```
sudo xattr -cr /Applications/OBDium.app
```

Then open OBDium again. See [Installing on macOS](../installing/macos.md) for why this is needed.

### It bounces in the Dock, then closes

You may have the build for the wrong kind of Mac. Apple Silicon Macs (M1 and newer) need the file ending in `aarch64.dmg`. Intel Macs need `x64.dmg`.

## Windows

### An error about a missing SQLite DLL

This affected early installers and is fixed. Uninstall OBDium, then install the [latest release](https://github.com/provrb/obdium/releases/latest).

### A blank white window

OBDium uses Microsoft Edge WebView2 to draw its window. It ships with Windows 11 and up-to-date Windows 10. If it is missing or broken, install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) from Microsoft and open OBDium again.

## Linux

### A blank white window

This has been reported on Fedora with the AppImage. It is a known problem between WebKitGTK and some graphics drivers. Starting OBDium with this setting often fixes it:

```
WEBKIT_DISABLE_DMABUF_RENDERING=1 ./obdium_*_amd64.AppImage
```

If you installed the `.deb` or `.rpm`, put the same setting in front of the `obdium` command.

### The `.deb` or `.rpm` will not install

Older packages depended on a version of WebKitGTK that newer distributions no longer ship. The latest release uses the current one. If your distribution still refuses the package, use the AppImage, or [build from source](../installing/building.md).

### The AppImage fails with a library error

Errors such as `symbol lookup error` or `EGL_BAD_PARAMETER` came from older AppImages. Download the latest one. If it still fails, [building from source](../installing/building.md) uses your system's own libraries and usually works.

## Still not working?

Open an [issue](https://github.com/provrb/obdium/issues) with your operating system and version, which file you installed, and the exact error or a screenshot. If you can start OBDium from a terminal, include what it prints.
