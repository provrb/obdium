use obdium::scalar::{Scalar, Unit};
use obdium::BankNumber;
use obdium::{Command, SensorNumber, Service, OBD, PAUSE_OBD_COUNT};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use std::{
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use tauri::{Emitter, Listener, WebviewWindow};

use crate::bridge::CUSTOM_PIDS_TRACKED;

macro_rules! update {
    ($win:expr, $($name:expr => $val:expr),* $(,)?) => {
        $(
            update_card($win, $name, $val);
        )*
    };
}

#[derive(Serialize, Deserialize, Clone)]
struct Card {
    name: String,
    unit: String,
    value: f32,
}

/// How many decimal places a reading in `unit` is worth showing. Enough to
/// keep what the PID can resolve (control module voltage, O2 sensor voltage,
/// lambda, fuel trims), without long tails from unit conversion.
fn display_decimals(unit: Unit) -> i32 {
    match unit {
        Unit::Ratio => 3,
        Unit::Volts | Unit::GramsPerSecond | Unit::Milliampere | Unit::Unknown => 2,
        Unit::Percent
        | Unit::Degrees
        | Unit::LitresPerHour
        | Unit::GallonsPerHour
        | Unit::KilogramsPerSecond
        | Unit::MiligramsPerStroke
        | Unit::PSI
        | Unit::Hours => 1,
        _ => 0,
    }
}

fn round_for_display(value: f32, unit: Unit) -> f32 {
    let scale = 10f32.powi(display_decimals(unit));
    (value * scale).round() / scale
}

fn update_card<T>(window: &WebviewWindow, name: T, scalar: Scalar)
where
    T: Into<String> + std::fmt::Debug,
{
    let card = Card {
        name: name.into(),
        unit: scalar.unit.as_str().to_string().to_uppercase(),
        value: round_for_display(scalar.value, scalar.unit),
    };

    let _ = window.emit("update-card", card);
}

/// Locks the connection, even if a thread panicked while holding it.
fn lock(obd: &Mutex<OBD>) -> MutexGuard<'_, OBD> {
    obd.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Calls `tick` every `period` on a thread of its own, until the connection
/// closes. Skips a tick while another task has paused polling.
///
/// Serial reads block, so polling runs on plain threads rather than on the
/// async runtime, where a slow adapter would hold up its worker threads.
fn poll_every<F>(period: Duration, obd: &Arc<Mutex<OBD>>, tick: F)
where
    F: FnMut(&Mutex<OBD>) + Send + 'static,
{
    poll_loop(period, obd, false, tick);
}

fn poll_loop<F>(period: Duration, obd: &Arc<Mutex<OBD>>, focused: bool, mut tick: F)
where
    F: FnMut(&Mutex<OBD>) + Send + 'static,
{
    let obd = Arc::clone(obd);
    thread::spawn(move || {
        let mut next = Instant::now();
        loop {
            if PAUSE_OBD_COUNT.load(Ordering::Relaxed) == 0 {
                let conn = lock(&obd);
                if !conn.is_connected() {
                    break;
                }
                let use_space = !conn.vehicle_responding() || DEMAND.lock().unwrap().is_some();
                drop(conn);
                if use_space == focused {
                    tick(&obd);
                }
            }

            // Wait for the next tick. After a tick that overran its period,
            // start again from now instead of firing a burst to catch up.
            next += period;
            let now = Instant::now();
            if next > now {
                thread::sleep(next - now);
            } else {
                next = now;
            }
        }
    });
}

// None runs Live data. Some(empty) is a Space with no numeric readings.
// Only source identifiers cross the bridge. Serial commands stay in Rust.
static DEMAND: Mutex<Option<Vec<String>>> = Mutex::new(None);

fn unique_sources(mut ids: Vec<String>) -> Vec<String> {
    ids.sort_unstable();
    ids.dedup();
    ids
}

pub fn listen_demand(window: &WebviewWindow) {
    window.listen("space-demand", |event| {
        if let Ok(ids) = serde_json::from_str::<Option<Vec<String>>>(event.payload()) {
            *DEMAND.lock().unwrap() = ids.map(unique_sources);
        }
    });
}

fn read_source(obd: &mut OBD, id: &str) -> Option<(&'static str, Scalar)> {
    if id == "adapter.voltage" {
        let value = obd.adapter_voltage().map_or_else(Scalar::no_data, |value| Scalar {
            value,
            unit: Unit::Volts,
        });
        return Some(("Adapter supply voltage", value));
    }
    if !obd.vehicle_responding() {
        return None;
    }
    Some(match id {
        "obd.01.0C" => ("Engine Speed", obd.rpm()),
        "obd.01.0D" => ("Vehicle Speed", obd.vehicle_speed()),
        "obd.01.42" => ("Control Module Voltage", obd.control_module_voltage()),
        "obd.01.04" => ("Engine Load", obd.engine_load()),
        "obd.01.11" => ("Throttle Pos.", obd.throttle_position()),
        "obd.01.0E" => ("Timing Advance", obd.timing_advance()),
        "obd.01.05" => ("Coolant Temp.", obd.coolant_temp()),
        "obd.01.0F" => ("Intake Air Temp.", obd.intake_air_temp()),
        "obd.01.5C" => ("Engine Oil Temp. (Mode 01)", obd.engine_oil_temp(Service::Mode01)),
        "obd.01.10" => ("MAF Airflow Rate", obd.maf_air_flow_rate()),
        "obd.01.0B" => ("Intake Manifold Abs. Pressure", obd.intake_manifold_abs_pressure()),
        "obd.01.06" => ("Short Term Fuel Trim (Bank 1)", obd.short_term_fuel_trim(&BankNumber::Bank1)),
        "obd.01.07" => ("Long Term Fuel Trim (Bank 1)", obd.long_term_fuel_trim(&BankNumber::Bank1)),
        "obd.01.14" => ("O2 Sensor (1) Voltage (1)", obd.read_oxygen_sensor(&SensorNumber::Sensor1).0),
        "obd.01.22" => ("Fuel Rail Pressure", obd.fuel_rail_pressure()),
        "obd.01.23" => ("Fuel Rail Gauge Pressure", obd.fuel_rail_guage_pressure()),
        "obd.01.2F" => ("Fuel Tank Level", obd.fuel_tank_level()),
        "obd.01.33" => ("Absolute Barometric Pressure", obd.abs_barometric_pressure()),
        "obd.01.2C" => ("Commanded EGR", obd.commanded_egr()),
        _ => return None,
    })
}

pub fn space_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    let mut due = std::collections::HashMap::new();
    poll_loop(Duration::from_millis(500), obd, true, move |obd| {
        let demand = DEMAND.lock().unwrap().clone();
        let adapter = [String::from("adapter.voltage")];
        let sources = demand.as_deref().unwrap_or(&adapter);
        due.retain(|id, _| sources.contains(id));
        for id in sources {
            if due.get(id).is_some_and(|time| *time > Instant::now()) {
                continue;
            }
            let mut conn = lock(obd);
            if !conn.is_connected() || PAUSE_OBD_COUNT.load(Ordering::Relaxed) != 0
                || *DEMAND.lock().unwrap() != demand {
                break;
            }
            let start = Instant::now();
            let result = read_source(&mut conn, id);
            drop(conn);
            if let Some((name, value)) = result {
                let ms = match id.as_str() {
                    "adapter.voltage" => 500,
                    "obd.01.2F" => 6000,
                    _ => 1000,
                };
                due.insert(id.clone(), start + Duration::from_millis(ms));
                update_card(&window, name, value);
            }
        }
    });
}

