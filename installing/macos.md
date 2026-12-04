# Installing on macOS

OBDium runs on Apple Silicon and Intel Macs. There is one extra step on macOS, because the app is not signed with a paid Apple Developer account.

## Install OBDium

1. Open the [latest release](https://github.com/provrb/obdium/releases/latest) on GitHub.
2. Under **Assets**, download the `.dmg` for your Mac. The table below shows which one.
3. Open the `.dmg` and drag **OBDium** into your **Applications** folder.

| Your Mac | File ending in |
| --- | --- |
| Apple Silicon (M1 and newer) | `aarch64.dmg` |
| Intel | `x64.dmg` |

Not sure which Mac you have? Open the Apple menu and choose **About This Mac**. If it says "Chip: Apple", download the Apple Silicon file.

## Fix the "OBDium is damaged" message

The first time you open OBDium, macOS will say it is damaged and should be moved to the Trash. OBDium is not damaged. macOS shows this for any app that has not been signed through Apple.

To fix it, open the **Terminal** app and run:

```
sudo xattr -cr /Applications/OBDium.app
```

Enter your Mac password when asked, then open OBDium again. You only need to do this once per install.

> **Only run this on apps you trust**
> The command tells macOS to stop blocking the app. OBDium's source code is public if you would like to check it or [build it yourself](building.md).

Donations go towards an Apple Developer account, which would remove this step. You can donate on [Ko-fi](https://ko-fi.com/provrb).

## First launch

The first time OBDium opens, it unpacks the database it uses for VIN decoding. This can take a few seconds and only happens once.

## Next steps

- [Connecting Your Adapter](../connecting/adapter.md)
- No adapter yet? Try every screen with [Demo Mode](../connecting/demo_mode.md).
- If OBDium still does not open, see [App Won't Open or Is Blank](../troubleshooting/wont_open.md).
