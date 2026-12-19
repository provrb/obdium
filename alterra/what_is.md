# What Alterra Is

Alterra is the next generation of OBDium. It has a new interface and features the current app does not have, including pages you build yourself, recordings you can play back, and alerts.

> [!WARNING]
> **Alterra is an experimental test**
> Expect bugs. You can [install it](installing.md) on Windows, macOS and Linux. It replaces OBDium 1.x on your computer, and you can go back.

## Two apps, one manual

This section covers Alterra only. Every other section covers the current release, OBDium 1.x, which is still the one to use if you want a finished app.

Where the two differ, go by the section for the app you are using. For example, OBDium 1.x works only with USB adapters, while Alterra can also connect over Bluetooth and Wi-Fi.

## What is new

| Feature | What it does |
| --- | --- |
| [Spaces](spaces.md) | Pages you build from readings, graphs, gauges, codes and notes. You can save one as a file and share it |
| [Bluetooth and Wi-Fi](connecting.md) | Connects to Bluetooth and Wi-Fi adapters as well as USB |
| [Looking back](history.md) | Keeps the last ten minutes of readings, with markers for the moments that matter |
| [Recordings](recordings.md) | Saves a drive and plays it back later |
| [Alerts](alerts.md) | Tells you when a reading passes a limit you set |
| [Maker readings](maker_readings.md) | Finds readings only your car's maker defines, if your car answers |
| [Test results](readiness.md#test-results) | Shows misfires per cylinder, and how close each part is to its limit |
| [Code lookup](trouble_codes.md#look-up-a-code-without-a-car) | Finds what a trouble code means without a car |
| [My cars](cars.md) | Remembers each car, what you call it, and the Space it opens |

Live data, graphs, trouble codes, readiness, VIN decoding, custom PIDs, the terminal, demo mode and agent access are all here too.

## What it has been tested on

| Year | Make | Model | Adapter |
| --- | --- | --- | --- |
| 2018 | Buick | Encore | Bluetooth ELM327 v1.5 |
| 2013 | Volkswagen | Golf | Bluetooth ELM327 v1.5 |

That is all so far. Other cars and adapters may work, but nobody has confirmed them with Alterra. The longer list in [Tested Vehicles](../before_you_start/tested_vehicles.md) is for OBDium 1.x.

## What it does not do

- It never clears trouble codes by itself. Codes are cleared only when you press **Clear codes** and confirm, when you send the command yourself in the terminal, or when an agent you gave control of the car does it.
- It never plays a sound. Alerts and problems appear on screen.

## Report a bug

Open an [issue on GitHub](https://github.com/provrb/obdium/issues). Say what you did, what happened, and which car and adapter you used. Include the build: open **Preferences**, find **About**, and click **Copy** beside the version.
