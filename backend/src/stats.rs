//! Live readings: the one thread that asks the car for them.
//!
//! What can be asked for is in `obdium::sources`, and what goes next is
//! decided by `obdium::polling`.

use obdium::common::{self, Filling, Finder};
use obdium::computers::Reply;
use obdium::diagnostics::fuel_system_status;
use obdium::equation::only_reads;
use obdium::polling::{Next, Scheduler, SupportedPids};
use obdium::scalar::{Scalar, Unit};
use obdium::sources::{plan, source, Boost, Demand, BOOST_CARD, CUSTOM, MANIFOLD_PRESSURE};
use obdium::{Command, OBD, PAUSE_OBD_COUNT};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::{
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use tauri::{Emitter, Listener, WebviewWindow};

use crate::bridge::{maker, recordings, CUSTOM_PIDS_TRACKED};

#[derive(Serialize, Clone)]
struct Card {
    /// The id of what fills it, so the window can ask for it
    source: String,
    name: String,
    unit: String,
    value: f32,
    /// For readings that are words, like the selected gear
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

/// How many decimal places a reading in `unit` is worth showing. Enough to
/// keep what the PID can resolve (control module voltage, O2 sensor voltage,
/// lambda, fuel trims), without long tails from unit conversion.
fn display_decimals(unit: Unit) -> i32 {
    match unit {
        Unit::Ratio | Unit::KilogramsPerSecond => 3,
        Unit::Volts
        | Unit::GramsPerSecond
        | Unit::Milliampere
        | Unit::GallonsPerHour
        | Unit::Unknown => 2,
        Unit::Percent
        | Unit::Degrees
        | Unit::LitresPerHour
        | Unit::MiligramsPerStroke
        | Unit::PSI
        | Unit::Hours => 1,
        _ => 0,
    }
}

fn round_for_display(source: &str, value: f32, unit: Unit) -> f32 {
    // The unit doesn't say how fine someone's own equation is.
    let least = if source.starts_with(CUSTOM) { 2 } else { 0 };
    let scale = 10f32.powi(display_decimals(unit).max(least));
    (value * scale).round() / scale
}

/// Shows a reading, and adds it to the recording if there is one.
fn send(window: &WebviewWindow, card: Card) {
    let value = (!card.unit.eq_ignore_ascii_case(Unit::NoData.as_str())).then_some(card.value);
    recordings::reading(window, &card.source, &card.name, &card.unit, value, card.text.as_deref());
    let _ = window.emit("update-card", card);
}

fn update_card(window: &WebviewWindow, source: &str, name: &str, scalar: Scalar) {
    let card = Card {
        source: source.to_string(),
        name: name.to_string(),
        unit: scalar.unit.as_str().to_uppercase(),
        value: round_for_display(source, scalar.value, scalar.unit),
        text: (source == "obd.01.03" && scalar.unit != Unit::NoData)
            .then(|| fuel_system_status(scalar.value as u8).map(str::to_string))
            .flatten(),
    };

    send(window, card);
}

/// Locks the connection, even if a thread panicked while holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the window last asked for. Live data, until it has said.
static DEMAND: Mutex<Option<Demand>> = Mutex::new(None);

pub fn listen_demand(window: &WebviewWindow) {
    window.listen("demand", |event| {
        match serde_json::from_str::<Demand>(event.payload()) {
            Ok(demand) => *lock(&DEMAND) = Some(demand),
            Err(err) => println!("ignored a demand: {err}"),
        }
    });
}

fn read_custom(obd: &mut OBD, name: &str) -> Scalar {
    let Some(pid) = lock(&CUSTOM_PIDS_TRACKED).get(name).cloned() else {
        return Scalar::no_data();
    };
    if !only_reads(&pid.command) {
        return Scalar::no_data();
    }
    let response = obd.query(Command::new_arb(&pid.command));
    obd.calculate_dynamic_equation(&pid.equation, &pid.unit, &response)
}

/// Asks for one maker request and fills every card it has the answer to.
/// Whether the car answered it.
///
/// `filling`: the readings every car shares that this car's make fills.
fn read_maker(
    window: &WebviewWindow,
    obd: &Mutex<OBD>,
    car: &obdium::maker::CarReadings,
    id: &str,
    filling: &[Filling],
    finder: &mut Finder,
) -> bool {
    let Some(index) = car.index_of(id) else { return false };
    let (reply, preferences) = {
        let mut obd = lock(obd);
        (obd.ask_computer(&car.requests[index]), obd.unit_preferences())
    };
    let demand = lock(&DEMAND).clone().unwrap_or_default();
    for reading in car.filled_by(index) {
        if !demand.sources.contains(&reading.id) && !demand.maker.contains(&reading.id) {
            continue;
        }
        let value = match &reply {
            Reply::Data(data) => reading.decode(data, preferences),
            _ => None,
        };
        let card = match value {
            Some(value) => Card {
                source: reading.id.clone(),
                name: reading.name.clone(),
                unit: value.unit,
                value: value.value,
                text: value.text,
            },
            None => Card {
                source: reading.id.clone(),
                name: reading.name.clone(),
                unit: Unit::NoData.as_str().to_string(),
                value: 0.0,
                text: None,
            },
        };
        send(window, card);
    }
    for one in filling {
        let reading = &car.readings[one.candidate.reading];
        let Some(common) = common::find(one.id).filter(|_| reading.request == index) else { continue };
        let value = match &reply {
            Reply::Data(data) => common.value(reading, &one.candidate, data, finder.seen(one.id), preferences),
            _ => None,
        };
        if !finder.heard(one, value.is_some()) {
            continue;
        }
        let (unit, value, text) = match value {
            Some(value) => (value.unit, value.value, value.text),
            None => (Unit::NoData.as_str().to_string(), 0.0, None),
        };
        send(window, Card { source: one.id.to_string(), name: common.info().name.clone(), unit, value, text });
    }
    matches!(reply, Reply::Data(_))
}

/// Asks the car for readings until the connection closes: one thread, one
/// request at a time.
///
/// A plain thread, because serial reads block and would hold up the async
/// runtime's workers.
pub fn start(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    let obd = Arc::clone(obd);
    thread::spawn(move || {
        let mut scheduler = Scheduler::default();
        let mut pids = SupportedPids::default();
        let mut boost = Boost::default();
        let mut was_responding = false;
        let mut units = lock(&obd).unit_preferences();
        let mut planned = None;
        let mut missing = Vec::new();
        let mut filling = Vec::new();
        let mut finder = Finder::default();
        let mut finder_for = 0;
        let mut announce_at = Instant::now();

        loop {
            if PAUSE_OBD_COUNT.load(Ordering::Relaxed) != 0 {
                thread::sleep(Duration::from_millis(20));
                continue;
            }

            let (responding, replaying) = {
                let mut conn = lock(&obd);
                if !conn.is_connected() {
                    break;
                }
                let responding = conn.vehicle_responding();
                if responding && !was_responding {
                    pids = conn.supported_pids();
                    scheduler.restart(Instant::now());
                    boost = Boost::default();
                }
                // Or distances, read now and then, keep their old unit a while.
                if conn.unit_preferences() != units {
                    units = conn.unit_preferences();
                    scheduler.restart(Instant::now());
                }
                (responding, conn.is_replaying())
            };
            was_responding = responding;

            let mut custom: Vec<String> = lock(&CUSTOM_PIDS_TRACKED).keys().cloned().collect();
            custom.sort_unstable();
            let (car, car_version) = maker::current();
            let (answered, answered_version) = maker::answered();
            if finder_for != car_version {
                finder_for = car_version;
                finder = Finder::default();
            }
            let current = (
                lock(&DEMAND).clone().unwrap_or_default(),
                custom,
                responding,
                (car_version, answered_version, finder.version),
            );
            if planned.as_ref() != Some(&current) {
                let (mut wanted, mut lacking) = plan(&current.0, &current.1, responding, &pids);
                // Another make's answer to these means something else, so not
                // before the VIN says it's a GM either. The demo recording has
                // them, and no VIN.
                if !replaying && !car.as_ref().is_some_and(|car| car.is_gm()) {
                    wanted.retain(|one| !one.id.starts_with("mfr.gm."));
                }
                filling.clear();
                if let Some(car) = car.as_ref().filter(|_| responding) {
                    // The demo recording only has standard readings.
                    if !replaying {
                        filling = finder.plan(car, &answered, &current.0, |pid| pids.worth_asking(pid));
                    }
                    wanted.extend(car.plan(&current.0, &filling));
                    lacking.retain(|source| !filling.iter().any(|one| one.id == source.id));
                }
                scheduler.want(&wanted, Instant::now());
                missing = lacking;
                announce_at = Instant::now();
                planned = Some(current);
            }

            // Clear empties the list, so repeat now and then which readings
            // this car doesn't have. It costs no request.
            if Instant::now() >= announce_at {
                for source in &missing {
                    for card in source.cards {
                        update_card(&window, source.id, card, Scalar::no_data());
                    }
                    if let Some(value) = boost.update(source.id, &Scalar::no_data()) {
                        update_card(&window, MANIFOLD_PRESSURE, BOOST_CARD, value);
                    }
                }
                announce_at = Instant::now() + Duration::from_secs(10);
            }

            let id = match scheduler.next(Instant::now()) {
                Next::Ask(id) => id,
                // Short, so a change of page is noticed straight away.
                Next::Wait(wait) => {
                    thread::sleep(wait.min(Duration::from_millis(50)));
                    continue;
                }
                Next::Nothing => {
                    thread::sleep(Duration::from_millis(50));
                    continue;
                }
            };

            let started = Instant::now();
            if let Some(name) = id.strip_prefix(CUSTOM) {
                let value = read_custom(&mut lock(&obd), name);
                scheduler.done(&id, started, value.unit != Unit::NoData);
                update_card(&window, &id, name, value);
            } else if let Some(car) = car.filter(|car| car.index_of(&id).is_some()) {
                let answered = read_maker(&window, &obd, &car, &id, &filling, &mut finder);
                scheduler.done(&id, started, answered);
            } else if let Some(source) = source(&id) {
                let values = (source.read)(&mut lock(&obd));
                let answered = values.iter().any(|value| value.unit != Unit::NoData);
                scheduler.done(&id, started, answered);
                let derived = values.first().and_then(|value| boost.update(&id, value));
                for (card, value) in source.cards.iter().zip(values) {
                    update_card(&window, &id, card, value);
                }
                if let Some(value) = derived {
                    update_card(&window, MANIFOLD_PRESSURE, BOOST_CARD, value);
                }
            }

            // Lets a scan or a terminal command that is waiting get in.
            thread::sleep(Duration::from_millis(2));
        }
        recordings::connection_ended(&window, &obd);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_decimals_a_reading_resolves() {
        assert_eq!(round_for_display("obd.01.0C", 12.6174, Unit::Volts), 12.62);
        assert_eq!(round_for_display("obd.01.0C", 0.455, Unit::Volts), 0.46);
        assert_eq!(round_for_display("obd.01.0C", 0.99731, Unit::Ratio), 0.997);
        assert_eq!(round_for_display("obd.01.0C", -3.125, Unit::Percent), -3.1);
        assert_eq!(round_for_display("obd.01.0C", 823.75, Unit::RPM), 824.0);
    }

    #[test]
    fn whole_units_stay_whole() {
        assert_eq!(round_for_display("obd.01.0C", 88.4, Unit::Celsius), 88.0);
        assert_eq!(round_for_display("obd.01.0C", 101.0, Unit::KiloPascal), 101.0);
    }

    #[test]
    fn your_own_readings_keep_decimals() {
        assert_eq!(round_for_display("custom.Oil", 88.456, Unit::Celsius), 88.46);
        assert_eq!(round_for_display("custom.Oil", 1.0, Unit::KiloPascal), 1.0);
    }
}