#[test]
fn a_shared_rpm_binding_schedules_one_read() {
    let rpm = String::from("obd.01.0C");
    assert_eq!(unique_sources(vec![rpm.clone(), rpm.clone()]), [rpm]);
    assert!(read_source(&mut OBD::new(), "ATZ").is_none());
}

pub fn critical_frequency_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    poll_every(Duration::from_millis(500), obd, move |obd| {
        let (rpm, turbocharger_rpm, vehicle_speed) = {
            let mut obd = lock(obd);
            (obd.rpm(), obd.turbocharger_rpm(), obd.vehicle_speed())
        };

        update!(
            &window,
            "Vehicle Speed" => vehicle_speed,
            "Engine Speed" => rpm,
            "Turbocharger RPM" => turbocharger_rpm,
        );
    });
}

pub fn high_frequency_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    let mut cycle = 0;
    poll_every(Duration::from_secs(1), obd, move |obd| {
        cycle = (cycle + 1) % 5;

        match cycle {
            0 => {
                // Cycle 1
                let (
                    maf_air_flow_rate,
                    engine_fuel_rate,
                    engine_oil_pressure,
                    drivers_demand_engine_torque,
                    actual_engine_torque,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.maf_air_flow_rate(),
                        obd.engine_fuel_rate(),
                        obd.engine_oil_pressure(),
                        obd.drivers_demand_engine_torque(),
                        obd.actual_engine_torque(),
                    )
                };

                update!(
                    &window,
                    "MAF Airflow Rate" => maf_air_flow_rate,
                    "Engine Fuel Rate" => engine_fuel_rate,
                    "Engine Oil Pressure" => engine_oil_pressure,
                    "Drivers Demand Engine Torque" => drivers_demand_engine_torque,
                    "Actual Engine Torque" => actual_engine_torque,
                );
            }
            1 => {
                // Cycle 2
                let (
                    engine_load,
                    ref_engine_torque,
                    fuel_pressure,
                    fuel_rail_pressure,
                    fuel_rail_gauge_pressure,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.engine_load(),
                        obd.reference_engine_torque(),
                        obd.fuel_pressure(),
                        obd.fuel_rail_pressure(),
                        obd.fuel_rail_guage_pressure(),
                    )
                };

                update!(
                    &window,
                    "Engine Load" => engine_load,
                    "Reference Engine Torque" => ref_engine_torque,
                    "Fuel Pressure" => fuel_pressure,
                    "Fuel Rail Pressure" => fuel_rail_pressure,
                    "Fuel Rail Gauge Pressure" => fuel_rail_gauge_pressure,
                );
            }
            2 => {
                // Cycle 3
                let (
                    cylinder_fuel_rate,
                    max_air_flow_rate_maf,
                    timing_advance,
                    boost_guage_pressure,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.cylinder_fuel_rate(),
                        obd.max_air_flow_rate_from_maf(),
                        obd.timing_advance(),
                        obd.boost_guage_pressure(),
                    )
                };

                update!(
                    &window,
                    "Cylinder Fuel Rate" => cylinder_fuel_rate,
                    "MAF Maximum Airflow Rate" => max_air_flow_rate_maf,
                    "Timing Advance" => timing_advance,
                    "Boost Gauge Pressure" => boost_guage_pressure,
                );
            }
            3 => {
                // Cycle 4
                let (throttle_pos, rel_throttle_pos, abs_throttle_b, abs_throttle_c, accel_pedal_d) = {
                    let mut obd = lock(obd);
                    (
                        obd.throttle_position(),
                        obd.relative_throttle_pos(),
                        obd.abs_throttle_position_b(),
                        obd.abs_throttle_position_c(),
                        obd.acc_pedal_position_d(),
                    )
                };

                update!(
                    &window,
                    "Throttle Pos." => throttle_pos,
                    "Relative Throttle Pos." => rel_throttle_pos,
                    "Abs. Throttle Pos. (D)" => abs_throttle_b,
                    "Abs. Throttle Pos. (C)" => abs_throttle_c,
                    "Accelerator Pedal Pos. (D)" => accel_pedal_d,
                );
            }
            4 => {
                // Cycle 5
                let (acc_pedal_pos_e, acc_pedal_pos_f, engine_torque_data) = {
                    let mut obd = lock(obd);
                    (
                        obd.acc_pedal_position_e(),
                        obd.acc_pedal_position_f(),
                        obd.engine_percent_torque_data(),
                    )
                };

                update!(
                    &window,
                    "Idle Engine Torque" => engine_torque_data.0,
                    "Engine Point 1 Torque" => engine_torque_data.1,
                    "Engine Point 2 Torque" => engine_torque_data.2,
                    "Engine Point 3 Torque" => engine_torque_data.3,
                    "Engine Point 4 Torque" => engine_torque_data.4,
                    "Accelerator Pedal Pos. (E)" => acc_pedal_pos_e,
                    "Accelerator Pedal Pos. (F)" => acc_pedal_pos_f,
                );
            }
            _ => unreachable!(),
        }
    });
}

