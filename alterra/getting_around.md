# Finding Your Way Around

You can reach everything in Alterra from the sidebar on the left, or by searching with <kbd>Ctrl K</kbd>.

## The sidebar

The top of the sidebar shows whether you are connected, the car's name, and its VIN. Below that are **Connection** and **Spaces**, then the other pages in three groups.

| Page | Group | What it is for |
| --- | --- | --- |
| Connection | | [Connecting to your adapter](connecting.md) |
| Spaces | | [Pages you build yourself](spaces.md) |
| Live data | Diagnostics | [Every reading your car reports](live_data.md) |
| Graphs | Diagnostics | [Readings drawn over time](live_data.md#graphs) |
| Recordings | Diagnostics | [Saved drives](recordings.md) |
| Alerts | Diagnostics | [Limits on readings](alerts.md) |
| Trouble codes | Diagnostics | [Scanning, reading and clearing codes](trouble_codes.md) |
| Readiness | Diagnostics | [Emissions self-tests](readiness.md) |
| Test results | Diagnostics | [What each self-test measured](readiness.md#test-results) |
| Vehicle & VIN | Vehicle | [Decoding a VIN](cars.md#vehicle-vin) |
| My cars | Vehicle | [Cars OBDium remembers](cars.md) |
| Maker readings | Vehicle | [Readings only your car's maker defines](maker_readings.md) |
| PIDs | Vehicle | [Supported PIDs, and adding your own](pids_terminal.md) |
| Terminal | Tools | [Raw commands to the adapter](pids_terminal.md#the-terminal) |
| Agent access | Tools | [Letting an AI agent read your car](agent.md) |
| Preferences | Tools | [Units, privacy and other settings](preferences.md) |

- Click a group's name to fold it away.
- Drag the sidebar's edge to resize it. Double-click the edge to reset it.
- Press <kbd>Ctrl B</kbd> to collapse the sidebar to icons, and again to bring it back.

Spaces you pinned or opened recently are listed under **Spaces**. Drag them to change their order.

## Search for anything

Press <kbd>Ctrl K</kbd> and type. It finds:

- Pages and Spaces.
- Readings on **Live data**, such as engine speed.
- Trouble codes, such as `P0301`, even with no car connected.
- Actions, such as connecting, scanning for codes, recording, or making a new Space.

Clearing codes and sending raw commands are never offered there.

Most pages also have their own search box at the top right. It searches only that page.

## Keyboard shortcuts

On macOS, use <kbd>⌘</kbd> in place of <kbd>Ctrl</kbd>.

| Keys | What they do |
| --- | --- |
| <kbd>Ctrl K</kbd> | Search |
| <kbd>Ctrl B</kbd> | Collapse or expand the sidebar |
| <kbd>Alt 1</kbd> to <kbd>Alt 5</kbd> | Open Spaces, Live data, Graphs, Trouble codes or Readiness |
| <kbd>M</kbd> | [Mark this moment](history.md#mark-a-moment) |
| <kbd>Space</kbd> | Play or pause an open recording |
| <kbd>Alt ↑</kbd> <kbd>Alt ↓</kbd> | Move the focused Space in the sidebar |

[Editing a Space](editing_spaces.md#use-the-keyboard) has its own shortcuts.

## The bar at the bottom

On **Live data**, **Graphs** and Spaces, a bar appears along the bottom while you are connected. Use it to [look back](history.md) over the last ten minutes, mark a moment, or [record](recordings.md). In demo mode it also has **Leave demo**. When you play a recording, it becomes the player.

## Notices

Notices appear in the corner of the window. Ones about finished work go away after about five seconds. Ones about a problem stay until you close them.

To see only problems, turn on **Only show problems** in [Preferences](preferences.md).
