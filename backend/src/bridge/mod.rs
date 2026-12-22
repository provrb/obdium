pub mod ai;
pub mod car_check;
pub mod chatter;
pub mod events;
pub mod learn;
pub mod maker;
pub mod mcp;
pub mod mcp_clients;
pub mod recordings;
pub mod spaces;

use obdium::OBD;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tauri::{EventId, Listener, WebviewWindow};

pub static ACTIVE_OBD: Lazy<Mutex<Option<Arc<Mutex<OBD>>>>> = Lazy::new(|| Mutex::new(None));
/// Event handlers that belong to the current vehicle connection. They are
/// removed when it ends, so a new connection doesn't add a second set (which
/// would answer every request once per connection made so far).
static CONNECTION_LISTENERS: Lazy<Mutex<Vec<EventId>>> = Lazy::new(|| Mutex::new(Vec::new()));

pub(crate) fn for_connection(id: EventId) {
    CONNECTION_LISTENERS.lock().unwrap_or_else(|p| p.into_inner()).push(id);
}

pub(crate) static CUSTOM_PIDS_TRACKED: Lazy<Mutex<HashMap<String, CustomPid>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

pub fn unlisten_events(window: &Arc<WebviewWindow>) {
    let ids: Vec<EventId> = std::mem::take(
        &mut *CONNECTION_LISTENERS.lock().unwrap_or_else(|p| p.into_inner()),
    );
    for id in ids {
        window.unlisten(id);
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct VehicleInfo {
    vin: String,
    make: String,
    model: String,
    year: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct CustomPid {
    pub name: String,
    pub mode: String,
    pub pid: String,
    pub unit: String,
    pub command: String,
    pub equation: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct VehicleInfoExtended {
    error_msg: String,
    vin: String,
    make: String,
    model: String,
    model_year: String,
    engine_model: String,
    cylinder_count: String,
    axel_count: String,
    traction_control: String,
    plant_country: String,
    plant_city: String,
    plant_state: String,
    semi_auto_headlamp_beam_switching: String,
    dynamic_brake_support: String,
    airbag_locations_knee: String,
    airbag_locations_side: String,
    drive_type: String,
    fuel_type: String,
    fuel_delivery_type: String,
    engine_manufacturer: String,
    anti_lock_braking_system: String,
    transmission_style: String,
    steering_location: String,
    keyless_ignition: String,
    top_speed: String,
    daytime_running_light: String,
    window_auto_reverse: String,
    airbag_locations_front: String,
    front_wheel_size: String,
    rear_wheel_size: String,
    automatic_crash_notification: String,
    trim: String,
    transmission_speeds: String,
    vehicle_base_price: String,
    number_of_rows: String,
    number_of_seats: String,
    brake_system: String,
    engine_displacement: String,
    gross_vehicle_weight_rating: String,
    airbag_locations_curtain: String,
    backup_camera: String,
    body_style: String,
    vehicle_manufacturer: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct ConnectionStatus {
    connected: bool,
    /// The adapter can stay connected while the car stops answering
    /// (ignition turned off). Only meaningful when `connected` is true.
    vehicle_responding: bool,
    message: String,
    serial_port: String,
    baud_rate: u32,
    protocol: u8,
    reason: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectPaylod {
    serial_port: String,
    baud_rate: u32,
    protocol: u8,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Setting {
    t_id: String,
    checked: bool,

    // The file path, for record_requests
    data: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Dtc {
    category: String,
    description: String,
    name: String,
    permanant: bool,
    /// "STORED" (service 03), "PENDING" (07) or "PERMANENT" (0A)
    status: String,
    status_meaning: String,
    /// What can be read from the code itself (generic or manufacturer
    /// specific, subsystem)
    #[serde(skip_deserializing)]
    offline: Option<obdium::explain::OfflineExplanation>,
    guide: Option<obdium::explain::CodeGuide>,
    location: String,
}
