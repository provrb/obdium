# The Dashboard

The dashboard, called **OBD Overview** in the app, shows what your vehicle is reporting right now. Each reading gets its own card with a name, a value, and a unit, and the cards update on their own while you are connected.

## Reading the dashboard

Cards appear as your vehicle answers, so the dashboard fills in over the first few seconds after connecting. You will only see readings your vehicle supports. No vehicle reports everything.

A card showing `N/A` means the vehicle was asked for that reading and had nothing to report.

Not sure what a reading means? Common ones:

| Reading | What it tells you |
| --- | --- |
| Engine Speed | How fast the engine is turning, in RPM |
| Engine Load | How hard the engine is working, as a percentage |
| Coolant Temperature | Engine temperature. Most engines settle around 85 to 105 °C once warm |
| Short and Long Term Fuel Trim | How much the engine is adding or removing fuel to stay balanced. Values far from 0% can point to a fuel or air problem |
| Intake Air Temperature | The temperature of the air entering the engine |
| Throttle Position | How far the throttle is open |

These are general descriptions. For what is normal on your vehicle, check its service manual.

## Pausing the dashboard

Click **Pause** to freeze every card where it is. This is useful for reading or writing down values that keep changing. The button becomes **Resume**. Click it to carry on.

Pausing only freezes the display. OBDium stays connected.

## Hiding a reading

Click a card to stop tracking that reading. It moves to the bottom of the dashboard, out of the way. Click it again down there to bring it back.

Hiding readings you do not care about makes the ones you do easier to follow.

## Clearing the dashboard

Click **Clear** to remove every card and start fresh. Readings come back as new values arrive from the vehicle.

## Searching for a reading

Type in the search box at the top of the app to show only the cards that match, for example `fuel` or `temp`. Press <kbd>Ctrl F</kbd>, or <kbd>/</kbd>, to jump to the search box from anywhere.

The search box works on whichever screen is open, so the same shortcut works for trouble codes, the PID list, and graphs.

## How often readings update

Fast-changing readings such as engine speed and vehicle speed update about twice a second. Slower ones, such as temperatures, update every few seconds. See [Units and Refresh Rates](../reference/units.md).

## Adding your own readings

If you know the command and formula for a reading OBDium does not include, you can add it as a custom PID. It gets its own card here. See [Supported PIDs](pids.md#adding-a-custom-pid).

## Changing units

Speed, distance, temperature, torque, pressure, and flow rate can each be shown in metric or imperial. Change them in [Preferences](../reference/preferences.md).

## Related

- [Live Graphs](graphs.md), to watch a reading change over time
- [Connected but No Data](../troubleshooting/no_data.md), if the dashboard stays empty
