//! Maker readings: which car's list is in use, and checking which of them
//! this car answers.

use obdium::common;
use obdium::computers::{AimTest, Reply};
use obdium::logs;
use obdium::maker::{self, CarReadings, Value};
use obdium::polling::PausePolling;
use obdium::speed::SpeedTest;
use obdium::survey::{Computers, Survey};
use obdium::OBD;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{Emitter, Listener, WebviewWindow};

use super::chatter::{self, Said};
use super::for_connection;

/// The list in use, and a number that changes when it does.
static CAR: Mutex<(Option<Arc<CarReadings>>, u32)> = Mutex::new((None, 0));
/// Goes up for every check, so starting or stopping one ends the last.
static CHECK: AtomicU32 = AtomicU32::new(0);
static CHECKING: AtomicBool = AtomicBool::new(false);

/// What this car answered when it was checked, as the window remembers it.
/// With a number that changes when it does.
static ANSWERED: Mutex<(Option<Arc<HashSet<String>>>, u32)> = Mutex::new((None, 0));

pub fn answered() -> (Arc<HashSet<String>>, u32) {
    let (answered, version) = ANSWERED.lock().unwrap_or_else(|p| p.into_inner()).clone();
    (answered.unwrap_or_default(), version)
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
        let ids = serde_json::from_str(event.payload()).ok().map(Arc::new);
        let mut answered = ANSWERED.lock().unwrap_or_else(|p| p.into_inner());
        *answered = (ids, answered.1 + 1);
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
    /// How many of the total come first, because they can fill the readings
    /// every car shares
    first: usize,
    answers: Vec<Answer<'a>>,
    finished: bool,
    /// Ended before every request was tried
    stopped: bool,
    problem: Option<&'static str>,
    /// What the car's computers did, once it has finished
    computers: Option<Computers>,
    /// How the adapter reached the engine computer: "alone", "everyone" when
    /// it can only ask all of them, or "no". None if it wasn't tested.
    reached: Option<&'static str>,
    /// The readings every car shares that got a better value just now
    common: Vec<Answer<'a>>,
    /// Once it has finished: what the car was asked, whatever it made of it.
    /// For the next check of this car to leave out.
    tried: Vec<String>,
    /// What was just asked, and how it went (`chatter.rs`)
    said: Option<Said>,
}

/// What the last check of this car found out.
#[derive(Deserialize, Default)]
struct Before {
    #[serde(default)]
    tried: HashSet<String>,
    #[serde(default)]
    reached: Option<String>,
}

/// Leaves out what the car was asked before and didn't answer.
fn left_to_try(
    car: &CarReadings,
    tried: &HashSet<String>,
    answered: &HashSet<String>,
) -> (Vec<usize>, usize) {
    let (order, first) = car.to_try();
    let wanted = |index: &usize| {
        !tried.contains(&car.requests[*index].key())
            || car.filled_by(*index).any(|reading| answered.contains(&reading.id))
    };
    let first = order[..first].iter().filter(|index| wanted(index)).count();
    (order.into_iter().filter(wanted).collect(), first)
}

/// Tries every request on the car's list once.
pub fn listen_check(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    window_stop(window);
    let client = Arc::clone(window);
    let connection = Arc::clone(obd);
    for_connection(window.listen("check-maker-readings", move |event| {
        let before: Before = serde_json::from_str(event.payload()).unwrap_or_default();
        let (Some(car), _) = current() else { return };
        if CHECKING.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = CHECK.fetch_add(1, Ordering::SeqCst) + 1;
        let window = Arc::clone(&client);
        let obd = Arc::clone(&connection);
        std::thread::spawn(move || {
            check(&window, &obd, &car, before, this);
            CHECKING.store(false, Ordering::SeqCst);
        });
    }));
}

fn window_stop(window: &Arc<WebviewWindow>) {
    for_connection(window.listen("stop-maker-check", move |_| {
        CHECK.fetch_add(1, Ordering::SeqCst);
    }));
}

/// This many that can't be sent, and none answered: the rest can't be either.
const IMPOSSIBLE: u32 = 3;

