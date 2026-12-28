use serialport::SerialPort;
use sqlite::State;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::str::{self, FromStr};
use std::thread::sleep;
use std::time::Duration;
use thiserror::Error;

use crate::cmd::{Command, CommandType};
use crate::response::Response;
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
    #[error("Could not reach the Wi-Fi adapter at {0}")]
    WifiConnectionFailed(String),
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
    #[error("No positive response received after sending OBD request to clear DTCs. Expected positive response '44' but got '{0}'")]
    DTCClearFailed(String),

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

// Fake serial port used for simulating.
// Specifically demo mode.
struct DummySerialPort;

impl SerialPort for DummySerialPort {
    fn name(&self) -> Option<String> {
        Some("DEMO MODE".to_string())
    }
    fn baud_rate(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn data_bits(&self) -> serialport::Result<serialport::DataBits> {
        Ok(serialport::DataBits::Eight)
    }
    fn flow_control(&self) -> serialport::Result<serialport::FlowControl> {
        Ok(serialport::FlowControl::None)
    }
    fn parity(&self) -> serialport::Result<serialport::Parity> {
        Ok(serialport::Parity::None)
    }
    fn stop_bits(&self) -> serialport::Result<serialport::StopBits> {
        Ok(serialport::StopBits::One)
    }
    fn timeout(&self) -> Duration {
        Duration::from_secs(0)
    }
    fn set_timeout(&mut self, _timeout: Duration) -> serialport::Result<()> {
        Ok(())
    }
    fn write_request_to_send(&mut self, _level: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn write_data_terminal_ready(&mut self, _level: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn read_clear_to_send(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn read_data_set_ready(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn read_ring_indicator(&mut self) -> serialport::Result<bool> {
        Ok(false)
    }
    fn read_carrier_detect(&mut self) -> serialport::Result<bool> {
        Ok(false)
    }
    fn bytes_to_read(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn bytes_to_write(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn clear(&self, _buffer: serialport::ClearBuffer) -> serialport::Result<()> {
        Ok(())
    }
    fn try_clone(&self) -> serialport::Result<Box<dyn SerialPort>> {
        Ok(Box::new(DummySerialPort))
    }
    fn set_baud_rate(&mut self, _baud_rate: u32) -> serialport::Result<()> {
        Ok(())
    }
    fn set_data_bits(&mut self, _data_bits: serialport::DataBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_flow_control(
        &mut self,
        _flow_control: serialport::FlowControl,
    ) -> serialport::Result<()> {
        Ok(())
    }
    fn set_parity(&mut self, _parity: serialport::Parity) -> serialport::Result<()> {
        Ok(())
    }
    fn set_stop_bits(&mut self, _stop_bits: serialport::StopBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_break(&self) -> serialport::Result<()> {
        Ok(())
    }
    fn clear_break(&self) -> serialport::Result<()> {
        Ok(())
    }
}

impl Read for DummySerialPort {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
}

impl Write for DummySerialPort {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Ok(0)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Baud rates tried when looking for an ELM327, most common first.
pub const PROBE_BAUD_RATES: [u32; 6] = [38400, 115200, 9600, 57600, 230400, 4800];

/// One serial port found by [`OBD::scan_serial_ports`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortCandidate {
    pub name: String,
    /// The speed an ELM327 answered at, if one did.
    pub baud_rate: Option<u32>,
    pub is_elm: bool,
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
fn read_probe_reply<R: Read + ?Sized>(connection: &mut R, wait: Duration) -> Vec<u8> {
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
fn is_elm_reply(reply: &[u8]) -> bool {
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
    connection: Option<Box<dyn SerialPort>>,
    elm_version: Option<String>,
    freeze_frame_query: bool,
    protocol: u8,

    pub(crate) requests_path: String,
    pub(crate) record_requests: bool,
    pub(crate) replay_requests: bool,

    pub(crate) unit_preferences: UnitPreferences,

    /// When an ECU last answered anything (see `has_vehicle_data`).
    last_vehicle_reply: Option<std::time::Instant>,
    /// Whether the vehicle is currently answering, as last decided by
    /// `check_vehicle_responding`. Starts true: `connect` only succeeds once
    /// the vehicle has answered.
    vehicle_responding: bool,
    /// Service 01 PIDs the car listed as supported, on pre-CAN protocols only.
    legacy_supported_pids: Option<Vec<String>>,
    last_vehicle_probe: Option<std::time::Instant>,
}

/// Protocols tried one by one when the adapter's automatic search fails:
/// ISO 9141-2 and KWP (older cars) first, then CAN.
const FALLBACK_PROTOCOLS: [u8; 7] = [3, 4, 5, 6, 7, 8, 9];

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

impl OBD {
    /// Test hook: an `OBD` that talks to the given (fake) serial port.
    #[cfg(test)]
    pub(crate) fn with_port(port: Box<dyn SerialPort>) -> Self {
        Self {
            connection: Some(port),
            ..Self::new()
        }
    }

    pub fn new() -> Self {
        Self {
            requests_path: "./data/requests.json".to_string(),
            vehicle_responding: true,
            ..Default::default()
        }
    }

    pub fn connect(&mut self, port: &str, baud_rate: u32, protocol: u8) -> Result<(), Error> {
        if port == "DEMO MODE" {
            // No connection required
            self.replay_requests = true;
            self.connection = Some(Box::new(DummySerialPort));

            return Ok(());
        }

        self.replay_requests = false;
        self.record_requests = false;

        if self.connection.is_some() {
            return Ok(());
        }
        self.legacy_supported_pids = None;

        // A Wi-Fi adapter is named by its address (`192.168.0.10:35000`,
        // `tcp://...`) and reached over TCP; anything else is a serial port.
        if let Some(address) = crate::tcp::parse_tcp_address(port) {
            match crate::tcp::TcpSerialPort::connect(&address, Duration::from_secs(1)) {
                Ok(stream) => self.connection = Some(Box::new(stream)),
                Err(err) => {
                    return Err(Error::WifiConnectionFailed(format!(
                        "{address}: {err}. Join the adapter's Wi-Fi network first (often named OBDII or WiFi_OBDII) and check its address"
                    )))
                }
            }
        } else {
            self.connection = serialport::new(port, baud_rate)
                .timeout(Duration::from_secs(1))
                .open()
                .ok();
        }

        if self.is_connected() {
            if protocol > 9 {
                return Err(Error::InvalidProtocol(protocol));
            }
            self.init()?;

            // Make sure the vehicle actually answers before reporting success.
            // This also lets the ELM finish its protocol search once, up front,
            // instead of during the first live-data polls.
            let reply = match self.try_protocol(protocol)? {
                None => return Ok(()),
                Some(reply) => reply,
            };

            // The adapter's own search misses the protocol of some cars (seen
            // on ISO 9141-2 with an ELM327 v1.5 clone), so try them by hand.
            if protocol == 0 {
                for candidate in FALLBACK_PROTOCOLS {
                    println!("automatic search failed, trying protocol {candidate}");
                    if self.try_protocol(candidate)?.is_none() {
                        return Ok(());
                    }
                }
                self.protocol = 0;
            }

            Err(self.vehicle_not_responding(&reply))
        } else {
            Err(Error::ConnectionFailed)
        }
    }

    /// Selects an OBD-II protocol (0 is the adapter's automatic search) and
    /// sends `0100` over it. Returns `None` if an ECU answered, otherwise
    /// what the adapter said instead.
    fn try_protocol(&mut self, protocol: u8) -> Result<Option<String>, Error> {
        let select: &'static [u8] = match protocol {
            0 => b"ATSP0",
            1 => b"ATSP1",
            2 => b"ATSP2",
            3 => b"ATSP3",
            4 => b"ATSP4",
            5 => b"ATSP5",
            6 => b"ATSP6",
            7 => b"ATSP7",
            8 => b"ATSP8",
            9 => b"ATSP9",
            _ => return Err(Error::InvalidProtocol(protocol)),
        };
        // If the previous request is still running, the first command only
        // interrupts it (`STOPPED`) and has to be sent again.
        for _ in 0..3 {
            self.send_command(&mut Command::new_at(select))?;
            // Also consumes the "OK>" so it does not leak into the next response.
            let reply = self.get_at_response();
            if !self.is_connected() {
                return Err(Error::NoConnection);
            }
            if reply.is_ok_and(|r| r.formatted_response.is_some_and(|r| r.contains("OK"))) {
                break;
            }
        }
        self.protocol = protocol;

        self.send_command(&mut Command::new_pid(b"0100"))?;
        let reply = self.read_until(b'>');
        if !self.is_connected() {
            return Err(Error::NoConnection);
        }
        let reply = reply
            .unwrap_or_else(|_| "UNABLE TO CONNECT".into())
            .replace("SEARCHING...", "")
            .replace('\r', " ");
        let reply = reply.trim().to_string();

        let ecu_answered = reply.split_whitespace().any(|t| t == "41");
        Ok((!ecu_answered).then_some(reply))
    }

    /// Closes the connection and explains why the vehicle did not answer. The
    /// error includes the voltage the adapter measures on OBD pin 16, which
    /// tells apart "adapter not powered by the car" from "car not answering".
    fn vehicle_not_responding(&mut self, reply: &str) -> Error {
        let voltage = self
            .send_command(&mut Command::new_at(b"ATRV"))
            .and_then(|_| self.get_at_response())
            .ok()
            .and_then(|r| r.formatted_response)
            .map(|v| v.trim().to_string())
            .unwrap_or_else(|| "unknown".into());

        let volts: Option<f32> = voltage.trim_end_matches(['V', 'v']).trim().parse().ok();
        let hint = if volts.is_some_and(|v| v < 9.0) {
            "the adapter sees no power from the OBD port. Check it is fully seated in the car and the car's OBD/12V fuse is good"
        } else if self.protocol == 0 {
            "turn the ignition ON (or start the engine) and try again. Automatic also tried protocols 3 to 9 one by one"
        } else {
            "turn the ignition ON (or start the engine) and set the OBD-II protocol to Automatic"
        };

        self.connection = None;
        Error::VehicleNotResponding(format!(
            "adapter replied '{reply}', voltage {voltage}: {hint}"
        ))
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
            Some(connection) => connection.baud_rate().ok(),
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
                    SerialPortCandidate {
                        name,
                        baud_rate,
                        is_elm: baud_rate.is_some(),
                    }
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

        let stream = match &mut self.connection {
            Some(stream) => stream,
            None => return Err(Error::NoConnection),
        };

        let _ = stream.set_timeout(Duration::from_secs(1));
        let _ = stream.clear(serialport::ClearBuffer::All);

        let mut cmd = req.as_bytes();
        if cmd.is_empty() {
            return Ok(());
        }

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

        let meta_data = Response {
            raw_response: Some(response.clone()),
            formatted_response: Some(response.replace("\r", "")),

            ..Default::default()
        };

        Ok(meta_data)
    }

    pub fn get_pid_response(&mut self) -> Result<Response, Error> {
        let response = self.read_until(b'>')?;
        self.parse_pid_response(&response)
    }

    pub(crate) fn parse_pid_response(&self, raw_response: &str) -> Result<Response, Error> {
        let mut response = raw_response.replace("SEARCHING...", "").replace("\r", "\n");

        // Cars from before CAN frame their replies differently.
        let legacy = crate::pid::diagnostics::legacy_messages(&response);
        if legacy.is_some() || (matches!(self.protocol, 1..=5) && has_vehicle_data(&response)) {
            return Ok(Self::legacy_response(response, legacy.unwrap_or_default()));
        }

        let payload_size = OBD::extract_payload_size(&response);
        let ecu_names = OBD::extract_ecu_names(&response);
        let escaped = response.clone();

        response = response.replace(" ", "").replace("\n", "").replacen(
            format!("{:02X}", payload_size).as_str(),
            "",
            1,
        );

        OBD::strip_ecu_names(&mut response, ecu_names.as_slice());

        if response.len() < 2 {
            return Err(Error::InvalidResponse);
        } else if response.contains("NODATA") {
            return Err(Error::NoData);
        }

        let parsed = Self::format_response(&response);
        let no_whitespace = parsed.replace(" ", "");
        let as_bytes = no_whitespace.as_bytes();

        let mut meta_data = Response::no_data();
        meta_data.responding_ecus = ecu_names;
        meta_data.formatted_response = Some(parsed.clone());
        meta_data.raw_response = Some(escaped);
        meta_data.payload_size = payload_size as usize;
        meta_data.service = [as_bytes[0], as_bytes[1]];
        meta_data.payload = Some(meta_data.payload_from_response());

        Ok(meta_data)
    }

    /// Builds the response for a J1850 / ISO 9141-2 / KWP reply. Damaged and
    /// negative (`7F`) replies count as no data.
    fn legacy_response(raw: String, messages: Vec<(String, Vec<u8>)>) -> Response {
        let messages: Vec<_> = messages
            .into_iter()
            .filter(|(_, payload)| payload[0] != 0x7F)
            .collect();
        let mut response = Response::no_data();
        response.raw_response = Some(raw);

        if let Some((_, first)) = messages.first() {
            let hex: Vec<String> = messages
                .iter()
                .flat_map(|(_, payload)| payload.iter().map(|b| format!("{b:02X}")))
                .collect();
            response.payload_size = first.len();
            response.service = [hex[0].as_bytes()[0], hex[0].as_bytes()[1]];
            response.formatted_response = Some(hex.join(" "));
            response.payload = response.formatted_response.clone();
            response.responding_ecus = messages.into_iter().map(|(ecu, _)| ecu).collect();
        }
        response
    }

    /// Whether to skip a live data request because the car said it does not
    /// have it. Only on the slow pre-CAN protocols, where asking anyway takes
    /// most of the time and leaves little for the readings that do exist.
    fn skip_unsupported(&self, request: &Command) -> bool {
        let pid = request.get_pid();
        *request.command_type() == CommandType::PIDCommand
            && pid.starts_with(b"01")
            // 00, 20, 40...: the lists of supported PIDs themselves
            && !(pid[3] == b'0' && matches!(pid[2], b'0' | b'2' | b'4' | b'6' | b'8' | b'A' | b'C'))
            && self
                .legacy_supported_pids
                .as_ref()
                .is_some_and(|supported| !supported.iter().any(|p| p.as_bytes() == &pid[2..]))
    }

    pub fn get_service_supported_pids(&mut self, service: &str) -> HashMap<String, Vec<String>> {
        // Service must be 2 characters long
        // An example of a service would be
        // '01' '05' or '09'
        if service.len() != 2 {
            println!("get_service_supported_pids; service ({service}) must be 2 characters long.");
            return HashMap::new();
        }

        let service_as_bytes = service.as_bytes();

        // A hashmap of supported pids for different ECUs
        // Key -> ECU Name
        // Value -> List of supported pids as strings
        let mut supported_pids: HashMap<String, Vec<String>> = HashMap::new();

        // The pids to request service 'service' to get a list of
        // supported pids by the car for that service
        let mut requests = Vec::new();
        let mut legacy = false;

        if service == "01" {
            requests = vec!["00", "20", "40", "60", "80", "A0", "C0"];
        } else if service == "05" || service == "09" {
            requests = vec!["00"];
        }

        for request_pid in requests {
            let request_pid_bytes = request_pid.as_bytes();
            let command = [
                service_as_bytes[0],
                service_as_bytes[1],
                request_pid_bytes[0],
                request_pid_bytes[1],
            ];
            let response = self.query(Command::new_pid(&command));
            legacy |= response
                .raw_response
                .as_deref()
                .is_some_and(|raw| crate::pid::diagnostics::legacy_messages(raw).is_some());

            let split = format!("41{}", request_pid);

            let mut parsed: HashMap<String, Vec<String>> = self.parse_supported_pids(
                &response,
                &split,
                i32::from_str_radix(request_pid, 16).unwrap_or_default(),
            );

            for (ecu_name, pids) in parsed.iter_mut() {
                supported_pids
                    .entry(ecu_name.to_string())
                    .and_modify(|existing| existing.extend(pids.clone()))
                    .or_insert(pids.to_vec());
            }
        }

        if service == "01" && !self.replay_requests {
            let all: Vec<String> = supported_pids.values().flatten().cloned().collect();
            self.legacy_supported_pids = (legacy && !all.is_empty()).then_some(all);
        }
        supported_pids
    }

    // todo: inefficient...
    pub(crate) fn parse_supported_pids(
        &self,
        response: &Response,
        expected_header_split: &str,
        start_pid: i32,
    ) -> HashMap<String, Vec<String>> {
        let sanitized = response.get_payload().unwrap_or_default().replace(" ", "");
        let mut responses: Vec<&str> = sanitized.split(expected_header_split).collect();
        responses = responses
            .iter()
            .filter(|x| !x.is_empty())
            .copied()
            .collect();

        // println!("{:?}", responses);
        // println!("split: {expected_header_split}");

        let mut pid = start_pid + 1;
        let mut respective_pids = HashMap::new();

        // This is a loop because it is possible that
        // the vehicle returns multiple responses from
        // different ECUs, telling us what pids EACH ECU supports.
        for (index, data) in responses.iter().enumerate() {
            let ecu = match response.responding_ecus.get(index) {
                Some(ecu_name) => ecu_name.clone(),
                None => String::default(),
            };
            let mut supported_pids: Vec<String> = Vec::new();

            // Loop through all characters in 'data'
            // Get the character as a number from the hex character 'ch'
            for byte_str in data.as_bytes().chunks(2).flat_map(std::str::from_utf8) {
                let as_num = u8::from_str_radix(byte_str, 16).unwrap_or_default();

                // Iterate through each character in binary representation
                // If bit is 1, that is a supported pid.
                for i in 0..8 {
                    if (as_num & (1 << (7 - i))) != 0 {
                        supported_pids.push(format!("{:02X}", pid));
                    }
                    pid += 1;
                }
            }

            respective_pids.insert(ecu, supported_pids);
            pid = start_pid + 1;
        }

        respective_pids
    }

    pub fn extract_ecu_names(response: &str) -> Vec<String> {
        response
            .lines()
            .filter_map(|line| {
                let split: Vec<&str> = line.split_whitespace().collect();
                if split.len() < 3 {
                    return None;
                }

                let ecu_name = split[0].to_string();
                if ecu_name.len() != 3 {
                    // can ids are 3 character hex strings
                    return None;
                }

                Some(ecu_name)
            })
            .collect()
    }

    pub fn extract_payload_size(response: &str) -> u32 {
        response
            .split_whitespace()
            .nth(1)
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .unwrap_or(0)
    }

    pub(crate) fn strip_ecu_names(response: &mut String, ecu_names: &[String]) {
        for ecu_name in ecu_names.iter() {
            *response = response.replace(ecu_name, "")
        }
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

    pub(crate) fn read_iso_tp_response(&mut self) -> Vec<String> {
        // Reference table.
        // Example response that may have multiple frames:
        // (PID 0902 response):
        // 7E8 10 14 49 02 01 4D 41 54 - Frame 1
        // 7E8 21 34 30 33 30 39 36 42 - Frame 2
        // 7E8 22 4E 4C 30 30 30 30 30 - Frame 3
        //
        // 10 - First frame indicator ISO-TP
        // 14 - Total number of data bytes (20)
        // 49 - 4 + 09
        // 02 - response to 02 pid
        // 01 - record 01.
        // 4D 41 54 - payload starts
        // 21 - 1st consecutive frame
        // 22 - 2nd consecutive frame

        // Payload. Array of hex characters
        // (e.g ["4D", "41" ...])
        let mut payload = Vec::new();

        // Parsing
        let mut response = self.read_until(b'>').unwrap_or_default();
        response = response.replace("SEARCHING...", "");

        let ecu_names = OBD::extract_ecu_names(&response);
        OBD::strip_ecu_names(&mut response, ecu_names.as_slice());

        let stack_frames: Vec<&str> = response
            .split('\r')
            .filter(|l| !l.trim().is_empty())
            .collect();

        // Parse each stack frame

        println!("stack frames: {stack_frames:?}");
        println!();
        for frame in stack_frames {
            let clean = frame.trim();
            let bytes: Vec<&str> = clean.split_whitespace().collect();
            if bytes.len() < 2 {
                continue;
            }
            println!("Frame: {frame:?}");
            println!("Clean: {clean}");
            println!("Bytes: {bytes:?}");

            let pci = match u8::from_str_radix(bytes[0], 16) {
                Ok(b) => b,
                Err(_) => continue,
            };

            let frame_type = pci >> 4;

            match frame_type {
                0x0 => {
                    // single frame
                    let length = (pci & 0x0F) as usize;
                    if bytes.len() >= 2 + length {
                        payload.extend(bytes[2..2 + length].iter().map(|&s| s.to_string()));
                    }
                }
                // first frame
                0x1 if bytes.len() >= 4 => {
                    payload.extend(bytes[4..].iter().map(|&s| s.to_string()));
                }
                // consecutive frame
                0x2 if !bytes.is_empty() => {
                    payload.extend(bytes[1..].iter().map(|&s| s.to_string()));
                }
                _ => {}
            }
        }
        payload
    }

    pub fn get_vin(&mut self) -> Option<VIN> {
        match self.send_command(&mut Command::new_pid(b"0902")) {
            Ok(()) => (),
            Err(_) => return None,
        }

        // Convert hex payload to ASCII string
        let mut vin = String::new();
        for byte in self.read_iso_tp_response().iter().skip(1) {
            vin.push(
                u8::from_str_radix(byte, 16)
                    .map(|s| s as char)
                    .expect("call to u8::from_str_radix failed on str '{byte}'"),
            );
        }

        match VIN::new(&vin) {
            Ok(vin) => Some(vin),
            Err(err) => {
                println!("error when getting vin {vin}. {err}");
                None
            }
        }
    }

    pub(crate) fn format_response(response: &str) -> String {
        let chunks = response
            .as_bytes()
            .chunks(2)
            .map(|pair| std::str::from_utf8(pair).unwrap_or(""))
            .collect::<Vec<&str>>();

        chunks.join(" ")
    }

    pub fn query(&mut self, mut request: Command) -> Response {
        if self.freeze_frame_query && *request.command_type() == CommandType::PIDCommand {
            let pid = request.get_pid();
            if pid.starts_with(b"01") {
                request.set_pid(&[b'0', b'2', pid[2], pid[3]]);
            }
        }

        if !self.replay_requests && self.skip_unsupported(&request) {
            return Response::no_data();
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
            self.get_pid_response().unwrap_or(Response::no_data())
        };

        if self.record_requests {
            self.save_request(&request, &response);
        }

        response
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
                match self.calculate_dynamic_equation(&equation, &unit, &response) {
                    Ok(value) => {
                        println!("successfully calculated pid {pid}. equation: {equation}. unit {unit}");
                        println!("description: {description}");
                        println!("calculated: {value}");
                        value
                    },
                    Err(err) => {
                        println!("error trying to calculate pid {pid}. equation: {equation}. unit {unit}");
                        println!("description: {description}");
                        println!("error: {err}");
                        Scalar::no_data()
                    }
                }
            });

            sleep(Duration::from_millis(500));
        }
    }

    pub fn calculate_dynamic_equation(
        &mut self,
        equation: &str,
        unit: &str,
        response: &Response,
    ) -> Result<Scalar, Box<dyn std::error::Error>> {
        use evalexpr::*;

        if *response.get_payload_size() == 0 {
            return Ok(Scalar::no_data());
        }

        let equation = equation.to_uppercase();

        // TODO: fix this ugly code.
        let mut context: HashMapContext<DefaultNumericTypes> = HashMapContext::new();
        let variables = [
            ("A", response.a_value()),
            ("B", response.b_value()),
            ("C", response.c_value()),
            ("D", response.d_value()),
            ("E", response.e_value()),
        ];

        for (variable, value) in variables {
            if equation.contains(variable) {
                context.set_value(variable.into(), Value::from_float(value as f64))?;
            }
        }

        if equation.contains("A") {
            context.set_value("A".into(), Value::from_float(response.a_value() as f64))?;
        }
        if equation.contains("B") {
            context.set_value("B".into(), Value::from_float(response.b_value() as f64))?;
        }
        if equation.contains("C") {
            context.set_value("C".into(), Value::from_float(response.c_value() as f64))?;
        }
        if equation.contains("D") {
            context.set_value("D".into(), Value::from_float(response.d_value() as f64))?;
        }
        if equation.contains("E") {
            context.set_value("E".into(), Value::from_float(response.e_value() as f64))?;
        }

        match eval_float_with_context(&equation, &context) {
            Ok(res) => Ok(Scalar::new(
                res as f32,
                Unit::from_str(unit).unwrap_or(Unit::Unknown),
                Some(self.unit_preferences),
            )),
            Err(err) => {
                println!("when evaluating dynamic equation {equation}. {err}");
                Err(Box::new(err))
            }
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
