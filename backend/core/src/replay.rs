use std::fs;
use std::io::Read;

use crate::{
    cmd::{Command, CommandType},
    obd::OBD,
    response::Response,
};
use rand::seq::IndexedRandom;
use serde_json::{json, Value};

const MAX_REPLAY_BYTES: u64 = 16 * 1024 * 1024;

impl OBD {
    pub fn record_requests(&mut self, state: bool, path: String) {
        if state && self.replay_requests {
            self.record_requests = false;
            return;
        }
        if state {
            self.requests_path = path;

            match fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.requests_path)
            {
                Ok(_) => {
                    self.record_requests = true;
                }
                Err(e) => {
                    println!("File creation to save requests failed: {e}. Not recording requests.");
                    self.record_requests = false;
                }
            }
        } else {
            self.record_requests = false;
        }

        println!("Recording requests: {state:?}");
    }

    pub fn replay_requests(&mut self, state: bool) {
        // stop recording when replaying
        if state {
            self.record_requests = false;
        }

        self.replay_requests = state;
        println!("Replaying requests: {state:?}");
    }

    pub(crate) fn save_request(&mut self, request: &Command, response: &Response) {
        // get the current file contents
        let mut contents_json = {
            let contents = fs::read_to_string(&self.requests_path).expect("file read error");
            if contents.trim().is_empty() {
                vec![]
            } else {
                serde_json::from_str(&contents).unwrap_or_else(|_| vec![])
            }
        };

        let obj = json!({
            "request": request.as_string(),
            "request_type": request.command_type(),
            "response": response.raw_response.as_deref().unwrap_or("")
        });

        contents_json.push(obj);

        let pretty =
            serde_json::to_string_pretty(&contents_json).expect("failed pretty'ing string");
        fs::write(&self.requests_path, pretty).expect("failed to write requests file");
    }

    pub(crate) fn get_recorded_response(&self, request: &Command) -> Response {
        let Ok(file) = fs::File::open(&self.requests_path) else {
            return Response::no_data();
        };
        let mut contents = Vec::new();
        if file
            .take(MAX_REPLAY_BYTES + 1)
            .read_to_end(&mut contents)
            .is_err()
            || contents.len() as u64 > MAX_REPLAY_BYTES
        {
            return Response::no_data();
        }
        let Ok(entries) = serde_json::from_slice::<Vec<Value>>(&contents) else {
            return Response::no_data();
        };

        let payload = request.as_string();
        let kind = json!(request.command_type());
        let related: Vec<_> = entries
            .iter()
            .filter(|value| {
                value["request"].as_str() == Some(payload.as_str())
                    && (value["request_type"].is_null() || value["request_type"] == kind)
                    && value["response"].is_string()
            })
            .collect();

        let Some(value) = related.choose(&mut rand::rng()) else {
            return Response::no_data();
        };
        let Some(raw) = value["response"].as_str() else {
            return Response::no_data();
        };
        if *request.command_type() == CommandType::PIDCommand {
            return self
                .parse_pid_response(raw)
                .unwrap_or_else(|_| Response::no_data());
        }
        Response::new(raw.to_string(), raw.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn fixture(entries: Value) -> (PathBuf, OBD) {
        let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("obdium-legacy-replay-{}-{id}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("requests.json");
        fs::write(&path, serde_json::to_vec(&entries).unwrap()).unwrap();
        let mut obd = OBD::new();
        obd.requests_path = path.to_string_lossy().into_owned();
        (root, obd)
    }

    #[test]
    fn legacy_pid_record_is_decoded_by_the_requested_type() {
        let (root, mut obd) = fixture(json!([
            {"request":"010C","response":"7E8 04 41 0C 1A F8\r"},
            {"request":"010C","request_type":"ATCommand","response":"wrong type"}
        ]));
        obd.replay_requests(true);
        let response = obd.get_recorded_response(&Command::new_pid(b"010C"));
        assert_eq!(
            response.checked_pid_data::<2>(&[0x41, 0x0C]),
            Ok([0x1A, 0xF8])
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn enabling_replay_never_rewrites_or_creates_the_recording() {
        let (root, mut obd) = fixture(json!([{"request":"ATI","played":true}]));
        let path = root.join("requests.json");
        let before = fs::read(&path).unwrap();
        obd.replay_requests(true);
        assert_eq!(fs::read(&path).unwrap(), before);
        fs::remove_file(&path).unwrap();
        obd.replay_requests(true);
        assert!(!path.exists());
        assert_eq!(
            obd.get_recorded_response(&Command::new_at(b"ATI"))
                .formatted_response
                .as_deref(),
            Some("NO DATA")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn replay_cannot_enable_recording_or_replace_the_source() {
        let (root, mut obd) = fixture(json!([
            {"request":"010C","response":"7E8 04 41 0C 1A F8\r"}
        ]));
        let original = root.join("requests.json");
        let before = fs::read(&original).unwrap();
        let other = root.join("other.json");
        obd.replay_requests(true);
        obd.record_requests(true, other.to_string_lossy().into_owned());

        assert!(!obd.record_requests);
        assert!(!other.exists());
        assert_eq!(fs::read(&original).unwrap(), before);
        assert_eq!(
            obd.get_recorded_response(&Command::new_pid(b"010C"))
                .checked_pid_data::<2>(&[0x41, 0x0C]),
            Ok([0x1A, 0xF8])
        );
        obd.replay_requests(false);
        obd.record_requests(true, other.to_string_lossy().into_owned());
        assert!(obd.record_requests);
        assert!(other.is_file());
        obd.record_requests(false, String::new());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_recording_is_read_only_and_returns_no_data() {
        let (root, mut obd) = fixture(json!([]));
        let path = root.join("requests.json");
        let invalid = b"[{\"request\":\"010C\"";
        fs::write(&path, invalid).unwrap();
        obd.replay_requests(true);
        assert_eq!(
            obd.get_recorded_response(&Command::new_pid(b"010C"))
                .formatted_response
                .as_deref(),
            Some("NO DATA")
        );
        assert_eq!(fs::read(&path).unwrap(), invalid);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn oversized_recording_is_not_loaded_or_modified() {
        let (root, mut obd) = fixture(json!([]));
        let path = root.join("requests.json");
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(MAX_REPLAY_BYTES + 1)
            .unwrap();
        obd.replay_requests(true);
        assert_eq!(
            obd.get_recorded_response(&Command::new_at(b"ATI"))
                .formatted_response
                .as_deref(),
            Some("NO DATA")
        );
        assert_eq!(fs::metadata(&path).unwrap().len(), MAX_REPLAY_BYTES + 1);
        fs::remove_dir_all(root).unwrap();
    }
}
