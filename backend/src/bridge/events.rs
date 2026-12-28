/// Events to bridge the frontend with
/// the backend.
///
/// Includes listening for requests from the frontend
/// to perform actions
///
use super::{
    ConnectPaylod, ConnectionStatus, Dtc, FrontendNotification, Setting, VehicleInfo,
    VehicleInfoExtended, ACTIVE_OBD,
};
use crate::bridge::{for_connection, unlisten_events, CustomPid, CUSTOM_PIDS_TRACKED};
use crate::{connect_obd, track_data, OBD};
use obdium::dicts::PID_INFOS;
use obdium::scalar::UnitPreferences;
use obdium::vin::VIN;
use obdium::{Command, SerialPortCandidate, PAUSE_OBD_COUNT};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{async_runtime::spawn, WebviewWindow};
use tauri::{Emitter, Listener};
use tokio::time::sleep;

// "Listen" events
//
// Where the backend "listens" for events from the frontend
// All listen events are prefixed with 'listen'

pub fn listen_send_pids(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(50));

    let window_arc = Arc::new(window.clone());
    let pids = {
        let mut obd = obd.lock().unwrap();
        obd.get_service_supported_pids("01")
    };

    println!("Supported pids list: \n{:?}", pids);

    let supported_pids: Vec<&String> = { pids.values().flatten().collect() };

    let mut supported_pids_info = PID_INFOS.to_owned();
    supported_pids_info
        .iter_mut()
        .for_each(|pid| pid.supported = supported_pids.contains(&&pid.pid.to_string()));
    supported_pids_info.sort_by_key(|b| std::cmp::Reverse(b.supported));

    if supported_pids_info.is_empty() {
        supported_pids_info = PID_INFOS.to_vec();
    }

    PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
    println!("Supported pids: {supported_pids_info:?}");

    for_connection(window.listen("get-pids", move |_| {
        let _ = window_arc.emit("update-pids", &supported_pids_info);
    }));
}

pub fn listen_track_custom_pid(window: &Arc<WebviewWindow>) {
    window.listen("track-custom-pid", move |event| {
        let payload = event.payload();
        println!("Request to track custom pid: {payload}");

        let mut pids = CUSTOM_PIDS_TRACKED.lock().unwrap();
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

        let mut pids = CUSTOM_PIDS_TRACKED.lock().unwrap();
        pids.remove(&pid_name);
    });
}

pub fn listen_send_readiness_test(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let window_arc = Arc::new(window.clone());
    let obd_arc = Arc::clone(obd);
    let window_clone = Arc::clone(&window_arc);
    let readiness_test_event = window_clone.listen("get-readiness-tests", move |_| {
        PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(50));

        let mut obd = obd_arc.lock().unwrap();
        let tests = [
            obd.get_common_tests_status().to_vec(),
            obd.get_advanced_tests_status().to_vec(),
        ]
        .concat();

        PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);

        let _ = window_arc.emit("update-readiness-tests", tests);
    });

    for_connection(readiness_test_event);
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
                .map(|name| SerialPortCandidate {
                    name,
                    baud_rate: None,
                    is_elm: false,
                })
                .collect();

            // While connected, the adapter is busy answering the dashboard,
            // so the ports are listed without being probed.
            let connected = ACTIVE_OBD.lock().unwrap().is_some();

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
                        ports: OBD::scan_serial_ports(),
                        scanning: false,
                        checked: true,
                    },
                );
            }

            PORT_SCAN_RUNNING.store(false, Ordering::SeqCst);
        });
    });
}

