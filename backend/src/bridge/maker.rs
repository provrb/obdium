//! Maker readings: which car's list is in use, and checking which of them
//! this car answers.

use obdium::computers::Reply;
use obdium::maker::{self, CarReadings, Value};
use obdium::polling::PausePolling;
use obdium::OBD;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Listener, WebviewWindow};

use super::for_connection;

/// The list in use, and a number that changes when it does.
static CAR: Mutex<(Option<Arc<CarReadings>>, u32)> = Mutex::new((None, 0));
/// Goes up for every check, so starting or stopping one ends the last.
static CHECK: AtomicU32 = AtomicU32::new(0);
static CHECKING: AtomicBool = AtomicBool::new(false);

/// What this car answered when it was checked, as the window remembers it.
static ANSWERED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub fn answered() -> HashSet<String> {
    ANSWERED.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_default()
}

pub fn current() -> (Option<Arc<CarReadings>>, u32) {
    CAR.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

#[derive(Deserialize)]
struct WhichCar {
    make: String,
    #[serde(default)]
    model: String,
    year: Option<i32>,
}

/// Looking up cars needs no connection.
pub fn listen(window: &Arc<WebviewWindow>) {
    window.listen("maker-answered", |event| {
        let ids = serde_json::from_str(event.payload()).unwrap_or_default();
        *ANSWERED.lock().unwrap_or_else(|p| p.into_inner()) = ids;
    });

    let client = Arc::clone(window);
    window.listen("get-maker-cars", move |_| match maker::cars() {
        Ok(cars) => {
            let _ = client.emit("update-maker-cars", cars);
        }
        Err(err) => println!("could not list the cars with maker readings: {err}"),
    });

    let client = Arc::clone(window);
    window.listen("get-maker-readings", move |event| {
        let which: WhichCar = match serde_json::from_str(event.payload()) {
            Ok(which) => which,
            Err(err) => {
                println!("ignored a request for maker readings: {err}");
                return;
            }
        };
        let found = maker::find(&which.make, &which.model, which.year).unwrap_or_else(|err| {
            println!("could not read the maker readings: {err}");
            None
        });
        let found = found.map(Arc::new);
        {
            let mut car = CAR.lock().unwrap_or_else(|p| p.into_inner());
            *car = (found.clone(), car.1 + 1);
        }
        // A check of another car's list says nothing about this one.
        CHECK.fetch_add(1, Ordering::SeqCst);
        let _ = client.emit("update-maker-readings", found.as_deref());
    });
}

#[derive(Serialize, Clone)]
struct Answer<'a> {
    id: &'a str,
    /// None where the car answered, but without a value right now
    value: Option<Value>,
}

#[derive(Serialize, Clone, Default)]
struct Progress<'a> {
    done: usize,
    total: usize,
    answers: Vec<Answer<'a>>,
    finished: bool,
    /// Ended before every request was tried
    stopped: bool,
    problem: Option<&'static str>,
}

/// Tries every request on the car's list once.
pub fn listen_check(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    window_stop(window);
    let client = Arc::clone(window);
    let connection = Arc::clone(obd);
    for_connection(window.listen("check-maker-readings", move |_| {
        let (Some(car), _) = current() else { return };
        if CHECKING.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = CHECK.fetch_add(1, Ordering::SeqCst) + 1;
        let window = Arc::clone(&client);
        let obd = Arc::clone(&connection);
        std::thread::spawn(move || {
            check(&window, &obd, &car, this);
            CHECKING.store(false, Ordering::SeqCst);
        });
    }));
}

fn window_stop(window: &Arc<WebviewWindow>) {
    for_connection(window.listen("stop-maker-check", move |_| {
        CHECK.fetch_add(1, Ordering::SeqCst);
    }));
}

/// A computer that has ignored this many requests and answered none is not in
/// this car. The rest of what it would have is skipped.
const IGNORED: u32 = 3;

fn check(window: &WebviewWindow, obd: &Mutex<OBD>, car: &CarReadings, this: u32) {
    let _pause = PausePolling::new();
    let order = car.to_try();
    let total = order.len();
    let mut ignored: HashMap<(&str, &str), Option<u32>> = HashMap::new();
    let mut done = 0;
    let mut problem = None;
    let mut impossible = 0;
    let mut answered = false;
    for index in order {
        if CHECK.load(Ordering::SeqCst) != this {
            break;
        }
        let request = &car.requests[index];
        let computer = ignored.entry((&request.to, &request.extended)).or_insert(Some(0));
        if computer.is_some_and(|times| times >= IGNORED) {
            done += 1;
            continue;
        }
        let (reply, preferences) = {
            let mut obd = obd.lock().unwrap_or_else(|p| p.into_inner());
            if !obd.is_connected() {
                problem = Some("The connection was lost.");
                break;
            }
            (obd.ask_computer(request), obd.unit_preferences())
        };
        done += 1;
        let mut answers = Vec::new();
        match &reply {
            Reply::Data(data) => {
                *computer = None;
                answered = true;
                answers.extend(
                    car.filled_by(index)
                        .map(|r| Answer { id: &r.id, value: r.decode(data, preferences) }),
                );
            }
            Reply::Refused => *computer = None,
            Reply::Silent => *computer = computer.map(|times| times + 1),
            // The adapter may manage some addresses and not others.
            Reply::Impossible => {
                *computer = Some(IGNORED);
                impossible += 1;
                if answered || impossible < IGNORED {
                    continue;
                }
                problem = Some("This car or adapter can't do this. It needs a car that uses CAN, and an adapter that can talk to one computer at a time.");
                break;
            }
        }
        let _ = window.emit("maker-check", Progress { done, total, answers, ..Default::default() });
    }
    let stopped = done < total;
    let _ = window
        .emit("maker-check", Progress { done, total, finished: true, stopped, problem, ..Default::default() });
}