pub fn frequent_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    let mut cycles = 0;
    poll_every(Duration::from_secs(4), obd, move |obd| {
        cycles = (cycles + 1) % 2;
        match cycles {
            0 => {
                let (stft_bank_1, intake_air_temp, intake_manifold_abs_pressure) = {
                    let mut obd = lock(obd);
                    (
                        obd.short_term_fuel_trim(&BankNumber::Bank1),
                        obd.intake_air_temp(),
                        obd.intake_manifold_abs_pressure(),
                    )
                };

                update!(&window,
                    "Short Term Fuel Trim (Bank 1)" => stft_bank_1,
                    "Intake Air Temp." => intake_air_temp,
                    "Intake Manifold Abs. Pressure" => intake_manifold_abs_pressure
                );
            }
            1 => {
                let stft_bank_2 = lock(obd).short_term_fuel_trim(&BankNumber::Bank2);

                update!(
                    &window,
                    "Short Term Fuel Trim (Bank 2)" => stft_bank_2,
                );
            }
            _ => unreachable!(),
        }
    });
}

pub fn less_frequent_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    let mut cycles = 0;
    poll_every(Duration::from_secs(3), obd, move |obd| {
        cycles = (cycles + 1) % 4;

        match cycles {
            0 => {
                let (
                    ltft_bank_1,
                    ltft_bank_2,
                    coolant_temp,
                    coolant_temp_sensors,
                    engine_oil_temp,
                    engine_oil_temp_ext,
                    engine_oil_temp_sensors,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.long_term_fuel_trim(&BankNumber::Bank1),
                        obd.long_term_fuel_trim(&BankNumber::Bank2),
                        obd.coolant_temp(),
                        obd.coolant_temp_sensors(),
                        obd.engine_oil_temp(Service::Mode01),
                        obd.engine_oil_temp(Service::Mode22),
                        obd.engine_oil_temp_sensors(),
                    )
                };

                update!(
                    &window,
                    "Long Term Fuel Trim (Bank 1)" => ltft_bank_1,
                    "Long Term Fuel Trim (Bank 2)" => ltft_bank_2,
                    "Coolant Temp." => coolant_temp,
                    "Engine Oil Temp. (Mode 22)" => engine_oil_temp_ext,
                    "Engine Oil Temp. (Mode 01)" => engine_oil_temp,
                    "Coolant Temp. (Sensors: A)" => coolant_temp_sensors.0,
                    "Coolant Temp. (Sensors: B)" => coolant_temp_sensors.1,
                    "Engine Oil Temp. (Sensors: A)" => engine_oil_temp_sensors.0,
                    "Engine Oil Temp. (Sensors: B)" => engine_oil_temp_sensors.1,
                );
            }
            1 => {
                let (
                    commanded_egr,
                    egr_error,
                    catalyst_temp_b1_s1,
                    catalyst_temp_b1_s2,
                    catalyst_temp_b2_s1,
                    catalyst_temp_b2_s2,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.commanded_egr(),
                        obd.egr_error(),
                        obd.catalyst_temp(BankNumber::Bank1, SensorNumber::Sensor1),
                        obd.catalyst_temp(BankNumber::Bank1, SensorNumber::Sensor2),
                        obd.catalyst_temp(BankNumber::Bank2, SensorNumber::Sensor1),
                        obd.catalyst_temp(BankNumber::Bank2, SensorNumber::Sensor2),
                    )
                };

                update!(
                    &window,
                    "Catalyst Temp. (Bank 1: Sensor 1)" => catalyst_temp_b1_s1,
                    "Catalyst Temp. (Bank 1: Sensor 2)" => catalyst_temp_b1_s2,
                    "Catalyst Temp. (Bank 2: Sensor 1)" => catalyst_temp_b2_s1,
                    "Catalyst Temp. (Bank 2: Sensor 2)" => catalyst_temp_b2_s2,
                    "Commanded EGR" => commanded_egr,
                    "EGR Error" => egr_error,
                );
            }
            2 => {
                let (barometric_pressure, ambient_air_temp, max_values_for, fuel_injection_timing) = {
                    let mut obd = lock(obd);
                    (
                        obd.abs_barometric_pressure(),
                        obd.ambient_air_temp(),
                        obd.max_values_for(),
                        obd.fuel_injection_timing(),
                    )
                };

                update!(
                    &window,
                    "Absolute Barometric Pressure" => barometric_pressure,
                    "Ambient Air Temp." => ambient_air_temp,
                    "Fuel Injection Timing" => fuel_injection_timing,
                    "Maximum AFR Value" => max_values_for.0,
                    "Maximum O2 Sensor Voltage" => max_values_for.1,
                    "Maximum O2 Sensor Current" => max_values_for.2,
                    "Maximum Intake Abs. Pressure" => max_values_for.3,
                );
            }
            3 => {
                let (
                    commanded_evap_purge,
                    evap_sys_vapor_pressure,
                    control_mod_voltage,
                    engine_runtime,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.commanded_evap_purge(),
                        obd.evap_system_vapor_pressure(),
                        obd.control_module_voltage(),
                        obd.engine_runtime(),
                    )
                };

                update!(
                    &window,
                    "Commanded EVAP Purge" => commanded_evap_purge,
                    "EVAP System Vapor Pressure" =>evap_sys_vapor_pressure,
                    "Control Module Voltage" => control_mod_voltage,
                    "Engine Runtime (Session)" => engine_runtime,
                );
            }
            _ => unreachable!(),
        }
    });
}

