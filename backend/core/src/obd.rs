use serialport::SerialPort;
use sqlite::State;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::str::{self, FromStr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};
use thiserror::Error;

use crate::cmd::{Command, CommandType};
use crate::pid_support::Pid00Inventory;
use crate::protocol::{
    confirm_automatic_probe, confirm_legacy_probe, correlate_can_probes, has_supported_probe_reply,
    parse_can_probes, parse_reported_protocol, validate_selection_ack, CanProbe, LegacyProbe,
    ObdProtocol, ProtocolEvidence, ProtocolSelection, ReportedProtocol,
};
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
    #[error("Cannot send an empty or whitespace-only adapter command")]
    EmptyCommand,
    #[error("Failed to establish connection with adapter")]
    ConnectionFailed,
    #[error("Attempted to perform a read/write action via serial connection, but no serial connection to adapter is active")]
    NoConnection,
    #[error("Adapter could not establish a compatible vehicle protocol")]
    VehicleProtocolUnavailable,

    #[error("Failed to initialize connection via adapter sending command: {0}")]
    InitFailedSendingCommand(String),
    #[error("Could not initialize connection via adapter - Failed reading response")]
    InitFailedReadingResponse,
    #[error("No response containing 'OK' received from adapter while initializing connection")]
    InitFailedNoOKReceived,

    #[error("Adapter reset did not return a recognized identification")]
    InvalidResetIdentification,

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
    #[error("Adapter reply exceeded the idle read timeout")]
    ReplyIdleTimeout,
    #[error("Adapter transaction exceeded the total deadline")]
    ReplyDeadlineExceeded,
    #[error("Diagnostic session cancelled")]
    Cancelled,
}

// Limit a single adapter reply to avoid unbounded allocation if its prompt is lost.
// Large/continuous diagnostic streams require a separate framing design.
const MAX_ADAPTER_REPLY_BYTES: usize = 64 * 1024;
const ADAPTER_IDLE_TIMEOUT: Duration = Duration::from_secs(1);
const ADAPTER_REPLY_DEADLINE: Duration = Duration::from_secs(5);

/// Validate the complete reset reply, not a substring or a formatted fragment.
/// Some compatible adapters emit leading NUL bytes and a command echo.
/// A recognized banner is not proof of genuine firmware or vehicle readiness.
fn reset_identification(raw: &str) -> Option<&str> {
    let mut lines = raw
        .trim_start_matches(['\0', '\r', '\n'])
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let first = lines.next()?;
    let banner = if first.eq_ignore_ascii_case("ATZ") {
        lines.next()?
    } else {
        first
    };
    if lines.next().is_some() {
        return None;
    }

    fn version_valid(version: &str) -> bool {
        let version = version.strip_prefix('v').unwrap_or(version);
        let numeric = version.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let suffix = &version[numeric.len()..];
        suffix.len() <= 1
            && numeric.contains('.')
            && numeric
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    }

    if let Some(version) = banner.strip_prefix("ELM327 ") {
        return version_valid(version).then_some(banner);
    }
    if let Some(version) = banner
        .strip_prefix("ELM327/ELM-USB ")
        .and_then(|text| text.strip_suffix(" (c) SECONS Ltd."))
    {
        return version_valid(version).then_some(banner);
    }
    let mut fields = banner.split_ascii_whitespace();
    let model = fields.next()?.strip_prefix("STN")?;
    if model.len() != 4 || !model.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match (fields.next(), fields.next()) {
        (None, None) => Some(banner),
        (Some(version), None) if version_valid(version) => Some(banner),
        _ => None,
    }
}

