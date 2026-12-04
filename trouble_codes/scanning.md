# Scanning for Trouble Codes

When something goes wrong, your vehicle saves a diagnostic trouble code (DTC), such as `P0301`. The **Trouble Codes** panel reads those codes, tells you what they mean, and lets you save them as a report.

## Scan your vehicle

1. Connect to a vehicle, or use [Demo Mode](../connecting/demo_mode.md).
2. Open the **Trouble Codes** panel.
3. Click **Scan**.

OBDium reads stored, pending, and permanent codes from every module that answers. A scan usually takes a few seconds.

If there is only one code, it opens straight away. Otherwise, click a code to open it.

## No codes found

`NO STORED, PENDING OR PERMANENT CODES` means your vehicle has nothing to report right now. That is good news.

If your check engine light is on but no codes are found, the fault may be in a module OBDium can't reach, such as ABS or airbags. See [What OBDium Can and Can't Do](../before_you_start/capabilities.md).

## Working with the list

- **Filter by status.** Use the **All**, **Stored**, **Pending**, and **Permanent** filters to show one kind of code. Each shows how many there are.
- **Copy a code.** Click the copy icon beside a code to copy it, for example to search for it online.
- **Search.** Type in the search box at the top of the app to filter by code or description.

For what the three statuses mean, see [Understanding a Trouble Code](understanding.md).

## Exporting a report

Click **Export** to save your codes to a file. The save dialog lets you pick the format:

| Format | Good for |
| --- | --- |
| Text | Handing to a mechanic, or pasting into a forum post. It is written to be read by a person |
| JSON | Using the data in other tools |

The report includes each code, its status and description, the [freeze frame](freeze_frame.md) saved with it, and any [explanation](explain.md) you asked for.

## Scanning automatically

Two options in [Preferences](../reference/preferences.md) save you a step:

- **Auto. check for codes** scans as soon as you connect.
- **Save trouble codes** keeps a log of the codes after every scan.

## Next steps

- [Understanding a Trouble Code](understanding.md)
- [Clearing Trouble Codes](clearing.md)
