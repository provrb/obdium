//! The files OBDium writes about your car, and deleting them when the app
//! closes ("Delete logs on exit" in Preferences).
//!
//! Only files OBDium made are ever deleted: the default recording, the
//! trouble code log, the last maker readings check, and a recording you gave a path to if OBDium created
//! that file. A file that already had something in it is left alone, and so
//! is the recording Demo mode plays.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    },
};

use crate::vin::APP_DATA_DIR;

/// The example recording that ships with the app. Never written, never deleted.
pub const DEMO_RECORDING: &str = "./data/requests.json";

/// Where the frontend saves the codes of each scan (dtcs.ts, `exportDtcs`).
const TROUBLE_CODE_LOG: &str = "./dtc_log.json";

static DELETE_ON_EXIT: AtomicBool = AtomicBool::new(false);

struct Recordings {
    /// Files at a path the user chose that OBDium created this run.
    created: Vec<PathBuf>,
    /// Set once the logs are deleted, so a reply that is still being saved
    /// on another thread can't bring the file back.
    closed: bool,
}

static RECORDINGS: Mutex<Recordings> = Mutex::new(Recordings {
    created: Vec::new(),
    closed: false,
});

fn recordings() -> MutexGuard<'static, Recordings> {
    RECORDINGS.lock().unwrap_or_else(|p| p.into_inner())
}

/// Where recordings go unless the user picks somewhere else.
pub fn default_recording() -> PathBuf {
    match APP_DATA_DIR.get() {
        Some(dir) => dir.join("recording.json"),
        None => PathBuf::from("./recording.json"),
    }
}

/// The last maker readings check: what was asked and whether it was answered,
/// for finding out why one came back empty. No replies, and no VIN.
fn maker_check_log() -> Option<PathBuf> {
    APP_DATA_DIR.get().map(|dir| dir.join("maker-check.json"))
}

pub fn save_maker_check(check: &serde_json::Value) {
    let Some(path) = maker_check_log() else { return };
    while_open(|| {
        if let Err(error) = fs::write(&path, format!("{check:#}")) {
            println!("Couldn't save {}: {error}", path.display());
        }
    });
}

pub fn set_delete_on_exit(on: bool) {
    DELETE_ON_EXIT.store(on, Ordering::SeqCst);
}

/// Call before recording to `path`, while it can still be told whether
/// OBDium is the one creating it.
pub(crate) fn about_to_record(path: &Path) {
    let had_contents = fs::metadata(path).is_ok_and(|file| file.len() > 0);
    let mut recordings = recordings();
    if !had_contents && !recordings.created.iter().any(|known| known == path) {
        recordings.created.push(path.to_path_buf());
    }
}

/// Runs `write` unless the logs have already been deleted for good.
pub(crate) fn while_open(write: impl FnOnce()) {
    let recordings = recordings();
    if !recordings.closed {
        write();
    }
}

/// Called once, as the app exits.
pub fn on_exit() {
    if !DELETE_ON_EXIT.load(Ordering::SeqCst) {
        return;
    }
    let mut recordings = recordings();
    recordings.closed = true;
    let mut files = std::mem::take(&mut recordings.created);
    files.push(default_recording());
    files.push(PathBuf::from(TROUBLE_CODE_LOG));
    files.extend(maker_check_log());
    delete(&files, Path::new(DEMO_RECORDING));
}

fn delete(files: &[PathBuf], keep: &Path) {
    let keep = keep.canonicalize().ok();
    for file in files {
        // A file that isn't there was never written.
        let Ok(real) = file.canonicalize() else {
            continue;
        };
        if Some(&real) == keep.as_ref() || !real.is_file() {
            continue;
        }
        if let Err(error) = fs::remove_file(&real) {
            println!("Couldn't delete {}: {error}", real.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("obdium-logs-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn file(&self, name: &str, contents: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, contents).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn deletes_logs_but_never_the_demo_recording() {
        let dir = TempDir::new("demo");
        let recording = dir.file("recording.json", "[]");
        let demo = dir.file("requests.json", "[]");
        let other = dir.file("notes.txt", "mine");

        // The demo file is kept even if it was recorded to by another spelling.
        let demo_again = dir.0.join(".").join("requests.json");
        delete(&[recording.clone(), demo_again, dir.0.join("never-written.json")], &demo);

        assert!(!recording.exists());
        assert!(demo.exists());
        assert!(other.exists());
    }

    #[test]
    fn leaves_folders_alone() {
        let dir = TempDir::new("folder");
        let inside = dir.file("keep.json", "[]");
        delete(&[dir.0.clone()], Path::new("nothing"));
        assert!(inside.exists());
    }

    #[test]
    fn only_claims_files_it_creates() {
        let dir = TempDir::new("created");
        let existing = dir.file("existing.json", "[1]");
        let new = dir.0.join("new.json");

        about_to_record(&existing);
        about_to_record(&new);
        // Recording again, now that it has contents, doesn't disown it.
        fs::write(&new, "[]").unwrap();
        about_to_record(&new);

        let created = recordings().created.clone();
        assert!(!created.contains(&existing));
        assert_eq!(created.iter().filter(|path| **path == new).count(), 1);
    }
}
