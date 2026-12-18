//! Recordings of readings over time, for playing back later.
//!
//! Each is two files in OBDium's app folder: `<id>.json` says what it is (car,
//! date, length, markers) and `<id>.jsonl` holds the readings, one line each,
//! added as they come in. A crash costs the last line at most.
//!
//! They never hold the VIN, and nothing here is ever part of a Space.
//! (`replay.rs` is something else: the adapter's raw replies, and Demo mode.)

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::Instant,
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::space::store::write_atomic;

const VERSION: u32 = 1;
/// More than half a day of readings from a fast adapter.
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_MARKERS: usize = 1000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Car {
    pub make: String,
    pub model: String,
    pub year: Option<i32>,
}

/// A moment the user marked, or an alert did.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    /// Milliseconds from the start
    pub t: u64,
    #[serde(default)]
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub version: u32,
    pub id: String,
    /// Empty until the user names it
    #[serde(default)]
    pub name: String,
    pub started_at: String,
    pub car: Option<Car>,
    /// The window's own id for the car, not the VIN
    pub car_id: Option<String>,
    /// Made from example data, not a car
    #[serde(default)]
    pub example: bool,
    #[serde(default)]
    pub length_ms: u64,
    #[serde(default)]
    pub readings: usize,
    #[serde(default)]
    pub markers: Vec<Marker>,
    /// False while recording, and after a crash
    #[serde(default)]
    pub finished: bool,
}

/// One line of the `.jsonl` file. `r` is the reading's number, and the line
/// that first uses a number says what it stands for.
#[derive(Serialize, Deserialize, Default)]
struct Line {
    t: u64,
    r: usize,
    v: Option<f32>,
    /// The value in words
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unit: Option<String>,
}

#[derive(Serialize, Debug, Default)]
pub struct Series {
    pub source: String,
    pub name: String,
    pub t: Vec<u64>,
    pub v: Vec<Option<f32>>,
    /// The unit, and the sample it starts at. More than one when Preferences
    /// changed while recording.
    pub units: Vec<(usize, String)>,
    /// What values mean, for readings in words
    pub words: BTreeMap<String, String>,
}

#[derive(Serialize, Debug)]
pub struct Loaded {
    pub recording: Recording,
    pub series: Vec<Series>,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, what)
}

/// Ids come from the window, and are only ever file names OBDium made.
fn file(dir: &Path, id: &str, extension: &str) -> io::Result<PathBuf> {
    let id = Uuid::parse_str(id).map_err(|_| invalid("not a recording"))?;
    Ok(dir.join(format!("{id}.{extension}")))
}

fn read(dir: &Path, id: &str) -> io::Result<Recording> {
    let recording: Recording = serde_json::from_slice(&fs::read(file(dir, id, "json")?)?)?;
    if recording.version > VERSION {
        return Err(invalid("made by a newer OBDium"));
    }
    if recording.id != id {
        return Err(invalid("not a recording"));
    }
    Ok(recording)
}

fn write(dir: &Path, recording: &Recording) -> io::Result<()> {
    write_atomic(&file(dir, &recording.id, "json")?, &serde_json::to_vec_pretty(recording)?)
}

fn clean(text: &str, longest: usize) -> String {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    line.trim().chars().take(longest).collect()
}

fn clean_markers(mut markers: Vec<Marker>) -> Vec<Marker> {
    markers.truncate(MAX_MARKERS);
    for marker in &mut markers {
        marker.id = clean(&marker.id, 64);
        marker.note = clean(&marker.note, 200);
    }
    markers.sort_by_key(|marker| marker.t);
    markers
}

/// Every reading in the file. Lines that make no sense are skipped, such as
/// the last one after a crash.
fn read_series(path: &Path) -> io::Result<Vec<Series>> {
    if fs::metadata(path)?.len() > 2 * MAX_BYTES {
        return Err(invalid("the recording is too big"));
    }
    let mut series: Vec<Series> = Vec::new();
    // By the line's number: which series, and its unit.
    let mut numbers: HashMap<usize, (usize, String)> = HashMap::new();
    let mut at: HashMap<(String, String), usize> = HashMap::new();
    for bytes in BufReader::new(File::open(path)?).split(b'\n') {
        let Ok(line) = serde_json::from_slice::<Line>(&bytes?) else {
            continue;
        };
        if let (Some(source), Some(name)) = (line.source, line.name) {
            let index = *at.entry((source.clone(), name.clone())).or_insert_with(|| {
                series.push(Series { source, name, ..Series::default() });
                series.len() - 1
            });
            numbers.insert(line.r, (index, line.unit.unwrap_or_default()));
        }
        let Some((index, unit)) = numbers.get(&line.r) else {
            continue;
        };
        let one = &mut series[*index];
        if one.t.last().is_some_and(|last| line.t < *last) {
            continue;
        }
        if one.units.last().is_none_or(|(_, last)| last != unit) {
            one.units.push((one.t.len(), unit.clone()));
        }
        if let (Some(value), Some(words)) = (line.v, line.x) {
            one.words.insert(value.to_string(), words);
        }
        one.t.push(line.t);
        one.v.push(line.v);
    }
    Ok(series)
}

