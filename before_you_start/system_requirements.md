# System Requirements

OBDium is a lightweight desktop-only application built on top of [Tauri](https://v2.tauri.app/start/) and thus requires very minimal processing power. It supports Windows, macOS, and Linux, and can be compiled from source on all supported platforms.

## Hardware

The following requirements serve as a general rule of thumb for OBDium on all operating systems:

| Component | Minimum | Recommended |
| --- | --- | --- |
| CPU | Dual-core x64 CPU | Quad-core x64 CPU or better |
| Memory | 1 GB RAM | 4 GB RAM or more |
| Storage | 2 GB available space <small>~25 MB for OBDium, ~1.4 GB for local databases</small> | 3 GB available space |

## Operating Systems

OBDium is currently supported on the following operating systems. Note that OBDium has been tested on real vehicles using Windows 10 and 11, and Arch Linux (KDE Plasma). Other environments are considered experimental and may vary in stability.

| Operating system | Status |
| --- | --- |
| Windows 11 (64-bit) | <span class="tag good">Supported, tested</span> |
| Windows 10 (64-bit) | <span class="tag good">Supported, tested</span> |
| Linux | <span class="tag good">Supported, tested</span> <small>May be experimental on some distributions</small> |
| macOS | <span class="tag warn">Supported, experimental</span> |

## Storage

You may notice that OBDium requires significantly more storage for offline databases than for the binary itself.

OBDium ships with a compressed [xz](https://en.wikipedia.org/wiki/XZ_Utils) archive containing an [SQLite](https://en.wikipedia.org/wiki/SQLite) database file derived from the [National Highway Traffic Safety Administration's](https://www.nhtsa.gov/) Vehicle Product Information Catalog dataset. During the first launch of the application, this database is extracted and used locally to retrieve model-specific information when decoding Vehicle Identification Numbers in the VIN Decoder section of the application.
