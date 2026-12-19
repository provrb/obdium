//! Every live reading the app knows how to ask for, and which of them to ask
//! for given what is on screen.
//!
//! The window only ever names readings by id. The requests stay in here.

use crate::polling::{Pace, Place, SupportedPids, Wanted};
use crate::scalar::{Scalar, Unit};
use crate::{BankNumber, SensorNumber, Service, OBD};
use serde::Deserialize;

/// One request to the car, and the cards its answer fills.
pub struct Source {
    /// The ids Spaces use: `obd.01.0C` is service 01, PID 0C.
    pub id: &'static str,
    pub pace: Pace,
    /// The names the window knows its values by. Graphs and Spaces match on
    /// them, so they must not change.
    pub cards: &'static [&'static str],
    pub read: fn(&mut OBD) -> Vec<Scalar>,
}

impl Source {
    /// The service 01 PID, which the car can say it doesn't have.
    fn pid(&self) -> Option<u8> {
        u8::from_str_radix(self.id.strip_prefix("obd.01.")?, 16).ok()
    }
}

macro_rules! sources {
    ($($id:literal $pace:ident [$($card:literal),+] $read:expr;)*) => {
        &[$(Source { id: $id, pace: Pace::$pace, cards: &[$($card),+], read: $read }),*]
    };
}

pub const ADAPTER_VOLTAGE: &str = "adapter.voltage";
pub const MANIFOLD_PRESSURE: &str = "obd.01.0B";
const BAROMETRIC_PRESSURE: &str = "obd.01.33";
pub const BOOST_CARD: &str = "Boost Gauge Pressure";
/// What the ids of the user's own PIDs start with.
pub const CUSTOM: &str = "custom.";

