# What OBDium Can and Can't Do

OBDium reads what your car's engine computer reports through the standard OBD-II port. It works the same way on every brand, which also sets its limits: anything that needs a manufacturer's own tool is out of reach.

## What it can do

- Show live data from more than 150 standard PIDs on [the dashboard](../live_data/dashboard.md).
- Graph up to four readings at once, including your own custom PIDs. See [Live Graphs](../live_data/graphs.md).
- List every known PID and whether your vehicle supports it. See [Supported PIDs](../live_data/pids.md).
- [Read](../trouble_codes/scanning.md) stored, pending and permanent trouble codes, and export them as a report.
- [Clear](../trouble_codes/clearing.md) stored and pending codes. Permanent codes clear themselves once the car passes its own test.
- Show the [freeze frame](../trouble_codes/freeze_frame.md): what the sensors read when a code was set.
- [Explain a code](../trouble_codes/explain.md) for your car, using the AI you choose.
- Show which [emissions readiness tests](../trouble_codes/readiness.md) have finished.
- [Decode a VIN](../vin_decoding/decoding.md) offline into model-specific details.
- Let an AI agent read codes and live data through a built-in [MCP server](../agent/what_is.md), while you watch every request.
- Send any command to the adapter or vehicle from [the terminal](../reference/terminal.md).

## What it can't do

- **Use Bluetooth or Wi-Fi adapters.** Only wired USB adapters work for now. See [Supported Adapters](supported_adapters.md).
- **Work with electric vehicles.**
- **Reach modules beyond the engine computer,** such as airbags, ABS, transmission or body control. These need manufacturer protocols (UDS) that OBDium does not speak yet.
- **Code, tune or flash a module.** OBDium does not write to your car, apart from clearing codes.
- **Read manufacturer-specific PIDs out of the box.** You can add one yourself as a custom PID if you know its formula.
- **Relearn tyre pressure sensors (TPMS).**