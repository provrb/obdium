# The Terminal

The **Terminal** panel lets you type commands straight to your adapter and see the raw reply. It is meant for people who want to go beyond what the other screens show, such as trying a manufacturer-specific request.

You do not need the terminal for everyday use.

## Send a command

1. Connect to a vehicle.
2. Open the **Terminal** panel.
3. Type a command after the `>` prompt and press <kbd>Enter</kbd>.

The reply appears below, exactly as the adapter sent it.

## Two kinds of commands

**AT commands** talk to the adapter itself. They start with `AT`.

| Command | What it does |
| --- | --- |
| `ATI` | Asks the adapter to identify itself, for example `ELM327 v1.5` |
| `ATRV` | Reads the vehicle's battery voltage |
| `ATDP` | Shows which OBD-II protocol is in use |

**OBD commands** go to the vehicle. They are a mode followed by a PID, written in hex.

| Command | What it asks for |
| --- | --- |
| `0100` | Which PIDs the vehicle supports |
| `010C` | Engine speed |
| `0105` | Coolant temperature |
| `0902` | The VIN |

## Reading a reply

Replies come back as hex bytes. For example, sending `0105` might return:

```
41 05 7B
```

`41 05` means this is the answer to `0105`. `7B` is the value: 123 in decimal. Coolant temperature is worked out as the value minus 40, so that is 83 °C.

The formula is different for each PID. The [PID List](../live_data/pids.md) shows the one OBDium uses for every PID it knows.

Other replies you may see:

| Reply | What it means |
| --- | --- |
| `NO DATA` | The vehicle did not answer. It may not support that request, or the ignition is off |
| `?` | The adapter did not understand the command |
| `SEARCHING...` | The adapter is working out the vehicle's protocol |
| `UNABLE TO CONNECT` | The adapter could not reach the vehicle |

## Be careful

> [!WARNING]
> The terminal sends exactly what you type. Reading data is safe, but some commands change things. Only send commands you understand.

In particular:

- `04` clears trouble codes, along with the freeze frame and readiness tests. Use the [Clear button](../trouble_codes/clearing.md) instead, which makes you confirm.
- `ATZ` and `ATD` reset the adapter's settings and can interrupt your connection. Disconnect and connect again if things stop working.
- Commands from forums for other modes, such as `22` or `2E`, are manufacturer-specific. Some of them write to the vehicle.

## Turn a command into a reading

If you find a command you want to watch, add it as a custom PID. OBDium will send it every second and show the result on the dashboard. See [Supported PIDs](../live_data/pids.md#adding-a-custom-pid).
