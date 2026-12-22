//! Car check: the few readings that say how a car is doing, read once, for a
//! page that shows them together. Mileage, battery, temperatures, tires, oil
//! and the faults its other computers have stored.
//!
//! Only reads. Everything it asks is something another page asks too; this
//! only picks the short list, so nobody has to open each page. Values are
//! sent in standard units (km, °C, kPa): the window converts them, and can
//! compare them with the last check whatever units were chosen then.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::common::{self, candidates};
use crate::computers::Reply;
use crate::maker::{CarReadings, Confidence};
use crate::obd::OBD;
use crate::scalar::{Unit, UnitPreferences};
use crate::sources::source;
use crate::space::readings;
use crate::survey::Survey;

const ENGINE_SPEED: &str = "obd.01.0C";
const ODOMETER: &str = "obd.01.A6";

/// Standard readings, which most cars since about 2008 have some of.
const STANDARD: &[&str] = &[
    ENGINE_SPEED, ODOMETER, "obd.01.42", "obd.01.05", "obd.01.5C", "obd.01.31", "obd.01.21", "obd.01.B2",
];

/// Those only the maker's own requests give. A standard reading above that
/// the car doesn't have is looked for this way too.
const MAKERS: &[&str] = &[
    "obd.01.5C", "obd.01.B2",
    "car.transmission_temperature",
    "car.tire_pressure_fl", "car.tire_pressure_fr", "car.tire_pressure_rl", "car.tire_pressure_rr",
    "car.oil_life", "car.oil_distance", "car.distance_to_service", "car.days_to_service",
    "car.aux_battery_soh", "car.dpf_soot_load", "car.def_level",
];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Found {
    pub id: &'static str,
    pub name: String,
    pub value: f32,
    pub unit: String,
}

/// The mileage one computer keeps.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Odometer {
    /// The computer's address, or None for the standard reading
    pub computer: Option<String>,
    pub km: f32,
    /// Known for this model. Otherwise it was worked out on another, and may
    /// be read wrong here: no reason to doubt the car.
    pub sure: bool,
}

/// What one of the car's computers has stored.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Faults {
    pub computer: String,
    /// One line each. Empty when it has none.
    pub faults: Vec<String>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CarCheck {
    /// None when the car doesn't say
    pub check_engine_light: Option<bool>,
    pub values: Vec<Found>,
    pub odometers: Vec<Odometer>,
    pub faults: Vec<Faults>,
    /// Ended before everything was asked
    pub stopped: bool,
}

/// The requests that fill one reading, best first.
fn requests_for(car: &CarReadings, answered: &HashSet<String>, id: &str) -> Vec<usize> {
    let mut found = candidates(car, answered, id);
    if found.is_empty() {
        // A check that was stopped, or found nothing for it.
        found = candidates(car, &HashSet::new(), id);
    }
    let mut requests: Vec<usize> = Vec::new();
    for one in found {
        let request = car.readings[one.reading].request;
        if !requests.contains(&request) {
            requests.push(request);
        }
    }
    requests
}

/// The requests for the faults of each computer: those the car answered when
/// its maker readings were checked, or every one it could have.
fn fault_requests(car: &CarReadings, answered: &HashSet<String>) -> Vec<usize> {
    let all = || car.readings.iter().filter(|reading| reading.system == "Faults");
    let known: Vec<usize> = all().filter(|reading| answered.contains(&reading.id)).map(|reading| reading.request).collect();
    if known.is_empty() { all().map(|reading| reading.request).collect() } else { known }
}

