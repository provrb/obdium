//! Records every reading to a file while the car is connected.
//!
//! One connection makes one "drive": a CSV of `time_ms,name,value,unit`
//! lines, appended as readings arrive so nothing is lost if the app is
//! closed. Exporting turns it into one row per second, one column per reading.

use chrono::{Local, TimeZone};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// A silence this long ends the drive; the next reading starts a new one.
const GAP_MS: i64 = 60_000;

struct Recorder {
    dir: PathBuf,
    enabled: bool,
    demo: bool,
    drive: Option<(File, i64)>,
}

static RECORDER: Mutex<Recorder> = Mutex::new(Recorder {
    dir: PathBuf::new(),
    enabled: true,
    demo: false,
    drive: None,
});

#[derive(Deserialize)]
struct Reading {
    name: String,
    unit: String,
    value: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Drive {
    pub id: String,
    pub started_ms: i64,
    pub seconds: i64,
    pub distance_km: Option<f64>,
    pub fuel_l: Option<f64>,
}

pub fn set_directory(dir: PathBuf) {
    RECORDER.lock().unwrap().dir = dir;
}

pub fn set_enabled(enabled: bool) {
    let mut recorder = RECORDER.lock().unwrap();
    recorder.enabled = enabled;
    if !enabled {
        recorder.drive = None;
    }
}

/// Called on every new connection. Replayed demo data is not recorded.
pub fn new_connection(demo: bool) {
    let mut recorder = RECORDER.lock().unwrap();
    recorder.demo = demo;
    recorder.drive = None;
}

/// Records one `update-card` payload.
pub fn record(payload: &str) {
    let Ok(reading) = serde_json::from_str::<Reading>(payload) else {
        return;
    };
    if reading.unit.eq_ignore_ascii_case("no data") {
        return;
    }

    let mut recorder = RECORDER.lock().unwrap();
    if !recorder.enabled || recorder.demo || recorder.dir.as_os_str().is_empty() {
        return;
    }

    let now = Local::now();
    let now_ms = now.timestamp_millis();
    let stale = recorder
        .drive
        .as_ref()
        .is_none_or(|(_, last)| now_ms - last > GAP_MS);
    if stale {
        let path = recorder
            .dir
            .join(format!("drive-{}.csv", now.format("%Y%m%d-%H%M%S")));
        let _ = fs::create_dir_all(&recorder.dir);
        recorder.drive = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
            .map(|file| (file, now_ms));
    }

    if let Some((file, last)) = recorder.drive.as_mut() {
        // Commas separate the fields, so none may be left inside one.
        let line = format!(
            "{now_ms},{},{},{}\n",
            reading.name.replace(',', " "),
            reading.value,
            reading.unit.replace(',', " ")
        );
        if file.write_all(line.as_bytes()).is_ok() {
            *last = now_ms;
        }
    }
}

fn lines(text: &str) -> impl Iterator<Item = (i64, &str, &str, &str)> {
    text.lines().filter_map(|line| {
        let mut fields = line.splitn(4, ',');
        Some((
            fields.next()?.parse().ok()?,
            fields.next()?,
            fields.next()?,
            fields.next()?,
        ))
    })
}

fn summarise(id: String, text: &str) -> Option<Drive> {
    let (mut first, mut last) = (None, 0);
    let (mut distance_km, mut fuel_l) = (None, None);
    for (time, name, value, _) in lines(text) {
        first.get_or_insert(time);
        last = time;
        // Trip totals only grow, so the last one is the drive's total.
        match name {
            "Trip Distance" => distance_km = value.parse().ok(),
            "Est. Fuel Used" => fuel_l = value.parse().ok(),
            _ => {}
        }
    }
    let started_ms = first?;
    Some(Drive {
        id,
        started_ms,
        seconds: (last - started_ms) / 1000,
        distance_km,
        fuel_l,
    })
}

/// One row per second, one column per reading, each holding its latest value.
fn table(text: &str) -> String {
    let mut columns: Vec<String> = Vec::new();
    let mut seen = HashMap::new();
    for (_, name, _, unit) in lines(text) {
        seen.entry(name).or_insert_with(|| {
            columns.push(format!("{name} ({unit})"));
            columns.len() - 1
        });
    }

    let mut out = format!("Time,{}\n", columns.join(","));
    let mut latest = vec![""; columns.len()];
    let mut second = None;
    let mut push_row = |second: i64, latest: &[&str]| {
        if let Some(time) = Local.timestamp_opt(second, 0).single() {
            out.push_str(&format!(
                "{},{}\n",
                time.format("%Y-%m-%d %H:%M:%S"),
                latest.join(",")
            ));
        }
    };
    for (time, name, value, _) in lines(text) {
        if let Some(previous) = second.filter(|previous| *previous != time / 1000) {
            push_row(previous, &latest);
        }
        second = Some(time / 1000);
        latest[seen[name]] = value;
    }
    if let Some(second) = second {
        push_row(second, &latest);
    }
    out
}

/// The file of a drive, refusing anything that is not one of ours.
fn drive_path(dir: &Path, id: &str) -> Result<PathBuf, String> {
    let valid = id.starts_with("drive-")
        && id.ends_with(".csv")
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && !id.contains("..");
    valid.then(|| dir.join(id)).ok_or_else(|| "No such drive".into())
}

fn directory() -> PathBuf {
    RECORDER.lock().unwrap().dir.clone()
}

/// Saved drives, newest first.
#[tauri::command]
pub fn list_drives() -> Vec<Drive> {
    let Ok(entries) = fs::read_dir(directory()) else {
        return Vec::new();
    };
    let mut drives: Vec<Drive> = entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            drive_path(&directory(), &id).ok()?;
            summarise(id, &fs::read_to_string(entry.path()).ok()?)
        })
        .collect();
    drives.sort_by_key(|drive| std::cmp::Reverse(drive.started_ms));
    drives
}