fn check_cancelled(stop: Option<&AtomicBool>) -> Result<(), Error> {
    if stop.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn map_serial_error(error: serialport::Error) -> Error {
    if error.kind() == serialport::ErrorKind::NoDevice {
        Error::NoConnection
    } else {
        Error::AdapterReadWriteError(error.to_string())
    }
}

fn map_read_error(error: std::io::Error) -> Error {
    if error.kind() == std::io::ErrorKind::TimedOut {
        Error::ReplyIdleTimeout
    } else {
        Error::AdapterReadWriteError(error.to_string())
    }
}

fn write_command_with_deadline(
    mut bytes: &[u8],
    mut elapsed: impl FnMut() -> Duration,
    mut write: impl FnMut(&[u8], Duration) -> Result<usize, Error>,
) -> Result<(), Error> {
    while !bytes.is_empty() {
        let remaining = ADAPTER_REPLY_DEADLINE.saturating_sub(elapsed());
        if remaining.is_zero() {
            return Err(Error::ReplyDeadlineExceeded);
        }
        let result = write(bytes, remaining.min(ADAPTER_IDLE_TIMEOUT));
        if elapsed() >= ADAPTER_REPLY_DEADLINE {
            return Err(Error::ReplyDeadlineExceeded);
        }
        let written = result?;
        if written == 0 || written > bytes.len() {
            return Err(Error::AdapterReadWriteError(
                "Invalid serial write progress".into(),
            ));
        }
        bytes = &bytes[written..];
    }
    Ok(())
}

/// Read a complete prompt-terminated reply without clearing or discarding input.
/// A partial reply is never accepted on EOF, timeout or I/O failure.
fn read_prompt_with_deadline(
    until: u8,
    mut elapsed: impl FnMut() -> Duration,
    mut read: impl FnMut(&mut [u8], Duration) -> Result<usize, Error>,
) -> Result<String, Error> {
    let mut response = String::new();
    let mut buffer = [0u8; 1];

    loop {
        let remaining = ADAPTER_REPLY_DEADLINE.saturating_sub(elapsed());
        if remaining.is_zero() {
            return Err(Error::ReplyDeadlineExceeded);
        }
        let result = read(&mut buffer, remaining.min(ADAPTER_IDLE_TIMEOUT));
        if elapsed() >= ADAPTER_REPLY_DEADLINE {
            return Err(Error::ReplyDeadlineExceeded);
        }
        match result {
            Ok(1) => {
                let byte = buffer[0];
                if byte == until {
                    return Ok(response);
                }
                if !byte.is_ascii() || response.len() >= MAX_ADAPTER_REPLY_BYTES {
                    return Err(Error::InvalidResponse);
                }
                response.push(char::from(byte));
            }
            Ok(_) => return Err(Error::InvalidResponse),
            Err(error) => return Err(error),
        }
    }
}

// The deadline starts before adapter setup, not at the first read. Driver
// calls may block beyond their configured timeout; reject late completion,
// but do not claim this synchronous API can preempt a blocked driver.
fn read_serial_prompt(
    port: &mut dyn SerialPort,
    until: u8,
    start: Instant,
    stop: Option<&AtomicBool>,
) -> Result<String, Error> {
    check_cancelled(stop)?;
    let mut timeout = port.timeout();
    read_prompt_with_deadline(
        until,
        || start.elapsed(),
        |buffer, remaining| {
            check_cancelled(stop)?;
            // Avoid reconfiguring the port for every byte while the full idle budget remains.
            if timeout != remaining {
                port.set_timeout(remaining).map_err(map_serial_error)?;
                timeout = remaining;
            }
            if start.elapsed() >= ADAPTER_REPLY_DEADLINE {
                return Err(Error::ReplyDeadlineExceeded);
            }
            check_cancelled(stop)?;
            let result = port.read(buffer).map_err(map_read_error);
            check_cancelled(stop)?;
            result
        },
    )
}

#[cfg(test)]
fn read_prompt<R: Read + ?Sized>(reader: &mut R, until: u8) -> Result<String, Error> {
    read_prompt_with_deadline(
        until,
        || Duration::ZERO,
        |buffer, _| reader.read(buffer).map_err(map_read_error),
    )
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

#[derive(Default)]
pub struct OBD {
    connection: Option<Box<dyn SerialPort>>,
    shutdown: Option<Arc<AtomicBool>>,
    transaction_started_at: Option<Instant>,
    current_pid00: Option<Pid00Inventory>,
    elm_version: Option<String>,
    freeze_frame_query: bool,
    protocol: u8,

    pub(crate) requests_path: String,
    pub(crate) record_requests: bool,
    pub(crate) replay_requests: bool,

    pub(crate) unit_preferences: UnitPreferences,
}

impl OBD {
    pub fn new() -> Self {
        Self {
            requests_path: "./data/requests.json".to_string(),
            ..Default::default()
        }
    }

    pub(crate) fn with_shutdown(shutdown: Arc<AtomicBool>) -> Self {
        Self {
            shutdown: Some(shutdown),
            ..Self::new()
        }
    }

    fn ensure_active(&mut self) -> Result<(), Error> {
        if let Err(error) = check_cancelled(self.shutdown.as_deref()) {
            self.disconnect();
            return Err(error);
        }
        Ok(())
    }

    pub fn connect(&mut self, port: &str, baud_rate: u32, protocol: u8) -> Result<(), Error> {
        self.ensure_active()?;
        if self.connection.is_some() {
            return Ok(());
        }

        self.current_pid00 = None;
        self.protocol = 0;
        self.elm_version = None;
        self.freeze_frame_query = false;

        if port == "DEMO MODE" {
            // No connection required
            self.replay_requests = true;
            self.connection = Some(Box::new(DummySerialPort));

            return Ok(());
        }

        self.replay_requests = false;
        self.record_requests = false;

        let selection =
            ProtocolSelection::try_from(protocol).map_err(|_| Error::InvalidProtocol(protocol))?;

        self.ensure_active()?;
        self.connection = serialport::new(port, baud_rate)
            .timeout(Duration::from_secs(1))
            .open()
            .ok();
        self.ensure_active()?;

        if !self.is_connected() {
            return Err(Error::ConnectionFailed);
        }

        self.initialize_protocol(selection, protocol)
    }

    fn initialize_protocol(
        &mut self,
        selection: ProtocolSelection,
        protocol: u8,
    ) -> Result<(), Error> {
        if let Err(error) = self.init().and_then(|()| self.select_protocol(selection)) {
            self.disconnect();
            return Err(error);
        }

        self.ensure_active()?;
        // This is the selected configuration, not the negotiated ECU protocol.
        self.protocol = protocol;
        Ok(())
    }

    fn select_protocol(&mut self, selection: ProtocolSelection) -> Result<(), Error> {
        self.send_command(&mut Command::new_at(selection.command()))?;
        let response = self.get_at_response()?;
        validate_selection_ack(response.raw_response.as_deref().unwrap_or_default())
            .map_err(|_| Error::InitFailedNoOKReceived)
    }

    pub fn disconnect(&mut self) {
        self.current_pid00 = None;
        self.transaction_started_at = None;
        self.connection = None;
        self.protocol = 0;
        self.elm_version = None;
        self.freeze_frame_query = false;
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

    pub fn get_open_serial_ports() -> Vec<(String, u32)> {
        let ports = match serialport::available_ports() {
            Ok(p) => p,
            Err(err) => {
                println!("error getting available serial ports: {err}");
                return Vec::new();
            }
        };

        const BAUD_RATES: [u32; 6] = [38400, 9600, 115200, 57600, 230400, 4800];
        let handles: Vec<_> = ports
            .into_iter()
            .map(|port| {
                std::thread::spawn(move || {
                    let port_name = port.port_name;
                    for baud_rate in BAUD_RATES.iter() {
                        let Ok(mut con) = serialport::new(&port_name, *baud_rate)
                            .timeout(Duration::from_millis(500))
                            .open()
                        else {
                            continue;
                        };

                        let _ = con.clear(serialport::ClearBuffer::All);

                        if con.write_all(b"ATZ\r").is_err() {
                            continue;
                        }

                        std::thread::sleep(Duration::from_millis(500));
                        let _ = con.clear(serialport::ClearBuffer::All);

                        if con.write_all(b"ATI\r").is_err() {
                            continue;
                        }

                        let mut buffer: [u8; 256] = [0u8; 256];
                        let mut total_read = 0;
                        loop {
                            match con.read(&mut buffer[total_read..]) {
                                Ok(n) if n > 0 => total_read += n,
                                Ok(_) => break,
                                Err(e)
                                    if e.kind() == std::io::ErrorKind::TimedOut
                                        || e.kind() == std::io::ErrorKind::WouldBlock =>
                                {
                                    break
                                }
                                Err(_) => break,
                            }
                        }

                        let response = String::from_utf8_lossy(&buffer[..total_read]);
                        let cleaned = response.trim_matches(|c: char| !c.is_ascii_graphic());

                        println!(
                            "- response: `{}` for port: {}",
                            cleaned.escape_debug(),
                            port_name
                        );

                        if cleaned.ends_with('>') || cleaned.contains("ELM") {
                            return Some((port_name, *baud_rate));
                        }
                    }
                    None
                })
            })
            .collect();

        let open_serial_ports: Vec<(String, u32)> = handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect();

        println!("Ports: {:?}", open_serial_ports);
        open_serial_ports
    }

    pub fn init(&mut self) -> Result<(), Error> {
        self.current_pid00 = None;
        self.transaction_started_at = None;
        self.elm_version = None;
        self.protocol = 0;
        self.freeze_frame_query = false;

        match self.initialize_adapter() {
            Ok(()) => Ok(()),
            Err(error) => {
                self.disconnect();
                Err(error)
            }
        }
    }

    fn initialize_adapter(&mut self) -> Result<(), Error> {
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
                    .map_err(|error| match error {
                        Error::Cancelled => error,
                        _ => Error::InitFailedSendingCommand(command.as_string()),
                    })?;
                self.get_at_response()?
            };

            if self.record_requests {
                self.save_request(&command, &response);
            }

            let raw = response.raw_response.as_deref().unwrap_or_default();
            if command.get_at() == b"ATZ" {
                let identity =
                    reset_identification(raw).ok_or(Error::InvalidResetIdentification)?;
                self.elm_version = Some(identity.to_owned());
            } else if validate_selection_ack(raw).is_err() {
                return Err(Error::InitFailedNoOKReceived);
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
        if let Err(error) = self.read_console_input(&mut stdin.lock(), &mut stdout) {
            eprintln!("Console I/O failed: {error}");
        }
    }

    fn read_console_input(
        &mut self,
        input: &mut impl std::io::BufRead,
        output: &mut impl Write,
    ) -> std::io::Result<()> {
        loop {
            let mut line = String::new();
            output.write_all(b"\n> ")?;
            output.flush()?;
            if input.read_line(&mut line)? == 0 {
                break;
            }

            let message = line.replace(['\n', '\r'], "");
            if message == "exit" {
                break;
            }
            if message.bytes().all(|byte| byte.is_ascii_whitespace()) {
                continue;
            }

            if self.send_command(&mut Command::new_arb(&message)).is_err() {
                writeln!(output, "< error sending message {message}")?;
                continue;
            }

            if let Ok(response) = self.read_until(b'>') {
                if response.is_empty() {
                    continue;
                }

                let printable_raw = response.escape_default();
                writeln!(output, "< '{printable_raw}'")?;
            } else {
                writeln!(output, "< error receiving response for {message}")?;
            }
        }
        Ok(())
    }

    pub fn send_command(&mut self, req: &mut Command) -> Result<(), Error> {
        self.ensure_active()?;
        // Any subsequent command may change adapter addressing, vehicle state,
        // or transaction provenance. Do not reuse a prior capability snapshot.
        self.current_pid00 = None;
        let mut cmd = req.as_bytes();
        if cmd.iter().all(u8::is_ascii_whitespace) {
            return Err(Error::EmptyCommand);
        }

        self.transaction_started_at = None;
        // Replay has no physical transaction.
        if self.replay_requests {
            return Ok(());
        }

        let stop = self.shutdown.as_deref();
        let stream = match &mut self.connection {
            Some(stream) => stream,
            None => return Err(Error::NoConnection),
        };

        let start = Instant::now();
        let setup = (|| {
            check_cancelled(stop)?;
            stream
                .set_timeout(ADAPTER_IDLE_TIMEOUT)
                .map_err(map_serial_error)?;
            check_cancelled(stop)?;
            if start.elapsed() >= ADAPTER_REPLY_DEADLINE {
                return Err(Error::ReplyDeadlineExceeded);
            }
            stream
                .clear(serialport::ClearBuffer::All)
                .map_err(map_serial_error)?;
            check_cancelled(stop)?;
            if start.elapsed() >= ADAPTER_REPLY_DEADLINE {
                return Err(Error::ReplyDeadlineExceeded);
            }
            Ok(())
        })();
        if let Err(error) = setup {
            if matches!(
                &error,
                Error::NoConnection | Error::ReplyDeadlineExceeded | Error::Cancelled
            ) {
                self.disconnect();
            }
            return Err(error);
        }

        cmd.push(b'\r');
        let mut timeout = stream.timeout();
        let result = write_command_with_deadline(
            &cmd,
            || start.elapsed(),
            |bytes, remaining| {
                check_cancelled(stop)?;
                if timeout != remaining {
                    stream.set_timeout(remaining).map_err(map_serial_error)?;
                    timeout = remaining;
                }
                if start.elapsed() >= ADAPTER_REPLY_DEADLINE {
                    return Err(Error::ReplyDeadlineExceeded);
                }
                check_cancelled(stop)?;
                let result = stream
                    .write(bytes)
                    .map_err(|error| Error::AdapterReadWriteError(error.to_string()));
                check_cancelled(stop)?;
                result
            },
        );
        if let Err(error) = result {
            self.disconnect();
            return Err(error);
        }

        self.ensure_active()?;
        self.transaction_started_at = Some(start);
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
        self.ensure_active()?;
        let start = self
            .transaction_started_at
            .take()
            .unwrap_or_else(Instant::now);
        if self.replay_requests {
            return Ok(String::new());
        }

        let port = match &mut self.connection {
            Some(port) => port,
            None => return Err(Error::NoConnection),
        };

        // The buffer is cleared before sending a command, never after it.
        // A fast adapter may already have returned the entire reply.
        let response =
            match read_serial_prompt(port.as_mut(), until, start, self.shutdown.as_deref()) {
                Ok(response) => response,
                Err(error) => {
                    // Without a validated prompt boundary, the next reply cannot be
                    // attributed safely. Require an explicit reconnect; never retry.
                    self.disconnect();
                    return Err(error);
                }
            };

        self.ensure_active()?;
        if response.contains("UNABLE TO CONNECT") {
            // A complete prompt proves the adapter replied, not that the vehicle did.
            // Keep the synchronized serial transport available for explicit follow-up.
            Err(Error::VehicleProtocolUnavailable)
        } else {
            Ok(response)
        }
    }

    pub(crate) fn read_iso_tp_response(&mut self) -> Vec<String> {
        // Compatibility for the legacy DTC callers until #20 migrates them to
        // checked per-ECU diagnostic results. Do not use for new read paths.
        self.read_iso_tp_response_checked().unwrap_or_default()
    }

    fn read_iso_tp_response_checked(&mut self) -> Result<Vec<String>, Error> {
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
        let mut response = self.read_until(b'>')?;
        response = response.replace("SEARCHING...", "");
        if response.trim() == "NO DATA" {
            return Err(Error::NoData);
        }

        let ecu_names = OBD::extract_ecu_names(&response);
        OBD::strip_ecu_names(&mut response, ecu_names.as_slice());

        let stack_frames: Vec<&str> = response
            .split('\r')
            .filter(|l| !l.trim().is_empty())
            .collect();

        // Parse each stack frame

        for frame in stack_frames {
            let clean = frame.trim();
            let bytes: Vec<&str> = clean.split_whitespace().collect();
            if bytes.len() < 2 {
                continue;
            }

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
        Ok(payload)
    }

    /// Compatibility wrapper. Use get_vin_checked to distinguish diagnostic failures.
    pub fn get_vin(&mut self) -> Option<VIN> {
        self.get_vin_checked().ok()
    }

    /// Preserve transport errors and reject invalid VIN bytes without panicking.
    /// Full per-ECU ISO-TP reassembly validation is tracked separately.
    pub fn get_vin_checked(&mut self) -> Result<VIN, Error> {
        self.send_command(&mut Command::new_pid(b"0902"))?;
        let payload = self.read_iso_tp_response_checked()?;

        let mut vin = String::new();
        for byte in payload.iter().skip(1) {
            if byte.len() != 2 {
                return Err(Error::InvalidResponse);
            }
            let value = u8::from_str_radix(byte, 16).map_err(|_| Error::InvalidResponse)?;
            if !(value.is_ascii_digit()
                || (value.is_ascii_uppercase() && !matches!(value, b'I' | b'O' | b'Q')))
            {
                return Err(Error::InvalidResponse);
            }
            vin.push(char::from(value));
        }

        VIN::new(vin).map_err(|_| Error::InvalidResponse)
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
            self.get_at_response()?
        };

        if self.record_requests {
            self.save_request(&request, &response);
        }

        response.formatted_response.ok_or(Error::InvalidResponse)
    }

    /// Read the adapter's protocol configuration; this does not verify ECU communication.
    /// Demo recordings do not contain authoritative live adapter state.
    pub fn get_reported_protocol(&mut self) -> Result<ReportedProtocol, Error> {
        if self.replay_requests {
            return Err(Error::InvalidResponse);
        }
        let mut request = Command::new_at(b"AT DPN");
        self.send_command(&mut request)?;
        let response = self.get_at_response()?;
        parse_reported_protocol(response.raw_response.as_deref().unwrap_or_default())
            .map_err(|_| Error::InvalidResponse)
    }

    /// Read-only CAN probe, using the standard supported-PID request.
    /// A successful result correlates ECU response framing with the adapter report.
    /// The nominal bus speed is reported by the adapter, not measured independently.
    /// Legacy protocol layouts are not supported by this verification path.
    pub fn probe_can_protocol(&mut self) -> Result<ObdProtocol, Error> {
        self.probe_can_protocol_evidence()
            .map(|(protocol, _)| protocol)
    }

    /// Preserve every validated source identifier and its individual PID bitmap.
    /// The compatibility method above intentionally returns only the protocol.
    pub fn probe_can_protocol_evidence(&mut self) -> Result<(ObdProtocol, Vec<CanProbe>), Error> {
        if self.replay_requests {
            return Err(Error::InvalidResponse);
        }
        let selection = ProtocolSelection::try_from(self.protocol)
            .map_err(|_| Error::InvalidProtocol(self.protocol))?;
        if matches!(selection, ProtocolSelection::Manual(protocol) if protocol.can_parameters().is_none())
        {
            return Err(Error::InvalidResponse);
        }
        self.send_command(&mut Command::new_pid(b"0100"))?;
        let raw = self.read_until(b'>')?;
        let probes = parse_can_probes(&raw).map_err(|_| Error::InvalidResponse)?;
        let report = self.get_reported_protocol()?;
        let protocol =
            correlate_can_probes(selection, report, &probes).map_err(|_| Error::InvalidResponse)?;
        Ok((protocol, probes))
    }

    /// Explicit read-only legacy probe. Only manually selected legacy protocols
    /// are accepted here; automatic detection is not yet orchestrated.
    /// Timing and initialization method are adapter-reported, not measured.
    pub fn probe_legacy_protocol(&mut self) -> Result<(ObdProtocol, Vec<LegacyProbe>), Error> {
        if self.replay_requests {
            return Err(Error::InvalidResponse);
        }
        let selection = ProtocolSelection::try_from(self.protocol)
            .map_err(|_| Error::InvalidProtocol(self.protocol))?;
        let ProtocolSelection::Manual(protocol) = selection else {
            return Err(Error::InvalidResponse);
        };
        if protocol.can_parameters().is_some() {
            return Err(Error::InvalidResponse);
        }

        self.send_command(&mut Command::new_pid(b"0100"))?;
        let raw = self.read_until(b'>')?;
        // Validate all ECU frames before requesting adapter configuration.
        let expected = ReportedProtocol {
            automatic: false,
            protocol: Some(protocol),
        };
        confirm_legacy_probe(selection, expected, &raw).map_err(|_| Error::InvalidResponse)?;
        let report = self.get_reported_protocol()?;
        confirm_legacy_probe(selection, report, &raw).map_err(|_| Error::InvalidResponse)
    }

    /// Explicit automatic read-only probe. No fallback commands or retries.
    /// A returned protocol is correlated evidence, not measured bus timing.
    pub fn probe_automatic_protocol(&mut self) -> Result<ProtocolEvidence, Error> {
        if self.replay_requests || self.protocol != 0 {
            return Err(Error::InvalidResponse);
        }
        self.send_command(&mut Command::new_pid(b"0100"))?;
        let raw = self.read_until(b'>')?;
        if !has_supported_probe_reply(&raw) {
            return Err(Error::InvalidResponse);
        }
        let report = self.get_reported_protocol()?;
        confirm_automatic_probe(report, &raw).map_err(|_| Error::InvalidResponse)
    }

    /// Explicit read-only capability inventory from the already validated
    /// protocol probes. No higher-range queries, retries, or cached results.
    pub fn probe_pid00_inventory(&mut self) -> Result<Pid00Inventory, Error> {
        self.current_pid00 = None;
        let selection = ProtocolSelection::try_from(self.protocol)
            .map_err(|_| Error::InvalidProtocol(self.protocol))?;
        let evidence = match selection {
            ProtocolSelection::Automatic => self.probe_automatic_protocol()?,
            ProtocolSelection::Manual(protocol) if protocol.can_parameters().is_some() => {
                let (protocol, probes) = self.probe_can_protocol_evidence()?;
                ProtocolEvidence::Can(protocol, probes)
            }
            ProtocolSelection::Manual(_) => {
                let (protocol, probes) = self.probe_legacy_protocol()?;
                ProtocolEvidence::Legacy(protocol, probes)
            }
        };
        Ok(Pid00Inventory::from_probe(evidence))
    }

    /// Obtain initial capabilities and retain them only on this OBD instance.
    /// No extra commands. A failed refresh never preserves older evidence.
    pub fn refresh_current_pid00(&mut self) -> Result<&Pid00Inventory, Error> {
        self.current_pid00 = None;
        let inventory = self.probe_pid00_inventory()?;
        Ok(self.current_pid00.insert(inventory))
    }

    /// Borrow the last explicitly refreshed inventory while the connection
    /// remains live and no subsequent command has been attempted.
    /// This conservative checkpoint is not a durable session cache.
    pub fn current_pid00(&self) -> Option<&Pid00Inventory> {
        if self.is_connected() && !self.replay_requests {
            self.current_pid00.as_ref()
        } else {
            None
        }
    }

    /// Requested configuration, not an independently verified ECU protocol.
    pub fn get_protocol_number(&self) -> u8 {
        if self.is_connected() {
            self.protocol
        } else {
            0
        }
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

            match self.query_mode22_equation(&pid, &equation, &unit) {
                Ok(value) if value.unit != Unit::NoData => {
                    println!(
                        "successfully calculated pid {pid}. equation: {equation}. unit {unit}"
                    );
                    println!("description: {description}");
                    println!("calculated: {value}");
                }
                Ok(_) => {}
                Err(err) => {
                    println!(
                        "error trying to calculate pid {pid}. equation: {equation}. unit {unit}"
                    );
                    println!("description: {description}");
                    println!("error: {err}");
                }
            }

            sleep(Duration::from_millis(500));
        }
    }

    // Database formula rows may only request one read-only Mode 22 DID.
    // Canonicalize compact or space-separated hex without accepting control characters.
    fn query_mode22_equation(
        &mut self,
        pid: &str,
        equation: &str,
        unit: &str,
    ) -> Result<Scalar, Box<dyn std::error::Error>> {
        if pid.len() > 8 {
            return Err(Error::InvalidResponse.into());
        }
        let compact: String = pid.chars().filter(|&ch| ch != ' ').collect();
        if compact.len() != 6
            || !compact.starts_with("22")
            || !compact.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(Error::InvalidResponse.into());
        }
        let did_high = u8::from_str_radix(&compact[2..4], 16)?;
        let did_low = u8::from_str_radix(&compact[4..6], 16)?;
        let command = Command::new_arb(&format!("22{did_high:02X}{did_low:02X}"));
        let response = self.query(command);
        self.calculate_dynamic_equation_with_header(
            equation,
            unit,
            &response,
            Some([0x62, did_high, did_low]),
        )
    }

    pub fn calculate_dynamic_equation(
        &mut self,
        equation: &str,
        unit: &str,
        response: &Response,
    ) -> Result<Scalar, Box<dyn std::error::Error>> {
        self.calculate_dynamic_equation_with_header(equation, unit, response, None)
    }

    fn calculate_dynamic_equation_with_header(
        &mut self,
        equation: &str,
        unit: &str,
        response: &Response,
        expected_header: Option<[u8; 3]>,
    ) -> Result<Scalar, Box<dyn std::error::Error>> {
        use evalexpr::*;

        if *response.get_payload_size() == 0 {
            return Ok(Scalar::no_data());
        }

        let equation = equation.to_uppercase();

        let Some(payload) = response.get_payload() else {
            return Ok(Scalar::no_data());
        };
        let parse_byte = |token: &str| -> Result<u8, Error> {
            if token.len() != 2 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(Error::InvalidResponse);
            }
            u8::from_str_radix(token, 16).map_err(|_| Error::InvalidResponse)
        };
        let mut tokens = payload.split_ascii_whitespace().peekable();
        let service = parse_byte(tokens.next().ok_or(Error::InvalidResponse)?)?;
        if let Some(expected) = expected_header {
            // The legacy extractor cannot establish a unique reassembled reply
            // when multiple ECU lines were reported.
            if service != expected[0] || response.responding_ecus.len() > 1 {
                return Err(Error::InvalidResponse.into());
            }
            for byte in &expected[1..] {
                if parse_byte(tokens.next().ok_or(Error::InvalidResponse)?)? != *byte {
                    return Err(Error::InvalidResponse.into());
                }
            }
        } else {
            let identifier_bytes = match service {
                0x41 => 1,
                0x62 => 2,
                _ => return Err(Error::InvalidResponse.into()),
            };
            for _ in 0..identifier_bytes {
                parse_byte(tokens.next().ok_or(Error::InvalidResponse)?)?;
            }
        }
        if tokens.peek().is_none() {
            return Err(Error::InvalidResponse.into());
        }

        // Bind only actual bytes, once. Missing variables must not become zero.
        let mut context: HashMapContext<DefaultNumericTypes> = HashMapContext::new();
        for (index, token) in tokens.enumerate() {
            let byte = parse_byte(token)?;
            if let Some(variable) = ["A", "B", "C", "D", "E"].get(index) {
                context.set_value((*variable).into(), Value::from_float(f64::from(byte)))?;
            }
        }

        let value = eval_float_with_context(&equation, &context)? as f32;
        let scalar = Scalar::new(
            value,
            Unit::from_str(unit).unwrap_or(Unit::Unknown),
            Some(self.unit_preferences),
        );
        if !scalar.value.is_finite() {
            return Err(Error::InvalidResponse.into());
        }
        Ok(scalar)
    }
}