/// Asks the car. `with` lends the connection for one request at a time, and
/// gives None once it's gone or the check was stopped. `car`: its maker
/// readings, where they are known.
pub fn run(
    car: Option<&CarReadings>,
    answered: &HashSet<String>,
    mut with: impl FnMut(&mut dyn FnMut(&mut OBD)) -> bool,
    mut progress: impl FnMut(usize, usize),
) -> CarCheck {
    let mut check = CarCheck::default();
    let units = UnitPreferences::default();

    let faults = car.map(|car| fault_requests(car, answered)).unwrap_or_default();
    let mut done = 0;
    let total = 1 + STANDARD.len() + car.map_or(0, |_| MAKERS.len() + 1) + faults.len();
    let mut step = |done: &mut usize| {
        *done += 1;
        progress(*done, total);
    };

    if !with(&mut |obd| check.check_engine_light = obd.check_engine_light()) {
        return CarCheck { stopped: true, ..check };
    }
    step(&mut done);

    for &id in STANDARD {
        let mut value = None;
        let read = source(id).expect("a test checks that each is listed").read;
        let asked = with(&mut |obd| {
            // Under the same lock, so nothing else is read in these units.
            let chosen = obd.unit_preferences();
            obd.set_unit_preferences(units);
            value = read(obd).into_iter().next().filter(|value| value.unit != Unit::NoData);
            obd.set_unit_preferences(chosen);
        });
        if !asked {
            return CarCheck { stopped: true, ..check };
        }
        if let Some(value) = value {
            if id == ODOMETER {
                check.odometers.push(Odometer { computer: None, km: value.value, sure: true });
            }
            check.values.push(Found { id, name: name(id), value: value.value, unit: value.unit.as_str().into() });
        }
        step(&mut done);
    }

    let Some(car) = car else { return check };
    let mut survey = Survey::default();
    // One reply can fill several readings.
    let mut heard: HashMap<usize, Option<Vec<u8>>> = HashMap::new();
    let mut ask = |index: usize| -> Option<Option<Vec<u8>>> {
        if let Some(data) = heard.get(&index) {
            return Some(data.clone());
        }
        let request = &car.requests[index];
        let mut data = None;
        let asked = with(&mut |obd| {
            if let Some(knock) = survey.knock(request) {
                let reply = obd.ask_computer(&knock);
                survey.knocked(request, &reply);
            }
            if survey.skips(request) {
                return;
            }
            let (reply, raw) = obd.ask_computer_raw(request);
            survey.heard(request, &reply, &raw);
            if let Reply::Data(found) = reply {
                data = Some(found);
            }
        });
        asked.then(|| {
            heard.insert(index, data.clone());
            data
        })
    };
    let value_from = |id: &str, index: usize, data: &[u8]| {
        common::values(car, index, data, units).filter(|(found, ..)| *found == id).min_by_key(|(_, place, _)| *place)
    };

    // Every computer that keeps the mileage, to see whether they agree.
    for index in requests_for(car, answered, ODOMETER) {
        let Some(data) = ask(index) else { return CarCheck { stopped: true, ..check } };
        let Some((_, place, value)) = data.and_then(|data| value_from(ODOMETER, index, &data)) else { continue };
        let reading = &car.readings[car.common[ODOMETER][place].reading];
        let computer = reading.technical.split(' ').next().unwrap_or_default().to_string();
        if check.odometers.iter().any(|one| one.computer.as_ref() == Some(&computer)) {
            continue;
        }
        let sure = matches!(reading.confidence, Confidence::Confirmed | Confidence::OtherYears);
        check.odometers.push(Odometer { computer: Some(computer), km: value.value, sure });
    }
    step(&mut done);

    for &id in MAKERS {
        if !check.values.iter().any(|found| found.id == id) {
            for index in requests_for(car, answered, id) {
                let Some(data) = ask(index) else { return CarCheck { stopped: true, ..check } };
                if let Some((_, _, value)) = data.and_then(|data| value_from(id, index, &data)) {
                    check.values.push(Found { id, name: name(id), value: value.value, unit: value.unit });
                    break;
                }
            }
        }
        step(&mut done);
    }

    for index in faults {
        let Some(data) = ask(index) else { return CarCheck { stopped: true, ..check } };
        let text = data.and_then(|data| {
            let reading = car.filled_by(index).next()?;
            Some((reading, reading.decode(&data, units)?.text?))
        });
        if let Some((reading, text)) = text {
            let computer = reading.technical.split(' ').next().unwrap_or_default().to_string();
            let faults = if text == NONE_STORED { Vec::new() } else { text.lines().map(String::from).collect() };
            check.faults.push(Faults { computer, faults });
        }
        step(&mut done);
    }
    check
}

/// How `idents.rs` says that a computer has no faults.
const NONE_STORED: &str = "None stored";

