//! The readings a Space can show, by name, for callers that can't see the
//! app's picker (the agent tools), and whether a car has them.
//!
//! `readings.json` is made from `frontend/prototype/space/sources.ts`; a test
//! there fails when the two differ.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, LazyLock};

use serde::Deserialize;

use crate::common;
use crate::maker::CarReadings;
use crate::polling::SupportedPids;

#[derive(Debug, Clone, Deserialize)]
pub struct ReadingInfo {
    pub id: String,
    pub name: String,
    pub technical: String,
    /// "number" or "status"
    pub kind: String,
    /// The standard unit, which a gauge's `min` and `max` are in.
    pub unit: String,
    pub category: String,
    /// "adapter" or "vehicle"
    pub needs: String,
    pub derived: bool,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub states: Option<BTreeMap<String, String>>,
}

static READINGS: LazyLock<Vec<ReadingInfo>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("readings.json")).expect("readings.json is checked by a test")
});

pub fn all() -> &'static [ReadingInfo] {
    &READINGS
}

pub fn find(id: &str) -> Option<&'static ReadingInfo> {
    READINGS.iter().find(|reading| reading.id == id)
}

/// What is known about the connected car. Empty when nothing is connected.
#[derive(Default, Clone)]
pub struct Car {
    pub connected: bool,
    pub responding: bool,
    /// The demo recording, which has no adapter readings.
    pub demo: bool,
    pub pids: SupportedPids,
    /// This car's maker readings, if its make has a list.
    pub maker: Option<Arc<CarReadings>>,
    /// The maker readings it answered when it was checked.
    pub answered: HashSet<String>,
}

/// Whether the connected car has a reading. Never guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Yes,
    No,
    Unknown,
}

impl Support {
    pub fn as_str(self) -> &'static str {
        match self {
            Support::Yes => "yes",
            Support::No => "no",
            Support::Unknown => "unknown",
        }
    }
}

impl Car {
    pub fn supports(&self, id: &str) -> Support {
        if !self.connected {
            return Support::Unknown;
        }
        if common::find(id).is_some_and(|one| one.pid().is_none_or(|pid| self.pid(pid) == Support::No)) {
            let Some(car) = &self.maker else { return Support::Unknown };
            return match common::candidates(car, &self.answered, id).is_empty() {
                true => Support::No,
                false if self.answered.is_empty() => Support::Unknown,
                false => Support::Yes,
            };
        }
        if id.starts_with("mfr.") {
            return match &self.maker {
                _ if self.answered.contains(id) => Support::Yes,
                Some(car) if !car.readings.iter().any(|r| r.id == id) => Support::No,
                _ => Support::Unknown,
            };
        }
        match id {
            "adapter.connection" => Support::Yes,
            "adapter.voltage" if self.demo => Support::No,
            "adapter.voltage" => Support::Yes,
            // Worked out from engine speed.
            "vehicle.engine_running" => self.pid(0x0C),
            _ => match id.strip_prefix("obd.01.") {
                Some(pid) => u8::from_str_radix(pid, 16).map_or(Support::Unknown, |pid| self.pid(pid)),
                None => Support::Unknown,
            },
        }
    }

    fn pid(&self, pid: u8) -> Support {
        match self.pids.reported(pid) {
            Some(true) => Support::Yes,
            Some(false) => Support::No,
            None => Support::Unknown,
        }
    }

    /// A reading's name, if it is one OBDium can show on this car.
    pub fn name_of(&self, id: &str) -> Option<&str> {
        if let Some(reading) = find(id) {
            return Some(&reading.name);
        }
        let car = self.maker.as_ref()?;
        car.readings.iter().find(|r| r.id == id).map(|r| r.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::source_id::{SourceId, SourceKind};

    #[test]
    fn every_reading_can_go_in_a_space_and_be_read() {
        assert!(all().len() > 80);
        for reading in all() {
            let kind = SourceId::parse(&reading.id).expect(&reading.id).kind();
            let expected = match reading.kind.as_str() {
                "status" => SourceKind::Status,
                _ => SourceKind::Number,
            };
            assert_eq!(kind, expected, "{}", reading.id);
            let worked_out = ["adapter.connection", "vehicle.engine_running"];
            assert!(
                crate::sources::source(&reading.id).is_some()
                    || common::find(&reading.id).is_some()
                    || worked_out.contains(&reading.id.as_str()),
                "{}",
                reading.id
            );
        }
    }

    #[test]
    fn support_is_unknown_until_the_car_says() {
        assert_eq!(Car::default().supports("obd.01.0C"), Support::Unknown);
        let mut pids = SupportedPids::default();
        // 0C and nothing else up to 20.
        pids.record(0x00, 1 << (32 - 0x0C));
        let car = Car { connected: true, responding: true, pids, ..Default::default() };
        assert_eq!(car.supports("obd.01.0C"), Support::Yes);
        assert_eq!(car.supports("vehicle.engine_running"), Support::Yes);
        assert_eq!(car.supports("obd.01.05"), Support::No);
        assert_eq!(car.supports("obd.01.42"), Support::Unknown);
        assert_eq!(car.supports("adapter.voltage"), Support::Yes);
        assert_eq!(Car { demo: true, ..car }.supports("adapter.voltage"), Support::No);
    }
}
