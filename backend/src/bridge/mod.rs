pub mod events;

use obdium::OBD;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};
use tauri::{EventId, Listener, WebviewWindow};

pub static ACTIVE_OBD: Lazy<Mutex<Option<Arc<Mutex<OBD>>>>> = Lazy::new(|| Mutex::new(None));
/// Retire only the owner of the active slot, never an equal-valued replacement.
/// The caller must hold the slot lock through any associated publication.
pub(super) fn retire_if_current<T>(slot: &mut Option<Arc<T>>, expected: &Arc<T>) -> bool {
    if slot
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, expected))
    {
        *slot = None;
        true
    } else {
        false
    }
}

/// A catalog belongs to the connection that produced it, not to an
/// equal-valued replacement. A weak owner never keeps its transport alive.
pub(super) struct SessionSnapshot<T, V> {
    owner: Weak<T>,
    value: V,
}

impl<T, V> SessionSnapshot<T, V> {
    pub(super) fn new(owner: &Arc<T>, value: V) -> Self {
        Self {
            owner: Arc::downgrade(owner),
            value,
        }
    }

    /// Caller holds the active-slot lock until publication completes.
    pub(super) fn for_active(&self, slot: &Option<Arc<T>>) -> Option<&V> {
        slot.as_ref()
            .filter(|active| self.owner.ptr_eq(&Arc::downgrade(active)))
            .map(|_| &self.value)
    }
}

/// Install and return evidence only while its original owner is active.
/// The caller holds the active and snapshot locks through publication.
pub(super) fn install_snapshot_if_current<'a, T, V>(
    active: &Option<Arc<T>>,
    stored: &'a mut Option<SessionSnapshot<T, V>>,
    snapshot: SessionSnapshot<T, V>,
) -> Option<&'a V> {
    snapshot.for_active(active)?;
    Some(&stored.insert(snapshot).value)
}

pub static USER_COMMAND_LISTENER: Lazy<Mutex<Option<EventId>>> = Lazy::new(|| Mutex::new(None));
pub static READINESS_TESTS_LISTENER: Lazy<Mutex<Option<EventId>>> = Lazy::new(|| Mutex::new(None));

pub(crate) static CUSTOM_PIDS_TRACKED: Lazy<Mutex<HashMap<String, CustomPid>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

pub fn unlisten_events(window: &Arc<WebviewWindow>) {
    {
        let mut handler = USER_COMMAND_LISTENER.lock().unwrap();
        if let Some(id) = handler.take() {
            window.unlisten(id);
        }
    }
    {
        let mut handler = READINESS_TESTS_LISTENER.lock().unwrap();
        if let Some(id) = handler.take() {
            window.unlisten(id);
        }
    }
}

// Structs that are used as payloads between frontend and backend.

/// Very brief vehicle information
/// No detailed information- use VehicleInfoExtended
/// with the VIN struct for that instead.
#[derive(Serialize, Deserialize, Clone)]
struct VehicleInfo {
    vin: String,
    make: String,
    model: String,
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

#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct FrontendNotification {
    pub title: &'static str,
    pub description: &'static str,
}

/// All relevant information about a
/// vehicle.
///
/// Essential when the frontend
/// requests vehicle info about a VIN but
/// can't use the VIN struct and it's methods.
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

/// Tells the frontend the serial port
/// connection status.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct ConnectionStatus {
    connected: bool,
    message: String,
    serial_port: String,
    baud_rate: u32,
    protocol: u8,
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

    // Optional data to send
    // Used for record_requests file pat
    data: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Dtc {
    category: String,
    description: String,
    name: String,
    permanant: bool,
    location: String,
}

#[cfg(test)]
mod session_ownership_tests {
    use super::{install_snapshot_if_current, retire_if_current, SessionSnapshot};
    use std::sync::{Arc, Mutex};

    #[test]
    fn superseded_watcher_cannot_retire_a_replacement() {
        let old = Arc::new(Mutex::new(42));
        let replacement = Arc::new(Mutex::new(42));
        let mut slot = Some(Arc::clone(&replacement));
        assert!(!retire_if_current(&mut slot, &old));
        assert!(slot
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, &replacement)));
    }

    #[test]
    fn completed_catalog_is_available_without_another_request() {
        let owner = Arc::new(Mutex::new(1));
        let active = Some(Arc::clone(&owner));
        let mut stored = None;
        assert_eq!(
            install_snapshot_if_current(
                &active,
                &mut stored,
                SessionSnapshot::new(&owner, "ready")
            ),
            Some(&"ready")
        );
        assert_eq!(stored.as_ref().unwrap().for_active(&active), Some(&"ready"));
    }

    #[test]
    fn delayed_catalog_cannot_replace_or_publish_current_catalog() {
        let old = Arc::new(Mutex::new(1));
        let current = Arc::new(Mutex::new(2));
        let active = Some(Arc::clone(&current));
        let mut stored = Some(SessionSnapshot::new(&current, "current"));
        let late = SessionSnapshot::new(&old, "late");
        assert_eq!(
            install_snapshot_if_current(&active, &mut stored, late),
            None
        );
        assert_eq!(
            stored.as_ref().unwrap().for_active(&active),
            Some(&"current")
        );
        assert_eq!(
            install_snapshot_if_current(
                &None,
                &mut stored,
                SessionSnapshot::new(&current, "disconnected")
            ),
            None
        );
    }

    #[test]
    fn catalog_snapshot_only_belongs_to_its_active_owner() {
        let first = Arc::new(Mutex::new(42));
        let second = Arc::new(Mutex::new(42));
        let snapshot = SessionSnapshot::new(&first, "first");
        assert_eq!(
            snapshot.for_active(&Some(Arc::clone(&first))),
            Some(&"first")
        );
        assert_eq!(snapshot.for_active(&Some(second)), None);
        assert_eq!(snapshot.for_active(&None), None);
    }

    #[test]
    fn catalog_snapshot_does_not_retain_disconnected_transport() {
        let first = Arc::new(Mutex::new(42));
        let weak = Arc::downgrade(&first);
        let snapshot = SessionSnapshot::new(&first, "first");
        drop(first);
        assert!(weak.upgrade().is_none());
        assert_eq!(snapshot.for_active(&None), None);
    }

    #[test]
    fn current_owner_can_retire_exactly_once() {
        let current = Arc::new(Mutex::new(42));
        let mut slot = Some(Arc::clone(&current));
        assert!(retire_if_current(&mut slot, &current));
        assert!(slot.is_none());
        assert!(!retire_if_current(&mut slot, &current));
    }

    #[test]
    fn delayed_watcher_after_replacement_cannot_clear_active_slot() {
        let old = Arc::new(Mutex::new(1));
        let replacement = Arc::new(Mutex::new(2));
        let slot = Arc::new(Mutex::new(Some(Arc::clone(&old))));
        let (resume, wait) = std::sync::mpsc::channel();
        let worker_slot = Arc::clone(&slot);
        let watcher = std::thread::spawn(move || {
            wait.recv().unwrap();
            let mut slot = worker_slot.lock().unwrap();
            retire_if_current(&mut slot, &old)
        });
        *slot.lock().unwrap() = Some(Arc::clone(&replacement));
        resume.send(()).unwrap();
        assert!(!watcher.join().unwrap());
        assert!(slot
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, &replacement)));
    }
}
