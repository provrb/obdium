//! The readings people look for on any car, whatever its maker calls them:
//! "Transmission temperature", "Gear", "Front left tire pressure". A Space or
//! an alert that names one works on every car that has it.
//!
//! Which of a car's maker readings can fill each is in the database (`match`
//! in `data/import_maker_readings.py`). Here the first that gives a sensible
//! value is found, and turned into the same unit and words for every maker.
//!
//! Some have a standard request too, like the oil temperature. Those keep
//! their standard id, and the maker's is only used on cars without it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;

use crate::maker::{CarReadings, Reading, Value};
use crate::polling::{Pace, Place};
use crate::scalar::{Scalar, Unit, UnitPreferences};
use crate::sources::Demand;
use crate::space::readings::{self, ReadingInfo};

pub struct Common {
    pub id: &'static str,
    pub pace: Pace,
    decimals: usize,
    /// What the real thing can be, in the reading's unit. Anything else is a
    /// car's way of saying it has no value, or the wrong way to work it out.
    possible: (f64, f64),
    /// A first 0 is a sensor that is asleep or not there.
    zero_is_none: bool,
}

macro_rules! commons {
    ($($id:literal $pace:ident $decimals:literal $low:literal..$high:literal $($zero:ident)?;)*) => {
        &[$(Common {
            id: $id,
            pace: Pace::$pace,
            decimals: $decimals,
            possible: ($low as f64, $high as f64),
            zero_is_none: commons!(@ $($zero)?),
        }),*]
    };
    (@ zero_is_none) => { true };
    (@) => { false };
}

