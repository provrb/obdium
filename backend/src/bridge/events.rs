/// Events to bridge the frontend with
/// the backend.
///
/// Includes listening for requests from the frontend
/// to perform actions
///
use super::{
    ConnectPaylod, ConnectionStatus, Dtc, Setting, VehicleInfo, VehicleInfoExtended, ACTIVE_OBD,
};
use crate::bridge::{for_connection, unlisten_events, CustomPid, CUSTOM_PIDS_TRACKED};
use crate::{connect_obd, OBD};
use obdium::dicts::PID_INFOS;
use obdium::polling::PausePolling;
use obdium::scalar::UnitPreferences;
use obdium::vin::{vpic_state, VpicState, VIN};
use obdium::{SerialPortCandidate, PAUSE_OBD_COUNT};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::WebviewWindow;
use tauri::{Emitter, Listener};

// "Listen" events
//
// Where the backend "listens" for events from the frontend
// All listen events are prefixed with 'listen'

pub fn listen_send_pids(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let client = Arc::clone(window);
    let connection = Arc::clone(obd);
    for_connection(window.listen("get-pids", move |_| {
        let _pause = PausePolling::new();
        let mut obd = connection.lock().unwrap_or_else(|p| p.into_inner());
        if !obd.is_connected() || !obd.vehicle_responding() {
            return;
        }
        let pids = obd.get_service_supported_pids("01");
        drop(obd);
        let supported: Vec<&String> = pids.values().flatten().collect();
        let mut info = PID_INFOS.to_owned();
        for pid in &mut info {
            pid.supported = supported.contains(&&pid.pid.to_string());
        }
        info.sort_by_key(|pid| std::cmp::Reverse(pid.supported));
        let _ = client.emit("update-pids", &info);
    }));
}

/// The index itself, to look through without a car. Which of them a car
/// supports comes with "get-pids".
pub fn listen_send_pid_index(window: &Arc<WebviewWindow>) {
    let client = Arc::clone(window);
    window.listen("get-pid-index", move |_| {
        let _ = client.emit("pid-index", PID_INFOS);
    });
}

pub fn listen_track_custom_pid(window: &Arc<WebviewWindow>) {
    window.listen("track-custom-pid", move |event| {
        let payload = event.payload();
        println!("Request to track custom pid: {payload}");

        let mut pids = CUSTOM_PIDS_TRACKED.lock().unwrap_or_else(|p| p.into_inner());
        let custom_pid: CustomPid = match serde_json::from_str(payload) {
            Ok(p) => p,
            Err(e) => {
                println!("Failed to parse pid payload: {e}");
                return;
            }
        };

        // println!("Tracking PID {:?}", &custom_pid);
        pids.insert(custom_pid.name.clone(), custom_pid);
    });

    window.listen("remove-custom-pid", move |event| {
        // The name arrives as a JSON string, quotes included; without
        // decoding it, it never matches the name the PID is stored under.
        let pid_name: String = match serde_json::from_str(event.payload()) {
            Ok(name) => name,
            Err(e) => {
                println!("Failed to parse custom pid name: {e}");
                return;
            }
        };
        println!("Request to remove custom pid: {pid_name}");

        let mut pids = CUSTOM_PIDS_TRACKED.lock().unwrap_or_else(|p| p.into_inner());
        pids.remove(&pid_name);
    });
}

pub fn listen_send_readiness_test(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window_arc = Arc::new(window.clone());
    let obd_arc = Arc::clone(obd);
    let window_clone = Arc::clone(&window_arc);
    let readiness_test_event = window_clone.listen("get-readiness-tests", move |_| {
        let pause = PausePolling::new();
        let mut obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
        let tests = [
            obd.get_common_tests_status().to_vec(),
            obd.get_advanced_tests_status().to_vec(),
        ]
        .concat();
        drop(obd);
        drop(pause);

        let _ = window_arc.emit("update-readiness-tests", tests);
    });

    for_connection(readiness_test_event);
}

/// The car's own test results (service 06). `null` when the car was not there
/// to ask; an empty list means it keeps none it will show.
pub fn listen_send_monitor_tests(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let client = Arc::clone(window);
    let connection = Arc::clone(obd);
    for_connection(window.listen("get-monitor-tests", move |_| {
        let _pause = PausePolling::new();
        let mut obd = connection.lock().unwrap_or_else(|p| p.into_inner());
        let tests = obd.vehicle_responding().then(|| obd.monitor_tests()).filter(|_| obd.is_connected());
        drop(obd);
        let _ = client.emit("update-monitor-tests", tests);
    }));
}

