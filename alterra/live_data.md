# Live Data and Graphs

**Live data** shows every reading OBDium is getting from your car. **Graphs** draws up to four of them over time.

## Live data

Connect, then open **Live data**. Each card is one reading with its latest value.

- Use the search box at the top right to find one by name.
- Click a card to stop it updating. It moves to the end. Click it again to resume.
- **Pause** stops every card. **Resume** starts them again.
- **Clear** removes all the cards. They come back as new readings arrive.
- Click **+** on a card to add that reading to a [Space](spaces.md).

Most cars report only some of the standard readings. The rest are hidden behind a button at the end of the list, such as **Show 12 readings with no data**.

PIDs you [added yourself](pids_terminal.md#add-your-own-pid) show up here too, and so do the [maker readings](maker_readings.md) you choose.

## How fast it updates

An adapter answers one request at a time, and a cheap one manages about four a second. OBDium asks for fast-changing readings, such as engine speed, more often than slow ones, such as temperatures. Readings in an open Space or graph come before the rest.

If you need a few readings to update quickly, put them in a Space.

## Graphs

1. Open **Graphs**.
2. Click a reading in the list to graph it. Click it again to close its graph.
3. Drag a reading onto a graph to replace what it shows.

You can have four graphs open at once. Each shows the current value, and the lowest and highest in view. Use the menu on a graph to show 1, 5 or 10 minutes.

Only readings that have had a value since you connected are listed.

A gap in a line means no reading arrived then. OBDium does not draw a missing value as zero.

## Look back

Drag the line at the bottom of the window, or drag a graph sideways, to see earlier values. See [Looking Back and Markers](history.md).
