//! Tauri commands for recordings (`obdium::recordings`), and the one being
//! made now. Readings go into it here, on their way to the window (stats.rs),
//! so it doesn't depend on what the window is doing.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use obdium::recordings::{self, Car, Full, Loaded, Marker, Recorder, Recording};
use obdium::OBD;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::ACTIVE_OBD;

struct Active {
    recorder: Recorder,
    /// Which connection it records, so an old one ending can't end it.
    connection: usize,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

fn active() -> MutexGuard<'static, Option<Active>> {
    ACTIVE.lock().unwrap_or_else(|p| p.into_inner())
}

fn connection_id(obd: &Arc<Mutex<OBD>>) -> usize {
    Arc::as_ptr(obd) as usize
}

type Answer<T> = Result<T, String>;

fn dir(app: &AppHandle) -> Answer<PathBuf> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings"))
}

/// Says that a recording ended without the user stopping it.
#[derive(Serialize, Clone)]
struct Ended {
    recording: Option<Recording>,
    /// "disconnected", "full" or "failed"
    why: &'static str,
}

/// Every reading on its way to the window.
pub fn reading(window: &WebviewWindow, source: &str, name: &str, unit: &str, value: Option<f32>, words: Option<&str>) {
    let mut active = active();
    let Some(current) = active.as_mut() else { return };
    let why = match current.recorder.add(source, name, unit, value, words) {
        Ok(()) => return,
        Err(Full::TooLong) => "full",
        Err(Full::Io(error)) => {
            println!("stopped recording: {error}");
            "failed"
        }
    };
    let recording = active.take().and_then(|current| current.recorder.finish().ok());
    let _ = window.emit("recording-ended", Ended { recording, why });
}

/// The connection is gone, and its recording with it.
pub fn connection_ended(window: &WebviewWindow, obd: &Arc<Mutex<OBD>>) {
    let mut active = active();
    if active.as_ref().is_none_or(|current| current.connection != connection_id(obd)) {
        return;
    }
    let recording = active.take().and_then(|current| current.recorder.finish().ok());
    let _ = window.emit("recording-ended", Ended { recording, why: "disconnected" });
}

/// The app is closing.
pub fn on_exit() {
    if let Some(current) = active().take() {
        let _ = current.recorder.finish();
    }
}

#[tauri::command(async)]
pub fn recording_start(app: AppHandle, car: Option<Car>, car_id: Option<String>) -> Answer<Recording> {
    let obd = ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner()).clone().ok_or("Connect to your car first.")?;
    let example = obd.lock().unwrap_or_else(|p| p.into_inner()).is_replaying();
    let mut active = active();
    if active.is_some() {
        return Err("Already recording.".into());
    }
    let recorder = Recorder::start(&dir(&app)?, car, car_id, example).map_err(|e| e.to_string())?;
    let recording = recorder.recording().clone();
    *active = Some(Active { recorder, connection: connection_id(&obd) });
    Ok(recording)
}

#[tauri::command(async)]
pub fn recording_stop() -> Answer<Option<Recording>> {
    let current = active().take();
    current.map(|current| current.recorder.finish()).transpose().map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn recordings_list(app: AppHandle) -> Answer<Vec<Recording>> {
    // Held throughout, so one being started isn't taken for one cut short.
    let active = active();
    let id = active.as_ref().map(|current| current.recorder.recording().id.clone());
    recordings::list(&dir(&app)?, id.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn recording_load(app: AppHandle, id: String) -> Answer<Loaded> {
    recordings::load(&dir(&app)?, &id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn recording_rename(app: AppHandle, id: String, name: String) -> Answer<Recording> {
    recordings::rename(&dir(&app)?, &id, &name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn recording_set_markers(app: AppHandle, id: String, markers: Vec<Marker>) -> Answer<()> {
    if let Some(current) = active().as_mut().filter(|current| current.recorder.recording().id == id) {
        return current.recorder.set_markers(markers).map_err(|e| e.to_string());
    }
    recordings::set_markers(&dir(&app)?, &id, markers).map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn recording_delete(app: AppHandle, id: String) -> Answer<()> {
    if active().as_ref().is_some_and(|current| current.recorder.recording().id == id) {
        return Err("Stop recording first.".into());
    }
    recordings::delete(&dir(&app)?, &id).map_err(|e| e.to_string())
}
