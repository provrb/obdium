# Performance baseline

Measured on 17 and 18 December 2026, before the polling engine was rebuilt. The
figures after it are in [With the polling engine](#with-the-polling-engine).

All app numbers come from demo mode. No real car or adapter was used.

## How it was measured

- Windows 11 desktop, production build (`cargo build --release --features custom-protocol`), security policy on.
- A script drove the window over the WebView2 debugging port. CPU and memory cover the app and all of its WebView processes.
- CPU is a share of one core, not of the whole processor. Memory is private memory.
- The display runs at about 280 Hz, so a frame is about 3.6 ms.

## Start and idle

| | |
|---|---|
| Window ready to use | 1.0 to 1.1 s |
| First paint | about 240 ms |
| CPU, not connected, 15 s after start | 1.1% |
| Memory, not connected | 314 MB |

## Live data and Spaces

"Shared" Spaces repeat a few readings across their widgets. "Unique" Spaces use
a different reading for each widget, as far as the demo data allows.

| Screen | Opens in | CPU | Memory | Readings/s | Slowest 1% of frames |
|---|---|---|---|---|---|
| Live data | | 5.4% | 300 MB | 15 | 3.7 ms |
| Space, 5 shared | 36 ms | 33%* | 349 MB | 0.8 | 3.7 ms |
| Space, 5 unique | 23 ms | 4.6% | 314 MB | 3.3 | 3.7 ms |
| Space, 10 shared | 25 ms | 2.2% | 312 MB | 0.8 | 3.7 ms |
| Space, 10 unique | 27 ms | 3.1% | 313 MB | 7.5 | 3.7 ms |
| Space, 25 shared | 35 ms | 3.7% | 328 MB | 0.8 | 3.7 ms |
| Space, 25 unique | 30 ms | 5.9% | 348 MB | 13.8 | 3.7 ms |
| Space, 50 shared | 38 ms | 4.2% | 337 MB | 0.8 | 3.7 ms |
| Space, 50 unique | 33 ms | 6.3% | 366 MB | 13.6 | 3.7 ms |

\* The first Space opened in a run. It was high in both runs (32% and 33%) and
the cause was not investigated.

A reading used by many widgets is requested once.

An earlier run counted frames during the CPU measurement, which added load of
its own. It gave 7 to 32% for Spaces and 14% for Live data. Use the table above.

## Memory over time

Live data, left open: 489 MB at the start, 327 MB after 5 minutes. The
JavaScript heap stayed at 8 MB. The run was stopped there, so this does not
show whether memory grows over hours.

## Adapter speed

OBDium's own serial code against a simulated adapter with a fixed delay:

| Adapter delay | Requests/s |
|---|---|
| 50 ms | 19.4 |
| 120 ms | 8.2 |
| 250 ms | 4.0 |

OBDium adds about 2 ms to each request. The rest is the adapter.

Counted from the code, Live data asks for about 13 readings a second. An
adapter that takes 120 ms or more cannot keep up with that. The polling engine
has to choose what to read first.

Run it again with:

```
cargo test --release adapter_rate -- --ignored --nocapture
```

## With the polling engine

Measured on 18 December 2026. One thread now asks for readings, one at a time,
and only for those on screen. `backend/src/polling.rs` picks what goes next and
`backend/src/sources.rs` lists what can be asked for.

Worked out with the engine's own code, a pretend clock, and a car that reports
32 of the readings. "Filled in" is when every reading has been asked for once.

| Screen | Adapter delay | Requests/s | Engine speed every | Engine load every | Coolant every | Filled in |
|---|---|---|---|---|---|---|
| Live data | 50 ms | 12.9 | 0.5 s | 3 s | 5 s | 2.2 s |
| Live data | 120 ms | 8.3 | 0.6 s | 6 s | 10 s | 6 s |
| Live data | 250 ms | 4.0 | 1.3 s | 12 s | 20 s | 14 s |
| Space, 6 readings | 50 ms | 11.5 | 0.25 s | 1 s | 2 s | 0.4 s |
| Space, 6 readings | 120 ms | 8.3 | 0.4 s | 1.3 s | 2.5 s | 1.4 s |
| Space, 6 readings | 250 ms | 4.0 | 0.6 s | 4.3 s | 8.6 s | 5.5 s |

Run it again with:

```
cargo test --lib polling_baseline -- --ignored --nocapture
```

Counted in the desktop app, demo mode:

| Screen | Readings sent to the window |
|---|---|
| Trouble codes | none |
| Trouble codes, with engine speed still on a graph | 4/s, engine speed only |
| Live data, paused | none |

Production build, same checks as above:

| Screen | CPU | Memory | Readings/s | Slowest 1% of frames |
|---|---|---|---|---|
| Live data | 8% | 298 MB | 17 | 3.7 ms |
| Space from the Engine overview template | 4.4% | 349 MB | 9.5 | 3.7 ms |

Live data uses a little more CPU than before (5.4%), with more readings
arriving. Space figures can't be compared directly: engine speed, vehicle speed
and throttle are now read four times a second instead of once.

## Security policy

With the policy on, a request to an outside site, an inline script and an
inline event handler were all blocked. Every screen and eight Spaces opened
with no policy violations and no console errors.

## Not measured

- A real car or a real adapter.
- macOS and Linux.
- Memory over hours.
- A slow computer.