#[cfg(test)]
mod dynamic_equation_tests {
    use super::*;

    fn fixture(payload: &str) -> Response {
        Response {
            payload: Some(payload.into()),
            payload_size: payload.split_ascii_whitespace().count(),
            ..Default::default()
        }
    }

    #[test]
    fn dynamic_equation_preserves_valid_scaling_and_real_zero() {
        let mut obd = OBD::new();
        for (payload, equation, expected) in [
            ("62 F4 0D 00", "a * 1.0", 0.0),
            ("62 F4 0D 01 02", "(256.0 * A + B) / 2.0", 129.0),
            ("41 0C 1A F8", "(256.0 * A + B) / 4.0", 1726.0),
            ("62 F4 0D 01 02 03 04 05 06", "A + B + C + D + E", 15.0),
        ] {
            let result = obd
                .calculate_dynamic_equation(equation, "RPM", &fixture(payload))
                .unwrap();
            assert_eq!(result.unit, Unit::RPM);
            assert_eq!(result.value, expected);
        }
        let missing = obd
            .calculate_dynamic_equation("A * 1.0", "RPM", &Response::no_data())
            .unwrap();
        assert_eq!(missing.unit, Unit::NoData);
    }

    #[test]
    fn dynamic_equation_rejects_missing_bytes_and_malformed_payloads() {
        let mut obd = OBD::new();
        for (payload, equation) in [
            ("62 F4 0D 01", "B * 1.0"),
            ("62 F4 0D GG", "A * 1.0"),
            ("62 F4 0D +1", "A * 1.0"),
            ("62 F4 0D é", "A * 1.0"),
            ("62 F4", "A * 1.0"),
            ("62 F4 0D", "1.0"),
            ("62 GG 0D 01", "A * 1.0"),
            ("42 0C 01", "A * 1.0"),
            ("62 F4 0D 01 02 03 04 05 GG", "A * 1.0"),
        ] {
            assert!(
                obd.calculate_dynamic_equation(equation, "RPM", &fixture(payload))
                    .is_err(),
                "payload: {payload}; equation: {equation}"
            );
        }
    }

    #[test]
    fn mode22_formula_rejects_ambiguous_named_ecu_lines() {
        let mut obd = OBD::new();
        let mut response = fixture("62 F4 0D 01");
        response.responding_ecus = vec!["7E8".into(), "7E9".into()];
        assert!(obd
            .calculate_dynamic_equation_with_header(
                "A * 1.0",
                "RPM",
                &response,
                Some([0x62, 0xF4, 0x0D]),
            )
            .is_err());
    }

    #[test]
    fn dynamic_equation_rejects_nonfinite_results() {
        let mut obd = OBD::new();
        let response = fixture("62 F4 0D 01");
        for equation in [
            "A / 0.0",
            "A * 100000000000000000000.0 * 100000000000000000000.0",
        ] {
            assert!(obd
                .calculate_dynamic_equation(equation, "RPM", &response)
                .is_err());
        }
    }
}

#[cfg(test)]
mod serial_prompt_tests {
    use super::*;
    use std::io::{self, Cursor};

    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FixtureState {
        events: Vec<&'static str>,
        pending: VecDeque<u8>,
        written: Vec<u8>,
        reads: usize,
        timeout: Duration,
        fail_timeout: bool,
        fail_clear: bool,
        device_removed: bool,
        fail_write: bool,
        eof_when_empty: bool,
        scripted_replies: VecDeque<Vec<u8>>,
        cancel_on_read: Option<Arc<AtomicBool>>,
        cancel_on_write: Option<Arc<AtomicBool>>,
    }

    #[derive(Clone)]
    struct FixturePort {
        state: Arc<Mutex<FixtureState>>,
    }

