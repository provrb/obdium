# Preferences

The **Preferences** panel holds every setting in OBDium. Changes are saved as you make them and remembered the next time you open the app.

## Logging

| Setting | What it does |
| --- | --- |
| Record OBD responses | Saves every response from your vehicle to a file, so you can replay it later. See [Demo Mode](../connecting/demo_mode.md#record-your-own-vehicle) |
| Replay saved responses | Replays a recording instead of reading from a vehicle. Turning this on turns recording off |
| Hide notifications | Stops the notifications that pop up in the app |
| Log file path | Where recordings are saved and read from. Click **Choose a file** to change it |

## Diagnostics

| Setting | What it does |
| --- | --- |
| Save trouble codes | Keeps a log of your trouble codes after every scan |
| Auto. check for codes | Scans for trouble codes as soon as you connect |
| Auto. connect on startup | Connects with your last port, baud rate, and protocol when OBDium opens |

## Privacy

| Setting | What it does |
| --- | --- |
| Show partial VIN | Shows only the first six characters of your VIN at the top of the app. Useful for screenshots |
| Delete logs on exit app | Deletes saved logs when you close OBDium |
| Hide AI features | Removes code explanations, their settings, and the Agent panel entirely. Also stops the agent server if it is running |

## Unit conversion

Choose the units for speed, distance, temperature, torque, pressure, and flow rate. See [Units and Refresh Rates](units.md) for the options.

## Code explanations

Pick the AI service that writes [code explanations](../trouble_codes/explain.md), and save or remove its API key. This section is hidden when **Hide AI features** is on.

## What OBDium keeps on your computer

OBDium works fully offline. Your settings, custom PIDs, saved explanations, and recordings stay on your computer.

The only things that go online are optional, and only happen when you ask:

- [Code explanations](../trouble_codes/explain.md), which send your trouble codes and vehicle details, never your VIN, to the AI service you chose.
- [Agent Access](../agent/what_is.md), where the agent you connected sends what it reads to its own AI service.

API keys are stored in your system's keychain.