fn name(id: &str) -> String {
    readings::find(id).expect("a test checks that each is listed").name.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;
    use crate::maker;

    fn check(car: Option<&CarReadings>, obd: &mut OBD, stop_after: usize) -> (CarCheck, Vec<(usize, usize)>) {
        let mut steps = Vec::new();
        let mut left = stop_after;
        let found = run(
            car,
            &HashSet::new(),
            |ask| {
                if left == 0 {
                    return false;
                }
                left -= 1;
                ask(obd);
                true
            },
            |done, total| steps.push((done, total)),
        );
        (found, steps)
    }

    /// The adapter settings that aim at the computers of a Buick Encore.
    fn encore() -> Vec<(&'static str, &'static str)> {
        let mut script: Vec<(&str, &str)> = [
            "ATSH7DF", "ATAR", "ATSH241", "ATCRA641", "ATSH7E0", "ATCRA7E8", "ATSH7E1", "ATCRA7E9", "ATSH7E2", "ATCRA7EA",
        ]
        .map(|line| (line, "OK\r\r"))
        .to_vec();
        script.extend([
            ("ATDPN", "A6\r\r"),
            ("0101", "7E8 06 41 01 82 07 E5 04 \r\r"),
            ("010C", "7E8 04 41 0C 00 00 \r\r"),
            ("0142", "7E8 04 41 42 2F 44 \r\r"),
            ("0105", "7E8 03 41 05 7B \r\r"),
            ("0131", "7E8 04 41 31 00 0C \r\r"),
        ]);
        script
    }

    #[test]
    fn each_is_listed() {
        for id in STANDARD {
            assert!(source(id).is_some(), "{id}");
            assert!(!name(id).is_empty());
        }
        for id in MAKERS {
            assert!(common::find(id).is_some(), "{id}");
        }
    }

    #[test]
    fn reads_the_standard_ones_of_a_car_nobody_knows() {
        let (mut obd, log) = fake_obd(&encore());
        let mut chosen = serde_json::to_value(obd.unit_preferences()).unwrap();
        chosen["temperature"] = "Fahrenheit".into();
        obd.set_unit_preferences(serde_json::from_value(chosen.clone()).unwrap());
        let (found, steps) = check(None, &mut obd, usize::MAX);
        assert_eq!(found.check_engine_light, Some(true));
        assert!(!found.stopped && found.odometers.is_empty() && found.faults.is_empty());
        let values: Vec<_> = found.values.iter().map(|one| (one.id, one.value, one.unit.as_str())).collect();
        assert_eq!(
            values,
            [("obd.01.0C", 0.0, "RPM"), ("obd.01.42", 12.1, "V"), ("obd.01.05", 83.0, "°C"), ("obd.01.31", 12.0, "km")]
        );
        assert_eq!(steps.last(), Some(&(9, 9)));
        // The units people chose are what everything else keeps getting.
        assert_eq!(serde_json::to_value(obd.unit_preferences()).unwrap(), chosen);
        // Reading only: services 01 and the adapter's own commands.
        assert!(log.lock().unwrap().iter().all(|line| line.starts_with("01") || line.starts_with("AT")));
    }

    #[test]
    fn only_ever_reads() {
        for (make, model, year) in [("Buick", "Encore", 2018), ("Volkswagen", "Golf", 2013), ("Toyota", "Camry", 2018)] {
            let car = maker::find(make, model, Some(year)).unwrap().unwrap();
            let none = HashSet::new();
            let mut asked = fault_requests(&car, &none);
            for id in MAKERS.iter().chain([&ODOMETER]) {
                asked.extend(requests_for(&car, &none, id));
            }
            assert!(!asked.is_empty());
            for index in asked {
                let code = &car.requests[index].code;
                assert!(["01", "18", "19", "1A", "21", "22"].contains(&&code[..2]), "{make} {code}");
            }
        }
    }

    #[test]
    fn stops_when_told_and_keeps_what_it_has() {
        let car = maker::find("Buick", "Encore", Some(2018)).unwrap().unwrap();
        let (mut obd, _) = fake_obd(&encore());
        let (found, _) = check(Some(&car), &mut obd, 4);
        assert!(found.stopped);
        assert_eq!(found.check_engine_light, Some(true));
        assert_eq!(found.values.len(), 2);
    }

    #[test]
    fn asks_a_known_car_its_makers_way_too() {
        let car = maker::find("Buick", "Encore", Some(2018)).unwrap().unwrap();
        let mut script = encore();
        script.push(("221940", "7EA 04 62 19 40 78 \r\r"));
        let (mut obd, _) = fake_obd(&script);
        let (found, steps) = check(Some(&car), &mut obd, usize::MAX);
        let transmission = found.values.iter().find(|one| one.id == "car.transmission_temperature").unwrap();
        assert_eq!((transmission.value, transmission.unit.as_str()), (80.0, "°C"));
        let (done, total) = *steps.last().unwrap();
        assert_eq!(done, total);
    }
}
