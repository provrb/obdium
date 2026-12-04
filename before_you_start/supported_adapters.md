# Supported Adapters

OBDium talks to your vehicle through an ELM327 adapter plugged into the OBD-II port. Currently it only supports wired USB adapters.

## What to buy

Any wired USB ELM327 adapter should work. OBDium was built and tested with a cheap, generic USB ELM327 from Amazon, so you do not need an expensive one.

| Adapter | Connection | Status |
| --- | --- | --- |
| Generic ELM327 | USB | <span class="tag good">Works</span><small>What OBDium is developed and tested with</small> |
| OBDLink EX | USB | <span class="tag good">Reported working</span><small>Reported by a user, not tested by us</small> |
| Any ELM327 or compatible | Bluetooth, including BLE | <span class="tag warn">Not supported</span> |
| Any ELM327 or compatible | Wi-Fi | <span class="tag warn">Not supported</span> |

If you are choosing between two USB adapters, pick the one with better reviews. Very cheap clones sometimes ship with faulty chips that no software can fix.

## Bluetooth and Wi-Fi

Unfortunately, Bluetooth adapters do not work, and this is the most common reason OBDium can't connect. It applies to classic Bluetooth and BLE adapters alike, even when your computer has paired with the adapter or bound it to a serial port.

Bluetooth support is something we would like to add in the future. If you would like to help, feel free to open a pull request.

Wi-Fi adapters are not supported either. Some people forward a Wi-Fi adapter to a virtual serial port with a tool like `socat`. OBDium lets you type a port name by hand, so this may work, but it is untested. See [Choosing a Port by Hand](../connecting/choosing_port.md).

## Does my adapter work?

If your adapter is not listed above, the quickest way to find out is to try it:

1. Plug the adapter into your vehicle and your computer.
2. Turn the ignition on.
3. Open OBDium and look at the **Serial Port** list on the connection screen.

A port marked `ELM327` means OBDium found your adapter and it answered. If your port is marked `NO REPLY` or is missing, see [Adapter or Port Not Listed](../troubleshooting/no_port.md).

## Add your adapter

If OBDium works with an adapter that is not listed, feel free to add it. Use the Edit button at the top of this page to add a row, or let us know in a [GitHub issue](https://github.com/provrb/obdium/issues).
