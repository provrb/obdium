# Readiness and Test Results

Your car tests its own emissions parts as you drive. **Readiness** shows which tests have finished. **Test results** shows what they measured.

## Readiness

1. Connect, with the ignition on.
2. Open **Readiness** and click **Refresh**.

| Status | What it means |
| --- | --- |
| Ready | The test has finished since the codes were last cleared |
| Not ready | It has not finished yet |
| Not supported | Your car does not have this test |

Some cars also say whether each test finished on this drive. **Export** saves the list as JSON.

[I/M Readiness Tests](../trouble_codes/readiness.md) explains what this means for an inspection.

## Test results

Open **Test results**. OBDium asks the car the first time you open the page, which takes a few seconds. Click **Refresh** to ask again.

**Misfires** shows two counts for each cylinder: one for this drive or the last, and the average over the last ten drives. **Not reported** means the car gave no number. It does not mean zero.

**Tests** lists each measurement beside what the maker allows.

| Outcome | What it means |
| --- | --- |
| Passed | Within the limits |
| Failed | Outside the limits. These are listed first |
| Not run yet | The test has not run since the codes were cleared |

A result can pass and still be close to its limit, so compare the two numbers. **Export** saves the results as JSON.

### If there are no results

Your car does not share them. Most cars built before 2008 do not. Demo mode has no test results either.
