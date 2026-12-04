# Clearing Trouble Codes

Clearing asks your vehicle to erase its stored trouble codes and turn off the check engine light. It is the only thing OBDium changes on your vehicle, so it is worth understanding what else it resets before you do it.

## Before you clear

> [!WARNING]
> Clearing codes does not fix anything. If the fault is still there, the code and the check engine light will come back.

Clearing also:

- **Erases the freeze frame.** The snapshot saved with the code is gone for good. [Export a report](scanning.md#exporting-a-report) first if you might need it.
- **Resets every readiness test.** Your vehicle has to re-run its emissions self-tests, which takes some driving. Until it does, it can fail an emissions inspection. See [I/M Readiness Tests](readiness.md).

If you have an inspection coming up, do not clear your codes just before it.

## Clear your codes

1. [Scan for trouble codes](scanning.md), and export a report if you want a record.
2. Turn the ignition on. Many vehicles only accept this with the engine off.
3. Hold the **Clear** button until it completes. Holding it is deliberate, so you can't clear by accident.

OBDium then reads the codes again and shows what is left.

## What is left afterwards

- **Permanent codes stay.** No scan tool can erase them. They clear themselves once the vehicle re-runs its test and passes, which can take a few drives.
- **A code that returns straight away** means the fault is still present.

## If clearing does not work

- Try with the ignition on and the engine off, or the other way round. Vehicles differ on this.
- Some vehicles refuse to clear codes while a fault is active.
- In [Demo Mode](../connecting/demo_mode.md), clearing has no effect, since the recording does not change.

If your vehicle will not clear its codes and none of these apply, that may be a bug. Please [report it](https://github.com/provrb/obdium/issues) with your vehicle's year, make, and model.
