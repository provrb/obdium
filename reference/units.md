# Units and Refresh Rates

This page covers two things about live data: which units readings are shown in, and how often they update.

## Units

OBDium can show readings in metric or imperial units. Open **Preferences** and look under **Unit Conversion**.

| Reading | Options | Default |
| --- | --- | --- |
| Speed | km/h, mph | km/h |
| Distance | Kilometers, meters, miles, feet | Kilometers |
| Temperature | °C, °F | °C |
| Torque | Nm, ft-lb | Nm |
| Pressure | kPa, Pa, psi | kPa |
| Flow rate | L/h, gal/h | L/h |

A change applies straight away to the dashboard and graphs, and is remembered the next time you open OBDium.

Vehicles report in metric. OBDium converts the value for display, so changing units never changes what is read from the vehicle.

Custom PIDs are the exception. A custom PID shows whatever your equation works out, with the unit you picked as a label, and is not converted. See [Supported PIDs](../live_data/pids.md#adding-a-custom-pid).

## Refresh rates

OBDium does not ask for every reading at the same rate. An adapter can only answer one request at a time, so readings that change quickly are asked for more often than ones that barely move.

| Readings | Update about every |
| --- | --- |
| Engine speed, vehicle speed, turbocharger speed | Half a second |
| Most engine, fuel, and air readings | A few seconds |
| Slow-changing readings, such as temperatures and distances | Several seconds |
| Custom PIDs | One second |

[Live Graphs](../live_data/graphs.md) add a new point every second, using each reading's latest value.

## Why updates can be slower

- **Your vehicle's protocol.** Older protocols are much slower than CAN. On a pre-2008 vehicle, everything updates less often. See [OBD Protocols Explained](obd_protocols.md).
- **Your adapter.** Cheap adapters answer more slowly.
- **Many custom PIDs.** Each one is another request every second, which leaves less time for everything else.
- **An AI agent is working.** The dashboard pauses for a moment while an agent's request runs. See [What an Agent Can Do](../agent/permissions.md).

Refresh rates are set by OBDium and can't be changed in Preferences yet.
