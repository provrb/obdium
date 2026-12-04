# Demo Mode

Demo mode lets you use OBDium without a vehicle or an adapter. It replays responses recorded from a real vehicle, so every screen fills with data as if you were connected.

It is useful for trying OBDium before you buy an adapter, and for looking back at your own vehicle's data later.

## Start demo mode

1. Open the connection screen.
2. Open the **Serial Port** list and pick **Demo Mode**.
3. Click **Connect**.

The status line shows `DEMO MODE ACTIVE | READING FAKE DATA` so you always know the numbers are not live.

The recording that ships with OBDium includes trouble codes and a freeze frame, so you can try the [Trouble Codes](../trouble_codes/scanning.md) screen too.

## What is different in demo mode

- The values come from a recording, so they repeat and do not react to anything.
- Clearing trouble codes has no effect, since the recording does not change.
- Features that talk to a real adapter directly, such as [the terminal](../reference/terminal.md), may not do anything.

## Record your own vehicle

You can record your own vehicle and replay it later without being plugged in.

1. Connect to your vehicle.
2. Open **Preferences** and turn on **Record OBD responses**.
3. Use OBDium as usual. Every response is saved as it arrives.

By default the recording is saved in a folder called `data`, next to where the app runs. To save it somewhere else, click **Choose a file** under **Log file path**.

## Replay a recording

1. Put the recording, a `requests.json` file, in your `data` folder, or pick it with **Choose a file** in Preferences.
2. Connect using **Demo Mode**.

You can also use someone else's recording, or share yours so others can look at your vehicle's data. The recording that ships with OBDium is [here](https://github.com/provrb/obdium/blob/main/backend/data/requests.json).

> **Recordings can include your VIN**
> A recording holds what your vehicle answered, which can include its VIN. Keep that in mind before sharing one publicly.