// TODO: This is an eye sore.
pub fn listen_decode_vin(window: &WebviewWindow) {
    let window_arc = Arc::new(window.clone());
    let window_clone = Arc::clone(&window_arc);
    window_clone.listen("decode-vin", move |event| {
        let vin = match VIN::new(event.payload().replace("\"", "")) {
            Ok(vin) => vin,
            Err(err) => {
                // emit error
                let v_info = VehicleInfoExtended {
                    error_msg: format!("{}", err),
                    ..Default::default()
                };

                let _ = window_arc.emit("decode-vin-result", v_info);
                return;
            }
        };

        let error_message = {
            if let Err(error) = vin.checksum() {
                format!("{}", error)
            } else {
                "Decoded successfully.".to_string()
            }
        };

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

static DISCONNECTING: AtomicBool = AtomicBool::new(false);

pub(crate) fn disconnect_pending() -> bool {
    DISCONNECTING.load(Ordering::Acquire)
}

fn is_current_connection(obd: &Arc<Mutex<OBD>>) -> bool {
    ACTIVE_OBD.lock().unwrap().as_ref().is_some_and(|active| Arc::ptr_eq(active, obd))
}

// Called with the connection's OBD lock held. Keep the active Arc registered
// until cleanup finishes; a stale worker must never clean up a newer session.
fn finish_disconnect(window: &Arc<WebviewWindow>, connection: &Arc<Mutex<OBD>>, obd: &mut OBD, message: &str) {
    if !is_current_connection(connection) {
        return;
    }
    obd.disconnect();
    obdium::explain::forget();
    unlisten_events(window);
    *ACTIVE_OBD.lock().unwrap() = None;
    do_send_connection_status(window, obd, message.to_string(), false);
}

struct DisconnectGuard;
impl Drop for DisconnectGuard {
    fn drop(&mut self) {
        PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
        DISCONNECTING.store(false, Ordering::Release);
    }
}

pub fn listen_connect_elm(window: &Arc<WebviewWindow>) {
    // App-lifetime handler: do not put it in CONNECTION_LISTENERS.
    listen_disconnect_elm(window);
    let window_arc = Arc::new(window.clone());
    let window_clone = Arc::clone(&window_arc);

    window_clone.listen("connect-elm", move |event| {
        if ACTIVE_OBD.lock().unwrap().is_some() {
            return;
        }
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

            let obd = Arc::new(Mutex::new(obd));

            {
                let mut active = ACTIVE_OBD.lock().unwrap();
                *active = Some(Arc::clone(&obd));
            }

            listen_set_unit_preferences(&window_arc, &obd);
            listen_send_connection_status(&window_arc, &obd);
            listen_change_obd_settings(&window_arc, &obd);
            listen_send_pids(&window_arc, &obd);
            listen_send_readiness_test(&window_arc, &obd);
            listen_send_dtcs(&window_arc, &obd);
            listen_clear_dtcs(&window_arc, &obd);
            listen_run_user_command(&window_arc);

            {
                let obd = obd.lock().unwrap();
                let port = obd.serial_port_name().unwrap_or_default();
                let message = match obd.serial_port_baud_rate() {
                    Some(baud) => format!("Connected to port {port} on {baud} baud"),
                    // Wi-Fi adapters are reached over TCP and have no baud rate.
                    None => format!("Connected to Wi-Fi adapter {port}"),
                };
                do_send_connection_status(&window_arc, &obd, message, true);
            }

            do_send_vehicle_details(&window_arc, &obd);
            track_data(&window_arc, &obd);

            // spawn thread to keep checking if obd disconnects
            let window_arc_clone = Arc::clone(&window_arc);
            let obd_clone = Arc::clone(&obd);
            spawn(async move {
                let mut was_responding = true;
                loop {
                    sleep(Duration::from_secs(1)).await;
                    if !is_current_connection(&obd_clone) {
                        break;
                    }
                    let mut obd = obd_clone.lock().unwrap();
                    if !is_current_connection(&obd_clone) {
                        break;
                    }
                    if !obd.is_connected() {
                        finish_disconnect(&window_arc_clone, &obd_clone, &mut obd, "Connection dropped");
                        break;
                    }

                    // The USB adapter stays connected when the ignition is
                    // turned off, so also watch whether the car answers.
                    // Skip while another task has paused polling.
                    if PAUSE_OBD_COUNT.load(Ordering::Relaxed) > 0 {
                        continue;
                    }
                    let responding = obd.check_vehicle_responding(Duration::from_secs(4));
                    if !obd.is_connected() {
                        finish_disconnect(&window_arc_clone, &obd_clone, &mut obd, "Connection dropped");
                        break;
                    }
                    if responding != was_responding {
                        was_responding = responding;
                        let message = if responding {
                            "The vehicle is answering again.".to_string()
                        } else {
                            "The adapter is still connected, but the vehicle stopped answering. Turn the ignition on to resume.".to_string()
                        };
                        do_send_connection_status(&window_arc_clone, &obd, message, true);
                    }
                }
            });

        }
    });
}

pub fn listen_disconnect_elm(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::clone(window);
    window.listen("disconnect-elm", move |_| {
        if DISCONNECTING.swap(true, Ordering::AcqRel) {
            return;
        }
        // Pause before waiting for the adapter, so polling cannot queue more work.
        PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        let guard = DisconnectGuard;
        let connection = ACTIVE_OBD.lock().unwrap().clone();
        let window = Arc::clone(&window_arc);
        // Serial I/O is blocking. Never wait for the OBD mutex in this callback.
        std::thread::spawn(move || {
            let _guard = guard;
            if let Some(connection) = connection {
                let mut obd = connection.lock().unwrap_or_else(|p| p.into_inner());
                finish_disconnect(&window, &connection, &mut obd, "Disconnected from ELM327");
            } else if ACTIVE_OBD.lock().unwrap().is_none() {
                do_send_connection_status(&window, &OBD::default(), "Already disconnected".into(), false);
            }
        });
    });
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

        let mut obd = obd_arc.lock().unwrap();
        match setting.t_id.as_str() {
            "record-responses" => {
                if let Some(path) = setting.data {
                    println!("record response has a path: {path}");
                    obd.record_requests(setting.checked, path);
                } else {
                    obd.record_requests(setting.checked, "./data/requests.json".into());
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
    for_connection(window.listen("get-dtcs", move |event| {
        // `{"allModules": true}` adds a UDS scan of every module (opt-in,
        // see the "Scan all modules" setting). Older callers send nothing.
        let all_modules = serde_json::from_str::<serde_json::Value>(event.payload())
            .ok()
            .and_then(|payload| payload.get("allModules")?.as_bool())
            .unwrap_or(false);

        let mut obd = obd_arc.lock().unwrap();
        std::thread::sleep(Duration::from_secs(1));

        let check_engine_light = obd.has_check_engine_light();
        let mut groups = [
            ("STORED", obd.get_trouble_codes()),
            ("PENDING", obd.get_pending_trouble_codes()),
            ("PERMANENT", obd.get_permanant_trouble_codes()),
        ];

        if all_modules {
            match obd.get_module_trouble_codes() {
                Ok(module_codes) => {
                    println!("uds module codes: {module_codes:?}");
                    merge_module_codes(&mut groups, module_codes);
                }
                Err(err) => {
                    println!("uds module scan skipped: {err}");
                    let _ = window_arc.emit(
                        "display-notification",
                        FrontendNotification {
                            title: "SCAN ALL MODULES",
                            description: "Skipped: this vehicle does not use CAN, so it has no UDS module scan. Only emissions codes were read.",
                        },
                    );
                }
            }
        }
        println!("codes: {:?}", groups);

        // Remember the scan so a code can be explained without asking the
        // car again (by the Claude API path or an agent over MCP).
        obdium::explain::remember_codes(
            groups
                .iter()
                .flat_map(|(status, codes)| {
                    codes.iter().map(move |dtc| obdium::explain::ScannedCode {
                        code: dtc.dtc.clone(),
                        status: status.to_string(),
                        description: dtc.description.clone(),
                    })
                })
                .collect(),
            Some(check_engine_light),
        );

        // create serializable DTC struct from TroubleCode struct
        let serialized: Vec<Dtc> = groups
            .into_iter()
            .flat_map(|(status, codes)| codes.into_iter().map(move |dtc| (status, dtc)))
            .map(|(status, dtc)| Dtc {
                offline: obdium::explain::offline_explanation(&dtc.dtc),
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
    }));
}

/// Adds codes from the UDS module scan to the stored/pending groups.
///
/// A confirmed code is listed as stored, anything else (pending, or failed
/// its last test) as pending. A code the emissions services already listed
/// in that group is not repeated. The description says which module
/// reported it and the full UDS code, e.g. `(module 7E9, C0121-1C)`.
fn merge_module_codes(
    groups: &mut [(&'static str, Vec<obdium::diagnostics::TroubleCode>); 3],
    module_codes: Vec<obdium::diagnostics::ModuleTroubleCode>,
) {
    for module_code in module_codes {
        let status = if module_code.confirmed() { "STORED" } else { "PENDING" };
        let Some((_, codes)) = groups.iter_mut().find(|(s, _)| *s == status) else {
            continue;
        };
        if codes.iter().any(|c| c.dtc == module_code.code.dtc) {
            continue;
        }
        let mut code = module_code.code.clone();
        let module = if module_code.ecu.is_empty() {
            String::new()
        } else {
            format!("module {}, ", module_code.ecu)
        };
        code.description = format!("{} ({module}{})", code.description, module_code.full_code());
        codes.push(code);
    }
}

pub fn listen_clear_dtcs(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    for_connection(window.listen("clear-dtcs", move |_| {
        let mut obd = obd_arc.lock().unwrap();
        let _ = obd.clear_trouble_codes();
    }));
}

pub fn listen_send_connection_status(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    let obd_arc = Arc::clone(obd);
    let window_arc = Arc::clone(window);
    for_connection(window.listen("get-connection-status", move |_| {
        let obd = obd_arc.lock().unwrap();
        do_send_connection_status(&window_arc, &obd, "".into(), obd.is_connected());
    }));
}

pub fn listen_run_user_command(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::clone(window);
    let user_command_event = window.listen("terminal-command", move |event| {
        PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(50));

        let command = event.payload();

        let obd_arc = {
            let active = ACTIVE_OBD.lock().unwrap();
            active.clone()
        };

        if let Some(obd_arc) = obd_arc {
            let mut obd = obd_arc.lock().unwrap();
            if let Err(err) = obd.send_command(&mut Command::new_arb(command)) {
                do_send_command_output(&window_arc, format!("Response: {}", err));
            }

            match obd.get_pid_response() {
                Ok(response) => {
                    do_send_command_output(
                        &window_arc,
                        format!(
                            "Response: {}",
                            response
                                .raw_response()
                                .unwrap_or("n/a".to_string())
                                .replace("\n", " ")
                        ),
                    );
                }
                Err(err) => {
                    do_send_command_output(&window_arc, format!("Response: {}", err));
                }
            }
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

        let mut obd = obd_arc.lock().unwrap();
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
    spawn(async move {
        PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(4000));
        let connection = Arc::clone(&obd);
        let mut obd = obd.lock().unwrap();
        if !is_current_connection(&connection) || !obd.is_connected() || DISCONNECTING.load(Ordering::Acquire) {
            PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
            return;
        }

        // send the vin and vehicle details to the frontend
        match obd.get_vin() {
            Some(vin) => {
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

                obdium::explain::remember_vehicle(obdium::explain::VehicleContext::from_vin(&vin));

                let v_info = VehicleInfo {
                    vin: vin.get_vin().to_string(),
                    make,
                    model,
                    year: vin.get_model_year().ok(),
                };

                window.emit("vehicle-details", v_info).unwrap();
            }
            None => {
                println!("error: getting vin. vin is none.");
            }
        };

        PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
    });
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
    };

    println!("connection status: {conn_status:?}");
    let _ = window.emit("connection-status", conn_status);
}
