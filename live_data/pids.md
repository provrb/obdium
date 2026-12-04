# Supported PIDs

A PID (parameter ID) is the code for one piece of data a vehicle can report, such as engine speed or coolant temperature. The **PID List** panel shows every PID OBDium knows, whether your vehicle supports it, and any PIDs you have added yourself.

## See what your vehicle supports

1. Connect to a vehicle.
2. Open the **PID List** panel.

The top of the list tells you how many of the known PIDs your vehicle supports. Use the tabs to narrow it down:

| Tab | Shows |
| --- | --- |
| All | Every PID OBDium knows, plus your custom PIDs |
| Supported | PIDs your vehicle reports |
| Not supported | PIDs your vehicle does not report |
| Custom | PIDs you added |

Click a PID to see its details, including its mode, its code, and the formula OBDium uses to turn the vehicle's reply into a value.

To find a PID, type its name or code in the search box at the top of the app.

## Why a PID is not supported

Every vehicle supports a different set of PIDs. It depends on the engine, the model year, and what the manufacturer chose to report. A diesel will not report spark timing, for example.

A PID marked not supported is not a fault with your vehicle, your adapter, or OBDium.

## Adding a custom PID

If you know the command and formula for a reading that OBDium does not include, you can add it. This is how you read a manufacturer-specific PID, as long as you know how to decode it. You can often find these on forums for your vehicle.

1. In the **PID List** panel, click **Add PID**.
2. Fill in the form. The table below explains each field.
3. Click **Track PID**.

| Field | What to enter | Example |
| --- | --- | --- |
| Name | What to call the reading. This becomes the title of its card on the dashboard | `Oil Temperature` |
| Mode | Two hex digits | `01` or `22` |
| PID | Two, four, or six hex digits | `0C` or `1234` |
| Equation | The formula that turns the reply into a value | `(256*A+B)/4` |
| Unit | The unit to show beside the value, or none | `°C` |

OBDium sends the command every second and shows the result as a card on [the dashboard](dashboard.md). You can also [graph it](graphs.md).

### Writing the equation

The vehicle's reply is a series of bytes. In the equation, `A` is the first byte, `B` the second, and so on up to `E`. You can use those letters with numbers and `+ - * / ( )`.

For example, engine speed arrives as two bytes and is worked out with `(256*A+B)/4`. Coolant temperature is one byte, `A-40`.

The equation must use at least one reply byte.

### Removing a custom PID

Open the PID in the **Custom** tab and remove it. Its card leaves the dashboard as well.

Custom PIDs are remembered between sessions.

> **Custom PIDs send whatever you enter**
> A custom PID sends a real command to your vehicle every second. Reading data is safe, but only add commands you understand.