pub fn oxygen_sensors(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    let mut cycles = 0;
    poll_every(Duration::from_secs(6), obd, move |obd| {
        cycles = (cycles + 1) % 4;

        match cycles {
            0 => {
                let (o2_sensor_1, o2_sensor_2, o2_sensor_3, o2_sensor_4) = {
                    let mut obd = lock(obd);
                    (
                        obd.read_oxygen_sensor(&SensorNumber::Sensor1),
                        obd.read_oxygen_sensor(&SensorNumber::Sensor2),
                        obd.read_oxygen_sensor(&SensorNumber::Sensor3),
                        obd.read_oxygen_sensor(&SensorNumber::Sensor4),
                    )
                };

                update!(
                    &window,
                    "O2 Sensor (1) Voltage (1)" => o2_sensor_1.0,
                    "O2 Sensor (1) STFT" => o2_sensor_1.1,
                    "O2 Sensor (2) Voltage (1)" => o2_sensor_2.0,
                    "O2 Sensor (2) STFT" => o2_sensor_2.1,
                    "O2 Sensor (3) Voltage (1)" => o2_sensor_3.0,
                    "O2 Sensor (3) STFT" => o2_sensor_3.1,
                    "O2 Sensor (4) Voltage (1)" => o2_sensor_4.0,
                    "O2 Sensor (4) STFT" => o2_sensor_4.1,
                );
            }
            1 => {
                let (
                    o2_sensor_af_ratio_1,
                    o2_sensor_af_ratio_2,
                    o2_sensor_af_ratio_3,
                    o2_sensor_af_ratio_4,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor1),
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor2),
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor3),
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor4),
                    )
                };

                update!(
                    &window,
                    "O2 Sensor (1) AFR" => o2_sensor_af_ratio_1.0,
                    "O2 Sensor (1) Voltage (2)" => o2_sensor_af_ratio_1.1,
                    "O2 Sensor (2) AFR" => o2_sensor_af_ratio_2.0,
                    "O2 Sensor (2) Voltage (2)" => o2_sensor_af_ratio_2.1,
                    "O2 Sensor (3) AFR" => o2_sensor_af_ratio_3.0,
                    "O2 Sensor (3) Voltage (2)" => o2_sensor_af_ratio_3.1,
                    "O2 Sensor (4) AFR" => o2_sensor_af_ratio_4.0,
                    "O2 Sensor (4) Voltage (2)" => o2_sensor_af_ratio_4.1,
                );
            }
            2 => {
                let (o2_sensor_5, o2_sensor_6, o2_sensor_7, o2_sensor_8) = {
                    let mut obd = lock(obd);
                    (
                        obd.read_oxygen_sensor(&SensorNumber::Sensor5),
                        obd.read_oxygen_sensor(&SensorNumber::Sensor6),
                        obd.read_oxygen_sensor(&SensorNumber::Sensor7),
                        obd.read_oxygen_sensor(&SensorNumber::Sensor8),
                    )
                };

                update!(
                    &window,
                    "O2 Sensor (5) Voltage (1)" => o2_sensor_5.0,
                    "O2 Sensor (5) STFT" => o2_sensor_5.1,
                    "O2 Sensor (6) Voltage (1)" => o2_sensor_6.0,
                    "O2 Sensor (6) STFT" => o2_sensor_6.1,
                    "O2 Sensor (7) Voltage (1)" => o2_sensor_7.0,
                    "O2 Sensor (7) STFT" => o2_sensor_7.1,
                    "O2 Sensor (8) Voltage (1)" => o2_sensor_8.0,
                    "O2 Sensor (8) STFT" => o2_sensor_8.1,
                );
            }
            3 => {
                let (
                    o2_sensor_af_ratio_5,
                    o2_sensor_af_ratio_6,
                    o2_sensor_af_ratio_7,
                    o2_sensor_af_ratio_8,
                ) = {
                    let mut obd = lock(obd);
                    (
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor5),
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor6),
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor7),
                        obd.read_oxygen_sensor_abcd(&SensorNumber::Sensor8),
                    )
                };

                update!(
                    &window,
                    "O2 Sensor (5) AFR" => o2_sensor_af_ratio_5.0,
                    "O2 Sensor (5) Voltage (2)" => o2_sensor_af_ratio_5.1,
                    "O2 Sensor (6) AFR" => o2_sensor_af_ratio_6.0,
                    "O2 Sensor (6) Voltage (2)" => o2_sensor_af_ratio_6.1,
                    "O2 Sensor (7) AFR" => o2_sensor_af_ratio_7.0,
                    "O2 Sensor (7) Voltage (2)" => o2_sensor_af_ratio_7.1,
                    "O2 Sensor (8) AFR" => o2_sensor_af_ratio_8.0,
                    "O2 Sensor (8) Voltage (2)" => o2_sensor_af_ratio_8.1,
                );
            }
            _ => unreachable!(),
        }
    });
}

