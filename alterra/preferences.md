# Alterra Preferences

**Preferences** holds Alterra's settings. Changes are saved as you make them. Use the search box to find one.

## Units

Choose units for speed, distance, temperature, torque, pressure and fuel flow. Readings, alerts and Spaces all use them.

## Connection and codes

| Setting | What it does |
| --- | --- |
| Connect on startup | Connects to the last adapter you used when OBDium opens |
| Check for codes on connect | Scans for trouble codes every time you connect |
| Save trouble codes | Saves each scan to `dtc_log.json`. A new scan replaces the last one |
| Only show problems | Hides notices about things that worked. Errors still show |

## Privacy

| Setting | What it does |
| --- | --- |
| Show partial VIN | Hides everything after the first six characters of your VIN. See [Hide your VIN](cars.md#hide-your-vin) |
| Delete logs on exit | Deletes the raw reply file and saved codes when OBDium closes. [Recordings](recordings.md) stay |
| Hide AI features | Removes AI explanations and [agent access](agent.md), and stops the agent server |

## Code explanations

Pick the service that writes [AI explanations](trouble_codes.md#explain-with-ai), and save or remove its API key. Keys are stored in your system's keychain.

## Raw replies

These save and replay exactly what the adapter sends. To save a drive, use [Recordings](recordings.md) instead.

| Setting | What it does |
| --- | --- |
| Save raw replies | Saves what the adapter sends back, word for word |
| Replay raw replies | Answers from the saved file instead of reading your car |
| Raw reply file | Where the file is kept |

The first two need a connected adapter, and only one can be on at a time. A raw reply file can contain your VIN, so check it before you share it.

## About

This shows which build you have. Click **Copy** and paste it into a bug report. **Licences** covers OBDium's own license and the data it uses.

## What stays on your computer

Alterra works offline. Your Spaces, recordings, alerts, cars and settings are kept on your computer.

Nothing about your car goes online unless you ask for it:

- [AI explanations](trouble_codes.md#explain-with-ai) send your codes and car details, never the VIN, to the service you chose.
- [Agent access](agent.md) lets the agent you connected read your car. The agent sends what it reads to its own AI service.