static PORT_SCAN_RUNNING: AtomicBool = AtomicBool::new(false);

/// What the Connect screen receives for its serial port dropdown.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SerialPortList {
    ports: Vec<SerialPortCandidate>,
    /// True while the ports are still being checked for an ELM327; a second
    /// list with the results follows.
    scanning: bool,
    /// Whether these ports have been checked. False for the first, instant
    /// list, and while connected (the adapter is busy, so nothing is probed).
    checked: bool,
}

pub fn listen_send_ports(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::new(window.clone());
    let window_clone = Arc::clone(&window_arc);
    window_clone.listen("get-serial-ports", move |_| {
        // One scan at a time: two scans would fight over the same ports.
        if PORT_SCAN_RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }

        // Checking every port takes several seconds, so do it off the event
        // thread and show the port names straight away.
        let window = Arc::clone(&window_arc);
        std::thread::spawn(move || {
            println!("sending serial ports!");

            let unchecked: Vec<SerialPortCandidate> = OBD::list_serial_ports()
                .into_iter()
                .map(|name| SerialPortCandidate::serial(name, None))
                .collect();

            // While connected, the adapter is busy answering the dashboard,
            // so the ports are listed without being probed.
            let connected = ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner()).is_some();

            let _ = window.emit(
                "update-serial-ports",
                SerialPortList {
                    ports: unchecked,
                    scanning: !connected,
                    checked: false,
                },
            );

            if !connected {
                let _ = window.emit(
                    "update-serial-ports",
                    SerialPortList {
                        ports: OBD::scan_adapters(),
                        scanning: false,
                        checked: true,
                    },
                );
            }

            PORT_SCAN_RUNNING.store(false, Ordering::SeqCst);
        });
    });
}

/// Shown with a VIN whose details NHTSA's data likely gets wrong.
const NHTSA_UNRELIABLE: &str = "These details come from NHTSA, our data source, which mostly covers vehicles sold in North America. For a vehicle like this one they may be wrong or missing, the model year included.";

// TODO: This is an eye sore.
/// What is wrong with a typed VIN, and what to do about it.
fn vin_problem(typed: &str, error: &obdium::vin::Error) -> String {
    use obdium::vin::Error;
    match error {
        Error::InvalidVinLength => format!("A VIN has 17 characters. This one has {}.", typed.chars().count()),
        Error::InvalidCharacter { ch, .. } => format!("A VIN can't contain \u{201c}{ch}\u{201d}. Check for a typo."),
        Error::InvalidCheckDigit { .. } => "This VIN may have a typo. Check it against the one on the car. VINs from outside North America can show this and still be right.".into(),
        other => other.to_string(),
    }
}