/// The end of a recording that was cut short, worked out from its readings.
fn finish_cut_short(dir: &Path, recording: &mut Recording) -> io::Result<()> {
    let series = read_series(&file(dir, &recording.id, "jsonl")?)?;
    recording.length_ms = series.iter().filter_map(|one| one.t.last()).copied().max().unwrap_or(0);
    recording.readings = series.len();
    recording.finished = true;
    write(dir, recording)
}

/// Newest first. `active` is the one being made now, and isn't listed.
pub fn list(dir: &Path, active: Option<&str>) -> io::Result<Vec<Recording>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if path.extension().is_none_or(|extension| extension != "json") || Some(id) == active {
            continue;
        }
        let Ok(mut recording) = read(dir, id) else {
            continue;
        };
        if !recording.finished && finish_cut_short(dir, &mut recording).is_err() {
            continue;
        }
        found.push(recording);
    }
    found.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(found)
}

pub fn load(dir: &Path, id: &str) -> io::Result<Loaded> {
    let mut recording = read(dir, id)?;
    let series = read_series(&file(dir, id, "jsonl")?)?;
    let last = series.iter().filter_map(|one| one.t.last()).copied().max();
    recording.length_ms = recording.length_ms.max(last.unwrap_or(0));
    Ok(Loaded { recording, series })
}

pub fn rename(dir: &Path, id: &str, name: &str) -> io::Result<Recording> {
    let mut recording = read(dir, id)?;
    recording.name = clean(name, 80);
    write(dir, &recording)?;
    Ok(recording)
}

pub fn set_markers(dir: &Path, id: &str, markers: Vec<Marker>) -> io::Result<Recording> {
    let mut recording = read(dir, id)?;
    recording.markers = clean_markers(markers);
    write(dir, &recording)?;
    Ok(recording)
}

pub fn delete(dir: &Path, id: &str) -> io::Result<()> {
    // The readings first: without them the rest is nothing to keep, and a
    // failure leaves it in the list to try again.
    for extension in ["jsonl", "json"] {
        match fs::remove_file(file(dir, id, extension)?) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => (),
        }
    }
    Ok(())
}

/// Why a recording can't take another reading.
#[derive(Debug)]
pub enum Full {
    TooLong,
    Io(io::Error),
}

/// A recording being made.
pub struct Recorder {
    dir: PathBuf,
    recording: Recording,
    file: File,
    started: Instant,
    bytes: u64,
    /// Source, name and unit to the number it's written as
    numbers: HashMap<(String, String, String), usize>,
    /// Each reading's last number, and whether its last value was missing
    last: HashMap<(String, String), (usize, bool)>,
}

