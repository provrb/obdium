use sqlite::State;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::str::{self, FromStr};
use std::thread::sleep;
use std::time::Duration;
use thiserror::Error;

use crate::cmd::{Command, CommandType};
use crate::link::{self, Address, DemoLink, Link};
use crate::response::{answers, Response};
use crate::scalar::{Scalar, Unit, UnitPreferences};
use crate::vin::VIN;
use crate::MODE22_PIDS_DB_PATH;

#[derive(Debug)]
pub enum BankNumber {
    Bank1,
    Bank2,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SensorNumber {
    Sensor1,
    Sensor2,
    Sensor3,
    Sensor4,
    Sensor5,
    Sensor6,
    Sensor7,
    Sensor8,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Failed to establish connection with adapter")]
    ConnectionFailed,
    #[error("Attempted to perform a read/write action via serial connection, but no serial connection to adapter is active")]
    NoConnection,

    #[error("Failed to initialize connection via adapter sending command: {0}")]
    InitFailedSendingCommand(String),
    #[error("Could not initialize connection via adapter - Failed reading response")]
    InitFailedReadingResponse,
    #[error("No response containing 'OK' received from adapter while initializing connection")]
    InitFailedNoOKReceived,

    #[error("Invalid OBD protocol given while trying to connect. Expected number between 0-9, got: {0} ")]
    InvalidProtocol(u8),
    #[error("Received invalid or mangled response to command via serial connection")]
    InvalidResponse,
    #[error(
        "Received response explicitly containing 'NODATA' thus no meaningful data was received"
    )]
    NoData,
    #[error("The codes were not cleared: {0}")]
    DTCClearFailed(crate::diagnostics::ClearFailure),

    #[error(
        "Error occured during I/O operation via serial communication. Error details (if any): {0}"
    )]
    AdapterReadWriteError(String),

    #[error("Adapter connected, but the vehicle did not respond - {0}")]
    VehicleNotResponding(String),
}

pub enum Service {
    Mode01,
    Mode22,
}

/// Baud rates tried when looking for an ELM327, most common first.
pub const PROBE_BAUD_RATES: [u32; 6] = [38400, 115200, 9600, 57600, 230400, 4800];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdapterKind {
    Serial,
    Wifi,
    Bluetooth,
}

/// One place an adapter may be, found by [`OBD::scan_adapters`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortCandidate {
    /// What to connect to: a port name, or a [`link::Address`].
    pub name: String,
    pub kind: AdapterKind,
    /// The name the device gives itself, for Bluetooth LE.
    pub label: Option<String>,
    /// The speed an ELM327 answered at, if one did.
    pub baud_rate: Option<u32>,
    /// Whether an ELM327 answered. Bluetooth LE devices are only seen, not
    /// asked, until they are connected to.
    pub is_elm: bool,
}

impl SerialPortCandidate {
    pub fn serial(name: String, baud_rate: Option<u32>) -> Self {
        Self { name, kind: AdapterKind::Serial, label: None, baud_rate, is_elm: baud_rate.is_some() }
    }
}

/// Sorts and de-duplicates port names. macOS lists every adapter twice, as
/// `/dev/cu.NAME` and `/dev/tty.NAME`; only the `cu` one is kept, since both
/// lead to the same device and `cu` is the one meant for outgoing connections.
fn tidy_port_names(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names.dedup();

    let callout: Vec<String> = names
        .iter()
        .filter_map(|name| name.strip_prefix("/dev/cu."))
        .map(str::to_string)
        .collect();

    names.retain(|name| match name.strip_prefix("/dev/tty.") {
        Some(rest) => !callout.iter().any(|kept| kept == rest),
        None => true,
    });
    names
}

/// Collects a probe's reply: everything up to the ELM327 prompt (`>`), or
/// whatever arrived before `wait` ran out.
pub(crate) fn read_probe_reply<R: Read + ?Sized>(connection: &mut R, wait: Duration) -> Vec<u8> {
    let deadline = std::time::Instant::now() + wait;
    let mut reply = Vec::new();
    let mut buffer = [0u8; 64];

    while std::time::Instant::now() < deadline && reply.len() < 512 {
        match connection.read(&mut buffer) {
            Ok(0) => std::thread::sleep(Duration::from_millis(10)),
            Ok(read) => {
                reply.extend_from_slice(&buffer[..read]);
                if reply.contains(&b'>') {
                    break;
                }
            }
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => break,
        }
    }

    reply
}