pub fn listen_decode_vin(window: &WebviewWindow) {
    let window_arc = Arc::new(window.clone());
    let window_clone = Arc::clone(&window_arc);
    window_clone.listen("decode-vin", move |event| {
        let problem = match vpic_state() {
            VpicState::Ready => None,
            VpicState::Unpacking => Some("The VIN database is still being unpacked. This happens once. Try again in a minute."),
            VpicState::Failed => Some("The VIN database could not be unpacked. It needs 1.5 GB of free disk space. Restart OBDium to try again."),
        };
        if let Some(problem) = problem {
            let v_info = VehicleInfoExtended { error_msg: problem.to_string(), ..Default::default() };
            let _ = window_arc.emit("decode-vin-result", v_info);
            return;
        }

        let typed = event.payload().replace("\"", "");
        let vin = match VIN::new(typed.clone()) {
            Ok(vin) => vin,
            Err(err) => {
                // emit error
                let v_info = VehicleInfoExtended {
                    error_msg: vin_problem(&typed, &err),
                    ..Default::default()
                };

                let _ = window_arc.emit("decode-vin-result", v_info);
                return;
            }
        };

        let mut notes = Vec::new();
        if let Err(error) = vin.checksum() {
            notes.push(vin_problem(&typed, &error));
        }
        if vin.nhtsa_unreliable() {
            notes.push(NHTSA_UNRELIABLE.to_string());
        }
        let error_message = notes.join(" ");

        let v_info = VehicleInfoExtended {
            error_msg: error_message,
            vin: vin.get_vin().to_string(),
            make: vin.get_vehicle_make().unwrap_or("N/A".into()),
            model: vin.get_vehicle_model().unwrap_or("N/A".into()),
            model_year: vin.get_model_year().unwrap_or(-1).to_string(),
            engine_model: vin.get_engine_model().unwrap_or("N/A".into()),
            cylinder_count: vin.get_cylinder_count().unwrap_or(-1).to_string(),
            axel_count: vin.get_axle_count().unwrap_or(-1).to_string(),
            traction_control: vin.traction_control().unwrap_or("N/A".into()),
            plant_country: vin.get_plant_country().unwrap_or("N/A".into()),
            plant_city: vin.get_plant_city().unwrap_or("N/A".into()),
            plant_state: vin.get_plant_state().unwrap_or("N/A".into()),
            semi_auto_headlamp_beam_switching: vin
                .semiauto_headlamp_beam_switching()
                .unwrap_or("N/A".into()),
            dynamic_brake_support: vin.dynamic_brake_support().unwrap_or("N/A".into()),
            airbag_locations_knee: vin.airbag_locations_knee().unwrap_or("N/A".into()),
            airbag_locations_side: vin.airbag_locations_side().unwrap_or("N/A".into()),
            body_style: vin.get_body_class().unwrap_or("N/A".into()),
            fuel_type: vin.get_fuel_type().unwrap_or("N/A".into()),
            fuel_delivery_type: vin.get_fuel_delivery_type().unwrap_or("N/A".into()),
            engine_manufacturer: vin.get_engine_manufacturer().unwrap_or("N/A".into()),
            anti_lock_braking_system: vin.abs_availablility().unwrap_or("N/A".into()),
            transmission_style: vin.get_transmission_style().unwrap_or("N/A".into()),
            steering_location: vin.get_steering_location().unwrap_or("N/A".into()),
            keyless_ignition: vin.keyless_ignition_availability().unwrap_or("N/A".into()),
            top_speed: vin.get_vehicle_top_speed().unwrap_or(-1).to_string(),
            daytime_running_light: vin.daytime_running_light().unwrap_or("N/A".into()),
            window_auto_reverse: vin.windows_auto_reverse().unwrap_or("N/A".into()),
            airbag_locations_front: vin.airbag_locations_front().unwrap_or("N/A".into()),
            front_wheel_size: vin.get_front_wheel_size().unwrap_or(-1).to_string(),
            rear_wheel_size: vin.get_rear_wheel_size().unwrap_or(-1).to_string(),
            automatic_crash_notification: vin
                .automatic_crash_notification()
                .unwrap_or("N/A".into()),
            trim: vin.vehicle_trim().unwrap_or("N/A".into()),
            transmission_speeds: vin.get_transmission_speeds().unwrap_or(-1).to_string(),
            vehicle_base_price: vin.get_vehicle_base_price().unwrap_or(-1.0).to_string(),
            number_of_rows: vin.number_of_rows().unwrap_or(-1).to_string(),
            number_of_seats: vin.number_of_seats().unwrap_or(-1).to_string(),
            brake_system: vin.get_brake_system().unwrap_or("N/A".into()),
            engine_displacement: vin.get_engine_displacement().unwrap_or(-1.0).to_string(),
            gross_vehicle_weight_rating: vin.get_vehicle_weight_rating().unwrap_or("N/A".into()),
            airbag_locations_curtain: vin.airbag_locations_curtain().unwrap_or("N/A".into()),
            backup_camera: vin.backup_camera().unwrap_or("N/A".into()),
            drive_type: vin.get_drive_type().unwrap_or("N/A".into()),
            vehicle_manufacturer: vin.get_vehicle_manufacturer().unwrap_or("N/A".into()),
        };

        let _ = window_arc.emit("decode-vin-result", v_info);
    });
}