impl Recorder {
    pub fn start(dir: &Path, car: Option<Car>, car_id: Option<String>, example: bool) -> io::Result<Recorder> {
        fs::create_dir_all(dir)?;
        let recording = Recording {
            version: VERSION,
            id: Uuid::new_v4().to_string(),
            name: String::new(),
            started_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            car,
            car_id,
            example,
            length_ms: 0,
            readings: 0,
            markers: Vec::new(),
            finished: false,
        };
        let readings = file(dir, &recording.id, "jsonl")?;
        let file = OpenOptions::new().create_new(true).append(true).open(readings)?;
        write(dir, &recording)?;
        Ok(Recorder {
            dir: dir.to_path_buf(),
            recording,
            file,
            started: Instant::now(),
            bytes: 0,
            numbers: HashMap::new(),
            last: HashMap::new(),
        })
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    /// `value` is None when the car gave no answer.
    pub fn add(&mut self, source: &str, name: &str, unit: &str, value: Option<f32>, words: Option<&str>) -> Result<(), Full> {
        let value = value.filter(|value| value.is_finite());
        let who = (source.to_string(), name.to_string());
        let mut line = Line {
            t: self.started.elapsed().as_millis() as u64,
            v: value,
            x: words.map(str::to_string),
            ..Line::default()
        };
        if value.is_none() {
            // One gap is enough, and none for a reading this car never gave.
            match self.last.get_mut(&who) {
                Some((number, missing @ false)) => {
                    *missing = true;
                    line.r = *number;
                }
                _ => return Ok(()),
            }
        } else {
            let next = self.numbers.len();
            line.r = *self.numbers.entry((who.0.clone(), who.1.clone(), unit.to_string())).or_insert(next);
            if line.r == next {
                line.source = Some(who.0.clone());
                line.name = Some(who.1.clone());
                line.unit = Some(unit.to_string());
            }
            self.last.insert(who, (line.r, false));
        }
        let mut bytes = serde_json::to_vec(&line).map_err(|error| Full::Io(error.into()))?;
        bytes.push(b'\n');
        if self.bytes + bytes.len() as u64 > MAX_BYTES {
            return Err(Full::TooLong);
        }
        self.file.write_all(&bytes).map_err(Full::Io)?;
        self.bytes += bytes.len() as u64;
        Ok(())
    }

    pub fn set_markers(&mut self, markers: Vec<Marker>) -> io::Result<()> {
        self.recording.markers = clean_markers(markers);
        write(&self.dir, &self.recording)
    }

    pub fn finish(mut self) -> io::Result<Recording> {
        self.recording.length_ms = self.started.elapsed().as_millis() as u64;
        self.recording.readings = self.last.len();
        self.recording.finished = true;
        self.file.sync_all()?;
        write(&self.dir, &self.recording)?;
        Ok(self.recording)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            Dir(std::env::temp_dir().join(format!("obdium-recordings-{name}-{}", Uuid::new_v4())))
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const RPM: (&str, &str) = ("obd.01.0C", "Engine Speed");

    #[test]
    fn keeps_readings_gaps_and_markers() {
        let dir = Dir::new("round-trip");
        let mut recorder = Recorder::start(&dir.0, None, None, false).unwrap();
        let id = recorder.recording().id.clone();
        // Never answered: not in the recording at all.
        recorder.add("obd.01.5C", "Oil", "NO DATA", None, None).unwrap();
        recorder.add(RPM.0, RPM.1, "RPM", Some(790.0), None).unwrap();
        recorder.add(RPM.0, RPM.1, "NO DATA", None, None).unwrap();
        recorder.add(RPM.0, RPM.1, "NO DATA", None, None).unwrap();
        recorder.add(RPM.0, RPM.1, "RPM", Some(0.0), None).unwrap();
        recorder.add("mfr.x.gear", "Gear", "", Some(3.0), Some("Third")).unwrap();
        recorder
            .set_markers(vec![Marker { id: "a".into(), t: 5, note: " stumble\n".into() }])
            .unwrap();
        assert!(list(&dir.0, Some(&id)).unwrap().is_empty(), "not listed while it is being made");
        let done = recorder.finish().unwrap();
        assert_eq!(done.readings, 2);

        assert_eq!(list(&dir.0, None).unwrap(), vec![done]);
        let loaded = load(&dir.0, &id).unwrap();
        assert_eq!(loaded.recording.markers[0].note, "stumble");
        assert_eq!(loaded.series.len(), 2);
        // Missing stays missing, and a real zero stays zero.
        assert_eq!(loaded.series[0].v, vec![Some(790.0), None, Some(0.0)]);
        assert_eq!(loaded.series[1].words["3"], "Third");
    }

    #[test]
    fn a_unit_changed_partway_is_one_reading_with_two_units() {
        let dir = Dir::new("units");
        let mut recorder = Recorder::start(&dir.0, None, None, false).unwrap();
        recorder.add("obd.01.05", "Coolant", "°C", Some(90.0), None).unwrap();
        recorder.add("obd.01.05", "Coolant", "°F", Some(194.0), None).unwrap();
        recorder.add("obd.01.05", "Coolant", "°C", Some(91.0), None).unwrap();
        let done = recorder.finish().unwrap();
        let series = load(&dir.0, &done.id).unwrap().series;
        assert_eq!(series.len(), 1);
        assert_eq!(series[0].units, vec![(0, "°C".into()), (1, "°F".into()), (2, "°C".into())]);
    }

    #[test]
    fn a_crash_loses_only_the_broken_line() {
        let dir = Dir::new("crash");
        let mut recorder = Recorder::start(&dir.0, None, None, false).unwrap();
        let id = recorder.recording().id.clone();
        recorder.add(RPM.0, RPM.1, "RPM", Some(800.0), None).unwrap();
        recorder.file.write_all(b"{\"t\":40,\"r\":0,\"v\":810.0}\n{\"t\":90,\"r\":0,\"v\"").unwrap();
        drop(recorder);
        let found = list(&dir.0, None).unwrap();
        assert!(found[0].finished);
        assert_eq!((found[0].length_ms, found[0].readings), (40, 1));
        assert_eq!(load(&dir.0, &id).unwrap().series[0].v.len(), 2);
    }

    #[test]
    fn ids_cannot_leave_the_folder() {
        let dir = Dir::new("ids");
        fs::create_dir_all(&dir.0).unwrap();
        let outside = dir.0.join("keep.json");
        fs::write(&outside, "{}").unwrap();
        for id in ["keep", "../keep", "", "C:\\keep"] {
            assert!(delete(&dir.0, id).is_err());
            assert!(load(&dir.0, id).is_err());
        }
        assert!(outside.exists());
        assert!(list(&dir.0, None).unwrap().is_empty());
    }

    #[test]
    fn renames_and_deletes() {
        let dir = Dir::new("rename");
        let done = Recorder::start(&dir.0, None, None, true).unwrap().finish().unwrap();
        assert!(done.example);
        assert_eq!(rename(&dir.0, &done.id, "  Cold\tstart ").unwrap().name, "Cold start");
        delete(&dir.0, &done.id).unwrap();
        assert!(list(&dir.0, None).unwrap().is_empty());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }
}
