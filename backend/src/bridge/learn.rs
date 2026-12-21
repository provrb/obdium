//! Learning names: reads a car's blocks over and over, each one next to a
//! standard reading, so the window can see which block values move with
//! which standard reading. The window does the matching (state/learn.ts);
//! this only asks and says what came back, and when.
//!
//! Only reads, like everything else. Normal polling stops while it runs, as
//! it does for a check.

use obdium::computers::Reply;
use obdium::maker::CarReadings;
use obdium::polling::PausePolling;
use obdium::scalar::Unit;
use obdium::sources::source;
use obdium::OBD;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Emitter, Listener, WebviewWindow};

use super::{for_connection, maker};

/// Goes up to end the one running.
static LEARN: AtomicU32 = AtomicU32::new(0);
static LEARNING: AtomicBool = AtomicBool::new(false);
/// The block readings still worth asking for. The window shrinks it as names
/// are settled, so each round is quicker than the last.
static WANTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Standard readings a block value might be a copy of. Those that change
/// fast are asked for after every block, the rest in turn.
const FAST: &[&str] = &["obd.01.0C", "obd.01.04", "obd.01.11", "obd.01.0D", "obd.01.10", "obd.01.0E", "obd.01.49"];
const SLOW: &[&str] = &[
    "obd.01.05", "obd.01.0F", "obd.01.06", "obd.01.07", "obd.01.42", "obd.01.0B", "obd.01.33", "obd.01.14",
    "obd.01.15", "obd.01.24", "obd.01.34", "obd.01.44", "obd.01.43", "obd.01.45", "obd.01.47", "obd.01.4A",
    "obd.01.46", "obd.01.2F", "obd.01.5C", "obd.01.2E", "obd.01.3C",
];

#[derive(Deserialize)]
struct Start {
    ids: Vec<String>,
}

#[derive(Serialize, Clone)]
struct Sample {
    /// A block reading's id, or a standard reading's: its source id, `#`
    /// and which of the source's values
    id: String,
    value: f32,
    unit: String,
    /// Milliseconds since learning started
    at: u64,
}

#[derive(Serialize, Clone, Default)]
struct Progress {
    samples: Vec<Sample>,
    /// Rounds through every wanted block so far
    rounds: u32,
    /// The names of the standard readings, the first time they come
    names: Vec<(String, String)>,
    finished: bool,
    problem: Option<&'static str>,
}

pub fn listen(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let client = Arc::clone(window);
    let connection = Arc::clone(obd);
    for_connection(window.listen("learn-names", move |event| {
        let Ok(start) = serde_json::from_str::<Start>(event.payload()) else { return };
        *WANTED.lock().unwrap_or_else(|p| p.into_inner()) = start.ids;
        let (Some(car), _) = maker::current() else { return };
        if LEARNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = LEARN.fetch_add(1, Ordering::SeqCst) + 1;
        let window = Arc::clone(&client);
        let obd = Arc::clone(&connection);
        std::thread::spawn(move || {
            learn(&window, &obd, &car, this);
            LEARNING.store(false, Ordering::SeqCst);
        });
    }));
    for_connection(window.listen("learn-wanted", |event| {
        if let Ok(start) = serde_json::from_str::<Start>(event.payload()) {
            *WANTED.lock().unwrap_or_else(|p| p.into_inner()) = start.ids;
        }
    }));
    for_connection(window.listen("stop-learn", |_| {
        LEARN.fetch_add(1, Ordering::SeqCst);
    }));
}

/// The requests that fill `ids`, once each, in the car's order.
fn requests_for(car: &CarReadings, ids: &[String]) -> Vec<usize> {
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    car.readings
        .iter()
        .filter(|reading| wanted.contains(reading.id.as_str()))
        .map(|reading| reading.request)
        .filter(|request| seen.insert(*request))
        .collect()
}

fn learn(window: &WebviewWindow, obd: &Mutex<OBD>, car: &CarReadings, this: u32) {
    let _pause = PausePolling::new();
    let began = Instant::now();
    let lock = || obd.lock().unwrap_or_else(|p| p.into_inner());
    let at = || began.elapsed().as_millis() as u64;
    let running = || LEARN.load(Ordering::SeqCst) == this;

    // Only the standard readings this car has.
    let (fast, slow): (Vec<&str>, Vec<&str>) = {
        let mut obd = lock();
        let pids = obd.supported_pids();
        let has = |id: &&str| u8::from_str_radix(&id[7..], 16).is_ok_and(|pid| pids.worth_asking(pid));
        (FAST.iter().copied().filter(has).collect(), SLOW.iter().copied().filter(has).collect())
    };
    let mut named = HashSet::new();
    let mut ask_standard = |id: &str, progress: &mut Progress| {
        let Some(source) = source(id) else { return };
        let values = (source.read)(&mut lock());
        let when = at();
        for (place, (card, value)) in source.cards.iter().zip(values).enumerate() {
            if value.unit == Unit::NoData {
                continue;
            }
            let id = format!("{id}#{place}");
            if named.insert(id.clone()) {
                progress.names.push((id.clone(), (*card).to_string()));
            }
            progress.samples.push(Sample { id, value: value.value, unit: value.unit.as_str().to_string(), at: when });
        }
    };

    let mut rounds = 0;
    let (mut next_fast, mut next_slow) = (0, 0);
    let mut problem = None;
    'learning: while running() {
        let ids = WANTED.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let requests = requests_for(car, &ids);
        if requests.is_empty() {
            // Nothing left to learn: say so, and wait in case more is wanted.
            let _ = window.emit("learn-progress", Progress { rounds, ..Default::default() });
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        for (step, &index) in requests.iter().enumerate() {
            if !running() {
                break 'learning;
            }
            let mut progress = Progress { rounds, ..Default::default() };
            let (reply, preferences) = {
                let mut obd = lock();
                if !obd.is_connected() {
                    problem = Some("The connection was lost.");
                    break 'learning;
                }
                (obd.ask_computer(&car.requests[index]), obd.unit_preferences())
            };
            let when = at();
            if let Reply::Data(data) = &reply {
                for reading in car.filled_by(index) {
                    if let Some(value) = reading.decode(data, preferences).filter(|value| value.text.is_none()) {
                        progress.samples.push(Sample { id: reading.id.clone(), value: value.value, unit: value.unit, at: when });
                    }
                }
            }
            // One that changes fast after every block, and one of the rest
            // after every other.
            if let Some(id) = fast.get(next_fast % fast.len().max(1)) {
                ask_standard(id, &mut progress);
                next_fast += 1;
            }
            if step % 2 == 0 {
                if let Some(id) = slow.get(next_slow % slow.len().max(1)) {
                    ask_standard(id, &mut progress);
                    next_slow += 1;
                }
            }
            let _ = window.emit("learn-progress", progress);
        }
        rounds += 1;
    }
    let _ = window.emit("learn-progress", Progress { rounds, finished: true, problem, ..Default::default() });
}