pub fn listen_connect_elm(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::new(window.clone());
    let window_clone = Arc::clone(&window_arc);

    window_clone.listen("connect-elm", move |event| {
        let payload = event.payload();
        let connect_payload: ConnectPaylod = match serde_json::from_str(payload) {
            Ok(p) => p,
            Err(e) => {
                println!("Failed to parse connect payload: {e}");
                return;
            }
        };

        let obd = connect_obd(
            &window_arc,
            connect_payload.serial_port,
            connect_payload.baud_rate,
            connect_payload.protocol,
        );

        if let Some(obd) = obd {
            // Handlers from an earlier connection (one that dropped rather
            // than being disconnected) would otherwise answer too, once per
            // old connection.
            unlisten_events(&window_arc);
            // The last car's codes stay on screen after disconnecting, and can
            // still be explained. This may be another car.
            obdium::explain::forget();

            let obd = Arc::new(Mutex::new(obd));

            {
                let mut active = ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner());
                *active = Some(Arc::clone(&obd));
            }

            listen_disconnect_elm(&window_arc);
            listen_set_unit_preferences(&window_arc, &obd);
            listen_send_connection_status(&window_arc, &obd);
            listen_change_obd_settings(&window_arc, &obd);
            listen_send_pids(&window_arc, &obd);
            listen_send_readiness_test(&window_arc, &obd);
            listen_send_monitor_tests(&window_arc, &obd);
            super::maker::listen_check(&window_arc, &obd);
            super::learn::listen(&window_arc, &obd);
            super::car_check::listen(&window_arc, &obd);
            listen_send_dtcs(&window_arc, &obd);
            listen_clear_dtcs(&window_arc, &obd);
            listen_run_user_command(&window_arc);

            let initially_ready = {
                let conn = obd.lock().unwrap_or_else(|p| p.into_inner());
                let message = if conn.vehicle_responding() {
                    format!("Connected to {}", conn.serial_port_name().unwrap_or_default())
                } else {
                    "Adapter connected. Waiting for a vehicle response.".to_string()
                };
                do_send_connection_status(&window_arc, &conn, message, true);
                conn.vehicle_responding()
            };
            if initially_ready {
                do_send_vehicle_details(&window_arc, &obd);
            }

            // Live tracking data
            crate::stats::start(&window_arc, &obd);

            // Keep checking whether the connection dropped. A thread rather
            // than an async task: the check can do a blocking serial read.
            let window_arc_clone = Arc::clone(&window_arc);
            let obd_clone = Arc::clone(&obd);
            std::thread::spawn(move || {
                let mut was_responding = initially_ready;
                let mut last_reason = obd_clone.lock().unwrap_or_else(|p| p.into_inner()).silence_reason();
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    let mut obd = obd_clone.lock().unwrap_or_else(|p| p.into_inner());

                    // DISCONNECT takes the connection away (before it locks
                    // it) and reports that itself. Reporting it again here
                    // would show a second, "could not connect", notification.
                    let still_active = ACTIVE_OBD
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .as_ref()
                        .is_some_and(|active| Arc::ptr_eq(active, &obd_clone));
                    if !still_active {
                        break;
                    }

                    if !obd.is_connected() {
                        do_send_connection_status(
                            &window_arc_clone,
                            &obd,
                            "Connection dropped".to_string(),
                            false,
                        );
                        let mut active = ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner());
                        *active = None;
                        drop(obd);
                        unlisten_events(&window_arc_clone);
                        break;
                    }

                    // The USB adapter stays connected when the ignition is
                    // turned off, so also watch whether the car answers.
                    // Skip while another task has paused polling.
                    if PAUSE_OBD_COUNT.load(Ordering::Relaxed) > 0 {
                        continue;
                    }
                    let responding = obd.check_vehicle_responding(Duration::from_secs(4));
                    let reason = obd.silence_reason();
                    if responding == was_responding && reason != last_reason {
                        // Still silent, but the adapter now gives another
                        // reason (Automatic moved on to the K-line protocols).
                        last_reason = reason;
                        let message = "The vehicle is still not answering.".to_string();
                        do_send_connection_status(&window_arc_clone, &obd, message, true);
                    } else if responding != was_responding {
                        last_reason = reason;
                        was_responding = responding;
                        let message = if responding {
                            "The vehicle is answering again.".to_string()
                        } else {
                            "The adapter is still connected, but the vehicle stopped answering. Turn the ignition on to resume.".to_string()
                        };
                        do_send_connection_status(&window_arc_clone, &obd, message, true);
                        if responding {
                            drop(obd);
                            do_send_vehicle_details(&window_arc_clone, &obd_clone);
                        }
                    }
                }
            });
        }
    });
}