/// Whether a probe reply came from an ELM327 talking at the right speed.
///
/// An adapter either names itself (`ELM327 v1.5`) or, if it was mid-command,
/// answers with an error and its `>` prompt. At the wrong speed the bytes
/// come back as noise, which is rejected for not being plain text.
pub(crate) fn is_elm_reply(reply: &[u8]) -> bool {
    let text = String::from_utf8_lossy(reply);
    if text.contains("ELM") {
        return true;
    }

    let plain_text = reply
        .iter()
        .all(|byte| byte.is_ascii_graphic() || matches!(byte, b' ' | b'\r' | b'\n'));

    plain_text && text.trim_end().ends_with('>')
}

#[derive(Default)]
pub struct OBD {
    connection: Option<Box<dyn Link>>,
    elm_version: Option<String>,
    freeze_frame_query: bool,
    protocol: u8,

    pub(crate) requests_path: String,
    pub(crate) record_requests: bool,
    pub(crate) replay_requests: bool,
    /// The recorded requests file, read once for replaying (see `replay.rs`).
    pub(crate) recorded_replies: Option<crate::replay::RecordedReplies>,

    pub(crate) unit_preferences: UnitPreferences,

    /// When an ECU last answered anything (see `has_vehicle_data`).
    last_vehicle_reply: Option<std::time::Instant>,
    /// Whether the vehicle is currently answering, as last decided by
    /// `check_vehicle_responding`. A working adapter may outlive an ECU session.
    vehicle_responding: bool,
    last_vehicle_probe: Option<std::time::Instant>,

    /// What the adapter was told to talk to one computer (see `computers.rs`).
    pub(crate) aim: crate::computers::Aim,
    /// A conversation with a Volkswagen computer (see `tp20.rs`).
    pub(crate) channel: Option<crate::tp20::Channel>,
}

/// True if an ELM327 reply contains at least one line of vehicle data
/// (e.g. `7E8 03 41 0C 1A F8` or `41 0C 1A F8`), as opposed to adapter text
/// like `OK`, `NO DATA`, `CAN ERROR`, `UNABLE TO CONNECT` or `12.3V`.
pub(crate) fn has_vehicle_data(reply: &str) -> bool {
    reply.replace("SEARCHING...", "").split(['\r', '\n']).any(|line| {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        tokens.len() >= 3
            && tokens.iter().all(|t| {
                (t.len() == 2 || t.len() == 3) && t.chars().all(|c| c.is_ascii_hexdigit())
            })
    })
}

