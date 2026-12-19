# Recordings

A recording saves your car's readings to your computer, so you can play a drive back later as if you were still connected.

## Record

1. Connect to your car.
2. Click **Record** on the **Recordings** page, or in the bar at the bottom of **Live data**, **Graphs** or a Space.
3. Drive. Have a passenger press <kbd>M</kbd> to [mark a moment](history.md#mark-a-moment).
4. Click **Stop**.

It keeps every reading OBDium gets. Those in Spaces and graphs you open while recording are read most often, so open the ones you care about first.

If the connection drops, what was recorded so far is saved. A recording also stops by itself when it reaches 32 MB, which is more than half a day of driving.

> [!WARNING]
> **Do not use OBDium while you are driving**
> Start the recording before you leave, or have a passenger do it.

## Play one back

On the **Recordings** page, click **Play**. OBDium can't read your car and play a recording at once, so if you are connected to a car it asks before disconnecting.

The recording opens in the Space chosen for that car in [My cars](cars.md#open-a-space-when-a-car-connects). If there is none, it opens in the Space you used last, or on **Live data**. The bar at the bottom is the player:

- Play or pause with the button, or with <kbd>Space</kbd>.
- Drag the line to go to any moment.
- Change the speed, from 0.5× to 8×.
- Go to markers, or add new ones. They are saved with the recording.
- Click **Close** when you are done.

Only live readings are recorded. Widgets for trouble codes and readiness tests stay empty during playback.

## Rename or delete

Use the pencil on a recording to name it, and the bin to delete it. A deleted recording can't be restored.

## What is saved

Recordings stay on your computer. Each one holds the readings, the date, the car's year, make and model, and your markers. It does not hold the VIN.

Recordings are not the same as **Save raw replies** in [Preferences](preferences.md#raw-replies), which saves exactly what the adapter sent.
