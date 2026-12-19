# PIDs and the Terminal

**PIDs** lists the readings your car supports and lets you add your own. **Terminal** sends raw commands to the adapter. Most people need neither.

## See what your car supports

Connect, then open **PIDs**. The list fills in shortly after you connect. Use **Supported**, **Not supported** and **Custom** to narrow it down, or search by name or code. Click a row for its command, equation and unit.

## Add your own PID

If you know a PID that OBDium does not have, you can add it. Check [Maker Readings](maker_readings.md) first, since it may already be there.

1. Click **Add PID**.
2. Fill in the fields below.
3. Click **Track PID**.

| Field | What to enter |
| --- | --- |
| Name | What to call it on Live data |
| Mode | Two hex digits, such as `22` |
| PID | Two, four or six hex digits, such as `1234` |
| Equation | How to turn the reply into a number, such as `(256*A+B)/4`. `A` to `E` are the bytes of the reply, in order |
| Unit | Optional |

OBDium then asks your car for it every second and shows it on [Live data](live_data.md).

Only modes that read are allowed: 01, 02, 05, 06, 09, 1A, 21 and 22. To remove a PID, click its row, then **Remove**.

## The terminal

Connect, type a command and press <kbd>Enter</kbd>. The reply appears above, with the time. For example, `ATRV` asks the adapter for its voltage, and `010C` asks the car for engine speed.

Turn **Auto-scroll** off to read something further up while replies keep arriving.

> [!WARNING]
> **The terminal does not check what you type**
> Some commands change the adapter's settings or the car. `04` clears trouble codes without asking. Only send commands you understand.

[The Terminal](../reference/terminal.md) explains the commands and how to read a reply.
