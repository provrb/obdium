# Trouble Codes in Alterra

**Trouble codes** reads the codes your car has set, explains them, and clears them if you ask it to.

## Scan

1. Connect, with the ignition on.
2. Open **Trouble codes** and click **Scan**.

Use the buttons above the list to show only stored, pending or permanent codes. [Understanding a Trouble Code](../trouble_codes/understanding.md) covers what those mean.

To scan every time you connect, turn on **Check for codes on connect** in [Preferences](preferences.md).

## Read a code

Click a code to open it. It shows what its status means. If OBDium has them, it also shows:

- **When this code was set**: what the sensors read at the moment the car saved a stored code.
- **Likely causes**, **What you may notice** and **How the car decides**. These are built in and work offline.

Makers define some codes themselves, and the same code can mean different things on different makes. OBDium says when a code is one of those.

## Look up a code without a car

Type a code such as `P0301`, or a word from its description, in the search box on this page. You can also type it after pressing <kbd>Ctrl K</kbd>. You do not need to be connected.

## Explain with AI

This is optional. Open a code and click **Explain with AI** for what it means on your car, whether it is safe to drive, the likely causes, and what to check first.

The first time, you choose a service. Some need an API key, and the service may charge you for using it. Others use an app you already have installed. You can change it later in [Preferences](preferences.md#code-explanations).

OBDium sends your codes and your car's year, make, model, engine and transmission. It never sends the VIN. AI makes mistakes, so check before you buy parts.

## Save a report

Click **Export** to save the codes as a text report for a mechanic, or as JSON. The report names the year, make and model of your car, but not the VIN.

The list is emptied when you disconnect, so export before you unplug.

## Clear codes

> [!WARNING]
> **Clearing does not fix anything**
> If the fault is still there, the light comes back. Clearing also erases the saved sensor readings and starts the readiness tests over, so the car can fail an inspection until they finish.

1. Export the codes first if you may need them.
2. Turn the ignition on and leave the engine off. Many cars refuse while it is running.
3. Click **Clear codes**, read what it says, and click **Clear codes** again.

The page then says whether the car cleared them, refused, or did not answer. Permanent codes stay until the car re-runs the test and passes.

OBDium never clears codes by itself.
