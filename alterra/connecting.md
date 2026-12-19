# Connecting in Alterra

Alterra opens on the **Connection** page. Plug in, pick your adapter, and click **Connect**. If you have no adapter, you can start demo mode from the same page.

## Connect

1. Plug the adapter into your car's OBD-II port. It is usually under the dashboard, on the driver's side.
2. Turn the ignition on. The engine can be running or off.
3. Link the adapter to your computer. See [USB, Bluetooth or Wi-Fi](#usb-bluetooth-or-wi-fi).
4. Wait a few seconds while OBDium looks for adapters. One that answers is picked for you.
5. Click **Connect**.

If your adapter is not picked, choose it from the **Adapter** list. Click the refresh button above the list to look again.

## USB, Bluetooth or Wi-Fi

| Adapter | How to link it |
| --- | --- |
| USB | Plug in the cable |
| Bluetooth LE | Nothing to do first. Nearby adapters show up in the list, and are checked when you connect |
| Other Bluetooth | Pair it in your computer's settings. It then appears as a serial port |
| Wi-Fi | Join the adapter's own network. OBDium checks the usual addresses |

So far Alterra has been [tested on cars](what_is.md#what-it-has-been-tested-on) with a Bluetooth adapter only.

If yours is not listed, pick **Other port or IP address** at the bottom of the list. Type a port such as `COM3`, or an address such as `192.168.0.10`, and press <kbd>Enter</kbd>.

## Baud rate and protocol

You can usually leave both alone.

- **Baud rate** is filled in when a serial adapter answers. If it did not answer, try `38400`, which most adapters use. Bluetooth LE and Wi-Fi adapters do not use it.
- **OBD-II protocol** should stay on **Automatic** unless connecting fails.

## Your car is not answering

The adapter gets its power from the car, so it can be connected while the car itself says nothing. The sidebar then shows **Adapter only**.

1. Turn the ignition on. OBDium keeps trying, and readings start when the car answers.
2. Push the adapter all the way in.
3. If that does not help, click **Disconnect**, pick another protocol, and connect again.

## Connect automatically

Turn on **Connect on startup** in [Preferences](preferences.md). OBDium then uses the last adapter you connected to. You can also choose a Space to open when a certain car connects. See [My Cars and VIN Decoding](cars.md#open-a-space-when-a-car-connects).

## Demo mode

Demo mode replays recorded example data, so you can look around without a car or an adapter.

1. On the **Connection** page, click **Start demo**.
2. Open **Live data**, **Trouble codes** or a Space.
3. When you are done, click **Leave demo** in the bar at the bottom.

The sidebar and the bar both say you are in demo mode. Some things work differently there:

- Clearing codes does nothing. The recorded codes stay.
- There are no maker readings and no test results.
- The demo car is not added to **My cars**.
- You can record, but the recording is marked **Example data**.