/// Everything Live data shows, in the order it is first asked for.
#[rustfmt::skip]
pub const SOURCES: &[Source] = sources![
    "obd.01.0C" Fast ["Engine Speed"] |o| vec![o.rpm()];
    "obd.01.0D" Fast ["Vehicle Speed"] |o| vec![o.vehicle_speed()];
    "obd.01.11" Fast ["Throttle Pos."] |o| vec![o.throttle_position()];
    "obd.01.04" Normal ["Engine Load"] |o| vec![o.engine_load()];
    "obd.01.05" Slow ["Coolant Temp."] |o| vec![o.coolant_temp()];
    "obd.01.42" Normal ["Control Module Voltage"] |o| vec![o.control_module_voltage()];
    "obd.01.0B" Normal ["Intake Manifold Abs. Pressure"] |o| vec![o.intake_manifold_abs_pressure()];
    "obd.01.10" Normal ["MAF Airflow Rate"] |o| vec![o.maf_air_flow_rate()];
    "obd.01.0E" Normal ["Timing Advance"] |o| vec![o.timing_advance()];
    "obd.01.0F" Slow ["Intake Air Temp."] |o| vec![o.intake_air_temp()];
    "obd.01.06" Normal ["Short Term Fuel Trim (Bank 1)"] |o| vec![o.short_term_fuel_trim(&BankNumber::Bank1)];
    "obd.01.07" Normal ["Long Term Fuel Trim (Bank 1)"] |o| vec![o.long_term_fuel_trim(&BankNumber::Bank1)];
    "obd.01.08" Normal ["Short Term Fuel Trim (Bank 2)"] |o| vec![o.short_term_fuel_trim(&BankNumber::Bank2)];
    "obd.01.09" Normal ["Long Term Fuel Trim (Bank 2)"] |o| vec![o.long_term_fuel_trim(&BankNumber::Bank2)];
    "obd.01.74" Normal ["Turbocharger RPM"] |o| vec![o.turbocharger_rpm()];
    "obd.01.0A" Normal ["Fuel Pressure"] |o| vec![o.fuel_pressure()];
    "obd.01.22" Normal ["Fuel Rail Pressure"] |o| vec![o.fuel_rail_pressure()];
    "obd.01.23" Normal ["Fuel Rail Gauge Pressure"] |o| vec![o.fuel_rail_guage_pressure()];
    "obd.01.9D" Normal ["Engine Fuel Rate"] |o| vec![o.engine_fuel_rate()];
    "obd.01.A2" Normal ["Cylinder Fuel Rate"] |o| vec![o.cylinder_fuel_rate()];
    "obd.01.5D" Normal ["Fuel Injection Timing"] |o| vec![o.fuel_injection_timing()];
    "obd.01.45" Normal ["Relative Throttle Pos."] |o| vec![o.relative_throttle_pos()];
    "obd.01.47" Normal ["Abs. Throttle Pos. (B)"] |o| vec![o.abs_throttle_position_b()];
    "obd.01.48" Normal ["Abs. Throttle Pos. (C)"] |o| vec![o.abs_throttle_position_c()];
    "obd.01.49" Normal ["Accelerator Pedal Pos. (D)"] |o| vec![o.acc_pedal_position_d()];
    "obd.01.4A" Normal ["Accelerator Pedal Pos. (E)"] |o| vec![o.acc_pedal_position_e()];
    "obd.01.4B" Normal ["Accelerator Pedal Pos. (F)"] |o| vec![o.acc_pedal_position_f()];
    "obd.01.61" Normal ["Drivers Demand Engine Torque"] |o| vec![o.drivers_demand_engine_torque()];
    "obd.01.62" Normal ["Actual Engine Torque"] |o| vec![o.actual_engine_torque()];
    "obd.01.2C" Normal ["Commanded EGR"] |o| vec![o.commanded_egr()];
    "obd.01.2D" Normal ["EGR Error"] |o| vec![o.egr_error()];
    "obd.01.2E" Normal ["Commanded EVAP Purge"] |o| vec![o.commanded_evap_purge()];
    "obd.01.32" Slow ["EVAP System Vapor Pressure"] |o| vec![o.evap_system_vapor_pressure()];
    "obd.01.5C" Slow ["Engine Oil Temp. (Mode 01)"] |o| vec![o.engine_oil_temp(Service::Mode01)];
    "obd.01.67" Slow ["Coolant Temp. (Sensors: A)", "Coolant Temp. (Sensors: B)"] |o| pair(o.coolant_temp_sensors());
    "obd.01.46" Slow ["Ambient Air Temp."] |o| vec![o.ambient_air_temp()];
    "obd.01.3C" Slow ["Catalyst Temp. (Bank 1: Sensor 1)"] |o| vec![o.catalyst_temp(BankNumber::Bank1, SensorNumber::Sensor1)];
    "obd.01.3E" Slow ["Catalyst Temp. (Bank 1: Sensor 2)"] |o| vec![o.catalyst_temp(BankNumber::Bank1, SensorNumber::Sensor2)];
    "obd.01.3D" Slow ["Catalyst Temp. (Bank 2: Sensor 1)"] |o| vec![o.catalyst_temp(BankNumber::Bank2, SensorNumber::Sensor1)];
    "obd.01.3F" Slow ["Catalyst Temp. (Bank 2: Sensor 2)"] |o| vec![o.catalyst_temp(BankNumber::Bank2, SensorNumber::Sensor2)];
    "obd.01.33" Rare ["Absolute Barometric Pressure"] |o| vec![o.abs_barometric_pressure()];
    "obd.01.1F" Slow ["Engine Runtime (Session)"] |o| vec![o.engine_runtime()];
    "obd.01.14" Normal ["O2 Sensor (1) Voltage (1)", "O2 Sensor (1) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor1));
    "obd.01.15" Normal ["O2 Sensor (2) Voltage (1)", "O2 Sensor (2) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor2));
    "obd.01.16" Normal ["O2 Sensor (3) Voltage (1)", "O2 Sensor (3) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor3));
    "obd.01.17" Normal ["O2 Sensor (4) Voltage (1)", "O2 Sensor (4) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor4));
    "obd.01.18" Normal ["O2 Sensor (5) Voltage (1)", "O2 Sensor (5) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor5));
    "obd.01.19" Normal ["O2 Sensor (6) Voltage (1)", "O2 Sensor (6) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor6));
    "obd.01.1A" Normal ["O2 Sensor (7) Voltage (1)", "O2 Sensor (7) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor7));
    "obd.01.1B" Normal ["O2 Sensor (8) Voltage (1)", "O2 Sensor (8) STFT"] |o| pair(o.read_oxygen_sensor(&SensorNumber::Sensor8));
    "obd.01.24" Normal ["O2 Sensor (1) Lambda", "O2 Sensor (1) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor1));
    "obd.01.25" Normal ["O2 Sensor (2) Lambda", "O2 Sensor (2) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor2));
    "obd.01.26" Normal ["O2 Sensor (3) Lambda", "O2 Sensor (3) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor3));
    "obd.01.27" Normal ["O2 Sensor (4) Lambda", "O2 Sensor (4) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor4));
    "obd.01.28" Normal ["O2 Sensor (5) Lambda", "O2 Sensor (5) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor5));
    "obd.01.29" Normal ["O2 Sensor (6) Lambda", "O2 Sensor (6) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor6));
    "obd.01.2A" Normal ["O2 Sensor (7) Lambda", "O2 Sensor (7) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor7));
    "obd.01.2B" Normal ["O2 Sensor (8) Lambda", "O2 Sensor (8) Voltage (2)"] |o| pair(o.read_oxygen_sensor_abcd(&SensorNumber::Sensor8));
    "obd.01.2F" Rare ["Fuel Tank Level"] |o| vec![o.fuel_tank_level()];
    "obd.01.64" Rare ["Idle Engine Torque", "Engine Point 1 Torque", "Engine Point 2 Torque", "Engine Point 3 Torque", "Engine Point 4 Torque"] |o| {
        let t = o.engine_percent_torque_data();
        vec![t.0, t.1, t.2, t.3, t.4]
    };
    "obd.01.63" Rare ["Reference Engine Torque"] |o| vec![o.reference_engine_torque()];
    "obd.01.50" Rare ["MAF Maximum Airflow Rate"] |o| vec![o.max_air_flow_rate_from_maf()];
    "obd.01.4F" Rare ["Maximum Lambda", "Maximum O2 Sensor Voltage", "Maximum O2 Sensor Current", "Maximum Intake Abs. Pressure"] |o| {
        let m = o.max_values_for();
        vec![m.0, m.1, m.2, m.3]
    };
    "obd.01.30" Rare ["Warm-Ups Since Codes Cleared"] |o| vec![o.warm_ups_since_codes_cleared()];
    "obd.01.31" Rare ["Dist. Since Codes Cleared"] |o| vec![o.distance_traveled_since_codes_cleared()];
    "obd.01.21" Rare ["Dist. With Check Engine Light"] |o| vec![o.distance_traveled_with_mil()];
    "obd.01.4E" Rare ["Time Since Codes Cleared"] |o| vec![o.time_since_codes_cleared()];
    "obd.01.4D" Rare ["Time With Check Engine Light"] |o| vec![o.time_run_with_mil()];
    "obd.01.A6" Rare ["Odometer"] |o| vec![o.odometer()];
    "obd.01.52" Rare ["Ethanol Fuel Percentage"] |o| vec![o.ethanol_fuel_percentage()];
    "obd.01.34" Normal ["Wideband O2 Sensor (1) Lambda", "Wideband O2 Sensor (1) Current"] |o| pair(o.wideband_sensor(1));
    "obd.01.35" Normal ["Wideband O2 Sensor (2) Lambda", "Wideband O2 Sensor (2) Current"] |o| pair(o.wideband_sensor(2));
    "obd.01.36" Normal ["Wideband O2 Sensor (3) Lambda", "Wideband O2 Sensor (3) Current"] |o| pair(o.wideband_sensor(3));
    "obd.01.37" Normal ["Wideband O2 Sensor (4) Lambda", "Wideband O2 Sensor (4) Current"] |o| pair(o.wideband_sensor(4));
    "obd.01.38" Normal ["Wideband O2 Sensor (5) Lambda", "Wideband O2 Sensor (5) Current"] |o| pair(o.wideband_sensor(5));
    "obd.01.39" Normal ["Wideband O2 Sensor (6) Lambda", "Wideband O2 Sensor (6) Current"] |o| pair(o.wideband_sensor(6));
    "obd.01.3A" Normal ["Wideband O2 Sensor (7) Lambda", "Wideband O2 Sensor (7) Current"] |o| pair(o.wideband_sensor(7));
    "obd.01.3B" Normal ["Wideband O2 Sensor (8) Lambda", "Wideband O2 Sensor (8) Current"] |o| pair(o.wideband_sensor(8));
    "obd.01.03" Normal ["Fuel System Status", "Fuel System Status (2)"] |o| pair(o.fuel_system_readings());
    "obd.01.44" Normal ["Commanded Lambda"] |o| vec![o.commanded_lambda()];
    "obd.01.43" Normal ["Absolute Load"] |o| vec![o.absolute_load()];
    "obd.01.59" Normal ["Fuel Rail Abs. Pressure"] |o| vec![o.fuel_rail_absolute_pressure()];
    "obd.01.5E" Normal ["Fuel Use"] |o| vec![o.fuel_use()];
    "obd.01.70" Normal ["Boost Pressure", "Commanded Boost Pressure"] |o| pair(o.boost_control());
    "obd.01.78" Slow ["Exhaust Gas Temp. (Bank 1: Sensor 1)", "Exhaust Gas Temp. (Bank 1: Sensor 2)", "Exhaust Gas Temp. (Bank 1: Sensor 3)", "Exhaust Gas Temp. (Bank 1: Sensor 4)"] |o| o.exhaust_gas_temps(1);
    "obd.01.79" Slow ["Exhaust Gas Temp. (Bank 2: Sensor 1)", "Exhaust Gas Temp. (Bank 2: Sensor 2)", "Exhaust Gas Temp. (Bank 2: Sensor 3)", "Exhaust Gas Temp. (Bank 2: Sensor 4)"] |o| o.exhaust_gas_temps(2);
    "obd.01.7A" Normal ["Particulate Filter Pressure Drop", "Particulate Filter Inlet Pressure", "Particulate Filter Outlet Pressure"] |o| o.particulate_filter_pressure();
    "obd.01.7C" Slow ["Particulate Filter Inlet Temp.", "Particulate Filter Outlet Temp."] |o| pair(o.particulate_filter_temps());
    "obd.01.8B" Rare ["Next Particulate Filter Cleaning", "Dist. Between Filter Cleanings", "Time Between Filter Cleanings"] |o| o.particulate_filter_cleaning();
    "obd.01.9B" Rare ["Diesel Exhaust Fluid Level", "Diesel Exhaust Fluid Temp.", "Diesel Exhaust Fluid Strength"] |o| o.exhaust_fluid();
    "obd.01.5B" Slow ["Hybrid Battery Charge"] |o| vec![o.hybrid_battery_charge()];
    "obd.01.B2" Rare ["Hybrid Battery Health"] |o| vec![o.hybrid_battery_health()];
    // GM only. No car says whether it has these, so they are tried.
    "mfr.gm.221154" Slow ["Engine Oil Temp. (Mode 22)"] |o| vec![o.engine_oil_temp(Service::Mode22)];
    "mfr.gm.221470" Normal ["Engine Oil Pressure"] |o| vec![o.engine_oil_pressure()];
    "mfr.gm.221940" Rare ["Engine Oil Life"] |o| vec![o.engine_oil_life()];
    "adapter.voltage" Fast ["Adapter supply voltage"] |o| vec![o
        .adapter_voltage()
        .map_or_else(Scalar::no_data, |value| Scalar { value, unit: Unit::Volts })];
];

fn pair((a, b): (Scalar, Scalar)) -> Vec<Scalar> {
    vec![a, b]
}

pub fn source(id: &str) -> Option<&'static Source> {
    SOURCES.iter().find(|source| source.id == id)
}

/// What the window needs right now.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Demand {
    /// The long list in Live data and Graphs
    pub all: bool,
    /// On an open Space or graph, so worth asking for more often
    pub sources: Vec<String>,
    /// Cards the user stopped
    pub skip: Vec<String>,
    /// Maker readings the user put on Live data
    pub maker: Vec<String>,
    /// A recording is being made, which keeps all there is
    pub record: bool,
}

impl Demand {
    /// Where the reading `id` is wanted, if anywhere. `listed`: it is one
    /// that Live data shows.
    pub fn place(&self, id: &str, listed: bool) -> Option<Place> {
        let is = |one: &String| one == id;
        if self.sources.iter().any(is) {
            Some(Place::Focus)
        } else if listed && self.all && !self.skip.iter().any(is) {
            Some(Place::List)
        } else {
            // Also what is stopped on Live data: that is about the screen.
            (listed && self.record).then_some(Place::Recording)
        }
    }
}

impl Default for Demand {
    fn default() -> Self {
        Self {
            all: true,
            sources: Vec::new(),
            skip: Vec::new(),
            maker: Vec::new(),
            record: false,
        }
    }
}

/// What to ask for, and which wanted readings the car says it doesn't have.
pub fn plan(
    demand: &Demand,
    custom: &[String],
    responding: bool,
    pids: &SupportedPids,
) -> (Vec<Wanted>, Vec<&'static Source>) {
    let mut wanted = Vec::new();
    let mut missing = Vec::new();
    for source in SOURCES {
        let from_adapter = source.id == ADAPTER_VOLTAGE;
        if !(responding || from_adapter) {
            continue;
        }
        // Live data shows the adapter's voltage only while the car is quiet
        // and there is nothing else to show.
        let Some(place) = demand.place(source.id, !from_adapter || !responding) else {
            continue;
        };
        if source.pid().is_some_and(|pid| !pids.worth_asking(pid)) {
            missing.push(source);
            continue;
        }
        wanted.push(Wanted {
            id: source.id.into(),
            pace: source.pace,
            place,
        });
    }
    if responding {
        for name in custom {
            let id = format!("{CUSTOM}{name}");
            if let Some(place) = demand.place(&id, true) {
                wanted.push(Wanted { id, pace: Pace::Normal, place });
            }
        }
    }
    (wanted, missing)
}

/// Boost is worked out from two readings that are asked for anyway.
#[derive(Default)]
pub struct Boost {
    manifold: Option<Scalar>,
    barometric: Option<Scalar>,
}

impl Boost {
    /// The new boost reading, if `id` is one of its two parts.
    pub fn update(&mut self, id: &str, value: &Scalar) -> Option<Scalar> {
        // In one unit: the preference can change between the two.
        let known = value.convert(Unit::KiloPascal);
        match id {
            MANIFOLD_PRESSURE => self.manifold = known,
            BAROMETRIC_PRESSURE => self.barometric = known,
            _ => return None,
        }
        let (Some(manifold), Some(barometric)) = (&self.manifold, &self.barometric) else {
            return Some(Scalar::no_data());
        };
        Some(
            (manifold.clone() - barometric.clone())
                .convert(Unit::PSI)
                .unwrap_or(Scalar::no_data()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pid::diagnostics::dtc_rigorous_tests::fake_obd;

    fn ids(wanted: &[Wanted]) -> Vec<&str> {
        wanted.iter().map(|w| w.id.as_str()).collect()
    }

    #[test]
    fn every_source_sends_its_own_request_and_fills_its_cards() {
        for source in SOURCES {
            let (mut obd, log) = fake_obd(&[]);
            let values = (source.read)(&mut obd);
            assert_eq!(values.len(), source.cards.len(), "{}", source.id);
            // No answer must never look like a value.
            assert!(
                values.iter().all(|v| v.unit == Unit::NoData),
                "{}",
                source.id
            );
            let request = match source.id {
                ADAPTER_VOLTAGE => "ATRV".to_string(),
                id => id
                    .trim_start_matches("obd.")
                    .trim_start_matches("mfr.gm.")
                    .replace('.', ""),
            };
            let log = log.lock().unwrap();
            assert!(
                !log.is_empty() && log.iter().all(|sent| *sent == request),
                "{}: {log:?}",
                source.id
            );
        }
    }

    #[test]
    fn every_source_and_card_is_listed_once() {
        for (i, a) in SOURCES.iter().enumerate() {
            for b in &SOURCES[i + 1..] {
                assert_ne!(a.id, b.id);
                assert!(a.cards.iter().all(|card| !b.cards.contains(card)));
            }
        }
    }

    /// Spaces keep their own list, with ranges and plain names.
    #[test]
    fn spaces_offer_every_standard_reading() {
        let spaces = include_str!("../../frontend/prototype/space/sources.ts");
        for source in SOURCES {
            let left_out = [
                "obd.01.4F", // limits, not live readings
                "obd.01.64",
            ];
            if source.id.starts_with("mfr.") || left_out.contains(&source.id) {
                continue;
            }
            assert!(
                spaces.contains(&format!("\"{}\"", source.cards[0])),
                "{} {}",
                source.id,
                source.cards[0]
            );
        }
    }

    #[test]
    fn a_space_asks_only_for_its_own_readings() {
        let demand: Demand =
            serde_json::from_str(r#"{"all":false,"sources":["obd.01.0C","obd.01.0C","ATZ"]}"#)
                .unwrap();
        let (wanted, missing) = plan(&demand, &["Mine".into()], true, &SupportedPids::default());
        assert_eq!(ids(&wanted), ["obd.01.0C"]);
        assert!(wanted[0].place == Place::Focus && missing.is_empty());
    }

    #[test]
    fn a_recording_keeps_everything_behind_what_is_on_screen() {
        let demand: Demand = serde_json::from_str(
            r#"{"all":false,"sources":["obd.01.0B"],"skip":["obd.01.0C"],"record":true}"#,
        )
        .unwrap();
        let place = |wanted: &[Wanted], id: &str| wanted.iter().find(|w| w.id == id).map(|w| w.place);
        let (wanted, _) = plan(&demand, &["Mine".into()], true, &SupportedPids::default());
        assert_eq!(place(&wanted, "obd.01.0B"), Some(Place::Focus));
        for id in ["obd.01.0C", "obd.01.0D", "custom.Mine"] {
            assert_eq!(place(&wanted, id), Some(Place::Recording), "{id}");
        }
        assert_eq!(place(&wanted, ADAPTER_VOLTAGE), None);
        // Live data being open comes first.
        let (wanted, _) = plan(&Demand { record: true, ..Default::default() }, &[], true, &SupportedPids::default());
        assert_eq!(place(&wanted, "obd.01.0D"), Some(Place::List));
    }

    #[test]
    fn live_data_asks_for_everything_but_stopped_cards() {
        let demand = Demand {
            skip: vec!["obd.01.0C".into()],
            ..Default::default()
        };
        let (wanted, _) = plan(&demand, &["Mine".into()], true, &SupportedPids::default());
        let ids = ids(&wanted);
        assert!(ids.contains(&"obd.01.0D") && ids.contains(&"custom.Mine"));
        assert!(!ids.contains(&"obd.01.0C") && !ids.contains(&ADAPTER_VOLTAGE));
    }

    #[test]
    fn a_reading_the_car_lacks_is_reported_not_asked_for() {
        let mut pids = SupportedPids::default();
        pids.record(0x00, 0x0010_0000); // only PID 0C
        pids.none_after(0x20);
        let (wanted, missing) = plan(&Demand::default(), &[], true, &pids);
        assert_eq!(
            ids(&wanted),
            [
                "obd.01.0C",
                "mfr.gm.221154",
                "mfr.gm.221470",
                "mfr.gm.221940"
            ]
        );
        assert_eq!(wanted.len() + missing.len(), SOURCES.len() - 1);
    }

    #[test]
    fn a_quiet_car_is_left_alone() {
        let (wanted, missing) = plan(
            &Demand::default(),
            &["Mine".into()],
            false,
            &SupportedPids::default(),
        );
        assert_eq!(ids(&wanted), [ADAPTER_VOLTAGE]);
        assert!(missing.is_empty());
    }

    /// Figures for docs/performance-baseline.md:
    /// `cargo test --lib polling_baseline -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn polling_baseline() {
        use crate::polling::{Next, Scheduler};
        use std::{collections::HashMap, time::Duration, time::Instant};

        // What a typical petrol car from the 2010s reports.
        let has = [
            0x04, 0x05, 0x06, 0x07, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x14, 0x15, 0x1F,
            0x21, 0x23, 0x2C, 0x2E, 0x2F, 0x30, 0x31, 0x33, 0x3C, 0x42, 0x45, 0x46, 0x47, 0x49,
            0x4A, 0x4D, 0x4E, 0x5C,
        ];
        let mut pids = SupportedPids::default();
        for base in (0x00..0xE0u8).step_by(0x20) {
            let bit = |pid: &u8| 1 << (31 - (pid - base - 1));
            let bits = has
                .iter()
                .filter(|p| **p > base && **p <= base + 0x20)
                .map(bit)
                .sum();
            pids.record(base, bits);
        }
        let space = Demand {
            all: false,
            sources: ["0C", "0D", "05", "04", "42", "10"]
                .map(|p| format!("obd.01.{p}"))
                .into(),
            skip: vec![],
            ..Default::default()
        };
        for (screen, demand) in [("Live data", Demand::default()), ("Space of 6", space)] {
            for latency in [20, 50, 120, 250] {
                let mut scheduler = Scheduler::default();
                let start = Instant::now();
                scheduler.want(&plan(&demand, &[], true, &pids).0, start);
                let length = Duration::from_secs(120);
                let (mut now, mut asked, mut first) = (start, HashMap::new(), Duration::ZERO);
                while now < start + length {
                    match scheduler.next(now) {
                        Next::Ask(id) => {
                            scheduler.done(&id, now, !id.starts_with("mfr."));
                            now += Duration::from_millis(latency);
                            *asked.entry(id).or_insert_with(|| {
                                first = now - start;
                                0
                            }) += 1;
                        }
                        Next::Wait(wait) => now += wait.max(Duration::from_millis(1)),
                        Next::Nothing => break,
                    }
                }
                let every = |id: &str| 120.0 / f64::from(asked[id]);
                println!(
                    "{screen}, {latency} ms: {:.1} requests/s, rpm every {:.2} s, load {:.1} s, coolant {:.1} s, all once after {:.1} s",
                    f64::from(asked.values().sum::<i32>()) / 120.0,
                    every("obd.01.0C"), every("obd.01.04"), every("obd.01.05"), first.as_secs_f64(),
                );
            }
        }
    }

    #[test]
    fn boost_needs_both_pressures() {
        let kpa = |value| Scalar {
            value,
            unit: Unit::KiloPascal,
        };
        let mut boost = Boost::default();
        let first = boost.update(MANIFOLD_PRESSURE, &kpa(150.0)).unwrap();
        assert_eq!(first.unit, Unit::NoData);
        let value = boost.update(BAROMETRIC_PRESSURE, &kpa(100.0)).unwrap();
        assert_eq!(value.unit, Unit::PSI);
        assert!((value.value - 7.25).abs() < 0.05, "{}", value.value);
        assert!(boost.update("obd.01.0C", &kpa(1.0)).is_none());
        // Someone who reads psi, also when they change to it between the two.
        let psi = kpa(150.0).convert(Unit::PSI).unwrap();
        let value = boost.update(MANIFOLD_PRESSURE, &psi).unwrap();
        assert!((value.value - 7.25).abs() < 0.05, "{}", value.value);
        let gone = boost.update(MANIFOLD_PRESSURE, &Scalar::no_data()).unwrap();
        assert_eq!(gone.unit, Unit::NoData);
    }
}