fn parse_voltage(reply: &str) -> Option<f32> {
    let number = reply.trim().trim_end_matches(['V', 'v']).trim();
    number.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

/// The VIN in an answer to `0902`. CAN cars send it in one piece, older ones
/// four characters at a time, each with its number in front.
fn read_vin(raw: &str) -> Option<String> {
    let mut pieces: std::collections::BTreeMap<(usize, String, u8), Vec<u8>> = Default::default();
    for (order, (ecu, data)) in answers("0902", raw).into_iter().enumerate() {
        let (number, text) = data.split_first()?;
        // Keeps the engine's first, but every piece from one computer together.
        let first = pieces.keys().find(|(_, e, _)| *e == ecu).map_or(order, |(first, ..)| *first);
        pieces.entry((first, ecu, *number)).or_insert_with(|| text.to_vec());
    }
    let mut vins: Vec<(String, String)> = Vec::new();
    for ((_, ecu, _), text) in pieces {
        let text = text.iter().filter(|b| b.is_ascii_alphanumeric()).map(|b| *b as char);
        match vins.last_mut().filter(|(last, _)| *last == ecu) {
            Some((_, vin)) => vin.extend(text),
            None => vins.push((ecu, text.collect())),
        }
    }
    vins.into_iter().map(|(_, vin)| vin).find(|vin| vin.len() == 17)
}

#[test]
fn vin_on_every_protocol() {
    let can = "7E8 10 14 49 02 01 34 54 31 \r7E8 21 42 31 31 48 4B 35 4B \r7E8 22 55 31 32 33 34 35 36 \r\r";
    let long = can.replace("7E8", "18 DA F1 10");
    // The gearbox sends its own copy in between.
    let two = "7E9 10 14 49 02 01 34 54 31 \r7E8 10 14 49 02 01 34 54 31 \r7E9 21 42 31 31 48 4B 35 4B \r7E8 21 42 31 31 48 4B 35 4B \r7E9 22 55 31 32 33 34 35 36 \r7E8 22 55 31 32 33 34 35 36 \r\r";
    let old = "48 6B 10 49 02 01 00 00 00 34 C4 \r48 6B 10 49 02 02 54 31 42 31 C4 \r48 6B 10 49 02 03 31 48 4B 35 C4 \r48 6B 10 49 02 04 4B 55 31 32 C4 \r48 6B 10 49 02 05 33 34 35 36 C4 \r\r";
    for raw in [can, long.as_str(), two, old] {
        assert_eq!(read_vin(raw).as_deref(), Some("4T1B11HK5KU123456"), "{raw}");
    }
    for raw in ["NO DATA\r", "7E8 03 7F 09 12 \r", "7E8 10 14 49 02 01 34 54 31 \r7E8 22 55 31 32 33 34 35 36 \r", "7E8 02 49 02 \r", ""] {
        assert_eq!(read_vin(raw), None, "{raw}");
    }
}

#[test]
fn voltage_is_not_an_ecu_reply() {
    assert_eq!(parse_voltage(" 12.6V\r"), Some(12.6));
    assert_eq!(parse_voltage("0.0 V"), Some(0.0));
    for bad in ["?", "NO DATA", "NaN", "-2V", "inf", "41 42 00"] {
        assert_eq!(parse_voltage(bad), None);
    }
    assert!(!has_vehicle_data("12.6V\r"));
}

impl OBD {
    /// Test hook: an `OBD` that talks to the given (fake) serial port.
    #[cfg(test)]
    pub(crate) fn with_port(port: Box<dyn serialport::SerialPort>) -> Self {
        Self {
            connection: Some(Box::new(link::SerialLink(port))),
            ..Self::new()
        }
    }

    #[cfg(test)]
    pub(crate) fn with_link(link: impl Link + 'static) -> Self {
        Self { connection: Some(Box::new(link)), ..Self::new() }
    }

    pub fn new() -> Self {
        Self {
            requests_path: crate::logs::DEMO_RECORDING.to_string(),
            vehicle_responding: true,
            ..Default::default()
        }
    }

    pub fn connect(&mut self, port: &str, baud_rate: u32, protocol: u8) -> Result<(), Error> {
        if !self.is_connected() {
            self.last_vehicle_reply = None;
            self.last_vehicle_probe = None;
            self.vehicle_responding = true;
        }
        if port == "DEMO MODE" {
            // No connection required
            self.replay_requests = true;
            self.connection = Some(Box::new(DemoLink));

            return Ok(());
        }

        self.replay_requests = false;
        self.record_requests = false;

        if self.connection.is_some() {
            return Ok(());
        }
        self.aim = Default::default();
        self.channel = None;

        self.connection = Address::parse(port)
            .open(baud_rate)
            .inspect_err(|err| println!("could not open {port}: {err}"))
            .ok();

        if self.is_connected() {
            let initialized = self.init();
            let mut command = match protocol {
                0 => Command::new_at(b"ATSP0"),
                1 => Command::new_at(b"ATSP1"),
                2 => Command::new_at(b"ATSP2"),
                3 => Command::new_at(b"ATSP3"),
                4 => Command::new_at(b"ATSP4"),
                5 => Command::new_at(b"ATSP5"),
                6 => Command::new_at(b"ATSP6"),
                7 => Command::new_at(b"ATSP7"),
                8 => Command::new_at(b"ATSP8"),
                9 => Command::new_at(b"ATSP9"),
                _ => return Err(Error::InvalidProtocol(protocol)),
            };

            initialized?;

            self.send_command(&mut command)?;
            // Consume the "OK>" so it does not leak into the next response.
            let _ = self.get_at_response();
            self.protocol = protocol;

            // Make sure the vehicle actually answers before reporting success.
            // This also lets the ELM finish its protocol search once, up front,
            // instead of during the first live-data polls.
            self.verify_vehicle_responds()
        } else {
            Err(Error::ConnectionFailed)
        }
    }

    // A silent ECU does not invalidate a successfully initialized adapter.
    pub(crate) fn verify_vehicle_responds(&mut self) -> Result<(), Error> {
        self.send_command(&mut Command::new_pid(b"0100"))?;
        let reply = self.read_until(b'>');
        if !self.is_connected() {
            return Err(Error::NoConnection);
        }
        self.vehicle_responding = reply.is_ok_and(|r| has_vehicle_data(&r) && r.split_whitespace().any(|t| t == "41"));
        self.last_vehicle_probe = Some(std::time::Instant::now());
        if !self.vehicle_responding {
            self.last_vehicle_reply = None;
            // Confirm the adapter is still responsive even if ATRV is unsupported.
            self.send_command(&mut Command::new_at(b"ATI"))?;
            if self.read_until(b'>')?.trim().is_empty() {
                return Err(Error::NoConnection);
            }
        }
        Ok(())
    }

    pub fn adapter_voltage(&mut self) -> Option<f32> {
        if self.replay_requests || !self.is_connected() {
            return None;
        }
        self.send_command(&mut Command::new_at(b"ATRV")).ok()?;
        parse_voltage(&self.read_until(b'>').ok()?)
    }

    /// Whether the vehicle was answering at the last check. The adapter can
    /// stay connected over USB after the ignition is turned off; this is how
    /// the app tells the two apart.
    pub fn vehicle_responding(&self) -> bool {
        self.vehicle_responding
    }

    /// Re-checks whether the vehicle is answering and returns the result.
    ///
    /// Cheap when live data is flowing: any ECU reply in the last
    /// `quiet_after` counts. Otherwise sends `0100` (supported by every
    /// OBD-II vehicle), at most once per `quiet_after`, so a car that was
    /// turned off is noticed, and one turned back on is picked up again.
    pub fn check_vehicle_responding(&mut self, quiet_after: Duration) -> bool {
        if self.replay_requests {
            return true;
        }

        let recent = |t: Option<std::time::Instant>| t.is_some_and(|t| t.elapsed() < quiet_after);
        if recent(self.last_vehicle_reply) {
            self.vehicle_responding = true;
        } else if !recent(self.last_vehicle_probe) {
            self.last_vehicle_probe = Some(std::time::Instant::now());
            let answered = self.send_command(&mut Command::new_pid(b"0100")).is_ok()
                && self.read_until(b'>').is_ok_and(|reply| has_vehicle_data(&reply));
            self.vehicle_responding = answered;
        }

        self.vehicle_responding
    }

    pub fn disconnect(&mut self) {
        if let Some(connection) = self.connection.take() {
            drop(connection);
            self.connection = None;
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connection.is_some()
    }

    pub fn serial_port_name(&self) -> Option<String> {
        match &self.connection {
            Some(connection) => connection.name(),
            None => None,
        }
    }

    pub fn serial_port_baud_rate(&self) -> Option<u32> {
        match &self.connection {
            Some(connection) => Some(connection.baud_rate()),
            None => None,
        }
    }

    /// Names of every serial port the operating system reports, whether or
    /// not anything answers on it.
    pub fn list_serial_ports() -> Vec<String> {
        let mut names: Vec<String> = match serialport::available_ports() {
            Ok(ports) => ports.into_iter().map(|port| port.port_name).collect(),
            Err(err) => {
                println!("error getting available serial ports: {err}");
                Vec::new()
            }
        };

        // Bluetooth serial links made with `rfcomm bind` are not always
        // reported by the OS port list, so look for them directly.
        if cfg!(target_os = "linux") {
            if let Ok(entries) = std::fs::read_dir("/dev") {
                names.extend(
                    entries
                        .filter_map(Result::ok)
                        .filter_map(|entry| entry.file_name().into_string().ok())
                        .filter(|name| name.starts_with("rfcomm"))
                        .map(|name| format!("/dev/{name}")),
                );
            }
        }

        tidy_port_names(names)
    }

    /// Asks whatever is on `port_name` to identify itself, trying each common
    /// ELM327 speed in turn. Returns the baud rate an ELM327 answered at.
    ///
    /// The probe is a plain `ATI`. It deliberately does not reset the adapter
    /// (`ATZ`): a reset takes about a second, during which the adapter ignores
    /// input, so anything sent right after it is lost.
    pub fn probe_serial_port(port_name: &str) -> Option<u32> {
        for (attempt, baud_rate) in PROBE_BAUD_RATES.iter().enumerate() {
            let mut connection = match serialport::new(port_name, *baud_rate)
                .timeout(Duration::from_millis(100))
                .open()
            {
                Ok(connection) => connection,
                // A port that cannot be opened (in use, or gone) will not
                // open at another speed either.
                Err(_) if attempt == 0 => return None,
                Err(_) => continue,
            };

            // The most common speed gets a second try and a longer wait, in
            // case the adapter was busy when the first request arrived.
            let (tries, wait) = if attempt == 0 {
                (2, Duration::from_millis(1200))
            } else {
                (1, Duration::from_millis(800))
            };

            for _ in 0..tries {
                let _ = connection.clear(serialport::ClearBuffer::Input);
                if connection.write_all(b"ATI\r").is_err() {
                    break;
                }

                let reply = read_probe_reply(connection.as_mut(), wait);
                println!(
                    "- response: `{}` for port: {} @ {} baud",
                    String::from_utf8_lossy(&reply).escape_debug(),
                    port_name,
                    baud_rate
                );

                if is_elm_reply(&reply) {
                    return Some(*baud_rate);
                }
            }
        }

        None
    }

    /// Lists every serial port and checks each one for an ELM327.
    ///
    /// Ports that do not answer are still returned (with `is_elm` false), so
    /// the user can pick one by hand when the check does not recognise their
    /// adapter.
    pub fn scan_serial_ports() -> Vec<SerialPortCandidate> {
        let handles: Vec<_> = Self::list_serial_ports()
            .into_iter()
            .map(|name| {
                std::thread::spawn(move || {
                    let baud_rate = Self::probe_serial_port(&name);
                    SerialPortCandidate::serial(name, baud_rate)
                })
            })
            .collect();

        let mut candidates: Vec<SerialPortCandidate> = handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .collect();

        // Adapters first, then everything else, each group in name order.
        candidates.sort_by(|a, b| b.is_elm.cmp(&a.is_elm).then_with(|| a.name.cmp(&b.name)));

        println!("Ports: {:?}", candidates);
        candidates
    }

    /// Looks everywhere an adapter can be: serial ports, Wi-Fi and Bluetooth
    /// LE, all at once. Ones that answered come first, then Bluetooth LE
    /// devices that look like adapters, then everything else.
    pub fn scan_adapters() -> Vec<SerialPortCandidate> {
        let wifi = std::thread::spawn(link::scan_wifi);
        let bluetooth = std::thread::spawn(link::scan_bluetooth);
        let mut found = Self::scan_serial_ports();

        found.extend(wifi.join().unwrap_or_default().into_iter().map(|name| SerialPortCandidate {
            name,
            kind: AdapterKind::Wifi,
            label: None,
            baud_rate: None,
            is_elm: true,
        }));
        found.extend(bluetooth.join().unwrap_or_default().into_iter().map(|(name, label)| {
            SerialPortCandidate {
                name,
                kind: AdapterKind::Bluetooth,
                label: Some(label),
                baud_rate: None,
                is_elm: false,
            }
        }));
        found.sort_by_key(|adapter| match (adapter.is_elm, adapter.kind) {
            (true, _) => 0,
            (false, AdapterKind::Bluetooth) => 1,
            _ => 2,
        });
        found
    }

    /// The serial ports an ELM327 answered on, with the baud rate it used.
    pub fn get_open_serial_ports() -> Vec<(String, u32)> {
        Self::scan_serial_ports()
            .into_iter()
            .filter_map(|port| Some((port.name, port.baud_rate?)))
            .collect()
    }

    pub fn init(&mut self) -> Result<(), Error> {
        // Initialization commands to send before
        // full communication can be established.
        // Without these, requests will always time out,
        // and the ECU wont understand what we're asking for.
        // Furthermore, causes unexpected behaviour when parsing the response.
        let commands = vec![
            Command::new_at(b"ATZ"),  // Reset all
            Command::new_at(b"ATE0"), // Echo off
            Command::new_at(b"ATL0"), // Linefeeds off
            Command::new_at(b"ATH1"), // Headers on
        ];

        for mut command in commands {
            // Cannot proceed with the initialization.
            // Refer to above. Furthermore, if we don't send a command
            // and read the buffer and then get junk values,
            // the program will be messed up.
            // Ensure the intiialization is 100% valid.

            let response = if self.replay_requests {
                self.get_recorded_response(&command)
            } else {
                self.send_command(&mut command)
                    .map_err(|_| Error::InitFailedSendingCommand(command.as_string()))?;
                self.get_at_response()?
            };

            if self.record_requests {
                self.save_request(&command, &response);
            }

            match (command.get_at(), response.formatted_response.as_deref()) {
                (b"ATZ", Some(data)) => {
                    self.elm_version = Some(data.to_owned());
                }
                (_, Some(data)) if data.contains("OK") => {}
                x => {
                    println!("{:?}", x);
                    return Err(Error::InitFailedNoOKReceived);
                }
            }
        }

        Ok(())
    }

    /// Toggles whether PID requests are redirected to freeze frame (service 02).
    ///
    /// If `self.freeze_frame_query` is `true`, all service 01 PID requests
    /// will be redirected to service 02 (freeze frame).
    ///
    /// Returns the updated value of `freeze_frame_query`.
    pub fn query_freeze_frame(&mut self, state: bool) {
        self.freeze_frame_query = state
    }

    pub fn read_from_user_input(&mut self) {
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        loop {
            let mut input = String::new();

            let _ = stdout.write(b"\n> ");
            let _ = stdout.flush();
            let _ = stdin.read_line(&mut input);

            let message = input.replace("\n", "").replace("\r", "");
            if message == "exit" {
                break;
            }

            if self.send_command(&mut Command::new_arb(&message)).is_err() {
                println!("< error sending message {message}");
                continue;
            }

            if let Ok(response) = self.read_until(b'>') {
                if response.is_empty() {
                    continue;
                }

                let printable_raw = response.escape_default();
                println!("< '{printable_raw}'");
            } else {
                println!("< error receiving response for {message}");
            }
        }
    }

    pub fn send_command(&mut self, req: &mut Command) -> Result<(), Error> {
        // We don't need to send a command since we already
        // know what the respond will be.
        if self.replay_requests {
            return Ok(());
        }

        let cmd = req.as_bytes();
        // The adapter's voltage doesn't depend on who it talks to.
        if self.is_aimed() && cmd != b"ATRV" {
            self.aim_at_everyone();
        }
        self.write_line(&cmd)
    }

    /// Sends a line to the adapter as it is.
    pub(crate) fn write_line(&mut self, line: &[u8]) -> Result<(), Error> {
        let stream = match &mut self.connection {
            Some(stream) => stream,
            None => return Err(Error::NoConnection),
        };

        stream.set_timeout(Duration::from_secs(1));
        stream.clear();

        if line.is_empty() {
            return Ok(());
        }
        let mut cmd = line.to_vec();
        cmd.push(b'\r');
        match stream.write_all(&cmd) {
            Ok(()) => (),

            // Connection dropped
            Err(_) => self.connection = None,
        }

        Ok(())
    }

    pub fn get_at_response(&mut self) -> Result<Response, Error> {
        let response = self.read_until(b'>')?;

        Ok(Response::text(response))
    }

    /// Sends something typed by hand and returns what came back, as it came.
    pub fn run_text(&mut self, command: &str) -> Result<String, Error> {
        let mut command = Command::new_arb(command);
        let raw = if self.replay_requests {
            self.get_recorded_response(&command).raw_response().unwrap_or_default()
        } else {
            self.send_command(&mut command)?;
            match self.read_until(b'>') {
                // What the adapter says when the car is off. It's still there.
                Err(Error::NoConnection) if self.is_connected() => "UNABLE TO CONNECT".to_string(),
                reply => reply?,
            }
        };
        let lines: Vec<&str> = raw.split(['\r', '\n', '>']).map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            return Err(Error::InvalidResponse);
        }
        Ok(lines.join(" "))
    }

    /// The PIDs each computer says it has for `service` ("01" or "09").
    pub fn get_service_supported_pids(&mut self, service: &str) -> HashMap<String, Vec<String>> {
        let mut supported: HashMap<String, Vec<String>> = HashMap::new();
        for base in (0x00..=0xE0u8).step_by(0x20) {
            let request = format!("{service}{base:02X}");
            let raw = self.request_raw(&request);
            let mut more = false;
            for (ecu, data) in answers(&request, &raw) {
                // Service 09 puts a count first where there are five bytes.
                let bits = if data.len() == 5 { &data[1..] } else { &data[..] };
                let Some(bits) = bits.first_chunk::<4>() else { continue };
                let bits = u32::from_be_bytes(*bits);
                more |= bits & 1 != 0;
                supported.entry(ecu).or_default().extend(
                    (0..32u8)
                        .filter(|i| bits & (1 << (31 - i)) != 0)
                        .filter_map(|i| base.checked_add(i + 1))
                        .map(|pid| format!("{pid:02X}")),
                );
            }
            // The last bit says whether there is another range.
            if !more {
                break;
            }
        }
        supported
    }

    pub(crate) fn read_until(&mut self, until: u8) -> Result<String, Error> {
        if self.replay_requests {
            return Ok(String::new());
        }

        let port = match &mut self.connection {
            Some(port) => port,
            None => return Err(Error::NoConnection),
        };

        // NOTE: the input buffer is already cleared in `send_command` *before*
        // the request is written. Clearing it again here (after the write) can
        // throw away the adapter's reply if it arrives quickly.

        // The ELM327 can go quiet for several seconds while it is
        // "SEARCHING..." for the vehicle's protocol, so a single read timeout
        // must not end the response. Keep reading until the prompt arrives or
        // an overall deadline passes.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut buffer = [0u8; 64];
        let mut response = String::new();

        'outer: while std::time::Instant::now() < deadline {
            match port.read(&mut buffer) {
                Ok(0) => std::thread::sleep(Duration::from_millis(10)),
                Ok(n) => {
                    for &byte in &buffer[..n] {
                        if byte == until {
                            break 'outer;
                        }
                        response.push(byte as char);
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::TimedOut
                        || e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::Interrupted =>
                {
                    continue;
                }
                Err(e) => {
                    let kind = e.kind();
                    if kind == std::io::ErrorKind::BrokenPipe
                        || kind == std::io::ErrorKind::NotConnected
                    {
                        self.connection = None;
                        return Err(Error::NoConnection);
                    }
                    return Err(Error::AdapterReadWriteError(e.to_string()));
                }
            }
        }

        if has_vehicle_data(&response) {
            self.last_vehicle_reply = Some(std::time::Instant::now());
        }

        if response.contains("UNABLE TO CONNECT") {
            println!("unable to connect");
            Err(Error::NoConnection)
        } else {
            Ok(response)
        }
    }

    pub fn get_vin(&mut self) -> Option<VIN> {
        let raw = self.request_raw("0902");
        let vin = read_vin(&raw)?;
        VIN::new(&vin)
            .inspect_err(|err| println!("error when getting vin {vin}. {err}"))
            .ok()
    }

    pub fn query(&mut self, mut request: Command) -> Response {
        if self.freeze_frame_query && *request.command_type() == CommandType::PIDCommand {
            let pid = request.get_pid();
            if pid.starts_with(b"01") {
                request.set_pid(&[b'0', b'2', pid[2], pid[3]]);
            }
        }

        match self.send_command(&mut request) {
            Ok(_) => (),
            Err(err) => {
                println!(
                    "{}\tAT: '{}' - PID: '{}' ",
                    err,
                    String::from_utf8_lossy(request.get_at()),
                    String::from_utf8(request.get_pid().to_vec()).unwrap_or_default()
                );
                return Response::default();
            }
        };

        let response = if self.replay_requests {
            self.get_recorded_response(&request)
        } else {
            let raw = self.read_until(b'>').unwrap_or_else(|_| "NO DATA".to_string());
            Response::answer(&request.as_string(), raw)
        };

        if self.record_requests {
            self.save_request(&request, &response);
        }

        response
    }

    pub fn unit_preferences(&self) -> UnitPreferences {
        self.unit_preferences
    }

    pub fn set_unit_preferences(&mut self, preferences: UnitPreferences) {
        self.unit_preferences = preferences;
    }

    pub fn get_protocol_name(&mut self) -> Result<String, Error> {
        let mut request = Command::new_at(b"AT DP");
        self.send_command(&mut request)?;

        let response = if self.replay_requests {
            self.get_recorded_response(&request)
        } else {
            self.get_at_response().unwrap_or(Response::no_data())
        };

        if self.record_requests {
            self.save_request(&request, &response);
        }

        response.formatted_response.ok_or(Error::InvalidResponse)
    }

    pub fn get_protocol_number(&self) -> u8 {
        self.protocol
    }

    /// Test and run Mode 22 pids from
    /// /data/model-pids.sqlite
    pub fn test_mode_22_pids(&mut self, vin: &VIN) {
        // This does not work when replaying requests
        if self.replay_requests {
            return;
        }

        // Get a Mode 22 pids for the model from the vin
        // Run them all, see if the output is valid.
        // Calculate equation and display
        // Sleep for a short period of time.
        // Repeat
        let model = match vin.get_engine_manufacturer() {
            Ok(em) => em,
            Err(_) => return,
        };

        // connect to mode 22 database
        let con = match sqlite::Connection::open(MODE22_PIDS_DB_PATH) {
            Ok(con) => con,
            Err(err) => {
                println!("when connecting to mode22 database: {err}");
                return;
            }
        };

        let query = "SELECT * FROM vehicle_pids WHERE model = ?";
        let mut statement = match con.prepare(query) {
            Ok(statement) => statement,
            Err(err) => {
                println!("when sanitizing statement {query}: {err}");
                return;
            }
        };

        match statement.bind((1, model.as_str())) {
            Ok(_) => {}
            Err(err) => {
                println!("when binding model '{}' to query {query}: {err}", model);
                return;
            }
        };

        while let Ok(State::Row) = statement.next() {
            let pid = statement
                .read::<String, _>("pid")
                .expect("reading column pid");
            let equation = statement
                .read::<String, _>("equation")
                .expect("reading column equation");
            let unit = statement
                .read::<String, _>("unit")
                .expect("reading column unit");
            let description = statement
                .read::<String, _>("description")
                .expect("reading description");

            let command = Command::new_arb(&pid);
            self.query(command).map_no_data(|response| {
                let value = self.calculate_dynamic_equation(&equation, &unit, &response);
                println!("{pid} ({description}): {value}");
                value
            });

            sleep(Duration::from_millis(500));
        }
    }

    pub fn calculate_dynamic_equation(
        &mut self,
        equation: &str,
        unit: &str,
        response: &Response,
    ) -> Scalar {
        match crate::equation::evaluate(equation, response.data()) {
            Some(value) => Scalar::new(
                value as f32,
                Unit::from_str(unit).unwrap_or(Unit::Unknown),
                Some(self.unit_preferences),
            ),
            None => Scalar::no_data(),
        }
    }
}

#[cfg(test)]
mod port_scan_tests {
    use super::*;

    #[test]
    fn recognises_an_elm327_identifying_itself() {
        assert!(is_elm_reply(b"ATI\rELM327 v1.5\r\r>"));
        assert!(is_elm_reply(b"\r\rELM327 v2.1\r\r>"));
        // Cut off before the prompt, but the name is enough.
        assert!(is_elm_reply(b"ELM327 v1.5"));
    }

    #[test]
    fn accepts_a_prompt_from_an_adapter_that_was_mid_command() {
        assert!(is_elm_reply(b"?\r\r>"));
        assert!(is_elm_reply(b"STOPPED\r\r>\r"));
    }

    #[test]
    fn rejects_silence_and_wrong_speed_noise() {
        assert!(!is_elm_reply(b""));
        assert!(!is_elm_reply(b"hello from some other device\r\n"));
        // Noise that happens to end in the prompt character.
        assert!(!is_elm_reply(&[0xF8, 0x00, 0x9C, 0xE6, b'>']));
    }

    #[test]
    fn keeps_one_name_per_macos_adapter() {
        let names = vec![
            "/dev/tty.usbserial-10".to_string(),
            "/dev/cu.usbserial-10".to_string(),
            "/dev/tty.only-dialin".to_string(),
            "/dev/cu.usbserial-10".to_string(),
        ];

        assert_eq!(
            tidy_port_names(names),
            vec![
                "/dev/cu.usbserial-10".to_string(),
                "/dev/tty.only-dialin".to_string(),
            ]
        );
    }

    #[test]
    fn leaves_other_port_names_alone() {
        let names = vec![
            "COM7".to_string(),
            "COM3".to_string(),
            "/dev/ttyUSB0".to_string(),
            "/dev/rfcomm0".to_string(),
        ];

        assert_eq!(
            tidy_port_names(names),
            vec![
                "/dev/rfcomm0".to_string(),
                "/dev/ttyUSB0".to_string(),
                "COM3".to_string(),
                "COM7".to_string(),
            ]
        );
    }
}

#[cfg(test)]
mod probe_reply_tests {
    use super::*;
    use std::collections::VecDeque;

    /// Hands out scripted results, then times out forever, like a quiet port.
    struct ScriptedPort(VecDeque<std::io::Result<Vec<u8>>>);

    impl Read for ScriptedPort {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            match self.0.pop_front() {
                Some(Ok(bytes)) => {
                    buffer[..bytes.len()].copy_from_slice(&bytes);
                    Ok(bytes.len())
                }
                Some(Err(err)) => Err(err),
                None => {
                    std::thread::sleep(Duration::from_millis(5));
                    Err(std::io::ErrorKind::TimedOut.into())
                }
            }
        }
    }

    #[test]
    fn waits_through_timeouts_for_a_slow_adapter() {
        let mut port = ScriptedPort(VecDeque::from([
            Err(std::io::ErrorKind::TimedOut.into()),
            Err(std::io::ErrorKind::TimedOut.into()),
            Ok(b"ELM327".to_vec()),
            Err(std::io::ErrorKind::TimedOut.into()),
            Ok(b" v1.5\r\r>".to_vec()),
            Ok(b"never read".to_vec()),
        ]));

        let reply = read_probe_reply(&mut port, Duration::from_secs(5));
        assert_eq!(reply, b"ELM327 v1.5\r\r>");
        assert!(is_elm_reply(&reply));
    }

    #[test]
    fn gives_up_on_a_silent_port_when_the_wait_runs_out() {
        let mut port = ScriptedPort(VecDeque::new());
        let started = std::time::Instant::now();

        let reply = read_probe_reply(&mut port, Duration::from_millis(60));
        assert!(reply.is_empty());
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(!is_elm_reply(&reply));
    }
}

#[cfg(test)]
mod vehicle_reply_tests {
    use super::has_vehicle_data;

    #[test]
    fn recognises_vehicle_data() {
        assert!(has_vehicle_data("7E8 04 41 0C 1A F8 \r\r"));
        assert!(has_vehicle_data("SEARCHING...\r7E9 06 41 00 98 18 80 13 \r7E8 06 41 00 BE 3F A8 13 \r"));
        assert!(has_vehicle_data("41 0C 1A F8\r"));
        assert!(has_vehicle_data("7E8 03 7F 22 31\r")); // negative reply still means the ECU is awake
    }

    #[test]
    fn adapter_text_is_not_vehicle_data() {
        for reply in [
            "", "OK\r", "NO DATA\r", "CAN ERROR\r", "SEARCHING...\rUNABLE TO CONNECT\r",
            "12.3V\r", "ELM327 v1.5\r", "AUTO, ISO 15765-4 (CAN 11/500)\r", "A6\r", "STOPPED\r",
            "BUS INIT: ...ERROR\r", "?\r",
        ] {
            assert!(!has_vehicle_data(reply), "{reply:?}");
        }
    }
}
