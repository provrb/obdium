# Editing a Space

Open a Space and click **Edit layout** to add, move, resize and remove widgets. Nothing is saved until you click **Done**, and **Cancel** puts everything back.

## Add a widget

1. Click **Add widget**.
2. Pick the kind of widget.
3. Pick the reading. Search by name, or by PID such as `010C`. Readings your car does not have are at the bottom.

For a graph or a list, pick every reading you want, then click **Add**.

## Kinds of widget

| Widget | What it shows |
| --- | --- |
| Value | One number, with its lowest and highest |
| Graph | Up to 4 readings over time. Choose **Separate graphs** to give each reading its own graph |
| Gauge | One reading on a dial |
| Bar | One reading on a scale |
| Readings list | Up to 12 readings in rows |
| Status | Whether you are connected, or whether the engine is running |
| Trouble codes | The codes from your last scan |
| Readiness | The emissions self-tests your car has, and which have finished |
| Vehicle | The year, make, model and VIN of the connected car |
| Tire pressure | The pressure at each wheel, if your car's [maker readings](maker_readings.md) have it |
| Notes | Text you type. Private unless you share it |

A Space can hold 200 widgets.

## Move and resize

- Drag a widget to move it. The others make room.
- Drag its bottom-right corner to resize it.
- Use the buttons on a widget to open its settings, duplicate it, or remove it.

While you edit, the toolbar shows about how many requests a second the Space needs. A cheap adapter manages about four, so a Space with many readings updates more slowly.

## Widget settings

Click the settings button on a widget, or select it and press <kbd>Enter</kbd>. What you can change depends on the widget.

| Setting | Widgets | What it does |
| --- | --- | --- |
| Title | All | Replaces the name at the top |
| Reading | Any that show one | Changes what the widget reads |
| Range | Gauge, bar | Sets the two ends of the scale |
| Decimals | Value, gauge, bar | Sets how many digits follow the decimal point |
| Lowest and highest | Value | Shows or hides them |
| History | Graph | Sets how much time is shown: 1, 5 or 10 minutes |
| Include when exporting | Notes | Puts the notes in the file when you [share the Space](sharing_spaces.md) |
| Show the VIN | Vehicle | Shows or hides the VIN. It is never saved in the Space |

## Use the keyboard

Select a widget first, by clicking it or with <kbd>Tab</kbd>.

| Keys | What they do |
| --- | --- |
| Arrow keys | Move it |
| <kbd>Shift</kbd> and arrow keys | Resize it |
| <kbd>Enter</kbd> | Open its settings |
| <kbd>Delete</kbd> | Remove it |
| <kbd>Ctrl Z</kbd> | Undo |
| <kbd>Ctrl Shift Z</kbd> | Redo |
| <kbd>Esc</kbd> | Deselect it |

If you open another page with unsaved changes, OBDium asks whether to save them first.
