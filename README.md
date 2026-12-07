![AppImage](/docs/banner2.jpg)


<div align="center">
  <h1>OBDium</h1>
  <b>Open-source vehicle diagnostics, with an offline-first design.</b>
  <p><em>A Rust-based vehicle diagnostics tool designed to connect with ELM327 adapters, offering live OBD-II data, fault code analysis, and offline VIN decoding.</em></p>
  
  <img src="https://img.shields.io/badge/upstream%20version-1.5.1-blue" alt="Upstream version">
  <img src="https://img.shields.io/badge/active%20development-Windows%20%7C%20Linux-blue" alt="Active development targets: Windows and Linux">
  <img src="https://img.shields.io/badge/license-GPL--3.0-purple" alt="License">
  <img src="https://img.shields.io/github/downloads/provrb/obdium/total?color=brightgreen" alt="Upstream total downloads">

   <a href="#about">About</a>
   ·
   <a href="https://github.com/provrb/obdium/releases">Upstream downloads</a>
   ·
   <a href="#quick-start">Quick Start</a>
   ·
   <a href="https://provrb.github.io/obdium/">User Manual</a>
   ·
   <a href="https://ko-fi.com/provrb">Sponsor</a>

</div>

## Fork development status

This repository is an active development fork of [provrb/obdium](https://github.com/provrb/obdium). Upstream ownership, copyright and GPL-3.0 licensing are preserved. The upstream version, downloads and screenshots below describe the upstream application; they are not evidence of a new fork release or Slint parity.

| Area | Current focus |
| :--- | :--- |
| Desktop | Staged migration to native Slint and Rust; existing application remains available during the transition |
| Diagnostics | OBD-II/ISO-TP communication, protocol-specific response handling and typed adapter errors |
| Validation | Windows and Linux are active targets; macOS acceptance and new distribution are deferred |
| Safety | Read-only diagnostics by default; sensitive operations require explicit authorization and validation |

- [Development roadmap](docs/ROADMAP.md) · [Slint architecture decision](docs/decisions/ADR-001-slint-migration.md)
- [Contribution guide](CONTRIBUTING.md) · [Engineering and safety rules](AGENTS.md) · [Rust formatting preflight](docs/ci-format-preflight.md)
- [Pull requests](https://github.com/croquete1/obdium/pulls) · [CI evidence](https://github.com/croquete1/obdium/actions) · [License](LICENSE)

Consult the roadmap and exact commit's validation evidence before relying on any feature or platform claim. No universal vehicle or OEM coverage is implied.

<details>
   <summary><b>Click to view app screenshots!</b></summary>

   ![connect-screen](/examples/connect-screen.png)
   <p align="center"><em>Connection Screen - Not Connected</em></p>

   ![connected-screen](/examples/connected-screen.png)
   <p align="center"><em>Connection Screen - Connected</em></p>

   ![obd-overview](/examples/obd-overview-screen.png)
   <p align="center"><em>OBD Overview Screen</em></p>

   ![readiness-tests](/examples/readiness-tests-screen.png)
   <p align="center"><em>I/M Readiness Test Status</em></p>

   ![supported-pids](/examples/supported-pids-screen.png)
   <p align="center"><em>A List of Supported Pids</em></p>

   ![vin-decoding](/examples/vin-decoding-screen.png)
   <p align="center"><em>OBDium VIN Decoder</em></p>

   ![settings](/examples/settings-screen.png)
   <p align="center"><em>Preferences Screen - With Freeze Frame Active</em></p>
  
</details>

## Table of Contents

- [About](#about)
- [Features](#features)
- [Download](#download)
- [Quick Start](#quick-start) 
- [Build from Source](#build-from-source)
- [Implementation & Logic](#implementation-and-logic)
- [Contributing](#contributing)
- [License](#license)

## About

**OBDium** is a Rust-based, offline-first diagnostic tool for OBD-II systems using compatible ELM327 serial adapters. It provides vehicle sensor readings, diagnostic trouble codes and local VIN lookups where supported. Available measurements depend on the vehicle, ECU, protocol and adapter; missing or unsupported data must not be interpreted as zero.

The fork aims to provide a free, maintainable and accessible native diagnostic application. Performance and compatibility claims require measured evidence.

## Features

The existing desktop application provides the following capabilities; see the roadmap for verified coverage and native Slint parity.

- **Diagnostic trouble codes:** Read reported powertrain, body, chassis and network codes where supported. A code is diagnostic evidence, not proof that a particular part has failed.
- **Live vehicle metrics:** Decode supported standard OBD-II PIDs. Manufacturer-specific measurements require verified definitions and compatibility evidence.
- **Offline VIN decoding:** Local SQLite-backed lookups using NHTSA vPIC-derived data; coverage and model-year resolution may be incomplete or ambiguous.
- **I/M readiness:** Display reported emissions monitor support and completion where available. Readiness does not certify component health, emissions compliance or roadworthiness.
- **Desktop interface:** The operational legacy UI uses Tauri 2 and JavaScript/HTML/CSS. A native Rust/Slint replacement is under staged development; preview features are not a production cutover.
- **Platform scope:** Windows and Linux are active development and acceptance targets. Historical upstream macOS builds are not evidence of current fork support.

## Download
[Browse historical upstream releases.](https://github.com/provrb/obdium/releases) These are upstream artifacts, not builds of this fork. Development commits and draft PRs are not release assets.

## Quick Start
For a full user manual, view the docs [here.](https://provrb.github.io/obdium/)

### Connecting to a vehicle

1. Run the application
2. Connect your ELM327 adapter to your vehicles OBD-II port and device
3. Keep the vehicle stationary and follow its manufacturer's diagnostic and ignition instructions. Never run an engine in an enclosed space or operate diagnostic controls while driving. Start with read-only diagnosis; do not clear codes or invoke state-changing functions as part of connection testing.
4. Navigate to the **Connection** panel:
   - Select your serial port. If no serial ports appear, you can click the refresh button to reload and rediscover serial ports
   - Optionally change or leave the `OBD-II Protocol` and `Baud Rate` settings as is
5. Click **Connect** and wait for the notification telling you the connection was established

### Understanding each feature

- OBD data will be recorded in the **OBD Dashboard**
- View diagnostic trouble codes in the **DTC** panel.
- View graphs for live data in the **Graphs** panel.
- Decode a VIN to receive model-specific information in the **VIN Decoding** panel.
- To stop tracking a metric, click on the card it's being displayed in, in the **OBD Dashboard**
  - Resume tracking by clicking on it again at the very bottom of the dashboard.
- Modify preferences like units, privacy, or startup settings in the **Settings** panel.
- View an index of all PIDs in the **PID List** panel.
- Add a custom PID to track in the **PID List** panel.

### Demo mode
Demo mode simulates diagnostic responses locally from an OBDium `requests.json` file. Simulated readings are not current measurements from a connected vehicle. Use trusted, sanitized fixtures; preserve original recordings before experimenting with replay.

You can record your own requests when connected to an actual vehicle by navigating to the **Settings** panel and toggling the **Record OBD Responses** option. By default, the file containing your recorded responses will be in a subfolder called `data` in the directory the app is ran in. You can change this by clicking the **Choose a File** button below.

To replay already recorded requests simply:
1. Download an existing recorded requests file. You can use another OBDium users requests file or use the one [here](https://github.com/provrb/obdium/blob/main/backend/data/requests.json)
   - Recordings can include VINs and other identifying or sensitive vehicle data. Use synthetic fixtures for public reports; do not upload raw customer or vehicle recordings. Redact identifying fields and obtain appropriate consent before any authorized sharing.
2. Drag and drop the file into your data directory
   - This allows you to use your own recorded requests from your vehicle at a later time without having to be hooked up
3. Navigate to the **Connection** panel
4. Select "DEMO MODE" under the serial port dropdown
5. Click 'Connect'

Data will start popping up and simulate a real vehicle.

## Build from Source
These instructions build the operational legacy application from this fork, not a released native Slint product. Install the platform prerequisites listed in the [CI workflow](.github/workflows/ci.yml). The current CI uses Rust 1.100.0. Use a disposable development worktree for experiments and consult the [migration ADR](docs/decisions/ADR-001-slint-migration.md) before changing architecture.

<details>
   <summary><b>Command-Line Installation</b></summary>


   1. **Install Rust**  
      Download and install from [rust-lang.org](https://www.rust-lang.org/tools/install).

   2. **Install Tauri**

      ```sh
      cargo install tauri-cli --version "^2.0.0" --locked
      ```

   3. **Clone the repository**

      ```sh
      git clone https://github.com/croquete1/obdium.git
      cd obdium/backend
      ```

   With this you can:

   1. **Build the project**

      ```sh
      cargo tauri build
      ```

   2. **Find the application**:

      - The application binary will be located in: `backend/target/release` (relative to the repository root)
      - Windows' MSI and NSIS installers will be located in: `backend/target/release/bundle`
      - Linux bundles will be located in:
         - `backend/target/release/bundle/deb`
         - `backend/target/release/bundle/rpm`
         - `backend/target/release/bundle/appimage`

   OR

   1. **Run the project in developer mode**

      ```sh
      cargo tauri dev --no-watch
      ```

</details>

## Implementation and Logic

This project required extensive research into concepts like ELM327, the OBD-II protocol, and response decoding. Below is a brief explanation of the implementation and logic behind OBDium.


<details>
   <summary><b>Implementation Logic</b></summary>

   1. **All real-time vehicle communication** is done through the [OBD](backend/core/src/obd.rs) struct. To initiate communication, OBDium establishes a serial port connection to the ELM327 adapter. Vehicle data is requested using PIDs (Parameter IDs) and service numbers. An example request to get the Engine Coolant Temperature would look as such: `0105`. A full list of standard OBD-II PIDs can be found [here](https://en.wikipedia.org/wiki/OBD-II_PIDs).

   2. **Responses** can include hexadecimal application data, framing, ECU identifiers or adapter status messages. After validating the response and extracting its data bytes, 'A' refers to the first data byte; the number and meaning of bytes depend on the service and PID. Finally, a specific equation is used alongside these special bytes (A, B, C, D, E) to calculate the expected result. See the implementation of the response logic at ['src/response.rs'](backend/core/src/response.rs). For Engine Coolant Temperature it would be `A - 40`.

   3. For the **VIN parsing implementation**, I spent several hours reverse engineering the [National Highway Traffic Safety Administration’s Product Information Catalog Vehicle Listing (vPIC) MSSQL implementation](https://vpic.nhtsa.dot.gov/api/) to work with SQLite and Rust. The local catalogue can report vehicle attributes where records match. A VIN alone does not guarantee a unique or complete result; unresolved year or conflicting catalogue evidence must remain explicit. Do not infer the presence of safety equipment from missing data.

   For any questions about the implementation or logic behind OBDium, feel free to create a Discussion or open an Issue!
</details>


## Contributing
Please view the [CONTRIBUTING](CONTRIBUTING.md) file for more information.

## License
This project is licensed under GPL-3.0. See [`LICENSE`](LICENSE) for details.