pub fn listen_disconnect_elm(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::clone(window);
    for_connection(window.listen("disconnect-elm", move |_| {
        // Taking it away first means a second DISCONNECT finds nothing to do.
        let Some(connection) = ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner()).take() else {
            return;
        };
        // Pause before waiting for the adapter, so polling can't queue more work.
        let pause = PausePolling::new();
        let window = Arc::clone(&window_arc);
        // The adapter can be busy for seconds, so never wait for it here.
        std::thread::spawn(move || {
            let _pause = pause;
            let mut obd = connection.lock().unwrap_or_else(|p| p.into_inner());
            obd.disconnect();
            unlisten_events(&window);
            // Said last: CONNECT works again from here, so the port has to be free.
            do_send_connection_status(&window, &obd, "Disconnected".to_string(), false);
        });
    }));
}

pub fn listen_change_obd_settings(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    for_connection(window.listen("settings-changed", move |event| {
        let payload = event.payload();
        let setting: Setting = match serde_json::from_str(payload) {
            Ok(p) => p,
            Err(e) => {
                println!("Failed to parse setting payload: {e}");
                return;
            }
        };

        let mut obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
        match setting.t_id.as_str() {
            "record-responses" => {
                if let Some(path) = setting.data {
                    println!("record response has a path: {path}");
                    obd.record_requests(setting.checked, path);
                } else {
                    let path = obdium::logs::default_recording();
                    obd.record_requests(setting.checked, path.to_string_lossy().into_owned());
                }
            }
            "replay-responses" => obd.replay_requests(setting.checked),
            _ => (),
        }
    }));
}

pub fn listen_send_dtcs(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    let window_arc = Arc::clone(window);
    for_connection(window.listen("get-dtcs", move |_| {
        let _pause = PausePolling::new();
        let mut obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
        std::thread::sleep(Duration::from_secs(1));

        let Some(scan) = obd.scan_codes() else {
            // No answer is not "no codes".
            let _ = window_arc.emit("update-dtcs", None::<Vec<Dtc>>);
            return;
        };
        println!("codes: {:?}", scan.codes);
        let incomplete = scan.incomplete;

        // Remember the scan so a code can be explained without asking the
        // car again (by the Claude API path or an agent over MCP).
        obdium::explain::remember_codes(
            scan.codes
                .iter()
                .map(|(status, dtc)| obdium::explain::ScannedCode {
                    code: dtc.dtc.clone(),
                    status: status.to_string(),
                    description: dtc.description.clone(),
                })
                .collect(),
            scan.check_engine_light,
        );

        // create serializable DTC struct from TroubleCode struct
        let serialized: Vec<Dtc> = scan
            .codes
            .into_iter()
            .map(|(status, dtc)| Dtc {
                offline: obdium::explain::offline_explanation(&dtc.dtc),
                guide: obdium::explain::code_guide(&dtc.dtc),
                status_meaning: obdium::explain::status_meaning(status).to_string(),
                name: dtc.dtc,
                category: dtc.category.system_letter().to_string(),
                description: dtc.description,
                permanant: dtc.permanant,
                status: status.to_string(),
                location: dtc.category.as_str().to_string(),
            })
            .collect();

        // The conditions saved when a code was set. Only stored codes have
        // one, and asking a car without codes would only cost time.
        let has_stored = serialized.iter().any(|dtc| dtc.status == "STORED");
        let freeze_frame = if has_stored { obd.get_freeze_frame() } else { None };
        let _ = window_arc.emit("freeze-frame", freeze_frame);

        let _ = window_arc.emit("update-dtcs", serialized);
        // After the codes: some computer's codes are missing from them.
        if incomplete {
            let _ = window_arc.emit("dtcs-incomplete", ());
        }
    }));
}

pub fn listen_clear_dtcs(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    let window_arc = Arc::clone(window);
    for_connection(window.listen("clear-dtcs", move |_| {
        let _pause = PausePolling::new();
        let mut obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
        let failure = match obd.clear_trouble_codes() {
            Ok(()) => None,
            Err(obdium::obd::Error::DTCClearFailed(failure)) => Some(failure),
            Err(_) => Some(obdium::diagnostics::ClearFailure::NoAnswer),
        };
        // null when every computer that answered said yes
        let _ = window_arc.emit("clear-dtcs-result", failure);
    }));
}

pub fn listen_send_connection_status(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    let window_arc = Arc::clone(window);
    for_connection(window.listen("get-connection-status", move |_| {
        let obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
        do_send_connection_status(&window_arc, &obd, "".into(), obd.is_connected());
    }));
}