    impl SerialPort for FixturePort {
        fn name(&self) -> Option<String> {
            Some("fixture".to_string())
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
            self.state.lock().unwrap().timeout
        }
        fn set_timeout(&mut self, timeout: Duration) -> serialport::Result<()> {
            let mut state = self.state.lock().unwrap();
            state.events.push("timeout");
            if state.fail_timeout {
                let kind = if state.device_removed {
                    serialport::ErrorKind::NoDevice
                } else {
                    serialport::ErrorKind::Unknown
                };
                return Err(serialport::Error::new(kind, "fixture setup failure"));
            }
            state.timeout = timeout;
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
            let mut state = self.state.lock().unwrap();
            state.events.push("clear");
            if state.fail_clear {
                let kind = if state.device_removed {
                    serialport::ErrorKind::NoDevice
                } else {
                    serialport::ErrorKind::Unknown
                };
                return Err(serialport::Error::new(kind, "fixture clear failure"));
            }
            state.pending.clear();
            Ok(())
        }
        fn try_clone(&self) -> serialport::Result<Box<dyn SerialPort>> {
            Ok(Box::new(self.clone()))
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

    impl Read for FixturePort {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let mut state = self.state.lock().unwrap();
            state.reads += 1;
            if let Some(flag) = &state.cancel_on_read {
                flag.store(true, Ordering::Release);
            }
            if buffer.is_empty() {
                return Ok(0);
            }
            if let Some(byte) = state.pending.pop_front() {
                buffer[0] = byte;
                Ok(1)
            } else if state.eof_when_empty {
                Ok(0)
            } else {
                Err(io::Error::new(io::ErrorKind::TimedOut, "fixture timeout"))
            }
        }
    }

    impl Write for FixturePort {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            let mut state = self.state.lock().unwrap();
            state.events.push("write");
            if state.fail_write {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "fixture write"));
            }
            state.written.extend_from_slice(buffer);
            if let Some(flag) = &state.cancel_on_write {
                flag.store(true, Ordering::Release);
            }
            // Simulate an adapter whose reply is already queued when write returns.
            let reply = state
                .scripted_replies
                .pop_front()
                .unwrap_or_else(|| b"ELM327 v1.5\r>".to_vec());
            state.pending.extend(reply);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn fixture_obd(state: FixtureState) -> (OBD, Arc<Mutex<FixtureState>>) {
        let state = Arc::new(Mutex::new(state));
        let mut obd = OBD::new();
        obd.connection = Some(Box::new(FixturePort {
            state: Arc::clone(&state),
        }));
        (obd, state)
    }

    fn initialization_replies(selection_reply: &[u8]) -> VecDeque<Vec<u8>> {
        VecDeque::from([
            b"ELM327 v1.5\r>".to_vec(),
            b"OK\r>".to_vec(),
            b"OK\r>".to_vec(),
            b"OK\r>".to_vec(),
            selection_reply.to_vec(),
        ])
    }