pub fn custom_pid_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window = Arc::clone(window);
    poll_every(Duration::from_secs(1), obd, move |obd| {
        let mut obd = lock(obd);
        let pids = CUSTOM_PIDS_TRACKED.lock().unwrap();
        for (_, pid) in pids.iter() {
            let response = obd.query(Command::new_arb(&pid.command));
            if let Ok(scalar) = obd.calculate_dynamic_equation(&pid.equation, &pid.unit, &response)
            {
                update!(&window, &pid.name => scalar);
            }
        }
    });
}

pub fn once_calls(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    // Once calls
    let window = Arc::clone(window);
    let obd = Arc::clone(obd);
    thread::spawn(move || {
        let mut obd = lock(&obd);
        let warm_ups = obd.warm_ups_since_codes_cleared();
        let dist_since = obd.distance_traveled_since_codes_cleared();
        let dist_with = obd.distance_traveled_with_mil();
        let time_since = obd.time_since_codes_cleared();
        let time_with = obd.time_run_with_mil();
        let odometer = obd.odometer();
        let ethanol_fuel_percent = obd.ethanol_fuel_percentage();
        let engine_oil_life = obd.engine_oil_life();
        drop(obd);

        update!(
            &window,
                "Warm-Ups Since Codes Cleared" => warm_ups,
                "Dist. Since Codes Cleared" => dist_since,
                "Dist. With Check Engine Light" => dist_with,
                "Time Since Codes Cleared" => time_since,
                "Time With Check Engine Light" => time_with,
                "Odometer" => odometer,
                "Ethanol Fuel Percentage" => ethanol_fuel_percent,
                "Engine Oil Life" => engine_oil_life,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_decimals_a_reading_resolves() {
        assert_eq!(round_for_display(12.6174, Unit::Volts), 12.62);
        assert_eq!(round_for_display(0.455, Unit::Volts), 0.46);
        assert_eq!(round_for_display(0.99731, Unit::Ratio), 0.997);
        assert_eq!(round_for_display(-3.125, Unit::Percent), -3.1);
        assert_eq!(round_for_display(823.75, Unit::RPM), 824.0);
    }

    #[test]
    fn whole_units_stay_whole() {
        assert_eq!(round_for_display(88.4, Unit::Celsius), 88.0);
        assert_eq!(round_for_display(101.0, Unit::KiloPascal), 101.0);
    }
}