/// Their names, units and words are in `space/readings.json`.
#[rustfmt::skip]
pub const COMMON: &[Common] = commons![
    "obd.01.5C" Slow 0 -39..200;
    "obd.01.A6" Rare 0 1..3_000_000;
    "obd.01.2F" Rare 1 0..100;
    "obd.01.46" Slow 0 -39..84;
    "obd.01.5B" Slow 1 0..100;
    "obd.01.B2" Rare 1 1..110;
    "car.transmission_temperature" Slow 0 -39..200;
    "car.oil_pressure" Normal 0 0..1500 zero_is_none;
    "car.gear_lever" Normal 0 0..99;
    "car.gear" Normal 0 0..99;
    "car.input_speed" Normal 0 -12000..12000;
    "car.output_speed" Normal 0 -12000..12000;
    "car.brake_pedal" Normal 0 0..99;
    "car.parking_brake" Normal 0 0..99;
    "car.steering_angle" Normal 0 -900..900;
    "car.knock_retard" Normal 1 -60..60;
    "car.cabin_temperature" Slow 0 -39..84;
    "car.tire_pressure_fl" Rare 0 0..1500 zero_is_none;
    "car.tire_pressure_fr" Rare 0 0..1500 zero_is_none;
    "car.tire_pressure_rl" Rare 0 0..1500 zero_is_none;
    "car.tire_pressure_rr" Rare 0 0..1500 zero_is_none;
    "car.tire_temperature_fl" Rare 0 -39..150;
    "car.tire_temperature_fr" Rare 0 -39..150;
    "car.tire_temperature_rl" Rare 0 -39..150;
    "car.tire_temperature_rr" Rare 0 -39..150;
    "car.wheel_speed_fl" Normal 0 0..400;
    "car.wheel_speed_fr" Normal 0 0..400;
    "car.wheel_speed_rl" Normal 0 0..400;
    "car.wheel_speed_rr" Normal 0 0..400;
    "car.hybrid_battery_voltage" Normal 1 1..1200;
    "car.hybrid_battery_current" Normal 1 -2000..2000;
    "car.hybrid_battery_temperature" Slow 0 -39..120;
    "car.lateral_g" Normal 2 -5..5;
    "car.longitudinal_g" Normal 2 -5..5;
    "car.yaw_rate" Normal 1 -300..300;
    "car.cell_voltage_min" Slow 3 1..6;
    "car.cell_voltage_max" Slow 3 1..6;
    "car.cell_voltage_avg" Slow 3 1..6;
    "car.crashes_front" Rare 0 0..255;
    "car.crashes_rear" Rare 0 0..255;
    "car.crashes_driver" Rare 0 0..255;
    "car.crashes_passenger" Rare 0 0..255;
    "car.rollovers" Rare 0 0..255;
    "car.launch_count" Rare 0 0..1_000_000;
    "car.seatbelt_driver" Normal 0 0..1;
    "car.seatbelt_passenger" Normal 0 0..1;
    "car.seatbelt_rear_left" Normal 0 0..1;
    "car.seatbelt_rear_right" Normal 0 0..1;
    "car.seatbelt_rear_centre" Normal 0 0..1;
    "car.door_driver" Normal 0 0..1;
    "car.door_passenger" Normal 0 0..1;
    "car.door_rear_left" Normal 0 0..1;
    "car.door_rear_right" Normal 0 0..1;
    "car.high_beam" Normal 0 0..1;
    "car.defog" Normal 0 0..1;
    "car.cruise_set_speed" Normal 0 0..400;
    "car.oil_distance" Rare 0 0..100_000;
    "car.distance_to_service" Rare 0 0..100_000;
    "car.oil_life" Rare 0 0..100;
    "car.days_to_service" Rare 0 0..3650;
    "car.ac" Normal 0 0..1;
    "car.cruise_on" Normal 0 0..1;
    "car.turn_left" Normal 0 0..1;
    "car.turn_right" Normal 0 0..1;
    "car.hazards" Normal 0 0..1;
    "car.brake_lights" Normal 0 0..1;
    "car.fog_rear" Normal 0 0..1;
    "car.low_beam" Normal 0 0..1;
    "car.dpf_regen_distance" Rare 0 0..100_000;
    "car.dpf_soot_load" Slow 1 0..100;
    "car.dpf_soot_level" Slow 0 0..100;
    "car.def_level" Slow 0 0..100;
    "car.drive_motor_temperature" Slow 0 -39..200;
    "car.inverter_temperature" Slow 0 -39..200;
    "car.awd_duty" Normal 0 0..100;
    "car.trunk" Normal 0 0..1;
    "car.hood" Normal 0 0..1;
    "car.rear_window" Normal 0 0..1;
    "car.hill_descent" Normal 0 0..1;
    "car.charge_port" Normal 0 0..1;
    "car.egt" Normal 0 -39..1000;
    "car.clutch1_temperature" Slow 0 -39..400;
    "car.clutch2_temperature" Slow 0 -39..400;
    "car.brake_pressure" Normal 0 0..25_000;
    "car.aux_battery_soh" Rare 0 0..100;
    "car.drive_time_total" Rare 0 0..1_000_000;
    "car.ready_on_time" Rare 0 0..1_000_000;
    "car.reverse_lights" Normal 0 0..1;
];

pub fn find(id: &str) -> Option<&'static Common> {
    COMMON.iter().find(|common| common.id == id)
}

/// One of the car's readings that can fill a common one.
#[derive(Clone, Debug)]
pub struct Candidate {
    /// Index into `CarReadings::readings`
    pub reading: usize,
    /// What its values mean, for gears and switches
    pub states: Option<BTreeMap<i64, String>>,
}

