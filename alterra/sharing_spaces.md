# Sharing and Deleting Spaces

You can save a Space as a `.obdspace` file and send it to someone else. Deleted Spaces go to the trash, where you can get them back for 30 days.

## Export a Space

1. Open the Space and click **Export**.
2. Read what the window says about notes and possible VINs.
3. Click **Export .obdspace** and choose where to save it.

## What is in the file

| In the file | Left out |
| --- | --- |
| The name of the Space | Your VIN, and which car you used |
| The layout | Values read from your car |
| Each widget's title, settings, and the readings it shows | Recordings, markers and trouble codes |
| Notes set to **Include when exporting** | Other notes, unless you tick **Include private notes** |
| The dates the Space was made and last edited | Your alerts, and the cars in **My cars** |

> [!WARNING]
> **Check what you typed**
> Anything you typed in the Space's name, a title or a shared note goes in the file. OBDium points out text that looks like a VIN, but it does not recognize names or addresses.

If the Space uses [maker readings](maker_readings.md), they can also show which make of car it was built for.

## Import a Space

1. On the **Spaces** page, click **Import**.
2. Pick the `.obdspace` file.

It opens as a new Space and never replaces one you have. It shows readings from your own car, not the car it was made on.

OBDium checks the file first, and refuses one that is damaged or not a valid Space. If the file was made by a newer OBDium, update yours to import it.

## Delete a Space

Open the **⋯** menu on the Space and click **Delete**. Click **Undo** on the notice if you did not mean to.

## The trash

Once you have deleted something, a **Trash** button appears on the **Spaces** page.

- **Restore** puts a Space back.
- The bin button deletes one Space for good.
- **Empty trash** deletes all of them for good.

Spaces are kept for 30 days, and each one shows how long it has left. After that, OBDium removes them when it starts. A Space deleted for good can't be restored.
