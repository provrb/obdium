# Connecting Your Adapter

This page takes you from an adapter in your hand to live data on the screen. You need a wired USB ELM327 adapter. If you are not sure yours will work, check [Supported Adapters](../before_you_start/supported_adapters.md) first.

## Connect to your vehicle

1. Plug the adapter into your vehicle's OBD-II port. It is usually under the dashboard on the driver's side.
2. Plug the adapter's USB end into your computer.
3. Turn the ignition on, or start the engine. The vehicle will not answer with the ignition off.
4. Open OBDium and go to the **Connection** panel in the sidebar.
5. Open the **Serial Port** list and pick your adapter. Ports that answered as an adapter are marked `ELM327` and listed first.
6. Leave **OBD-II Protocol** on **Automatic** and **Baud Rate** as it is. OBDium fills in the baud rate your adapter answered at.
7. Click **Connect** and wait for the notification saying the connection was established.

Once connected, live data starts to appear on [the dashboard](../live_data/dashboard.md).

If the port list looks out of date, click the refresh button beside it. Checking every port takes a few seconds.

## What the port list is telling you

| Label | What it means | What to do |
| --- | --- | --- |
| `ELM327` | An adapter answered on this port | Pick it and connect |
| `NO REPLY` | The port exists, but nothing answered as an adapter | You can still pick it and set the baud rate yourself. See [Choosing a Port by Hand](choosing_port.md) |
| `DEMO MODE` | Not a real port. Replays recorded data | See [Demo Mode](demo_mode.md) |
| `Other Port` | A port your computer did not list | Click it and type the port's name |

## What the status line is telling you

The top of the app always shows where the connection stands.

| Status | What it means |
| --- | --- |
| `ELM327 NOT CONNECTED` | OBDium is not connected to an adapter |
| `CONNECTED THROUGH SERIAL PORT ...` | The adapter and the vehicle are both answering |
| `ELM327 CONNECTED · VEHICLE NOT RESPONDING` | The adapter is connected, but the vehicle has stopped answering. This is normal when you turn the ignition off |
| `DEMO MODE ACTIVE` | You are looking at recorded data, not a vehicle |

## Disconnecting

Click **Disconnect** on the connection screen. It is fine to unplug the adapter afterwards.

## Connect automatically next time

OBDium can reconnect with the same settings every time it opens. Turn on **Auto. connect on startup** in [Preferences](../reference/preferences.md).

## If it does not connect

- Your adapter or its port is missing from the list: [Adapter or Port Not Listed](../troubleshooting/no_port.md).
- It connects, but there is no data, or the vehicle is not responding: [Connected but No Data](../troubleshooting/no_data.md).
