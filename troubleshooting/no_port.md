# Adapter or Port Not Listed

Your adapter is plugged in, but it is missing from the **Serial Port** list, or its port says `NO REPLY`. This is the most common problem people run into, so work through the checks below in order.

## Check these first

1. **Is your adapter wired?** Bluetooth and Wi-Fi adapters are not supported, even if your computer has paired with them. See [Supported Adapters](../before_you_start/supported_adapters.md).
2. **Are you on the latest version?** Finding adapters was reworked in v1.6.0, and it fixed this for many people. Download the [latest release](https://github.com/provrb/obdium/releases/latest).
3. **Is the adapter plugged into the vehicle, with the ignition on?** Many adapters only power up from the vehicle's OBD-II port.
4. **Did you refresh the list?** Click the refresh button beside the port list and give it a few seconds. Every port is checked at several speeds.
5. **Is another program using the adapter?** Only one program can use a serial port at a time. Close any other diagnostic software.

## The port is listed but says NO REPLY

The port exists, but nothing on it answered as an ELM327. You can still pick it and set the baud rate yourself. See [Choosing a Port by Hand](../connecting/choosing_port.md).

If it will not connect at any baud rate, the adapter itself may be the problem. Try it with another program or on another computer if you can.

## The port is not listed at all

### Windows

Open **Device Manager** and look under **Ports (COM & LPT)**.

- **You see a COM port for the adapter.** Note its name, then pick **Other Port** in OBDium and type it, for example `COM5`.
- **You see the adapter under "Other devices" with a warning icon.** Its driver is missing. Most USB ELM327 adapters use a CH340, FTDI, or CP210x chip. Install the driver for the chip named on your adapter's product page, then plug it in again.
- **Nothing changes when you plug it in.** Try another USB port and another cable. If that does not help, the adapter may be faulty.

### macOS

Run `ls /dev/tty.*` in Terminal with the adapter plugged in. You are looking for something like `/dev/tty.usbserial-10`.

- **It is there.** Pick **Other Port** in OBDium and type the full name.
- **It is not there.** Your adapter's chip may need a driver on your version of macOS. Check the product page for a CH340, FTDI, or CP210x driver.

### Linux

Most of the time this is a permissions problem. A normal user is not allowed to open serial ports until they are in the right group.

Add yourself to the group. Use `dialout` on Debian, Ubuntu, Mint, and Fedora, or `uucp` on Arch:

```
sudo usermod -aG dialout $USER
```

Log out and back in, then check that the adapter shows up with `ls /dev/ttyUSB* /dev/ttyACM*`, or run `dmesg` right after plugging it in.

If the port exists but OBDium does not list it, pick **Other Port** and type its name, for example `/dev/ttyUSB0`.

## Virtual ports and symlinks

Ports made by tools like `socat` or `rfcomm` are often not reported by the operating system, so they do not appear in the list. Pick **Other Port** and type the name. This is untested, so it may not work with every setup.

## Still not working?

Open an [issue](https://github.com/provrb/obdium/issues) and include:

- Your operating system and OBDium version
- Your adapter's name, and a link to it if you have one
- Whether the port shows up in Device Manager, `ls /dev/tty.*`, or `dmesg`
- The output from running OBDium in a terminal, if you [built it from source](../installing/building.md)

That is usually enough for us to work out what is going on.