fn check(window: &WebviewWindow, obd: &Mutex<OBD>, car: &CarReadings, mut before: Before, this: u32) {
    let _pause = PausePolling::new();
    let began = Instant::now();
    let mut survey = Survey::default();
    let mut done = 0;
    let mut problem = None;
    let mut impossible = 0;
    let mut any = false;
    let mut common: BTreeMap<&str, (usize, Value)> = BTreeMap::new();
    let mut aim: Option<AimTest> = None;
    // Other cars' engine computers have other addresses.
    if car.requests.iter().any(|request| request.to == "7E0") {
        let mut obd = obd.lock().unwrap_or_else(|p| p.into_inner());
        if obd.is_connected() {
            aim = Some(obd.test_aim());
        }
    }
    // An adapter that can ask one computer may hear from those that didn't
    // answer the last one.
    if before.reached.as_deref() != Some("alone") && aim.as_ref().is_some_and(|test| test.works && !test.to_everyone) {
        before.tried.clear();
    }
    let (order, first) = left_to_try(car, &before.tried, &answered().0);
    let total = order.len();
    let mut tried = Vec::new();
    let mut lengths: Vec<(usize, usize)> = Vec::new();
    let mut speed = SpeedTest::default();
    // Milliseconds and requests, for those that got an answer and the rest
    let mut waited = [(0u64, 0u64); 2];
    let test_speed = |speed: &mut SpeedTest, lengths: &[(usize, usize)]| {
        let found: Vec<_> = lengths.iter().map(|&(index, length)| (&car.requests[index], length)).collect();
        let mut obd = obd.lock().unwrap_or_else(|p| p.into_inner());
        if obd.is_connected() {
            speed.run(&mut obd, &found);
        }
    };
    for (place, index) in order.into_iter().enumerate() {
        if CHECK.load(Ordering::SeqCst) != this {
            break;
        }
        if place == first {
            survey.next_part();
            test_speed(&mut speed, &lengths);
        }
        let request = &car.requests[index];
        let ((reply, raw), preferences) = {
            let mut obd = obd.lock().unwrap_or_else(|p| p.into_inner());
            if !obd.is_connected() {
                problem = Some("The connection was lost.");
                break;
            }
            if let Some(knock) = survey.knock(request) {
                let reply = obd.ask_computer(&knock);
                survey.knocked(request, &reply);
            }
            if survey.skips(request) {
                done += 1;
                if survey.reaches(request) {
                    tried.push(request.key());
                }
                continue;
            }
            let asked = Instant::now();
            let reply = obd.ask_computer_raw(request);
            let (time, count) = &mut waited[usize::from(!matches!(reply.0, Reply::Data(_)))];
            *time += asked.elapsed().as_millis() as u64;
            *count += 1;
            (reply, obd.unit_preferences())
        };
        done += 1;
        survey.heard(request, &reply, &raw);
        if survey.reaches(request) {
            tried.push(request.key());
        }
        let mut answers = Vec::new();
        let mut shared = Vec::new();
        match &reply {
            Reply::Data(data) => {
                any = true;
                // The shortcuts being tried out are for ordinary requests.
                if request.tp20().is_none() {
                    lengths.push((index, data.len()));
                }
                answers.extend(
                    car.filled_by(index)
                        .map(|r| (r, r.decode(data, preferences)))
                        // Blocks have places that aren't used, and texts
                        // can be empty.
                        .filter(|(r, value)| !(r.in_block || r.text.is_some()) || value.is_some())
                        .map(|(r, value)| Answer { id: &r.id, value }),
                );
                for (id, place, value) in common::values(car, index, data, preferences) {
                    if common.get(id).is_none_or(|(best, _)| place < *best) {
                        common.insert(id, (place, value.clone()));
                        shared.retain(|one: &Answer| one.id != id);
                        shared.push(Answer { id, value: Some(value) });
                    }
                }
            }
            Reply::Refused | Reply::Silent | Reply::OutOfReach => {}
            // The adapter may manage some addresses and not others.
            Reply::Impossible => {
                impossible += 1;
                if any || impossible < IMPOSSIBLE {
                    continue;
                }
                problem = Some("This car or adapter can't do this. It needs a car that uses CAN, and an adapter that can talk to one computer at a time.");
                break;
            }
        }
        let said = chatter::said(car, index, &reply);
        let _ = window.emit("maker-check", Progress { done, total, first, answers, common: shared, said, ..Default::default() });
    }
    let stopped = done < total;
    if !stopped {
        test_speed(&mut speed, &lengths);
    }
    let computers = Some(survey.computers());
    logs::save_maker_check(&serde_json::json!({
        "car": { "make": car.make, "model": car.model, "year": car.year },
        "done": done,
        "total": total,
        "problem": problem,
        "computers": computers,
        "aim": aim,
        "first": first,
        "seconds": began.elapsed().as_secs(),
        "average_ms": waited.map(|(time, count)| time.checked_div(count)),
        "speed": speed,
        "asked": survey.asked(),
    }));
    let reached = aim.map(|test| match (test.works, test.to_everyone) {
        (false, _) => "no",
        (true, true) => "everyone",
        (true, false) => "alone",
    });
    let _ = window.emit(
        "maker-check",
        Progress { done, total, first, finished: true, stopped, problem, computers, reached, tried, ..Default::default() },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_what_every_car_shares_first() {
        for (make, model, year) in [("Buick", "Encore", 2018), ("Volkswagen", "Passat", 2013), ("Hyundai", "Elantra", 2018)] {
            let car = maker::find(make, model, Some(year)).unwrap().unwrap();
            let (order, first) = left_to_try(&car, &HashSet::new(), &HashSet::new());
            assert_eq!(order.len(), car.requests.len(), "nothing is left out");
            assert!(first > 0 && first * 2 < order.len(), "{make} {first} of {}", order.len());
            let fills = |index: usize| car.common.values().flatten().any(|one| car.readings[one.reading].request == index);
            assert!(order.iter().enumerate().all(|(place, &index)| fills(index) == (place < first)));
        }
    }

    #[test]
    fn the_next_check_leaves_out_what_did_not_answer() {
        let car = maker::find("Buick", "Encore", Some(2018)).unwrap().unwrap();
        let (order, _) = car.to_try();
        // Stopped after ten, of which one had answered.
        let tried: HashSet<String> = order[..10].iter().map(|&index| car.requests[index].key()).collect();
        let answered = car.filled_by(order[3]).map(|reading| reading.id.clone()).collect();
        let (left, _) = left_to_try(&car, &tried, &answered);
        assert_eq!(left.len(), order.len() - 9);
        assert!(left.contains(&order[3]) && !left.contains(&order[4]));
    }
}
