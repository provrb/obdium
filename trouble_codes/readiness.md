# I/M Readiness Tests

Your vehicle constantly runs self-tests on its emissions systems. These are called monitors. The **I/M Readiness** panel shows which monitors have finished, which is what an emissions inspection checks. I/M stands for inspection and maintenance.

## Check your readiness

1. Connect to a vehicle.
2. Open the **I/M Readiness** panel.

The top of the screen sums it up, for example `6 OF 8 SUPPORTED MONITORS ARE READY`. Click **Refresh** to read the status again.

## What each status means

| Status | What it means |
| --- | --- |
| Ready | The self-test has finished |
| Not ready | The self-test has not finished yet. This is not a fault |
| Not supported | Your vehicle does not have this monitor |

Monitors that still need to run are listed first, then the ones that are ready, then the ones your vehicle does not have.

OBDium shows the right set of monitors for your engine, whether it is spark ignition (petrol) or compression ignition (diesel).

## Why a monitor is not ready

A monitor only runs under certain driving conditions, so it can stay not ready for a while. The usual reasons are:

- You recently [cleared your trouble codes](clearing.md). This resets every monitor.
- The battery was disconnected or replaced.
- The vehicle has not been driven in the conditions that monitor needs.

## Getting monitors ready

There is no button for this. The vehicle has to run the tests itself while you drive.

A mix of driving over a few days usually does it: some cold starts, some steady highway driving, and some stop-and-go. The exact pattern is called a drive cycle, and it differs by manufacturer. Search for the drive cycle for your make and model if a monitor will not complete.

Some monitors, such as the evaporative system, need specific conditions like a certain fuel level and can take the longest.

## Before an emissions inspection

Rules vary by region, but most inspections fail a vehicle with too many monitors not ready, even with no trouble codes.

Check this screen a few days before your inspection. If monitors are not ready, keep driving normally and check again. Do not clear your codes right before an inspection.

## Saving the results

Click **Export** to save the readiness status to a file.

## If nothing is listed

`THIS VEHICLE DID NOT REPORT ANY SUPPORTED MONITORS` means the vehicle did not answer the request. Make sure the ignition is on, then click **Refresh**. If it persists, see [Connected but No Data](../troubleshooting/no_data.md).
