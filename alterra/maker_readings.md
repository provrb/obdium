# Maker Readings

Cars share a set of standard readings. Makers add their own on top, such as transmission temperature or tire pressure. **Maker readings** finds out which of those your car answers.

## Check your car

1. Park, and turn the ignition on.
2. Connect, then open **Maker readings**.
3. Make sure the car named at the top is yours. It comes from the VIN. If it is wrong or missing, click **Change car** or **Choose car**.
4. Click **Check my car**.

The check asks for each reading once. It only reads. The main readings come first, and the rest can take a few minutes. Other readings wait until it is done. You can click **Stop** and continue later.

The result is remembered for each car, so you do not need to check every time. **Check again** skips what your car did not answer before. **Check everything** asks for all of it.

## Use a reading

- Readings under **Same on every car** go on [Live data](live_data.md) by themselves once your car has answered them.
- For any other reading, click **Show on Live data**.
- Click **+** to add one to a [Space](spaces.md).

You can also set [alerts](alerts.md) on them.

## How sure it is

The definitions come from the [OBDb](https://github.com/OBDb) project, and some were worked out on a different car from yours. A reading says so when there is a reason to doubt it.

| Note | What it means |
| --- | --- |
| No note | Confirmed on this model and year |
| Confirmed on other model years | Confirmed on this model, but not this year |
| Confirmed on another model | Confirmed on another model of the same make |
| Confirmed on a related make | Confirmed on a car from a related maker |
| Not confirmed on any car | Nobody has confirmed it. The number may be wrong |

Compare a doubtful reading with another source before you act on it.

## If your car answers none

- Some adapters can only ask all of the car's computers at once, and many cars answer these requests only when one is asked directly. OBDium tells you if yours is like that. Another adapter may find more.
- Cars that do not use CAN, which is mostly older ones, can't be asked this way.
- Not every make has a list. If yours has none, the page says so.
