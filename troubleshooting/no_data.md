# Connected but No Data

OBDium found your adapter, but connecting fails, the dashboard stays empty, or the status says the vehicle is not responding. Usually the adapter is fine and it is the vehicle that is not answering.

## Check these first

1. **Is the ignition on?** The vehicle only answers with the ignition on. If it still does not answer, start the engine.
2. **Is the adapter pushed all the way into the OBD-II port?** A loose adapter gets power but no data.
3. **Is the protocol on Automatic?** A protocol picked by hand that your vehicle does not use will never connect. See [Choosing a Port by Hand](../connecting/choosing_port.md).
4. **Are you on the latest version?** v1.6.0 fixed replies from the adapter being dropped, which caused exactly this on some adapters. Download the [latest release](https://github.com/provrb/obdium/releases/latest).
5. **Does your vehicle support OBD-II?** See [Tested Vehicles](../before_you_start/tested_vehicles.md). Electric vehicles are not supported.

## What the message means

| Message | What it means | What to do |
| --- | --- | --- |
| `ELM327 CONNECTED · VEHICLE NOT RESPONDING` | The adapter is fine, but the vehicle has stopped answering | Turn the ignition on. This also appears, correctly, when you turn the vehicle off |
| `Adapter connected, but the vehicle did not respond` | The adapter answered, but the vehicle never did | Check the ignition and that the adapter is seated. Wait a little and try again, since the adapter can take several seconds to find the vehicle's protocol |
| `No response containing 'OK' received from adapter` | The adapter did not answer the setup commands | The baud rate is probably wrong, or the adapter is not an ELM327. Try another baud rate. This is also what a Bluetooth adapter usually produces |
| `Failed to establish connection with adapter` | The port could not be opened | Close other programs using the port. On Linux, check [your permissions](no_port.md#linux) |

## Connected, but some readings are missing

This is normal. No vehicle supports every PID, and OBDium only shows the ones yours answers. A reading showing `N/A` means the vehicle was asked and had nothing to report.

To see exactly what your vehicle supports, open the [PID list](../live_data/pids.md).

## Connected, but the values look wrong

- Check the units in [Preferences](../reference/preferences.md). A speed in km/h read as mph looks wrong, but is not.
- Manufacturer-specific readings are not supported, so OBDium will not match a manufacturer's own tool for everything. See [What OBDium Can and Can't Do](../before_you_start/capabilities.md).

If a standard reading is clearly wrong, that is a bug. Please [report it](https://github.com/provrb/obdium/issues) with your vehicle's year, make, and model.

## It worked, then stopped

- **You turned the ignition off.** The USB adapter stays connected, but the vehicle stops answering. Turn the ignition back on and data resumes.
- **The cable moved.** Reseat the adapter, then click **Disconnect** and **Connect** again.

## Still not working?

Open an [issue](https://github.com/provrb/obdium/issues) with your operating system, OBDium version, adapter, vehicle, and the exact message you see.
