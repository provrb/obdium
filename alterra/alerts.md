# Alerts

An alert tells you when a reading passes a limit you set, such as coolant above 110 °C. It works whichever page is open, as long as OBDium is connected to your car.

## Set an alert

1. Open **Alerts** and click **New alert**.
2. Pick a reading. Search by name, or by PID such as `0105`.
3. Choose **Above** or **Below**, and type the limit. The unit is the one you chose in [Preferences](preferences.md).
4. Choose whether it is for every car or only one.
5. Click **Save**.

You can have 50 alerts. Use the switch beside one to turn it off without deleting it.

OBDium does not suggest limits. What is normal depends on your car, so check its service information before you pick a number.

## When a limit is passed

- A notice says which reading it was, when, and the value.
- The moment is [marked](history.md#mark-a-moment), so you can go back and see what else was happening.
- The number is highlighted in Spaces.
- The sidebar shows how many alerts are past their limit.

When the reading comes back within the limit, the notice says how long it lasted and how far it went. It stays until you close it.

## What an alert does not do

- It does not make a sound. You have to be able to see the screen.
- It does not work while OBDium is closed or disconnected.
- It never does anything to the car.

> [!WARNING]
> **Alerts do not replace your car's warning lights**
> An alert is checked only when a reading arrives. With a slow adapter that can be seconds apart, so it can miss a short spike.