    #[test]
    fn cancellation_before_dispatch_prevents_any_serial_io() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.shutdown = Some(Arc::new(AtomicBool::new(true)));
        assert!(matches!(
            obd.send_command(&mut Command::new_pid(b"0100")),
            Err(Error::Cancelled)
        ));
        assert!(!obd.is_connected());
        assert!(state.lock().unwrap().events.is_empty());
    }

    #[test]
    fn cancellation_during_initialization_write_stops_followup_commands() {
        let stop = Arc::new(AtomicBool::new(false));
        let (mut obd, state) = fixture_obd(FixtureState {
            cancel_on_write: Some(Arc::clone(&stop)),
            ..Default::default()
        });
        obd.shutdown = Some(stop);
        assert!(matches!(
            obd.initialize_protocol(ProtocolSelection::try_from(6).unwrap(), 6),
            Err(Error::Cancelled)
        ));
        assert!(!obd.is_connected());
        let state = state.lock().unwrap();
        assert_eq!(state.written, b"ATZ\r");
        assert_eq!(state.reads, 0);
    }

    #[test]
    fn cancellation_during_read_discards_even_a_complete_prompt() {
        let stop = Arc::new(AtomicBool::new(false));
        let (mut obd, state) = fixture_obd(FixtureState {
            cancel_on_read: Some(Arc::clone(&stop)),
            scripted_replies: VecDeque::from([b">".to_vec()]),
            ..Default::default()
        });
        obd.shutdown = Some(stop);
        obd.send_command(&mut Command::new_pid(b"0100")).unwrap();
        assert!(matches!(obd.get_at_response(), Err(Error::Cancelled)));
        assert!(!obd.is_connected());
        assert_eq!(state.lock().unwrap().reads, 1);
    }

    #[test]
    fn every_protocol_selection_consumes_its_own_acknowledgement() {
        for id in 0..=9 {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: initialization_replies(b"OK\r>"),
                ..Default::default()
            });
            let selection = ProtocolSelection::try_from(id).unwrap();
            obd.initialize_protocol(selection, id).unwrap();
            assert_eq!(obd.get_protocol_number(), id);
            assert!(obd.is_connected());
            let state = state.lock().unwrap();
            let mut expected = b"ATZ\rATE0\rATL0\rATH1\r".to_vec();
            expected.extend_from_slice(selection.command());
            expected.push(b'\r');
            assert_eq!(state.written, expected);
            assert!(state.pending.is_empty());
        }
    }

    #[test]
    fn reset_identification_accepts_documented_compatible_banners() {
        for (raw, expected) in [
            ("ELM327 v1.5\r", "ELM327 v1.5"),
            ("\rATZ\r\nELM327 v1.3a\r\n", "ELM327 v1.3a"),
            ("\0\0\0\0\r\rELM327 v1.4b\r", "ELM327 v1.4b"),
            (
                "ELM327/ELM-USB v1.0 (c) SECONS Ltd.\r",
                "ELM327/ELM-USB v1.0 (c) SECONS Ltd.",
            ),
            ("STN2120\r", "STN2120"),
            ("STN1100 v1.2.3\r", "STN1100 v1.2.3"),
        ] {
            assert_eq!(reset_identification(raw), Some(expected));
        }
    }

    #[test]
    fn reset_identification_rejects_empty_errors_and_mixed_replies() {
        for raw in [
            "",
            "\r\n",
            "?",
            "ERROR",
            "NO DATA",
            "LV RESET",
            "OK",
            "ATZ",
            "ELM327 v",
            "ELM327 v1..5",
            "ELM327 v1.5 ERROR",
            "ERROR ELM327 v1.5",
            "ELM327 v1.5\rERROR",
            "ELM327 v1.5\rELM327 v1.5",
            "ATZ\rATZ\rELM327 v1.5",
            "STN2120 ERROR",
        ] {
            assert_eq!(reset_identification(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn invalid_reset_stops_initialization_before_echo_or_protocol_selection() {
        for reply in [
            b">".as_slice(),
            b"?\r>",
            b"LV RESET\r>",
            b"ELM327 v1.5\rERROR\r>",
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([reply.to_vec(), b"OK\r>".to_vec()]),
                ..Default::default()
            });
            assert!(matches!(
                obd.initialize_protocol(ProtocolSelection::try_from(6).unwrap(), 6),
                Err(Error::InvalidResetIdentification)
            ));
            assert!(!obd.is_connected());
            assert!(obd.elm_version.is_none());
            assert_eq!(state.lock().unwrap().written, b"ATZ\r");
        }
    }

    #[test]
    fn direct_reinitialization_failure_discards_old_session_metadata() {
        let mut replies = initialization_replies(b"OK\r>");
        replies.push_back(b"ELM327 v2.3\r>".to_vec());
        replies.push_back(b"?\r>".to_vec());
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: replies,
            ..Default::default()
        });
        obd.initialize_protocol(ProtocolSelection::try_from(7).unwrap(), 7)
            .unwrap();
        obd.query_freeze_frame(true);
        assert!(matches!(obd.init(), Err(Error::InitFailedNoOKReceived)));
        assert!(!obd.is_connected());
        assert_eq!(obd.protocol, 0);
        assert!(obd.elm_version.is_none());
        assert!(!obd.freeze_frame_query);
        assert!(state.lock().unwrap().written.ends_with(b"ATZ\rATE0\r"));
    }

    #[test]
    fn rejected_protocol_configuration_disconnects() {
        for reply in [b"?\r>".as_slice(), b"NOT OK\r>", b"OK\rERROR\r>"] {
            let (mut obd, _) = fixture_obd(FixtureState {
                scripted_replies: initialization_replies(reply),
                ..Default::default()
            });
            assert!(matches!(
                obd.initialize_protocol(ProtocolSelection::try_from(6).unwrap(), 6),
                Err(Error::InitFailedNoOKReceived)
            ));
            assert!(!obd.is_connected());
            assert_eq!(obd.get_protocol_number(), 0);
        }
    }

    #[test]
    fn failed_initialization_does_not_send_protocol_selection() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"ELM327 v1.5\r>".to_vec(), b"?\r>".to_vec()]),
            ..Default::default()
        });
        assert!(obd
            .initialize_protocol(ProtocolSelection::try_from(6).unwrap(), 6)
            .is_err());
        assert!(!obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"ATZ\rATE0\r");
    }

    #[test]
    fn misleading_initialization_acknowledgements_stop_before_selection() {
        for reply in [b"NOT OK\r>".as_slice(), b"OK\rERROR\r>"] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([b"ELM327 v1.5\r>".to_vec(), reply.to_vec()]),
                ..Default::default()
            });
            assert!(matches!(
                obd.initialize_protocol(ProtocolSelection::try_from(6).unwrap(), 6),
                Err(Error::InitFailedNoOKReceived)
            ));
            assert!(!obd.is_connected());
            assert_eq!(state.lock().unwrap().written, b"ATZ\rATE0\r");
        }
    }

    #[test]
    fn disconnect_clears_previous_protocol_configuration() {
        let (mut obd, _) = fixture_obd(FixtureState {
            scripted_replies: initialization_replies(b"OK\r>"),
            ..Default::default()
        });
        obd.initialize_protocol(ProtocolSelection::try_from(7).unwrap(), 7)
            .unwrap();
        obd.query_freeze_frame(true);
        obd.disconnect();
        assert_eq!(obd.get_protocol_number(), 0);
        assert!(obd.elm_version.is_none());
        assert!(!obd.freeze_frame_query);
    }

    #[test]
    fn transport_failures_clear_session_metadata() {
        for failure in ["setup", "write", "read"] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: initialization_replies(b"OK\r>"),
                ..Default::default()
            });
            obd.initialize_protocol(ProtocolSelection::try_from(7).unwrap(), 7)
                .unwrap();
            obd.query_freeze_frame(true);
            assert_eq!(obd.protocol, 7);
            assert!(obd.elm_version.is_some());
            assert!(obd.freeze_frame_query);

            match failure {
                "setup" => {
                    {
                        let mut state = state.lock().unwrap();
                        state.fail_clear = true;
                        state.device_removed = true;
                    }
                    assert!(matches!(
                        obd.send_command(&mut Command::new_at(b"ATI")),
                        Err(Error::NoConnection)
                    ));
                }
                "write" => {
                    state.lock().unwrap().fail_write = true;
                    assert!(matches!(
                        obd.send_command(&mut Command::new_at(b"ATI")),
                        Err(Error::AdapterReadWriteError(_))
                    ));
                }
                "read" => {
                    obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
                    state.lock().unwrap().pending = VecDeque::from(*b"ELM");
                    assert!(matches!(
                        obd.get_at_response(),
                        Err(Error::ReplyIdleTimeout)
                    ));
                }
                _ => unreachable!(),
            }

            assert!(!obd.is_connected(), "{failure}");
            assert_eq!(obd.protocol, 0, "{failure}");
            assert!(obd.elm_version.is_none(), "{failure}");
            assert!(!obd.freeze_frame_query, "{failure}");
        }
    }

    #[test]
    fn reported_protocol_is_read_without_changing_requested_selection() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"A7\r>".to_vec()]),
            ..Default::default()
        });
        let report = obd.get_reported_protocol().unwrap();
        assert!(report.automatic);
        assert_eq!(report.protocol.map(|protocol| protocol as u8), Some(7));
        assert_eq!(obd.get_protocol_number(), 0);
        assert_eq!(state.lock().unwrap().written, b"AT DPN\r");
    }

    #[test]
    fn can_probe_requires_positive_ecu_response_before_reading_adapter_report() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"SEARCHING...\r18DAF110 06 41 00 00 00 00 00\r>".to_vec(),
                b"A9\r>".to_vec(),
            ]),
            ..Default::default()
        });
        assert_eq!(obd.probe_can_protocol().unwrap(), ObdProtocol::Can29At250);
        assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
        assert_eq!(obd.get_protocol_number(), 0);
    }

    #[test]
    fn unsuccessful_can_probe_does_not_query_adapter_report() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"NO DATA\r>".to_vec()]),
            ..Default::default()
        });
        assert!(matches!(
            obd.probe_can_protocol(),
            Err(Error::InvalidResponse)
        ));
        assert_eq!(state.lock().unwrap().written, b"0100\r");
    }

    #[test]
    fn manual_legacy_selection_does_not_start_can_probe() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.protocol = 3;
        assert!(matches!(
            obd.probe_can_protocol(),
            Err(Error::InvalidResponse)
        ));
        assert!(state.lock().unwrap().written.is_empty());
    }

    #[test]
    fn can_probe_rejects_manual_protocol_mismatch() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 00 FF FF FF FF\r>".to_vec(),
                b"8\r>".to_vec(),
            ]),
            ..Default::default()
        });
        obd.protocol = 6;
        assert!(matches!(
            obd.probe_can_protocol(),
            Err(Error::InvalidResponse)
        ));
        assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
        assert_eq!(obd.get_protocol_number(), 6);
    }

    #[test]
    fn manual_can_probe_retains_each_ecu_bitmap_in_all_four_protocols() {
        for id in 6..=9 {
            let (reply, first, second) = if id == 6 || id == 8 {
                (
                    "7E8 06 41 00 00 00 00 00\r7E9 06 41 00 FF 01 02 03",
                    0x7E8,
                    0x7E9,
                )
            } else {
                (
                    "18DAF110 06 41 00 00 00 00 00\r18 DA F1 11 06 41 00 FF 01 02 03",
                    0x18DAF110,
                    0x18DAF111,
                )
            };
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    format!("{reply}\r>").into_bytes(),
                    format!("{id}\r>").into_bytes(),
                ]),
                ..Default::default()
            });
            obd.protocol = id;
            let (protocol, probes) = obd.probe_can_protocol_evidence().unwrap();
            let expected = ObdProtocol::try_from(id).unwrap();
            let width = expected.can_parameters().unwrap().0;
            assert_eq!(protocol, expected);
            assert_eq!(
                probes,
                vec![
                    CanProbe {
                        identifier: first,
                        identifier_width: width,
                        bitmap: [0; 4],
                    },
                    CanProbe {
                        identifier: second,
                        identifier_width: width,
                        bitmap: [255, 1, 2, 3],
                    },
                ]
            );
            assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
            assert_eq!(obd.get_protocol_number(), id);
        }
    }

    #[test]
    fn manual_can_probe_rejects_duplicate_sources_before_adapter_report() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 00 FF FF FF FF\r7E8 06 41 00 00 00 00 00\r>".to_vec(),
            ]),
            ..Default::default()
        });
        obd.protocol = 6;
        assert!(matches!(
            obd.probe_can_protocol_evidence(),
            Err(Error::InvalidResponse)
        ));
        assert_eq!(state.lock().unwrap().written, b"0100\r");
    }

    #[test]
    fn manual_legacy_probe_checks_all_five_protocols_through_serial_fixture() {
        for (id, reply) in [
            (1, "41 6B 10 41 00 00 00 00 00 9C"),
            (2, "48 6B 10 41 00 00 00 00 00 F6"),
            (3, "48 6B 10 41 00 00 00 00 00 04"),
            (4, "86 F1 11 41 00 FF FF FF FF C5"),
            (5, "86 F1 11 41 00 FF FF FF FF C5"),
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    format!("{reply}\r>").into_bytes(),
                    format!("{id}\r>").into_bytes(),
                ]),
                ..Default::default()
            });
            obd.protocol = id;
            let (protocol, probes) = obd.probe_legacy_protocol().unwrap();
            assert_eq!(protocol, ObdProtocol::try_from(id).unwrap());
            assert_eq!(probes.len(), 1);
            assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
            assert_eq!(obd.get_protocol_number(), id);
        }
    }

    #[test]
    fn invalid_legacy_frames_do_not_trigger_adapter_report() {
        for reply in [
            b"NO DATA\r>".as_slice(),
            b"48 6B 10 41 00 00 00 00 00 05\r>",
            b"48 6B 10 41 00 00 00 00 00 04\rNO DATA\r>",
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([reply.to_vec()]),
                ..Default::default()
            });
            obd.protocol = 3;
            assert!(matches!(
                obd.probe_legacy_protocol(),
                Err(Error::InvalidResponse)
            ));
            assert_eq!(state.lock().unwrap().written, b"0100\r");
        }
    }

    #[test]
    fn legacy_probe_rejects_report_mismatch_and_preserves_requested_selection() {
        for report in [b"2\r>".as_slice(), b"A3\r>", b"6\r>"] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    b"48 6B 10 41 00 00 00 00 00 04\r>".to_vec(),
                    report.to_vec(),
                ]),
                ..Default::default()
            });
            obd.protocol = 3;
            assert!(matches!(
                obd.probe_legacy_protocol(),
                Err(Error::InvalidResponse)
            ));
            assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
            assert_eq!(obd.get_protocol_number(), 3);
        }
    }

    #[test]
    fn legacy_probe_does_not_dispatch_in_automatic_can_or_replay_mode() {
        for id in [0, 6, 7, 8, 9] {
            let (mut obd, state) = fixture_obd(FixtureState::default());
            obd.protocol = id;
            assert!(matches!(
                obd.probe_legacy_protocol(),
                Err(Error::InvalidResponse)
            ));
            assert!(state.lock().unwrap().written.is_empty());
        }
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.protocol = 3;
        obd.replay_requests = true;
        assert!(matches!(
            obd.probe_legacy_protocol(),
            Err(Error::InvalidResponse)
        ));
        assert!(state.lock().unwrap().written.is_empty());
    }

    #[test]
    fn automatic_probe_correlates_all_nine_protocols_in_serial_fixture() {
        for (id, reply) in [
            (1, "41 6B 10 41 00 00 00 00 00 9C"),
            (2, "48 6B 10 41 00 00 00 00 00 F6"),
            (3, "48 6B 10 41 00 00 00 00 00 04"),
            (4, "86 F1 11 41 00 FF FF FF FF C5"),
            (5, "86 F1 11 41 00 FF FF FF FF C5"),
            (6, "7E8 06 41 00 FF FF FF FF"),
            (7, "18DAF110 06 41 00 FF FF FF FF"),
            (8, "7E8 06 41 00 FF FF FF FF"),
            (9, "18 DA F1 10 06 41 00 FF FF FF FF"),
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    format!("{reply}\r>").into_bytes(),
                    format!("A{id}\r>").into_bytes(),
                ]),
                ..Default::default()
            });
            let expected = ObdProtocol::try_from(id).unwrap();
            match obd.probe_automatic_protocol().unwrap() {
                ProtocolEvidence::Can(protocol, probes) => {
                    assert_eq!(protocol, expected);
                    assert!(id >= 6);
                    assert_eq!(probes.len(), 1);
                    assert_eq!(probes[0].bitmap, [255; 4]);
                    assert_eq!(
                        probes[0].identifier_width,
                        expected.can_parameters().unwrap().0
                    );
                }
                ProtocolEvidence::Legacy(protocol, probes) => {
                    assert_eq!(protocol, expected);
                    assert!(id <= 5);
                    assert_eq!(probes.len(), 1);
                }
            }
            assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
            assert_eq!(obd.get_protocol_number(), 0);
        }
    }

    #[test]
    fn automatic_probe_rejects_invalid_or_mixed_reply_before_adapter_report() {
        for reply in [
            b"NO DATA\r>".as_slice(),
            b"48 6B 10 41 00 00 00 00 00 05\r>",
            b"7E8 06 41 00 FF FF FF FF\r48 6B 10 41 00 00 00 00 00 04\r>",
            b"7E8 06 41 00 FF FF FF FF\r7E8 06 41 00 00 00 00 00\r>",
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([reply.to_vec()]),
                ..Default::default()
            });
            assert!(matches!(
                obd.probe_automatic_protocol(),
                Err(Error::InvalidResponse)
            ));
            assert_eq!(state.lock().unwrap().written, b"0100\r");
        }
    }

    #[test]
    fn automatic_probe_rejects_inconsistent_or_manual_report() {
        for report in [b"A0\r>".as_slice(), b"A2\r>", b"A6\r>", b"3\r>"] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    b"48 6B 10 41 00 00 00 00 00 04\r>".to_vec(),
                    report.to_vec(),
                ]),
                ..Default::default()
            });
            assert!(matches!(
                obd.probe_automatic_protocol(),
                Err(Error::InvalidResponse)
            ));
            assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
        }
    }

    #[test]
    fn automatic_probe_does_not_dispatch_in_manual_or_replay_mode() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.protocol = 3;
        assert!(obd.probe_automatic_protocol().is_err());
        obd.protocol = 0;
        obd.replay_requests = true;
        assert!(obd.probe_automatic_protocol().is_err());
        assert!(state.lock().unwrap().written.is_empty());
    }

    #[test]
    fn pid00_inventory_uses_existing_probe_for_auto_can_and_legacy() {
        use crate::pid_support::{EcuSource, PidSupport};
        for (selection, report, frame, source) in [
            (0, "A6", "7E8 06 41 00 80 00 00 01", EcuSource::Can11(0x7E8)),
            (8, "8", "7E8 06 41 00 80 00 00 01", EcuSource::Can11(0x7E8)),
            (
                3,
                "3",
                "48 6B 10 41 00 80 00 00 01 85",
                EcuSource::Legacy(0x10),
            ),
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    format!("{frame}\r>").into_bytes(),
                    format!("{report}\r>").into_bytes(),
                ]),
                ..Default::default()
            });
            obd.protocol = selection;
            let inventory = obd.probe_pid00_inventory().unwrap();
            assert_eq!(inventory.ecus().len(), 1);
            let ecu = &inventory.ecus()[0];
            assert_eq!(ecu.source(), source);
            assert_eq!(ecu.support(1), PidSupport::ReportedSupported);
            assert_eq!(ecu.support(2), PidSupport::ReportedUnsupported);
            assert_eq!(ecu.support(0x21), PidSupport::Unknown);
            assert!(ecu.reports_next_bitmap());
            assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
        }
    }

    #[test]
    fn pid00_inventory_does_not_return_evidence_for_replay_or_invalid_reply() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"NO DATA\r>".to_vec()]),
            ..Default::default()
        });
        obd.replay_requests = true;
        assert!(obd.probe_pid00_inventory().is_err());
        assert!(state.lock().unwrap().written.is_empty());
        obd.replay_requests = false;
        assert!(obd.probe_pid00_inventory().is_err());
        assert_eq!(state.lock().unwrap().written, b"0100\r");
    }

    #[test]
    fn collection_uses_real_serial_boundary_for_can_and_legacy() {
        use crate::pid_support::{EcuSource, PidSupport};

        for (initial, report, continuation, source) in [
            (
                "7E8 06 41 00 00 00 00 01\r>",
                "A6\r>",
                "7E8 06 41 20 80 00 00 00\r>",
                EcuSource::Can11(0x7E8),
            ),
            (
                "48 6B 10 41 00 00 00 00 01 05\r>",
                "A3\r>",
                "48 6B 10 41 20 80 00 00 00 A4\r>",
                EcuSource::Legacy(0x10),
            ),
        ] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([
                    initial.as_bytes().to_vec(),
                    report.as_bytes().to_vec(),
                    continuation.as_bytes().to_vec(),
                    report.as_bytes().to_vec(),
                ]),
                ..Default::default()
            });
            let inventory = obd.collect_pid_inventory().unwrap();
            assert_eq!(
                inventory.support(source, 0x21),
                PidSupport::ReportedSupported
            );
            assert_eq!(inventory.next_base(), None);
            assert_eq!(
                state.lock().unwrap().written,
                b"0100\rAT DPN\r0120\rAT DPN\r"
            );
        }
    }

    #[test]
    fn collection_rejects_changed_final_adapter_protocol() {
        use crate::pid_collection::CollectionError;

        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 00 00 00 00 01\r>".to_vec(),
                b"A6\r>".to_vec(),
                b"7E8 06 41 20 80 00 00 00\r>".to_vec(),
                b"A8\r>".to_vec(),
            ]),
            ..Default::default()
        });
        assert!(matches!(
            obd.collect_pid_inventory(),
            Err(CollectionError::ProtocolChanged)
        ));
        assert_eq!(
            state.lock().unwrap().written,
            b"0100\rAT DPN\r0120\rAT DPN\r"
        );
    }

    #[test]
    fn collection_stops_after_invalid_serial_continuation() {
        use crate::pid_collection::CollectionError;
        use crate::pid_support::PidRangeError;

        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 00 00 00 00 01\r>".to_vec(),
                b"A6\r>".to_vec(),
                b"7E9 06 41 20 80 00 00 01\r>".to_vec(),
            ]),
            ..Default::default()
        });
        assert!(matches!(
            obd.collect_pid_inventory(),
            Err(CollectionError::InvalidRange {
                base: 0x20,
                error: PidRangeError::UnexpectedSource,
            })
        ));
        assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r0120\r");
    }

    fn pid00_checkpoint_fixture() -> (OBD, Arc<Mutex<FixtureState>>) {
        fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 00 80 00 00 00\r>".to_vec(),
                b"A6\r>".to_vec(),
            ]),
            ..Default::default()
        })
    }

    #[test]
    fn pid00_checkpoint_is_owned_by_one_connection() {
        use crate::pid_support::PidSupport;

        let (mut obd, state) = pid00_checkpoint_fixture();
        let (other, _) = pid00_checkpoint_fixture();
        assert!(obd.current_pid00().is_none());
        let inventory = obd.refresh_current_pid00().unwrap();
        assert_eq!(
            inventory.ecus()[0].support(1),
            PidSupport::ReportedSupported
        );
        assert!(obd.current_pid00().is_some());
        assert!(other.current_pid00().is_none());
        assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r");
        obd.disconnect();
        assert!(obd.current_pid00().is_none());
        obd.connect("DEMO MODE", 0, 0).unwrap();
        assert!(obd.current_pid00().is_none());
    }

    #[test]
    fn pid00_checkpoint_is_invalidated_before_the_next_command() {
        let (mut obd, state) = pid00_checkpoint_fixture();
        obd.refresh_current_pid00().unwrap();
        state
            .lock()
            .unwrap()
            .scripted_replies
            .push_back(b"OK\r>".to_vec());
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        assert!(obd.current_pid00().is_none());
        assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\rATI\r");
    }

    #[test]
    fn failed_pid00_refresh_does_not_preserve_previous_capabilities() {
        let (mut obd, state) = pid00_checkpoint_fixture();
        obd.refresh_current_pid00().unwrap();
        state
            .lock()
            .unwrap()
            .scripted_replies
            .push_back(b"NO DATA\r>".to_vec());
        assert!(obd.refresh_current_pid00().is_err());
        assert!(obd.current_pid00().is_none());
        assert_eq!(state.lock().unwrap().written, b"0100\rAT DPN\r0100\r");
    }

    #[test]
    fn empty_commands_do_not_touch_transport_or_replay() {
        let (mut obd, state) = fixture_obd(FixtureState {
            pending: VecDeque::from(*b"X"),
            ..Default::default()
        });
        for replay in [false, true] {
            obd.replay_requests = replay;
            for mut command in [
                Command::default(),
                Command::new_arb(""),
                Command::new_arb(" \t\r\n"),
            ] {
                assert!(matches!(
                    obd.send_command(&mut command),
                    Err(Error::EmptyCommand)
                ));
            }
        }
        obd.replay_requests = false;
        assert!(obd.is_connected());
        {
            let state = state.lock().unwrap();
            assert!(state.events.is_empty());
            assert!(state.written.is_empty());
            assert_eq!(state.reads, 0);
            assert_eq!(state.pending, VecDeque::from(*b"X"));
        }
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        assert!(obd.get_at_response().is_ok());
        assert_eq!(state.lock().unwrap().written, b"ATI\r");
    }

    #[test]
    fn console_blank_lines_and_eof_do_not_touch_transport() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        let mut output = Vec::new();
        obd.read_console_input(&mut Cursor::new(b"\n \t\r\n"), &mut output)
            .unwrap();
        assert!(obd.is_connected());
        let state = state.lock().unwrap();
        assert!(state.events.is_empty());
        assert!(state.written.is_empty());
        assert_eq!(state.reads, 0);
    }

    #[test]
    fn console_reads_only_the_valid_command_between_blank_lines() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        let mut output = Vec::new();
        obd.read_console_input(&mut Cursor::new(b"\nATI\r\n\n"), &mut output)
            .unwrap();
        assert!(obd.is_connected());
        let state = state.lock().unwrap();
        assert_eq!(state.written, b"ATI\r");
        assert_eq!(state.events, ["timeout", "clear", "write"]);
        assert_eq!(state.reads, b"ELM327 v1.5\r>".len());
    }

    #[test]
    fn console_input_error_terminates_without_adapter_io() {
        struct BrokenInput;
        impl Read for BrokenInput {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "fixture stdin"))
            }
        }
        let (mut obd, state) = fixture_obd(FixtureState::default());
        let mut input = io::BufReader::new(BrokenInput);
        let mut output = Vec::new();
        let error = obd.read_console_input(&mut input, &mut output).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
        assert!(obd.is_connected());
        let state = state.lock().unwrap();
        assert!(state.events.is_empty());
        assert!(state.written.is_empty());
        assert_eq!(state.reads, 0);
    }

    #[test]
    fn transaction_keeps_reply_queued_during_write() {
        let (mut obd, state) = fixture_obd(FixtureState {
            pending: VecDeque::from(*b"X"),
            ..Default::default()
        });

        obd.send_command(&mut Command::new_at(b"ATI"))
            .expect("send succeeds");
        let reply = obd.get_at_response().expect("receive succeeds");

        assert_eq!(reply.raw_response().as_deref(), Some("ELM327 v1.5\r"));
        let state = state.lock().unwrap();
        assert_eq!(state.written, b"ATI\r");
        assert_eq!(state.events, ["timeout", "clear", "write"]);
        assert!(state.pending.is_empty());
    }

    #[test]
    fn timeout_setup_failure_prevents_write() {
        let (mut obd, state) = fixture_obd(FixtureState {
            fail_timeout: true,
            ..Default::default()
        });

        assert!(matches!(
            obd.send_command(&mut Command::new_at(b"ATI")),
            Err(Error::AdapterReadWriteError(_))
        ));
        let state = state.lock().unwrap();
        assert_eq!(state.events, ["timeout"]);
        assert!(state.written.is_empty());
        assert!(obd.is_connected());
    }

    #[test]
    fn clear_failure_prevents_write() {
        let (mut obd, state) = fixture_obd(FixtureState {
            fail_clear: true,
            ..Default::default()
        });

        assert!(matches!(
            obd.send_command(&mut Command::new_at(b"ATI")),
            Err(Error::AdapterReadWriteError(_))
        ));
        let state = state.lock().unwrap();
        assert_eq!(state.events, ["timeout", "clear"]);
        assert!(state.written.is_empty());
        assert!(obd.is_connected());
    }

    #[test]
    fn device_removed_during_setup_invalidates_connection() {
        for fail_timeout in [true, false] {
            let (mut obd, state) = fixture_obd(FixtureState {
                fail_timeout,
                fail_clear: !fail_timeout,
                device_removed: true,
                ..Default::default()
            });

            assert!(matches!(
                obd.send_command(&mut Command::new_at(b"ATI")),
                Err(Error::NoConnection)
            ));
            assert!(!obd.is_connected());
            assert!(matches!(
                obd.send_command(&mut Command::new_at(b"ATI")),
                Err(Error::NoConnection)
            ));
            let state = state.lock().unwrap();
            let expected: &[&str] = if fail_timeout {
                &["timeout"]
            } else {
                &["timeout", "clear"]
            };
            assert_eq!(state.events.as_slice(), expected);
            assert!(state.written.is_empty());
        }
    }

    #[test]
    fn failed_write_is_not_success_and_disconnects() {
        let (mut obd, state) = fixture_obd(FixtureState {
            fail_write: true,
            ..Default::default()
        });

        assert!(matches!(
            obd.send_command(&mut Command::new_at(b"ATI")),
            Err(Error::AdapterReadWriteError(_))
        ));
        assert!(!obd.is_connected());
        assert!(matches!(
            obd.send_command(&mut Command::new_at(b"ATI")),
            Err(Error::NoConnection)
        ));
        let state = state.lock().unwrap();
        assert_eq!(state.events, ["timeout", "clear", "write"]);
        assert!(state.written.is_empty());
    }

    #[test]
    fn partial_writes_share_the_original_deadline() {
        use std::cell::Cell;
        let elapsed = Cell::new(ADAPTER_REPLY_DEADLINE - Duration::from_millis(1200));
        let calls = Cell::new(0);
        let result = write_command_with_deadline(
            b"ATI\r",
            || elapsed.get(),
            |bytes, timeout| {
                calls.set(calls.get() + 1);
                match calls.get() {
                    1 => {
                        assert_eq!(bytes, b"ATI\r");
                        assert_eq!(timeout, ADAPTER_IDLE_TIMEOUT);
                        elapsed.set(elapsed.get() + Duration::from_millis(1000));
                        Ok(2)
                    }
                    2 => {
                        assert_eq!(bytes, b"I\r");
                        assert_eq!(timeout, Duration::from_millis(200));
                        elapsed.set(ADAPTER_REPLY_DEADLINE);
                        Ok(bytes.len())
                    }
                    _ => panic!("unexpected extra write"),
                }
            },
        );
        assert!(matches!(result, Err(Error::ReplyDeadlineExceeded)));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn zero_write_progress_is_an_error_and_is_not_retried() {
        let mut writes = 0;
        let result = write_command_with_deadline(
            b"ATI\r",
            || Duration::ZERO,
            |_, _| {
                writes += 1;
                Ok(0)
            },
        );
        assert!(matches!(result, Err(Error::AdapterReadWriteError(_))));
        assert_eq!(writes, 1);
    }

    #[test]
    fn read_after_transaction_expiration_never_touches_queued_reply() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        assert!(obd.transaction_started_at.is_some());
        obd.transaction_started_at =
            Some(Instant::now().checked_sub(ADAPTER_REPLY_DEADLINE).unwrap());
        let reads_before = state.lock().unwrap().reads;
        assert!(matches!(
            obd.get_at_response(),
            Err(Error::ReplyDeadlineExceeded)
        ));
        assert!(!obd.is_connected());
        assert!(obd.transaction_started_at.is_none());
        assert_eq!(state.lock().unwrap().reads, reads_before);
        assert_eq!(state.lock().unwrap().written, b"ATI\r");
    }

    #[test]
    fn partial_reply_timeout_invalidates_connection_and_blocks_next_write() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        state.lock().unwrap().pending = VecDeque::from(*b"ELM");
        assert!(matches!(
            obd.get_at_response(),
            Err(Error::ReplyIdleTimeout)
        ));
        assert!(!obd.is_connected());

        // Simulate the late remainder arriving after the failed transaction.
        state.lock().unwrap().pending.extend(b"327\r>");
        assert!(matches!(
            obd.send_command(&mut Command::new_at(b"ATI")),
            Err(Error::NoConnection)
        ));
        let state = state.lock().unwrap();
        assert_eq!(state.written, b"ATI\r");
        assert_eq!(state.events, ["timeout", "clear", "write"]);
    }

    #[test]
    fn premature_eof_invalidates_connection() {
        let (mut obd, state) = fixture_obd(FixtureState {
            eof_when_empty: true,
            ..Default::default()
        });
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        state.lock().unwrap().pending = VecDeque::from(*b"ELM");
        assert!(matches!(obd.get_at_response(), Err(Error::InvalidResponse)));
        assert!(!obd.is_connected());
    }

    #[test]
    fn malformed_byte_before_prompt_invalidates_connection() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        state.lock().unwrap().pending = VecDeque::from([b'E', 0xff, b'>']);
        assert!(matches!(obd.get_at_response(), Err(Error::InvalidResponse)));
        assert!(!obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"ATI\r");
    }

    #[test]
    fn vehicle_protocol_unavailable_is_not_a_serial_disconnect() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"SEARCHING...\rUNABLE TO CONNECT\r>".to_vec(),
                b"ELM327 v1.5\r>".to_vec(),
            ]),
            ..Default::default()
        });
        obd.send_command(&mut Command::new_pid(b"0100")).unwrap();
        assert!(matches!(
            obd.get_pid_response(),
            Err(Error::VehicleProtocolUnavailable)
        ));
        assert!(obd.is_connected());
        {
            let state = state.lock().unwrap();
            assert_eq!(state.written, b"0100\r");
            assert!(state.pending.is_empty());
        }
        // Only an explicit, subsequent adapter request is performed.
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        assert_eq!(
            obd.get_at_response().unwrap().formatted_response.as_deref(),
            Some("ELM327 v1.5")
        );
        assert!(obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"0100\rATI\r");
    }

    #[test]
    fn mode22_formula_correlates_requested_did_and_rejects_mismatch() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 04 62 F4 0D 01\r>".to_vec(),
                b"7E8 04 62 F4 0E 02\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let value = obd
            .query_mode22_equation("22 f4 0d", "A * 1.0", "RPM")
            .unwrap();
        assert_eq!(value.unit, Unit::RPM);
        assert_eq!(value.value, 1.0);
        assert!(obd
            .query_mode22_equation("22F40D", "A * 1.0", "RPM")
            .is_err());
        assert_eq!(state.lock().unwrap().written, b"22F40D\r22F40D\r");
    }

    #[test]
    fn invalid_mode22_formula_request_never_reaches_transport() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        for pid in ["04", "22F4", "22GG0D", "22F40D\r", "22F40D00", "2EF40D"] {
            assert!(obd.query_mode22_equation(pid, "A * 1.0", "RPM").is_err());
        }
        let state = state.lock().unwrap();
        assert!(state.events.is_empty());
        assert!(state.written.is_empty());
    }

    #[test]
    fn unverified_oil_sensor_channels_do_not_consume_coolant_replies() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 05 41 67 03 78 82\r>".to_vec(),
                b"7E8 03 41 5C 8C\r>".to_vec(),
                b"NO DATA\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let (oil_a, oil_b) = obd.engine_oil_temp_sensors();
        assert_eq!(oil_a.unit, Unit::NoData);
        assert_eq!(oil_b.unit, Unit::NoData);
        {
            let state = state.lock().unwrap();
            assert!(state.events.is_empty());
            assert!(state.written.is_empty());
            assert_eq!(state.scripted_replies.len(), 3);
        }

        let (coolant_a, coolant_b) = obd.coolant_temp_sensors();
        assert_eq!(coolant_a.unit, Unit::Celsius);
        assert_eq!(coolant_a.value, 80.0);
        assert_eq!(coolant_b.unit, Unit::Celsius);
        assert_eq!(coolant_b.value, 90.0);
        let oil = obd.engine_oil_temp(crate::Service::Mode01);
        assert_eq!(oil.unit, Unit::Celsius);
        assert_eq!(oil.value, 100.0);
        let missing = obd.engine_oil_temp(crate::Service::Mode01);
        assert_eq!(missing.unit, Unit::NoData);
        assert_eq!(state.lock().unwrap().written, b"0167\r015C\r015C\r");
    }

    #[test]
    fn compound_maf_preserves_supported_zero_and_independent_fields() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 07 41 66 03 04 00 08 00\r>".to_vec(),
                b"7E8 07 41 66 01 00 00 FF FF\r>".to_vec(),
                b"7E8 07 41 66 02 FF FF 00 20\r>".to_vec(),
                b"7E8 04 41 66 03 04\r>".to_vec(),
                b"7E8 07 41 66 04 00 01 00 01\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let (a, b) = obd.read_mass_air_flow_sensor();
        assert_eq!(a.unit, Unit::GramsPerSecond);
        assert_eq!(a.value, 32.0);
        assert_eq!(b.unit, Unit::GramsPerSecond);
        assert_eq!(b.value, 64.0);
        let (a, b) = obd.read_mass_air_flow_sensor();
        assert_eq!(a.unit, Unit::GramsPerSecond);
        assert_eq!(a.value, 0.0);
        assert_eq!(b.unit, Unit::NoData);
        let (a, b) = obd.read_mass_air_flow_sensor();
        assert_eq!(a.unit, Unit::NoData);
        assert_eq!(b.unit, Unit::GramsPerSecond);
        assert_eq!(b.value, 1.0);
        for _ in 0..2 {
            let (a, b) = obd.read_mass_air_flow_sensor();
            assert_eq!(a.unit, Unit::NoData);
            assert_eq!(b.unit, Unit::NoData);
        }
        assert_eq!(
            state.lock().unwrap().written,
            b"0166\r0166\r0166\r0166\r0166\r"
        );
    }

    #[test]
    fn unverified_oem_oil_methods_do_not_dispatch_or_consume_replies() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"7E8 03 41 5C 8C\r>".to_vec()]),
            ..Default::default()
        });

        assert_eq!(
            obd.engine_oil_temp(crate::Service::Mode22).unit,
            Unit::NoData
        );
        assert_eq!(obd.engine_oil_pressure().unit, Unit::NoData);
        assert_eq!(obd.engine_oil_life().unit, Unit::NoData);
        {
            let state = state.lock().unwrap();
            assert!(state.events.is_empty());
            assert!(state.written.is_empty());
            assert_eq!(state.scripted_replies.len(), 1);
        }

        let oil = obd.engine_oil_temp(crate::Service::Mode01);
        assert_eq!(oil.unit, Unit::Celsius);
        assert_eq!(oil.value, 100.0);
        assert_eq!(state.lock().unwrap().written, b"015C\r");
    }

    #[test]
    fn standard_oil_temperature_requires_exact_positive_payload() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 03 41 5C 28\r>".to_vec(),
                b"7E8 03 41 05 8C\r>".to_vec(),
                b"7E8 02 41 5C\r>".to_vec(),
                b"7E8 04 41 5C 8C 00\r>".to_vec(),
                b"NO DATA\r>".to_vec(),
            ]),
            ..Default::default()
        });

        let zero = obd.engine_oil_temp(crate::Service::Mode01);
        assert_eq!(zero.unit, Unit::Celsius);
        assert_eq!(zero.value, 0.0);
        for _ in 0..4 {
            assert_eq!(
                obd.engine_oil_temp(crate::Service::Mode01).unit,
                Unit::NoData
            );
        }
        assert_eq!(
            state.lock().unwrap().written,
            b"015C\r015C\r015C\r015C\r015C\r"
        );
    }

    #[test]
    fn warm_up_count_is_not_missing_data() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 03 41 30 00\r>".to_vec(),
                b"7E8 03 41 30 FF\r>".to_vec(),
                b"7E8 02 41 30\r>".to_vec(),
                b"NO DATA\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let zero = obd.warm_ups_since_codes_cleared();
        assert_eq!(zero.unit, Unit::Count);
        assert_eq!(zero.value, 0.0);
        let saturated = obd.warm_ups_since_codes_cleared();
        assert_eq!(saturated.unit, Unit::Count);
        assert_eq!(saturated.value, 255.0);
        assert_eq!(obd.warm_ups_since_codes_cleared().unit, Unit::NoData);
        assert_eq!(obd.warm_ups_since_codes_cleared().unit, Unit::NoData);
        assert_eq!(state.lock().unwrap().written, b"0130\r0130\r0130\r0130\r");
    }

    #[test]
    fn fuel_system_zero_and_missing_field_are_distinct() {
        use crate::pid::fuel::FuelSystemStatus;

        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 04 41 03 02 00\r>".to_vec(),
                b"7E8 03 41 03 02\r>".to_vec(),
                b"NO DATA\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let (a, b) = obd.fuel_system_status();
        assert!(matches!(
            a,
            FuelSystemStatus::Status("Closed loop, using O2 sensor feedback for fuel mix")
        ));
        assert!(matches!(
            b,
            FuelSystemStatus::Status("No active fuel system status reported")
        ));
        for _ in 0..2 {
            let (a, b) = obd.fuel_system_status();
            assert!(matches!(
                a,
                FuelSystemStatus::Status("Fuel system status unavailable")
            ));
            assert!(matches!(
                b,
                FuelSystemStatus::Status("Fuel system status unavailable")
            ));
        }
        assert_eq!(state.lock().unwrap().written, b"0103\r0103\r0103\r");
    }

    #[test]
    fn fuel_rate_uses_two_independent_words_and_rejects_bad_payloads() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 9D 01 F4 03 E8\r>".to_vec(),
                b"7E8 06 41 9D 00 00 00 32\r>".to_vec(),
                b"7E8 03 41 9D 01\r>".to_vec(),
                b"7E8 06 41 9C 01 F4 03 E8\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let (engine, vehicle) = obd.engine_and_vehicle_fuel_rates();
        assert_eq!(engine.unit, Unit::GramsPerSecond);
        assert_eq!(engine.value, 10.0);
        assert_eq!(vehicle.unit, Unit::GramsPerSecond);
        assert_eq!(vehicle.value, 20.0);
        let zero = obd.engine_fuel_rate();
        assert_eq!(zero.unit, Unit::GramsPerSecond);
        assert_eq!(zero.value, 0.0);
        for _ in 0..2 {
            let (engine, vehicle) = obd.engine_and_vehicle_fuel_rates();
            assert_eq!(engine.unit, Unit::NoData);
            assert_eq!(vehicle.unit, Unit::NoData);
        }
        assert_eq!(state.lock().unwrap().written, b"019D\r019D\r019D\r019D\r");
    }

    #[test]
    fn runtime_is_since_start_and_does_not_substitute_accumulated_counter() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 04 41 1F 00 3C\r>".to_vec(),
                b"NO DATA\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let duration = obd.engine_runtime();
        assert_eq!(duration.unit, Unit::Seconds);
        assert_eq!(duration.value, 60.0);
        assert_eq!(obd.engine_runtime().unit, Unit::NoData);
        assert_eq!(state.lock().unwrap().written, b"011F\r011F\r");
    }

    #[test]
    fn odometer_raw_counter_preserves_adjacent_words_and_rejects_missing_data() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 06 41 A6 01 00 00 00\r>".to_vec(),
                b"7E8 06 41 A6 01 00 00 01\r>".to_vec(),
                b"7E8 06 41 A6 00 00 00 00\r>".to_vec(),
                b"7E8 05 41 A6 01 00 00\r>".to_vec(),
            ]),
            ..Default::default()
        });
        assert_eq!(obd.odometer_raw_tenths_km(), Some(16_777_216));
        assert_eq!(obd.odometer_raw_tenths_km(), Some(16_777_217));
        let zero = obd.odometer();
        assert_eq!(zero.unit, Unit::Kilometers);
        assert_eq!(zero.value, 0.0);
        assert_eq!(obd.odometer().unit, Unit::NoData);
        assert_eq!(state.lock().unwrap().written, b"01A6\r01A6\r01A6\r01A6\r");
    }

    #[test]
    fn complete_no_data_reply_keeps_transport_synchronized() {
        let (mut obd, state) = fixture_obd(FixtureState::default());
        obd.send_command(&mut Command::new_pid(b"010C")).unwrap();
        state.lock().unwrap().pending = VecDeque::from(*b"NO DATA\r>");
        assert!(matches!(obd.get_pid_response(), Err(Error::NoData)));
        assert!(obd.is_connected());
        obd.send_command(&mut Command::new_at(b"ATI")).unwrap();
        assert!(obd.get_at_response().is_ok());
        assert_eq!(state.lock().unwrap().written, b"010C\rATI\r");
    }

    #[test]
    fn turbocharger_speed_respects_support_and_word_scaling() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([
                b"7E8 07 41 74 03 27 10 4E 20\r>".to_vec(),
                b"7E8 07 41 74 01 00 00 FF FF\r>".to_vec(),
                b"7E8 07 41 74 02 FF FF 00 01\r>".to_vec(),
                b"7E8 07 41 74 03 FF FF FF FF\r>".to_vec(),
                b"7E8 07 41 74 04 00 01 00 01\r>".to_vec(),
                b"7E8 03 41 74 03\r>".to_vec(),
                b"NO DATA\r>".to_vec(),
            ]),
            ..Default::default()
        });
        let (a, b) = obd.turbocharger_rpm_sensors();
        assert_eq!(a.unit, Unit::RPM);
        assert_eq!(a.value, 100_000.0);
        assert_eq!(b.unit, Unit::RPM);
        assert_eq!(b.value, 200_000.0);

        let (a, b) = obd.turbocharger_rpm_sensors();
        assert_eq!(a.unit, Unit::RPM);
        assert_eq!(a.value, 0.0);
        assert_eq!(b.unit, Unit::NoData);

        assert_eq!(obd.turbocharger_rpm().unit, Unit::NoData);
        let (a, b) = obd.turbocharger_rpm_sensors();
        assert_eq!(a.value, 655_350.0);
        assert_eq!(b.value, 655_350.0);

        for _ in 0..3 {
            let (a, b) = obd.turbocharger_rpm_sensors();
            assert_eq!(a.unit, Unit::NoData);
            assert_eq!(b.unit, Unit::NoData);
        }
        assert_eq!(
            state.lock().unwrap().written,
            b"0174\r0174\r0174\r0174\r0174\r0174\r0174\r"
        );
    }

    #[test]
    fn checked_vin_preserves_transport_and_no_data_errors() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"NO DATA\r>".to_vec()]),
            ..Default::default()
        });
        assert!(matches!(obd.get_vin_checked(), Err(Error::NoData)));
        assert!(obd.is_connected());
        state
            .lock()
            .unwrap()
            .scripted_replies
            .push_back(b"PARTIAL".to_vec());
        assert!(matches!(
            obd.get_vin_checked(),
            Err(Error::ReplyIdleTimeout)
        ));
        assert!(!obd.is_connected());
        assert!(matches!(obd.get_vin_checked(), Err(Error::NoConnection)));
        assert_eq!(state.lock().unwrap().written, b"0902\r0902\r");
    }

    #[test]
    fn checked_vin_rejects_non_hex_payload_without_panic() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"7E8 10 14 49 02 01 GG 42 43\r7E8 21 44 45 46 47 48 4A 4B\r7E8 22 4C 4D 4E 50 52 53 54\r>".to_vec()]),
            ..Default::default()
        });
        assert!(matches!(obd.get_vin_checked(), Err(Error::InvalidResponse)));
        assert!(obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"0902\r");
    }

    #[test]
    fn checked_vin_rejects_forbidden_ascii_with_valid_hex() {
        let reply = b"7E8 10 14 49 02 01 49 42 43\r7E8 21 44 45 46 47 48 4A 4B\r7E8 22 4C 4D 4E 50 52 53 54\r>";
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([reply.to_vec()]),
            ..Default::default()
        });
        assert!(matches!(obd.get_vin_checked(), Err(Error::InvalidResponse)));
        assert!(obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"0902\r");
    }

    #[test]
    fn checked_vin_accepts_complete_synthetic_ascii_payload() {
        let reply = b"7E8 10 14 49 02 01 41 42 43\r7E8 21 44 45 46 47 48 4A 4B\r7E8 22 4C 4D 4E 50 52 53 54\r>";
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([reply.to_vec()]),
            ..Default::default()
        });
        let vin = obd.get_vin_checked().unwrap();
        assert_eq!(vin.get_vin(), "ABCDEFGHJKLMNPRST");
        assert!(obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"0902\r");
    }

    #[test]
    fn protocol_name_preserves_read_timeout_and_invalid_frame() {
        for eof_when_empty in [false, true] {
            let (mut obd, state) = fixture_obd(FixtureState {
                scripted_replies: VecDeque::from([b"PARTIAL".to_vec()]),
                eof_when_empty,
                ..Default::default()
            });
            let error = obd.get_protocol_name().unwrap_err();
            if eof_when_empty {
                assert!(matches!(error, Error::InvalidResponse));
            } else {
                assert!(matches!(error, Error::ReplyIdleTimeout));
            }
            assert!(!obd.is_connected());
            assert_eq!(state.lock().unwrap().written, b"AT DP\r");
            assert!(matches!(obd.get_protocol_name(), Err(Error::NoConnection)));
        }
    }

    #[test]
    fn protocol_name_returns_complete_reply_without_disconnect() {
        let (mut obd, state) = fixture_obd(FixtureState {
            scripted_replies: VecDeque::from([b"ISO 15765-4 CAN\r>".to_vec()]),
            ..Default::default()
        });
        assert_eq!(obd.get_protocol_name().unwrap(), "ISO 15765-4 CAN");
        assert!(obd.is_connected());
        assert_eq!(state.lock().unwrap().written, b"AT DP\r");
    }

    #[test]
    fn non_timeout_io_error_retains_generic_error() {
        assert!(matches!(
            map_read_error(io::Error::new(io::ErrorKind::BrokenPipe, "fixture")),
            Error::AdapterReadWriteError(_)
        ));
    }

    #[test]
    fn immediate_reply_is_preserved_until_prompt() {
        let mut reader = Cursor::new(b"41 0C 1A F8\r>next");
        let result = read_prompt(&mut reader, b'>').expect("complete reply");
        assert_eq!(result, "41 0C 1A F8\r");
        assert_eq!(reader.position(), b"41 0C 1A F8\r>".len() as u64);
    }

    #[test]
    fn incomplete_reply_is_not_success() {
        let mut reader = Cursor::new(b"41 0C");
        assert!(matches!(
            read_prompt(&mut reader, b'>'),
            Err(Error::InvalidResponse)
        ));
    }

    #[test]
    fn io_error_after_partial_data_is_propagated() {
        struct BrokenReader {
            first: bool,
        }
        impl Read for BrokenReader {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                if self.first {
                    self.first = false;
                    buffer[0] = b'4';
                    Ok(1)
                } else {
                    Err(io::Error::new(io::ErrorKind::TimedOut, "fixture timeout"))
                }
            }
        }

        let mut reader = BrokenReader { first: true };
        assert!(matches!(
            read_prompt(&mut reader, b'>'),
            Err(Error::ReplyIdleTimeout)
        ));
    }

    #[test]
    fn reply_size_limit_is_enforced() {
        let mut bytes = vec![b'A'; MAX_ADAPTER_REPLY_BYTES];
        bytes.push(b'>');
        let mut reader = Cursor::new(bytes);
        let reply = read_prompt(&mut reader, b'>').expect("maximum complete reply");
        assert_eq!(reply.len(), MAX_ADAPTER_REPLY_BYTES);

        let mut reader = Cursor::new(vec![b'A'; MAX_ADAPTER_REPLY_BYTES + 1]);
        assert!(matches!(
            read_prompt(&mut reader, b'>'),
            Err(Error::InvalidResponse)
        ));
    }

    #[test]
    fn continuously_arriving_bytes_cannot_extend_total_deadline() {
        use std::cell::Cell;
        let elapsed = Cell::new(Duration::ZERO);
        let reads = Cell::new(0);
        let result = read_prompt_with_deadline(
            b'>',
            || elapsed.get(),
            |buffer, timeout| {
                assert!(timeout <= ADAPTER_IDLE_TIMEOUT);
                elapsed.set(elapsed.get() + Duration::from_millis(500));
                reads.set(reads.get() + 1);
                buffer[0] = b'A';
                Ok(1)
            },
        );
        assert!(matches!(result, Err(Error::ReplyDeadlineExceeded)));
        assert_eq!(reads.get(), 10);
    }

    #[test]
    fn final_read_budget_is_clamped_and_late_prompt_is_rejected() {
        use std::cell::Cell;
        let elapsed = Cell::new(ADAPTER_REPLY_DEADLINE - Duration::from_millis(200));
        let result = read_prompt_with_deadline(
            b'>',
            || elapsed.get(),
            |buffer, timeout| {
                assert_eq!(timeout, Duration::from_millis(200));
                elapsed.set(ADAPTER_REPLY_DEADLINE);
                buffer[0] = b'>';
                Ok(1)
            },
        );
        assert!(matches!(result, Err(Error::ReplyDeadlineExceeded)));
    }

    #[test]
    fn prompt_before_deadline_is_accepted() {
        use std::cell::Cell;
        let elapsed = Cell::new(ADAPTER_REPLY_DEADLINE - Duration::from_millis(200));
        let result = read_prompt_with_deadline(
            b'>',
            || elapsed.get(),
            |buffer, timeout| {
                assert_eq!(timeout, Duration::from_millis(200));
                elapsed.set(ADAPTER_REPLY_DEADLINE - Duration::from_millis(1));
                buffer[0] = b'>';
                Ok(1)
            },
        );
        assert_eq!(result.unwrap(), "");
    }

    #[test]
    fn expired_budget_never_starts_another_read() {
        let result = read_prompt_with_deadline(
            b'>',
            || ADAPTER_REPLY_DEADLINE,
            |_, _| panic!("read must not begin after deadline"),
        );
        assert!(matches!(result, Err(Error::ReplyDeadlineExceeded)));
    }

    #[test]
    fn non_ascii_reply_is_rejected() {
        let mut reader = Cursor::new([b'4', 0xff, b'>']);
        assert!(matches!(
            read_prompt(&mut reader, b'>'),
            Err(Error::InvalidResponse)
        ));
    }
}
