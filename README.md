![OBDium Alterra. The next generation of vehicle diagnostics.](docs/obdium-alterra-banner.webp)

<div align="center">
  <h1>OBDium Alterra</h1>
  <b>A whole new app consisting of the most desired community-requested features from OBDium.</b>
  <p><em>Works with USB, Bluetooth and Wi-Fi ELM327 adapters. Manufacturer-specific PIDs for 60 makes, Mode 06 test results with misfires per cylinder, custom dashboards you can share, drive recording and playback, alerts, offline explanations for trouble codes, VIN decoding, and a built-in MCP server for AI agents.</em></p>

  <img src="https://img.shields.io/badge/version-2.0.0-blue" alt="Version 2.0.0">
  <img src="https://img.shields.io/badge/status-experimental-orange" alt="Status: experimental">
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue" alt="Platform">
  <img src="https://img.shields.io/badge/license-GPL--3.0-purple" alt="License">

   <a href="https://github.com/provrb/obdium/releases"><b>Download</b></a>
   ·
   <a href="#why-switch">Why Switch</a>
   ·
   <a href="#alterra-and-legacy-obdium">Compared with 1.x</a>
   ·
   <a href="https://provrb.github.io/obdium/">User Manual</a>
   ·
   <a href="https://ko-fi.com/provrb">Sponsor</a>

</div>

![A Space with dials, graphs, tire pressures and trouble codes](examples/alterra/space.png)

| 60 makes | 11,900+ codes | 10 minutes | 0 accounts |
| :---: | :---: | :---: | :---: |
| with their own PIDs built in | described, without the internet | of readings you can rewind | Free, open source and offline |

## Why Switch

### Build your own dashboard
1.x gave everyone the same wall of cards. In Alterra you make **Spaces**: one for the battery, one for a misfire, one for your daily drive. Place dials, graphs, codes, tire pressures and notes where you want them, then share the Space as a file. Your VIN and readings are never in it.

![The Spaces page](examples/alterra/spaces.png)

### Read what generic scanners can't
Standard OBD-II leaves out most of what your car knows. Alterra has over 19,000 **manufacturer-specific PIDs** across 60 makes, such as transmission temperature, gear, oil pressure and the pressure in each tire. Press one button and it finds out which ones your car answers.

![Manufacturer PIDs a car answered](examples/alterra/maker-readings.png)

### See a fault before the light comes on
Your car tests its own parts and keeps the results. Alterra reads them with **Mode 06**: misfires counted per cylinder, and every result beside the limit its maker set.

![Misfires per cylinder, and test results beside their limits](examples/alterra/test-results.png)

### Rewind
Did something just happen? Drag back through the **last ten minutes**. Nothing had to be recording. To keep a drive, press **Record** and play it back later, in the same Spaces, as if you were still in the car.

![Four live graphs, with the last ten minutes along the bottom](examples/alterra/graphs.png)

### Know what a code means, offline
Open a code for its **likely causes, symptoms and how the car decides**, beside what the sensors read when it was set. It works in a garage with no signal, and you can look up any code without a car.

![A trouble code with its freeze frame and likely causes](examples/alterra/trouble-codes.png)

### Lose the cable
Connect over **Bluetooth** or **Wi-Fi** as well as USB.

### And more
- **Alerts** when a reading passes a limit you set.
- **My cars** remembers each car, its name, its alerts and the Space it opens.
- **<kbd>Ctrl K</kbd>** finds any page, reading, code or action.
- **AI agents** can read your car and build Spaces for you. They can't change anything unless you allow it.

## Alterra and Legacy OBDium

