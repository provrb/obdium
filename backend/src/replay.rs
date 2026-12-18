use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use crate::{
    cmd::Command,
    logs,
    obd::OBD,
    response::Response,
};
use rand::seq::IndexedRandom;
use serde_json::{json, Value};

/// Every reply saved by `save_request`, grouped by the request it answered.
pub(crate) type RecordedReplies = HashMap<String, Vec<String>>;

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
            .push(entry["response"].as_str().unwrap_or_default().to_string());
    }
    replies
}

/// Adds to the list in a file, which stays whole JSON after every one. Only
/// its end is written again: a drive is many thousands of requests.
fn append_entry(path: &Path, entry: &Value) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path)?;
    let length = file.metadata()?.len();
    let tail_at = length.saturating_sub(64);
    file.seek(SeekFrom::Start(tail_at))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;

    let last = |before: usize| tail[..before].iter().rposition(|b| !b.is_ascii_whitespace());
    let end = last(tail.len()).filter(|at| tail[*at] == b']');
    let (at, start) = match end.and_then(|end| Some((end, last(end)?))) {
        Some((_, before)) if tail[before] == b'[' => (tail_at + before as u64 + 1, "\n"),
        Some((_, before)) => (tail_at + before as u64 + 1, ",\n"),
        // Empty, or not a list: start over.
        None => (0, "[\n"),
    };
    file.seek(SeekFrom::Start(at))?;
    file.write_all(format!("{start}{entry}\n]").as_bytes())?;
    let length = file.stream_position()?;
    file.set_len(length)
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
            self.record_requests = false;
        }

        self.replay_requests = state;
        println!("Replaying requests: {state:?}");
    }

    pub(crate) fn save_request(&mut self, request: &Command, response: &Response) {
        logs::while_open(|| self.append_request(request, response));
    }

    fn append_request(&mut self, request: &Command, response: &Response) {
        let entry = json!({
            "request": request.as_string(),
            "request_type": request.command_type(),
            "response": response.raw_response.as_deref().unwrap_or("")
        });
        // The disk can fill up, or the drive it's on be pulled out.
        if let Err(err) = append_entry(Path::new(&self.requests_path), &entry) {
            println!("could not write to {}: {err}. Not recording requests.", self.requests_path);
            self.record_requests = false;
        }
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

        Response::answer(&request.as_string(), reply.clone())
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scalar::Unit;

    #[test]
    fn adds_to_the_list_in_a_file() {
        let path = std::env::temp_dir().join(format!("obdium-append-{}.json", std::process::id()));
        let read = || -> Vec<Value> { serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap() };
        for (before, kept) in [("", 0), ("[]", 0), ("[\n]\n", 0), ("{\"broken\": ", 0), ("[\n  {\"request\": \"010C\"}\n]\n", 1)] {
            fs::write(&path, before).unwrap();
            append_entry(&path, &json!({ "request": "010D" })).unwrap();
            append_entry(&path, &json!({ "request": "0105" })).unwrap();
            let entries = read();
            assert_eq!(entries.len(), kept + 2, "{before}");
            assert_eq!(entries.last().unwrap()["request"], "0105");
        }
        fs::remove_file(&path).unwrap();
        assert!(append_entry(&std::env::temp_dir().join("no-such-folder/x.json"), &json!({})).is_err());
    }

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
