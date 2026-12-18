use std::{collections::HashMap, fs, path::Path};

use crate::{
    cmd::{Command, CommandType},
    logs,
    obd::OBD,
    response::Response,
};
use rand::seq::IndexedRandom;
use serde_json::{json, Value};

/// One reply saved by `save_request`.
pub(crate) struct RecordedReply {
    pid_command: bool,
    response: String,
}

/// Every saved reply, grouped by the request it answered.
pub(crate) type RecordedReplies = HashMap<String, Vec<RecordedReply>>;

fn load_recorded_replies(path: &str) -> RecordedReplies {
    let entries: Vec<Value> = fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default();

    let mut replies = RecordedReplies::new();
    for entry in entries {
        let Some(request) = entry["request"].as_str() else {
            continue;
        };
        replies
            .entry(request.to_string())
            .or_default()
            .push(RecordedReply {
                pid_command: entry["request_type"] == json!(CommandType::PIDCommand),
                response: entry["response"].as_str().unwrap_or_default().to_string(),
            });
    }
    replies
}

impl OBD {
    pub fn record_requests(&mut self, state: bool, path: String) {
        self.recorded_replies = None;
        if state {
            self.requests_path = path;
            logs::about_to_record(Path::new(&self.requests_path));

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

    /// Whether readings come from a recording (demo mode too), not a car.
    pub fn is_replaying(&self) -> bool {
        self.replay_requests
    }

    pub fn replay_requests(&mut self, state: bool) {
        // Read the file again on the next request, in case it changed.
        self.recorded_replies = None;

        // stop recording when replaying
        if state {
            // Nothing recorded since the app opened: play the last recording
            // rather than the demo's.
            let last = logs::default_recording();
            if self.requests_path == logs::DEMO_RECORDING && last.is_file() {
                self.requests_path = last.to_string_lossy().into_owned();
            }
            self.reset_played_flags();
            self.record_requests = false;
        }

        self.replay_requests = state;
        println!("Replaying requests: {state:?}");
    }

    pub(crate) fn save_request(&mut self, request: &Command, response: &Response) {
        logs::while_open(|| self.append_request(request, response));
    }

    fn append_request(&self, request: &Command, response: &Response) {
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

    /// A reply to `request` from the recorded requests file, picked at
    /// random when there are several. The file is read once and kept in
    /// memory until replaying or recording is switched again.
    pub(crate) fn get_recorded_response(&mut self, request: &Command) -> Response {
        let replies = self
            .recorded_replies
            .get_or_insert_with(|| load_recorded_replies(&self.requests_path));

        let Some(reply) = replies
            .get(&request.as_string())
            .and_then(|replies| replies.choose(&mut rand::rng()))
        else {
            return Response::no_data();
        };

        let (pid_command, escaped_response) = (reply.pid_command, reply.response.clone());
        if pid_command {
            return self
                .parse_pid_response(&escaped_response)
                .unwrap_or(Response::no_data());
        }
        Response::new(escaped_response.clone(), escaped_response)
    }

    fn reset_played_flags(&self) {
        let mut contents_json: Vec<Value> = {
            let contents = fs::read_to_string(&self.requests_path).expect("file read error");
            serde_json::from_str(&contents).unwrap_or_else(|_| vec![])
        };

        if contents_json.is_empty() {
            return;
        }

        for value in contents_json.iter_mut() {
            if value["played"] == true {
                value["played"] = serde_json::Value::Bool(false);
            }
        }

        let pretty =
            serde_json::to_string_pretty(&contents_json).expect("failed pretty'ing string");

        fs::write(&self.requests_path, pretty).expect("failed to write requests file");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scalar::Unit;

    #[test]
    fn replays_from_memory_after_reading_the_file_once() {
        let path = std::env::temp_dir().join(format!("obdium-replay-{}.json", std::process::id()));
        fs::write(
            &path,
            r#"[{"request":"010C","request_type":"PIDCommand","response":"7E8 04 41 0C 1A F8 \n\n"}]"#,
        )
        .unwrap();

        let mut obd = OBD::new();
        obd.requests_path = path.to_string_lossy().into_owned();
        obd.replay_requests(true);

        // 0x1AF8 / 4
        assert_eq!(obd.rpm().value, 1726.0);

        // Still answered once the file is gone: it was only read once.
        fs::remove_file(&path).unwrap();
        assert_eq!(obd.rpm().value, 1726.0);

        // A request that was never recorded has no data.
        assert_eq!(obd.coolant_temp().unit, Unit::NoData);
    }
}