| | OBDium 1.x (legacy) | OBDium Alterra |
| --- | --- | --- |
| **Status** | Stable | Experimental |
| **Adapters** | Serial port | Serial port, Bluetooth LE, Wi-Fi |
| **Your own pages** | No | Spaces, with templates and sharing |
| **Earlier readings** | Only a file of raw adapter replies to replay | Last ten minutes, markers and recordings |
| **Alerts** | No | A limit on any reading |
| **Readings** | Standard, and PIDs you add | The same, and manufacturer PIDs |
| **The car's own tests** | Ready or not ready | Also the results, limits and misfires per cylinder |
| **Code explanations** | Basics built in, the rest with AI | Likely causes and symptoms built in, or with AI |
| **Cars** | Starts over each time | Remembers each car, its name, alerts and Space |
| **Agents** | Read the car | Also read Spaces, and edit them if you allow it |

## Download

**[Get OBDium Alterra from the releases page](https://github.com/provrb/obdium/releases)**, then pick the file for your computer:

| System | File |
| --- | --- |
| Windows 10 and 11 | `x64-setup.exe` |
| macOS, Apple silicon | `aarch64.dmg` |
| macOS, Intel | `x64.dmg` |
| Debian and Ubuntu | `amd64.deb` |
| Fedora | `x86_64.rpm` |
| Other Linux | `amd64.AppImage` |

- **It replaces OBDium 1.x.** To go back, uninstall Alterra and install 1.x from the same page.
- **Windows or macOS may warn you** that the developer is unknown, because the installers aren't signed with a paid certificate. On Windows, click **More info**, then **Run anyway**. On macOS, try to open it once, then go to **System Settings → Privacy & Security** and click **Open Anyway**.
- **No car nearby?** Click **Start demo** on the **Connection** page.

> [!WARNING]
> **Alterra is an experimental test. Expect bugs.**
> It has been tested on two cars, a 2018 Buick Encore and a 2013 Volkswagen Golf, with a Bluetooth ELM327 v1.5 adapter. Wi-Fi adapters and cars built before 2008 have only been tried with a simulated adapter. Some manufacturer PIDs were worked out on a different car from yours, and the app says so when there is a reason to doubt one.

**Your car is the test.** Tell us what worked and what didn't by [opening an issue](https://github.com/provrb/obdium/issues), with your car, your adapter, and the build from **Preferences → About**.

## All Features

| Feature | Description |
| --- | --- |
| **Spaces** | Pages you build from eleven kinds of widget: value, graph, gauge, bar, readings list, status, trouble codes, readiness, vehicle, tire pressure and notes. Deleted Spaces can be restored for 30 days. |
| **Quick Scan** | Finds problems without opening every page: one button reads codes, readiness, misfires, mileage, battery, temperatures and tires. Shows what needs a look first and what changed since the last scan, and stays after you disconnect. |
| **Live Data** | Every reading your car reports. Readings you have open are asked for more often. |
| **Live Graphs** | Up to four readings at once, over 1, 5 or 10 minutes. |
| **Looking Back** | Drag through the last ten minutes on Live data, Graphs and Spaces. |
| **Markers** | Mark a moment and say what happened. |
| **Recordings** | Save a drive and play it back at up to 8× speed. |
| **Alerts** | A notice when a reading passes a limit you set, with how long it lasted and how far it went. |
| **Trouble Codes** | Stored, pending and permanent codes from every module that answers, with what they mean and how to look into them. They stay on screen after you disconnect. |
| **Freeze Frame** | What the sensors read at the moment the car set a code. |
| **Reports** | Export codes as a text report for a mechanic, or as JSON. |
| **AI Explanations** | Optional. What a code means on your car, from the AI you choose. One switch hides every AI feature. |
| **Emissions Readiness** | Which emissions self-tests have finished. |
| **Misfires & Self-Tests (Mode 06)** | What each self-test measured, what is allowed, and misfires per cylinder. |
| **Manufacturer PIDs** | Readings only your car's maker defines, with how sure OBDium is about each one. |
| **My Cars** | Give each car a name, and choose the Space it opens when it connects. |
| **VIN Decoding** | Decode a VIN offline, using the NHTSA's vPIC database. |
| **PID Index** | Look up standard PIDs and see which your car supports. Add your own with a name, equation and unit. |
| **Control Modules** | The modules in your car, with the readings and stored faults of each one. |
| **Terminal** | Send raw commands to the adapter. |
| **Agent Access (MCP)** | One switch each for Claude Code, Claude Desktop, Cursor, VS Code, Codex CLI and Gemini CLI. |
| **Search** | <kbd>Ctrl K</kbd> finds any page, Space, reading, trouble code or action. |
| **Units** | Metric or imperial, chosen separately for speed, distance, temperature, torque, pressure and fuel flow. |
| **Demo Mode** | Look around with recorded data, without a car or an adapter. |
| **Offline** | Everything the app needs comes with it. Only AI features go online, and only if you use them. |

<details>
   <summary><b>More screenshots</b></summary>

   ![Editing a Space](examples/alterra/space-editing.png)
   <p align="center"><em>Editing a Space</em></p>

   ![Live data](examples/alterra/live-data.png)
   <p align="center"><em>Live data</em></p>

   ![Alerts](examples/alterra/alerts.png)
   <p align="center"><em>Alerts</em></p>

   ![Agent access](examples/alterra/agent-access.png)
   <p align="center"><em>Agent access (MCP)</em></p>

</details>

<p><em>Screenshots show example data, not a real car.</em></p>

## Quick Start

<details>
   <summary><b>Connecting, codes, Spaces, maker readings and agents</b></summary>

   ### Connect to your car

   1. Plug the adapter into your car's OBD-II port, and turn the ignition on.
   2. Link it to your computer:
      - **USB:** plug in the cable.
      - **Bluetooth LE:** nothing to do. It shows up in the list.
      - **Other Bluetooth:** pair it in your computer's settings. It then appears as a serial port.
      - **Wi-Fi:** join the adapter's own network.
   3. Open **Connection**. An adapter that answers is picked for you. If it isn't, choose it from the list, or pick **Other port or IP address** and type it.
   4. Click **Connect**. Leave the protocol on **Automatic** unless that fails.

   ### Read trouble codes

   1. Open **Trouble codes** and click **Scan**.
   2. Click a code to see what it means, what the sensors read when it was set, and the likely causes.
   3. Click **Export** to save a report.

   **Clear codes** erases them, along with the freeze frame and readiness tests. It fixes nothing, so export first. OBDium never clears codes by itself.

   ### Make a Space

   1. Open **Spaces** and click **New Space**, or pick a template.
   2. Click **Add widget**, then choose what to show.
   3. Drag widgets to move them, and drag a corner to resize them. Click **Done** to save.

   ### Find your car's manufacturer PIDs

   Park with the ignition on, open **Manufacturer PIDs** and click **Check my car**. It only reads. The result is remembered for that car.

   ### Use an AI agent

   1. Open **Agent access** and turn on the switch beside your agent. For any other agent, click **Start server**, then **Copy URL**, and add it as an MCP server over HTTP.
   2. Restart the agent, then ask it about your car. Every request shows up under **Activity**.

   The server only accepts connections from your own computer. What an agent reads, which can include your VIN, goes to the AI service it uses.

   ### Explain a code with AI

   Open a code and click **Explain with AI**. Use your own key for Claude, OpenAI or Gemini, or the Claude Code or Codex app you already have. OBDium sends the codes and your car's year, make, model, engine and transmission, never the VIN.

   To remove every AI feature, turn on **Hide AI features** in **Preferences**.

</details>

## Build from Source

<details>
   <summary><b>Command-line installation</b></summary>

   You need [Rust](https://www.rust-lang.org/tools/install), [Node.js](https://nodejs.org) 20.19 or newer, and Tauri's [system dependencies](https://v2.tauri.app/start/prerequisites/). On Debian and Ubuntu, also install:

   ```sh
   sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libudev-dev libdbus-1-dev liblzma-dev pkg-config
   ```

   Then:

   ```sh
   cargo install tauri-cli --version "^2.0.0"
   git clone --branch generation/alterra https://github.com/provrb/obdium.git
   cd obdium/backend
   cargo tauri build
   ```

   The app is put in `backend/target/release`, and the installers in `backend/target/release/bundle`.

   To run it in developer mode, run `npm install` in `frontend` once, then `cargo tauri dev --no-watch` in `backend`.

</details>

## Implementation and Logic

This project required extensive research into concepts like ELM327, the OBD-II protocol, and response decoding. Below is a brief explanation of the implementation and logic behind OBDium.


<details>
   <summary><b>Implementation Logic</b></summary>

   1. **All real-time vehicle communication** is done through the [OBD](backend/src/obd.rs) struct. To initiate communication, OBDium connects to the ELM327 adapter over a serial port, Bluetooth LE or Wi-Fi (see ['src/link'](backend/src/link)). Vehicle data is requested using PIDs (Parameter IDs) and service numbers. An example request to get the Engine Coolant Temperature would look as such: `0105`. A full list of standard OBD-II PIDs can be found [here](https://en.wikipedia.org/wiki/OBD-II_PIDs).

   2. **Responses** from the vehicle are returned as hexadecimal-encoded strings. In general, responses contain particular bytes: 'A' refers to the byte at index 0, which spans to 'E' at byte index 4. Finally, a specific equation is used alongside these special bytes (A, B, C, D, E) to calculate the expected result. See the implementation of the response logic at ['src/response.rs'](backend/src/response.rs). For Engine Coolant Temperature it would be `A - 40`.

   3. For the **VIN parsing implementation**, I spent several hours reverse engineering the [National Highway Traffic Safety Administration’s Product Information Catalog Vehicle Listing (vPIC) MSSQL implementation](https://vpic.nhtsa.dot.gov/api/) to work with SQLite and Rust. Now, from just a simple VIN, the exact, make, model and year of that vehicle can be decoded, providing specific details like airbag locations, the number of engine cylinders, or if the vehicle comes equipped with traction control.

   4. The **MCP server** lives in ['src/mcp'](backend/src/mcp) and is served over HTTP on your own computer only. Its tools use the same [OBD](backend/src/obd.rs) connection as the rest of the app, pausing live data while an agent's request runs. Each tool call is forwarded to the **Agent access** page so you can see what the agent asked for and what it received.

   5. **Live readings** are scheduled in ['src/polling.rs'](backend/src/polling.rs). An adapter answers one request at a time, so readings that change quickly, and the ones you have open, are asked for more often. A reading used in several places is asked for once.

   6. **Spaces** are saved as `.obdspace` files, a JSON format checked in ['src/space'](backend/src/space). An imported file is treated as untrusted: it can only lay out widgets OBDium already has, and can't run anything.

   7. **Maker readings** live in ['src/maker.rs'](backend/src/maker.rs), and their definitions in a SQLite database built by [this script](backend/data/import_maker_readings.py). The older computers of Volkswagen group cars are read through ['src/tp20.rs'](backend/src/tp20.rs) and ['src/blocks.rs'](backend/src/blocks.rs), and part numbers and stored faults in ['src/idents.rs'](backend/src/idents.rs).

   For any questions about the implementation or logic behind OBDium, feel free to create a Discussion or open an Issue!
</details>

## Contributing
Testing Alterra on your car is the most useful thing you can do right now. [Open an issue](https://github.com/provrb/obdium/issues) and say what worked and what didn't.

To work on the code, read [CONTRIBUTING](CONTRIBUTING.md).

## License
This project is licensed under GPL-3.0. See [`LICENSE`](LICENSE) for details.

Maker reading definitions come from [OBDb](https://github.com/OBDb), under CC BY-SA 4.0. The formulas for Volkswagen's value blocks are the ones collected at [blafusel.de](https://www.blafusel.de/obd/obd2_kw1281.html). Honda and Acura reading definitions are decoded from the Honda diagnostic tables published in [HondaDiagnosticSuite](https://github.com/huhwhatbruh/HondaDiagnosticSuite) (GPL-3.0); see `backend/data/import_honda.py`.