impl Common {
    pub fn info(&self) -> &'static ReadingInfo {
        readings::find(self.id).expect("a test checks that each is listed")
    }

    /// The standard request, if there is one.
    pub fn pid(&self) -> Option<u8> {
        u8::from_str_radix(self.id.strip_prefix("obd.01.")?, 16).ok()
    }

    /// The value in this reading's own unit or words, or None when it makes
    /// no sense. `seen`: it had a value before, so a 0 now is a real one.
    pub fn value(
        &self,
        reading: &Reading,
        candidate: &Candidate,
        data: &[u8],
        seen: bool,
        preferences: UnitPreferences,
    ) -> Option<Value> {
        let raw = reading.number(data)?;
        let info = self.info();
        if let Some(words) = &info.states {
            let word = candidate.states.as_ref()?.get(&(raw as i64)).filter(|_| raw.fract() == 0.0)?;
            let (code, word) = words.iter().find(|(_, listed)| *listed == word)?;
            return Some(Value { value: code.parse().ok()?, unit: String::new(), text: Some(word.clone()) });
        }
        // "bar" is the one unit makers use that the app has no setting for.
        let (raw, from) = match reading.unit.as_str() {
            "bar" => (raw * 100.0, "kPa"),
            unit => (raw, unit),
        };
        let (standard, unit) = match (Unit::from_str(from), Unit::from_str(&info.unit)) {
            (Ok(from), Ok(to)) => (Scalar::new(raw as f32, from, None).convert(to)?.value as f64, Some(to)),
            _ if from == info.unit => (raw, None),
            _ => return None,
        };
        let (low, high) = self.possible;
        if !(low..=high).contains(&standard) || (self.zero_is_none && !seen && standard == 0.0) {
            return None;
        }
        // Angles share a unit type with temperatures: leave them be.
        let (value, shown) = match unit.filter(|unit| *unit != Unit::Degrees) {
            Some(unit) => {
                let scalar = Scalar::new(standard as f32, unit, Some(preferences));
                (scalar.value as f64, scalar.unit.as_str().to_string())
            }
            None => (standard, info.unit.clone()),
        };
        // 1 psi is 7 kPa, so whole ones would hide most changes.
        let decimals = if shown == Unit::PSI.as_str() { 1 } else { self.decimals };
        let scale = 10f64.powi(decimals as i32);
        Some(Value { value: ((value * scale).round() / scale) as f32, unit: shown, text: None })
    }
}

/// Every reading of the car that may fill `id`, best first. After a check,
/// only those the car answered.
pub fn candidates<'a>(car: &'a CarReadings, answered: &HashSet<String>, id: &str) -> Vec<&'a Candidate> {
    let all = car.common.get(id).map(Vec::as_slice).unwrap_or_default();
    all.iter()
        .filter(|one| answered.is_empty() || answered.contains(&car.readings[one.reading].id))
        .collect()
}