pub fn listen_run_user_command(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::clone(window);
    let user_command_event = window.listen("terminal-command", move |event| {
        PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(50));

        // It arrives as a JSON string, quotes included.
        let command: String =
            serde_json::from_str(event.payload()).unwrap_or_else(|_| event.payload().to_string());

        let obd_arc = {
            let active = ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner());
            active.clone()
        };

        if let Some(obd_arc) = obd_arc {
            let mut obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
            let reply = obd.run_text(&command).unwrap_or_else(|err| err.to_string());
            do_send_command_output(&window_arc, format!("Response: {reply}"));
        }

        PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
    });

    for_connection(user_command_event);
}

pub fn listen_set_unit_preferences(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    for_connection(window.listen("set-unit-preferences", move |event| {
        let payload = event.payload();
        println!("Setting unit preference to {}", payload);

        let mut obd = obd_arc.lock().unwrap_or_else(|p| p.into_inner());
        let unit_preferences: UnitPreferences = match serde_json::from_str(payload) {
            Ok(unit_preferences) => unit_preferences,
            Err(err) => {
                println!("error serializing UnitPreferences from frontned: {err}");
                return;
            }
        };

        obd.set_unit_preferences(unit_preferences);
    }));
}

// Calls to the frontend from the backend
// where the backend umprompty tells the
// frontend to do something.
//
// In this case, the frontend would be listening for these events.

pub fn do_send_command_output(window: &Arc<WebviewWindow>, msg: String) {
    let _ = window.emit("update-command-output", msg);
}

pub fn do_send_vehicle_details(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd = Arc::clone(obd);
    let window = Arc::clone(window);
    // A thread rather than an async task: it sleeps and reads the serial port.
    std::thread::spawn(move || {
        // The first readings matter more than the car's name.
        std::thread::sleep(Duration::from_millis(4000));
        // One frame lost on the way loses the whole VIN, so ask again.
        let mut vin = None;
        for _ in 0..3 {
            let _pause = PausePolling::new();
            let mut obd = obd.lock().unwrap_or_else(|p| p.into_inner());
            if !obd.is_connected() {
                return;
            }
            vin = obd.get_vin();
            if vin.is_some() {
                break;
            }
        }
        let Some(vin) = vin else {
            println!("error: getting vin. vin is none.");
            return;
        };
        let unpacking = vpic_state() == VpicState::Unpacking;
        send_vehicle(&window, &vin);

        // The first time OBDium runs, the car can be there before the
        // database that knows its name. Say it again once that is ready.
        if unpacking {
            while vpic_state() == VpicState::Unpacking {
                std::thread::sleep(Duration::from_secs(1));
            }
            let connected = obd.lock().unwrap_or_else(|p| p.into_inner()).is_connected();
            if let (true, Ok(vin)) = (connected, VIN::new(vin.get_vin())) {
                send_vehicle(&window, &vin);
            }
        }
    });
}

fn send_vehicle(window: &WebviewWindow, vin: &VIN) {
    let make = match vin.get_vehicle_make() {
        Ok(make) => make,
        Err(err) => {
            println!(
                "failed to resolve vehicle make from vin: '{}'",
                vin.get_vin()
            );
            println!("error: {err}");
            "??".to_string()
        }
    };

    let model = match vin.get_vehicle_model() {
        Ok(model) => model,
        Err(err) => {
            println!(
                "failed to resolve vehicle model from vin: '{}'",
                vin.get_vin()
            );
            println!("error: {err}");
            "??".to_string()
        }
    };

    obdium::explain::remember_vehicle(obdium::explain::VehicleContext::from_vin(vin));

    let v_info = VehicleInfo {
        vin: vin.get_vin().to_string(),
        make,
        model,
        year: vin.get_model_year().ok(),
    };

    let _ = window.emit("vehicle-details", v_info);
}

pub fn do_send_connection_status(
    window: &WebviewWindow,
    obd: &OBD,
    message: String,
    connected: bool,
) {
    let port = obd.serial_port_name().unwrap_or_default();
    let baud = obd.serial_port_baud_rate().unwrap_or_default();
    let conn_status = ConnectionStatus {
        connected,
        vehicle_responding: obd.vehicle_responding(),
        message,
        serial_port: port,
        baud_rate: baud,
        protocol: obd.get_protocol_number(),
        reason: obd.silence_reason(),
    };

    println!("connection status: {conn_status:?}");
    let _ = window.emit("connection-status", conn_status);
}
