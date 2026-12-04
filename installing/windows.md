# Installing on Windows

OBDium runs on Windows 10 and Windows 11. Installing takes about a minute and needs no other software.

## Install OBDium

1. Open the [latest release](https://github.com/provrb/obdium/releases/latest) on GitHub.
2. Under **Assets**, download one of the two Windows installers. Both install the same app, so either is fine:
   - The file ending in `x64-setup.exe`
   - The file ending in `x64_en-US.msi`
3. Run the installer and follow its steps.
4. Open **OBDium** from the Start menu.

Windows may warn that the app comes from an unknown publisher, since OBDium is not signed with a paid certificate. Choose **More info**, then **Run anyway**. The source code is public if you would like to check it or [build it yourself](building.md).

## First launch

The first time OBDium opens, it unpacks the database it uses for VIN decoding. This can take a few seconds and only happens once. See [System Requirements](../before_you_start/system_requirements.md) for how much space it needs.

OBDium works fully offline. The only feature that goes online is the optional [code explanations](../trouble_codes/explain.md).

## Adapter drivers

Windows usually installs the driver for a USB ELM327 adapter on its own when you plug it in. If your adapter does not appear as a COM port, see [Adapter or Port Not Listed](../troubleshooting/no_port.md).

## Updating and uninstalling

- To update, download the newest installer and run it over the version you have.
- To uninstall, go to **Settings → Apps → Installed apps**, find OBDium, and choose **Uninstall**.

## Next steps

- [Connecting Your Adapter](../connecting/adapter.md)
- No adapter yet? Try every screen with [Demo Mode](../connecting/demo_mode.md).
- If OBDium does not open, see [App Won't Open or Is Blank](../troubleshooting/wont_open.md).
