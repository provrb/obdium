# Installing on Linux

OBDium is available for 64-bit (x86_64) Linux as a `.deb`, an `.rpm`, and an AppImage. It is developed on Arch Linux with KDE Plasma. Other distributions should work but are less tested, so please [let us know](https://github.com/provrb/obdium/issues) if something breaks on yours.

## Install OBDium

Open the [latest release](https://github.com/provrb/obdium/releases/latest) on GitHub and download the file for your distribution from **Assets**.

| Distribution | File ending in | Install with |
| --- | --- | --- |
| Debian, Ubuntu, Mint | `amd64.deb` | `sudo apt install ./obdium_*_amd64.deb` |
| Fedora, openSUSE | `x86_64.rpm` | `sudo dnf install ./obdium-*.x86_64.rpm` |
| Anything else, including Arch | `amd64.AppImage` | See below |

### Using the AppImage

The AppImage runs without installing anything. Make it executable, then run it:

```
chmod +x obdium_*_amd64.AppImage
./obdium_*_amd64.AppImage
```

## Let your user open serial ports

On most distributions, a normal user is not allowed to open serial ports, so OBDium will not see your adapter until you add yourself to the right group.

| Distribution | Command |
| --- | --- |
| Debian, Ubuntu, Mint, Fedora | `sudo usermod -aG dialout $USER` |
| Arch | `sudo usermod -aG uucp $USER` |

Log out and back in for the change to take effect.

## First launch

The first time OBDium opens, it unpacks the database it uses for VIN decoding. This can take a few seconds and only happens once.

## If the window is blank or it will not start

Older releases had packaging problems on some distributions, so first make sure you are on the latest release. If the window still opens blank or white, see [App Won't Open or Is Blank](../troubleshooting/wont_open.md).

You can also [build OBDium from source](building.md), which often works when a packaged build does not.

## Next steps

- [Connecting Your Adapter](../connecting/adapter.md)
- No adapter yet? Try every screen with [Demo Mode](../connecting/demo_mode.md).
