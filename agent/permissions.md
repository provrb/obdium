# What an Agent Can Do

An agent connected to OBDium can read from your vehicle. It can only change something if you allow it. This page lists exactly what an agent has access to, and how to watch what it does.

## What an agent can read

These are always available to a connected agent. None of them change anything on your vehicle.

| The agent can | What it gets |
| --- | --- |
| Check the connection | Whether OBDium is connected, and on which port, baud rate, and protocol |
| Read vehicle info | The VIN, decoded into make, model, year, and manufacturer |
| Read trouble codes | Whether the check engine light is on, plus stored, pending, and permanent codes with descriptions |
| Read readiness tests | Which emissions self-tests the vehicle supports and whether each has finished |
| List sensors | The names of the live readings it can ask for |
| Read sensors | Live values for the sensors it asks for |
| List supported PIDs | Which live data PIDs each module in the vehicle supports |
| Show an explanation | Puts its explanation of a code on OBDium's Trouble Codes screen. This does not talk to the vehicle |

## What an agent can do only if you allow it

These stay locked until you turn on **Let agents change the vehicle** on the **Agent** panel.

| The agent can | Why it is locked |
| --- | --- |
| Clear trouble codes | It also erases the freeze frame and resets every readiness test. See [Clearing Trouble Codes](../trouble_codes/clearing.md) |
| Send raw commands | A raw command can change the state of the adapter or the vehicle |

> [!WARNING]
> Only turn this on when you need it, and turn it off afterwards. With it on, an agent could clear your codes or send a command without asking you first, depending on how the agent is set up.

Even with this on, OBDium tells agents to clear codes only when you have clearly asked for it.

## Watching what an agent does

Every request shows up under **Activity** on the **Agent** panel as it happens, along with what the agent got back. You can leave the panel open while you work with the agent.

Click **Clear** to empty the list. This only clears the display.

While an agent's request is running, the dashboard pauses its own updates for a moment so the two do not get in each other's way. This is normal.

## What an agent can't do

An agent has the same limits as OBDium itself. It can't tune or flash a module, reach modules beyond the engine computer, or do anything listed under [What OBDium Can and Can't Do](../before_you_start/capabilities.md).

An agent also can't:

- Reach OBDium from another computer. The server only accepts connections from your own.
- Use your vehicle while OBDium is closed.
- Change OBDium's settings.

## Privacy

To answer your questions, the agent sends what it reads to its own AI service. That can include your trouble codes, sensor values, and your VIN, since reading vehicle info returns it.

That is covered by the agent's own privacy terms, not OBDium's. If you would prefer your VIN not be shared, ask the agent not to read vehicle info, or do not use Agent Access.

The optional [code explanations](../trouble_codes/explain.md) built into OBDium are different. They never send your VIN.
