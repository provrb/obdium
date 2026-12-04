# Choosing a Port by Hand

Most of the time OBDium finds your adapter on its own and marks its port `ELM327`. This page is for when it does not, and you need to pick the port, the baud rate, or the protocol yourself.

## Finding your adapter's port name

A serial port is how your computer talks to a USB adapter. Its name depends on your operating system.

| System | Looks like | How to find it |
| --- | --- | --- |
| Windows | `COM3` | Open **Device Manager** and look under **Ports (COM & LPT)**. Unplug the adapter and plug it back in to see which entry appears |
| macOS | `/dev/tty.usbserial-10` | Run `ls /dev/tty.*` in Terminal |
| Linux | `/dev/ttyUSB0` | Run `ls /dev/ttyUSB* /dev/ttyACM*` in a terminal, or check `dmesg` right after plugging the adapter in |

## Picking a port that says NO REPLY

`NO REPLY` means the port exists, but nothing on it answered as an ELM327 at any of the speeds OBDium tried. You can still use it:

1. Pick the port in the **Serial Port** list.
2. Set the **Baud Rate** yourself. Start with `38400`, the most common speed for ELM327 adapters.
3. Click **Connect**. If it fails, try the next baud rate.

## Typing a port that is not listed

Some ports never show up in the list, such as virtual ports or symlinks.

1. Open the **Serial Port** list and click **Other Port** at the bottom.
2. Type the port's name, for example `/dev/ttyUSB0` or `COM7`.
3. Set the **Baud Rate** and click **Connect**.

## Baud rate

The baud rate is the speed your computer and the adapter talk at. Both sides must use the same one, or the adapter's replies come through as nonsense.

OBDium tries these speeds, in this order, when it looks for an adapter: `38400`, `115200`, `9600`, `57600`, `230400`, `4800`. When a port is marked `ELM327`, the right speed is already filled in and you should leave it alone.

If you are setting it by hand, your adapter's manual or product page usually states its speed. Most USB adapters use `38400`. Some use `115200`.

## OBD-II protocol

The protocol is the language your vehicle speaks over the OBD-II port. Leave it on **Automatic** unless you have a reason to change it. The adapter works out the right one when it connects.

Setting the protocol by hand can help if connecting is slow or fails on a vehicle whose protocol you already know. See [OBD Protocols Explained](../reference/obd_protocols.md) for the full list and which vehicles use which.

## Still stuck?

See [Adapter or Port Not Listed](../troubleshooting/no_port.md).