#[tauri::command]
pub fn drive_csv(id: String) -> Result<String, String> {
    let path = drive_path(&directory(), &id)?;
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    Ok(table(&text))
}

#[tauri::command]
pub fn delete_drive(id: String) -> Result<(), String> {
    let path = drive_path(&directory(), &id)?;
    fs::remove_file(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVE: &str = "1000000,Engine Speed,700,RPM\n\
        1000200,Trip Distance,0.5,KM\n\
        1002000,Engine Speed,900,RPM\n\
        1002100,Est. Fuel Used,0.04,L\n\
        1002200,Trip Distance,1.2,KM\n";

    #[test]
    fn summary_takes_the_last_totals() {
        let drive = summarise("drive-1.csv".into(), DRIVE).unwrap();
        assert_eq!(drive.seconds, 2);
        assert_eq!(drive.distance_km, Some(1.2));
        assert_eq!(drive.fuel_l, Some(0.04));
        assert_eq!(summarise("drive-2.csv".into(), ""), None);
    }

    #[test]
    fn export_has_a_column_per_reading() {
        let table = table(DRIVE);
        let rows: Vec<&str> = table.lines().collect();
        assert_eq!(rows[0], "Time,Engine Speed (RPM),Trip Distance (KM),Est. Fuel Used (L)");
        assert_eq!(rows.len(), 3);
        assert!(rows[1].ends_with(",700,0.5,"), "{}", rows[1]);
        assert!(rows[2].ends_with(",900,1.2,0.04"), "{}", rows[2]);
    }

    #[test]
    fn only_drive_files_can_be_opened() {
        let dir = Path::new("drives");
        assert!(drive_path(dir, "drive-20261228-170000.csv").is_ok());
        for bad in ["../x.csv", "drive-../../x.csv", "drive-a/b.csv", "other.csv"] {
            assert!(drive_path(dir, bad).is_err(), "{bad}");
        }
    }
}