/// The common readings one reply gives a value for, and how good a choice
/// each is: 0 is the best.
pub fn values<'a>(
    car: &'a CarReadings,
    request: usize,
    data: &'a [u8],
    preferences: UnitPreferences,
) -> impl Iterator<Item = (&'static str, usize, Value)> + 'a {
    car.common.iter().flat_map(move |(id, found)| {
        found.iter().enumerate().filter_map(move |(place, one)| {
            let reading = car.readings.get(one.reading).filter(|reading| reading.request == request)?;
            Some((*id, place, find(id)?.value(reading, one, data, false, preferences)?))
        })
    })
}

/// A common reading that is wanted, and what it's read from right now.
#[derive(Clone, Debug)]
pub struct Filling {
    pub id: &'static str,
    pub candidate: Candidate,
    pub place: Place,
    /// How many candidates there are
    of: usize,
}

/// Remembers which candidate each common reading is read from while a
/// connection lasts. One that never gave a value makes way for the next.
#[derive(Default)]
pub struct Finder {
    at: HashMap<&'static str, usize>,
    seen: HashSet<&'static str>,
    /// Goes up when one makes way for another.
    pub version: u32,
}

impl Finder {
    /// What to read for what is on screen. `has_pid`: whether the car may
    /// answer a standard request, which then is the better one.
    pub fn plan(
        &self,
        car: &CarReadings,
        answered: &HashSet<String>,
        demand: &Demand,
        has_pid: impl Fn(u8) -> bool,
    ) -> Vec<Filling> {
        let mut plan = Vec::new();
        for common in COMMON {
            if common.pid().is_some_and(&has_pid) {
                continue;
            }
            let found = candidates(car, answered, common.id);
            // Live data lists those the car is known to have. An open Space
            // is reason enough to try.
            let listed = !answered.is_empty() && !found.is_empty();
            let Some(place) = demand.place(common.id, listed) else { continue };
            let at = self.at.get(common.id).copied().unwrap_or(0);
            if let Some(&candidate) = found.get(at).or(found.first()) {
                plan.push(Filling { id: common.id, candidate: candidate.clone(), place, of: found.len() });
            }
        }
        plan
    }

    pub fn seen(&self, id: &str) -> bool {
        self.seen.contains(id)
    }

    /// Notes whether a reading gave a value. False when there is another to
    /// try first, so saying that there is no data would be too early.
    pub fn heard(&mut self, filling: &Filling, gave: bool) -> bool {
        if gave {
            self.seen.insert(filling.id);
            return true;
        }
        if self.seen.contains(filling.id) || filling.of < 2 {
            return true;
        }
        let at = self.at.entry(filling.id).or_insert(0);
        *at = (*at + 1) % filling.of;
        self.version += 1;
        *at == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maker;
    use crate::space::source_id::SourceId;

    fn car(make: &str, model: &str, year: i32) -> CarReadings {
        maker::find(make, model, Some(year)).unwrap().unwrap()
    }

    fn read(car: &CarReadings, id: &str, code: &str, data: &[u8]) -> Option<(f32, String, Option<String>)> {
        let common = find(id).unwrap();
        let one = candidates(car, &HashSet::new(), id)
            .into_iter()
            .find(|one| car.requests[car.readings[one.reading].request].code == code)
            .unwrap_or_else(|| panic!("{id} isn't read from {code}"));
        common
            .value(&car.readings[one.reading], one, data, false, UnitPreferences::default())
            .map(|value| (value.value, value.unit, value.text))
    }

    #[test]
    fn each_is_listed_and_can_go_in_a_space() {
        for common in COMMON {
            assert!(SourceId::parse(common.id).is_ok(), "{}", common.id);
            assert_eq!(common.info().id, common.id);
            assert_eq!(crate::sources::source(common.id).is_some(), common.pid().is_some(), "{}", common.id);
        }
        let listed = readings::all().iter().filter(|r| r.id.starts_with("car.")).count();
        assert_eq!(listed, COMMON.iter().filter(|c| c.pid().is_none()).count());
    }

    /// Every car there is: each match has a unit that converts and words that
    /// are known, and there is something to show for nearly all of them.
    #[test]
    fn every_match_can_be_shown() {
        let (mut models, mut without) = (0, 0);
        for entry in maker::cars().unwrap() {
            for model in &entry.models {
                let car = maker::find(&entry.make, model, None).unwrap().unwrap();
                models += 1;
                without += usize::from(car.common.is_empty());
                for (id, found) in &car.common {
                    let info = find(id).unwrap_or_else(|| panic!("{id} isn't known")).info();
                    for one in found {
                        let reading = &car.readings[one.reading];
                        assert_ne!(reading.confidence, maker::Confidence::Unconfirmed);
                        match &info.states {
                            Some(words) => {
                                for word in one.states.as_ref().unwrap().values() {
                                    assert!(words.values().any(|listed| listed == word), "{id}: {word}");
                                }
                            }
                            None => {
                                let from = if reading.unit == "bar" { "kPa" } else { &reading.unit };
                                let converts = match (Unit::from_str(from), Unit::from_str(&info.unit)) {
                                    (Ok(from), Ok(to)) => Scalar::new(1.0, from, None).convert(to).is_some(),
                                    _ => from == info.unit,
                                };
                                assert!(converts, "{id}: {} to {}", reading.unit, info.unit);
                            }
                        }
                    }
                }
            }
        }
        println!("{} of {models} models have some", models - without);
        assert!(without * 20 < models, "{without} of {models} have none");
    }

    #[test]
    fn every_maker_ends_up_in_the_same_unit() {
        let encore = car("Buick", "Encore", 2018);
        let camry = car("Toyota", "Camry", 2018);
        let ford = car("Ford", "F-150", 2018);
        let (warm, unit, _) = read(&encore, "car.transmission_temperature", "221940", &[0x7D]).unwrap();
        assert_eq!((warm, unit.as_str()), (85.0, "°C"));
        for (car, code, data) in [(&encore, "225005", vec![0x0E, 0x60]), (&ford, "222813", vec![0x02, 0x80])] {
            let (value, unit, _) = read(car, "car.tire_pressure_fl", code, &data).unwrap();
            assert_eq!(unit, "kPa", "{code}");
            assert!((200.0..260.0).contains(&value), "{code}: {value}");
        }
        assert!(candidates(&camry, &HashSet::new(), "car.tire_pressure_fl")
            .iter()
            .any(|one| camry.readings[one.reading].unit == "bar"));
    }

    #[test]
    fn gears_say_the_same_words_on_every_car() {
        let said = |car: &CarReadings, id, code, data: &[u8]| read(car, id, code, data).and_then(|(.., text)| text);
        let encore = car("Buick", "Encore", 2018);
        assert_eq!(said(&encore, "car.gear_lever", "221B30", &[2]).as_deref(), Some("Park"));
        assert_eq!(said(&encore, "car.gear_lever", "221B30", &[6]).as_deref(), Some("Drive"));
        assert_eq!(said(&encore, "car.gear", "221B30", &[6]).as_deref(), Some("3rd"));
        assert_eq!(said(&encore, "car.gear", "22199A", &[1]).as_deref(), Some("1st, or not driving"));
        // Nobody knows what this stands for, so it isn't shown.
        assert_eq!(said(&encore, "car.gear", "221B30", &[255]), None);
        let ford = car("Ford", "F-150", 2018);
        assert_eq!(said(&ford, "car.gear_lever", "221E23", &[70]).as_deref(), Some("Park"));
    }

    #[test]
    fn a_value_that_makes_no_sense_is_none() {
        let encore = car("Buick", "Encore", 2018);
        assert_eq!(read(&encore, "car.oil_pressure", "22115C", &[0]), None);
        assert_eq!(read(&encore, "car.oil_pressure", "222345", &[0, 0]), None);
        assert_eq!(read(&encore, "car.transmission_temperature", "221940", &[0]), None);
    }

    #[test]
    fn one_that_gives_nothing_makes_way_for_the_next() {
        let encore = car("Buick", "Encore", 2018);
        let demand: Demand = serde_json::from_str(r#"{"all":false,"sources":["car.oil_pressure"]}"#).unwrap();
        let none = HashSet::new();
        let mut finder = Finder::default();
        let count = candidates(&encore, &none, "car.oil_pressure").len();
        assert!(count >= 3);
        let mut tried = HashSet::new();
        for nth in 1..=count {
            let plan = finder.plan(&encore, &none, &demand, |_| true);
            assert_eq!(plan.len(), 1);
            tried.insert(plan[0].candidate.reading);
            // Only once all were tried is there no data.
            assert_eq!(finder.heard(&plan[0], false), nth == count);
        }
        assert_eq!(tried.len(), count);
        // One that gave a value stays, also when it misses a beat.
        let plan = finder.plan(&encore, &none, &demand, |_| true);
        assert!(finder.heard(&plan[0], true) && finder.heard(&plan[0], false));
        let version = finder.version;
        assert_eq!(finder.plan(&encore, &none, &demand, |_| true)[0].candidate.reading, plan[0].candidate.reading);
        assert_eq!(finder.version, version);
    }

    #[test]
    fn a_check_leaves_only_what_the_car_answered() {
        let encore = car("Buick", "Encore", 2018);
        let all = candidates(&encore, &HashSet::new(), "car.gear");
        let last = encore.readings[all.last().unwrap().reading].id.clone();
        let answered = HashSet::from([last]);
        assert_eq!(candidates(&encore, &answered, "car.gear").len(), 1);
        assert!(candidates(&encore, &answered, "car.gear_lever").is_empty());
        // Live data lists it without being asked, once it's known to be there.
        let ids = |answered: &HashSet<String>| -> Vec<_> {
            Finder::default().plan(&encore, answered, &Demand::default(), |_| true).iter().map(|f| f.id).collect()
        };
        assert_eq!(ids(&answered), ["car.gear"]);
        assert!(ids(&HashSet::new()).is_empty());
    }

    #[test]
    fn the_standard_request_comes_first() {
        let encore = car("Buick", "Encore", 2018);
        let demand: Demand = serde_json::from_str(r#"{"all":false,"sources":["obd.01.5C"]}"#).unwrap();
        let plan = |has| Finder::default().plan(&encore, &HashSet::new(), &demand, |_| has).len();
        assert_eq!((plan(true), plan(false)), (0, 1));
    }
}
