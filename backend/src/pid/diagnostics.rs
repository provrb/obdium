use serde::{Deserialize, Serialize};
use sqlite::State;
use std::fmt;

use crate::{
    engine::EngineType,
    response::answers,
    scalar::{Scalar, Unit},
    Command, Error, Response, CODE_DESC_DB_PATH, OBD,
};

#[derive(Debug)]
pub enum OBDStandard {
    Standard(&'static str),
}

impl OBDStandard {
    pub fn from_u8(num: u8) -> Self {
        match num {
            1u8 => Self::Standard("OBD-II as defined by CARB"),
            2u8 => Self::Standard("OBD as defined by the EPA"),
            3u8 => Self::Standard("OBD and OBD-II"),
            4u8 => Self::Standard("OBD-I"),
            5u8 => Self::Standard("Not OBD compliant"),
            6u8 => Self::Standard("EOBD"),
            7u8 => Self::Standard("EOBD and OBD-II"),
            8u8 => Self::Standard("EOBD and OBD"),
            9u8 => Self::Standard("EOBD, OBD and OBD-II"),
            10u8 => Self::Standard("JOBD"),
            11u8 => Self::Standard("JOBD and OBD-II"),
            12u8 => Self::Standard("JOBD and EOBD"),
            13u8 => Self::Standard("JOBD, EOBD and OBD-II"),
            // 14-16: Reserved
            17u8 => Self::Standard("Engine Manufacturer Diagnostics"),
            18u8 => Self::Standard("Engine Manufacturer Diagnostics Enhanced"),
            19u8 => Self::Standard("Heavy Duty On-Board Diagnostics (Child/Partial)"),
            20u8 => Self::Standard("Heavy Duty On-Board Diagnostics"),
            21u8 => Self::Standard("World Wide Harmonized OBD"),
            // 22: Reserved
            23u8 => Self::Standard("Heavy Duty Euro OBD Stage I without NOx control"),
            24u8 => Self::Standard("Heavy Duty Euro OBD Stage I with NOx control"),
            25u8 => Self::Standard("Heavy Duty Euro OBD Stage II without NOx control"),
            26u8 => Self::Standard("Heavy Duty Euro OBD Stage II with NOx control"),
            // 27: Reserved
            28u8 => Self::Standard("Brazil OBD Phase 1"),
            29u8 => Self::Standard("Brazil OBD Phase 2"),
            30u8 => Self::Standard("Korean OBD"),
            31u8 => Self::Standard("India OBD I"),
            32u8 => Self::Standard("India OBD II"),
            33u8 => Self::Standard("Heavy Duty Euro OBD Stage VI"),
            // 34-250: Reserved
            // 251-255: Unavailable
            _ => Self::Standard("No data"),
        }
    }
}

impl fmt::Display for OBDStandard {
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OBDStandard::Standard(value) => write!(f, "{}", value),
        }
    }
}

#[derive(Debug)]
pub enum AuxiliaryInputStatus {
    InUse,
    NotInUse,
}

impl AuxiliaryInputStatus {
    pub fn as_str(&self) -> &str {
        match self {
            AuxiliaryInputStatus::InUse => "Active",
            AuxiliaryInputStatus::NotInUse => "Inactive",
        }
    }
}

impl fmt::Display for AuxiliaryInputStatus {
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub enum TroubleCodeCategory {
    Powertrain,
    Chassis,
    Body,
    Network,
    #[default]
    Unknown,
}

impl TroubleCodeCategory {
    pub fn system_letter(&self) -> char {
        match self {
            TroubleCodeCategory::Powertrain => 'P',
            TroubleCodeCategory::Chassis => 'C',
            TroubleCodeCategory::Body => 'B',
            TroubleCodeCategory::Network => 'U',
            TroubleCodeCategory::Unknown => '?',
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            TroubleCodeCategory::Powertrain => "Powertrain",
            TroubleCodeCategory::Chassis => "Chassis",
            TroubleCodeCategory::Body => "Body",
            TroubleCodeCategory::Network => "Network",
            TroubleCodeCategory::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for TroubleCodeCategory {
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Default, Clone)]
pub struct TroubleCode {
    pub category: TroubleCodeCategory,
    pub dtc: String,
    pub description: String,

    /// Is this a permanant OBD code or a pending one ?
    pub permanant: bool,
}

/// The trouble code database that ships with OBDium. Read-only: nothing in
/// the app writes to it, and the installed copy may not be writable.
pub fn open_code_database() -> sqlite::Result<sqlite::ConnectionThreadSafe> {
    let flags = sqlite::OpenFlags::new().with_read_only();
    let mut con = sqlite::Connection::open_thread_safe_with_flags(CODE_DESC_DB_PATH, flags)?;
    con.set_busy_timeout(1000)?;
    Ok(con)
}

impl TroubleCode {
    pub fn new(category: TroubleCodeCategory, dtc: String, permanant: bool) -> Self {
        let mut code = Self {
            category,
            dtc,
            description: String::default(),
            permanant,
        };

        code.set_description();
        code
    }

    pub fn set_description(&mut self) {
        self.description = "none".to_string(); // default

        // connect to trouble code data base
        let con = match open_code_database() {
            Ok(con) => con,
            Err(err) => {
                println!("when connecting to codes database: {err}");
                return;
            }
        };

        // query description for 'dtc'
        let query = "SELECT desc FROM codes WHERE id = ?";
        let mut statement = match con.prepare(query) {
            Ok(statement) => statement,
            Err(err) => {
                println!("when sanitizing statement {query}: {err}");
                return;
            }
        };

        match statement.bind((1, self.dtc.as_str())) {
            Ok(_) => {}
            Err(err) => {
                println!("when binding dtc '{}' to query {query}: {err}", self.dtc);
                return;
            }
        };

        if let Ok(State::Row) = statement.next() {
            self.description = statement.read::<String, _>("desc").unwrap_or_default();
        }
    }
}

impl fmt::Display for TroubleCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Showing details for trouble code {}:", self.dtc)?;
        writeln!(f, "Trouble code: {}", self.dtc)?;
        writeln!(f, "System letter: {}", self.category.system_letter())?;
        writeln!(f, "Location: {}", self.category)?;
        writeln!(f, "Description: {}", self.description)?;
        write!(f, "Overview: {} is an issue related to {}. This code is from the {} component of the vehicle.", self.dtc, self.description, self.category)
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Test {
    pub name: &'static str,
    pub available: bool,
    pub complete: bool,
    /// Whether it has finished since the engine was last started. None where
    /// the car doesn't say, or won't run it on this drive.
    #[serde(rename = "thisDrive")]
    pub this_drive: Option<bool>,
}

impl fmt::Display for Test {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Test name: {}", self.name).unwrap();
        writeln!(
            f,
            "Available: {}",
            if self.available { "Yes" } else { "No" }
        )
        .unwrap();
        write!(f, "Complete: {}", if self.complete { "Yes" } else { "No" })
    }
}

impl Test {
    pub fn new(name: &'static str, available: bool, complete: bool) -> Self {
        Self {
            name,
            available,
            complete,
            this_drive: None,
        }
    }

    fn no_data() -> Self {
        Self {
            name: "Unknown",
            ..Default::default()
        }
    }
}

/// One reading in a freeze frame, ready to show: e.g. "Engine speed",
/// "2150 RPM".
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct FreezeFrameReading {
    pub name: &'static str,
    pub value: String,
}

/// The snapshot the engine computer saved when a code was set (service 02,
/// frame 0): the conditions at the moment of the fault.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct FreezeFrame {
    /// The code that caused the snapshot, e.g. "P0301"
    pub code: String,
    pub readings: Vec<FreezeFrameReading>,
}

pub struct CodeScan {
    pub check_engine_light: Option<bool>,
    /// Each with its status: STORED, PENDING or PERMANENT.
    pub codes: Vec<(&'static str, TroubleCode)>,
    /// A computer's reply came back broken, also when asked again, so its
    /// codes are missing from `codes`.
    pub incomplete: bool,
}

/// What a freeze frame reading's bytes mean.
enum Reading {
    /// value = f(A, B), in `unit`, shown with `decimals`
    Number(fn(f32, f32) -> f32, Unit, usize),
    /// Fuel system status (PID 03): open or closed loop
    FuelSystem,
}

/// The readings shown from a freeze frame, in the order shown. Formulas per
/// SAE J1979 (the same as for live data, service 01).
const FREEZE_FRAME_PIDS: [(u8, &str, Reading); 19] = [
    (0x0C, "Engine speed", Reading::Number(|a, b| (256.0 * a + b) / 4.0, Unit::RPM, 0)),
    (0x0D, "Vehicle speed", Reading::Number(|a, _| a, Unit::KilometersPerHour, 0)),
    (0x04, "Engine load", Reading::Number(|a, _| a * 100.0 / 255.0, Unit::Percent, 0)),
    (0x05, "Coolant temperature", Reading::Number(|a, _| a - 40.0, Unit::Celsius, 0)),
    (0x03, "Fuel system", Reading::FuelSystem),
    (0x06, "Short-term fuel trim, bank 1", Reading::Number(|a, _| (a - 128.0) * 100.0 / 128.0, Unit::Percent, 1)),
    (0x07, "Long-term fuel trim, bank 1", Reading::Number(|a, _| (a - 128.0) * 100.0 / 128.0, Unit::Percent, 1)),
    (0x08, "Short-term fuel trim, bank 2", Reading::Number(|a, _| (a - 128.0) * 100.0 / 128.0, Unit::Percent, 1)),
    (0x09, "Long-term fuel trim, bank 2", Reading::Number(|a, _| (a - 128.0) * 100.0 / 128.0, Unit::Percent, 1)),
    (0x11, "Throttle position", Reading::Number(|a, _| a * 100.0 / 255.0, Unit::Percent, 0)),
    (0x0B, "Intake manifold pressure", Reading::Number(|a, _| a, Unit::KiloPascal, 0)),
    (0x10, "Air flow rate", Reading::Number(|a, b| (256.0 * a + b) / 100.0, Unit::GramsPerSecond, 1)),
    (0x0F, "Intake air temperature", Reading::Number(|a, _| a - 40.0, Unit::Celsius, 0)),
    (0x0E, "Timing advance", Reading::Number(|a, _| a / 2.0 - 64.0, Unit::Degrees, 1)),
    (0x1F, "Time since engine start", Reading::Number(|a, b| 256.0 * a + b, Unit::Seconds, 0)),
    (0x2F, "Fuel level", Reading::Number(|a, _| a * 100.0 / 255.0, Unit::Percent, 0)),
    (0x46, "Outside air temperature", Reading::Number(|a, _| a - 40.0, Unit::Celsius, 0)),
    (0x33, "Barometric pressure", Reading::Number(|a, _| a, Unit::KiloPascal, 0)),
    (0x42, "Battery voltage", Reading::Number(|a, b| (256.0 * a + b) / 1000.0, Unit::Volts, 1)),
];

/// A freeze frame value as shown: "2150 RPM", "+7.8%", "21 min 24 s".
fn format_reading(name: &str, scalar: &Scalar, decimals: usize) -> String {
    // Fuel trims are read as "adding" or "taking away" fuel; show the sign.
    if name.contains("fuel trim") {
        return format!("{:+.*}%", decimals, scalar.value);
    }
    if scalar.unit == Unit::Seconds && scalar.value >= 60.0 {
        let seconds = scalar.value as u32;
        return match seconds / 3600 {
            0 => format!("{} min {} s", seconds / 60, seconds % 60),
            hours => format!("{hours} h {} min", seconds % 3600 / 60),
        };
    }
    match scalar.unit {
        Unit::Percent | Unit::Degrees | Unit::Celsius | Unit::Fahrenheit => {
            format!("{:.*}{}", decimals, scalar.value, scalar.unit.as_str())
        }
        unit => format!("{:.*} {}", decimals, scalar.value, unit.as_str()),
    }
}

/// Fuel system status (PID 03, byte A) in plain words.
pub fn fuel_system_status(a: u8) -> Option<&'static str> {
    Some(match a {
        0x01 => "Open loop (engine still warming up)",
        0x02 => "Closed loop (normal)",
        0x04 => "Open loop (load or deceleration)",
        0x08 => "Open loop (system fault)",
        0x10 => "Closed loop (sensor fault)",
        _ => return None,
    })
}

impl OBD {
    /// The freeze frame: the code that caused it and the conditions saved
    /// with it. `None` when the car has no freeze frame stored.
    ///
    /// Asks which service 02 PIDs the car supports first, then reads only
    /// those of [`FREEZE_FRAME_PIDS`], so a scan stays quick.
    pub fn get_freeze_frame(&mut self) -> Option<FreezeFrame> {
        let (ecu, code) = self.freeze_frame_cause()?;
        let supported = self.freeze_frame_supported_pids(&ecu);
        let preferences = self.unit_preferences;

        let mut readings = Vec::new();
        for (pid, name, reading) in FREEZE_FRAME_PIDS.iter() {
            if supported.as_ref().is_some_and(|s| !s.contains(pid)) {
                continue;
            }
            let Some(bytes) = self.freeze_frame_bytes(*pid, &ecu) else {
                continue;
            };
            // Engine speed, air flow, run time and voltage take two bytes.
            let (a, b) = match (pid, bytes.get(1)) {
                (0x0C | 0x10 | 0x1F | 0x42, None) => continue,
                (_, b) => (bytes[0], b.copied().unwrap_or(0)),
            };
            let value = match reading {
                Reading::FuelSystem => fuel_system_status(a).map(str::to_string),
                Reading::Number(formula, unit, decimals) => {
                    let scalar = Scalar::new(formula(a as f32, b as f32), *unit, Some(preferences));
                    Some(format_reading(name, &scalar, *decimals))
                }
            };
            if let Some(value) = value {
                readings.push(FreezeFrameReading { name, value });
            }
        }

        Some(FreezeFrame { code: code.dtc, readings })
    }

    /// Service 02 PIDs the car supports (frame 0), from the 00/20/40
    /// bitmaps. `None` when the car doesn't say, so every PID is tried.
    fn freeze_frame_supported_pids(&mut self, ecu: &str) -> Option<Vec<u8>> {
        let mut supported = Vec::new();
        let mut base = 0x00u8;
        loop {
            let bytes = self.freeze_frame_bytes(base, ecu)?;
            if bytes.len() < 4 {
                return (base > 0).then_some(supported);
            }
            let bits = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            for i in 0..32u8 {
                if bits & (1 << (31 - i)) != 0 {
                    supported.push(base + i + 1);
                }
            }
            // The last bit says whether the next range is supported.
            let next = base.wrapping_add(0x20);
            if base >= 0x40 || !supported.contains(&next) {
                return Some(supported);
            }
            base = next;
        }
    }

    /// The data bytes of every computer's service 02 reply for `pid`, frame
    /// 0, the engine's first: the reply is `42 <pid> <frame> <data...>`.
    fn freeze_frame_replies(&mut self, pid: u8) -> Vec<(String, Vec<u8>)> {
        let raw = self.request_raw(&format!("02{pid:02X}00"));
        let mut replies: Vec<_> = reassemble_iso_tp(&raw)
            .into_iter()
            .filter_map(|(ecu, payload, framing)| {
                // Header-less single frames keep their length byte in front.
                let payload = match (framing, payload.first()) {
                    (Framing::Bare, Some(len)) if *len as usize == payload.len() - 1 => &payload[1..],
                    _ => &payload[..],
                };
                match payload {
                    [0x42, p, _frame, data @ ..] if *p == pid && !data.is_empty() => Some((ecu, data.to_vec())),
                    _ => None,
                }
            })
            .collect();
        replies.sort_by_key(|(ecu, _)| !matches!(ecu.as_str(), "7E8" | "10"));
        replies
    }

    /// One computer's answer: another's snapshot is of another moment.
    fn freeze_frame_bytes(&mut self, pid: u8, from: &str) -> Option<Vec<u8>> {
        self.freeze_frame_replies(pid)
            .into_iter()
            .find_map(|(ecu, data)| (ecu == from).then_some(data))
    }

    /// The code that caused the freeze frame, and the computer that has it.
    fn freeze_frame_cause(&mut self) -> Option<(String, TroubleCode)> {
        self.freeze_frame_replies(0x02).into_iter().find_map(|(ecu, data)| match data[..] {
            [a, b, ..] => TroubleCode::from_bytes(a, b, false).map(|code| (ecu, code)),
            _ => None,
        })
    }

    /// Permanent DTCs (service 0A). These stay until the car's own
    /// monitors confirm the fault is fixed, even after codes are cleared.
    pub fn get_permanant_trouble_codes(&mut self) -> Vec<TroubleCode> {
        self.read_trouble_codes("0A").0
    }

    /// Pending DTCs (service 07): faults seen on the current or last drive
    /// cycle that have not been confirmed yet. They do not turn on the MIL.
    pub fn get_pending_trouble_codes(&mut self) -> Vec<TroubleCode> {
        self.read_trouble_codes("07").0
    }

    /// Codes from service 03, 07 or 0A, and whether a reply came back broken.
    fn read_trouble_codes(&mut self, service: &str) -> (Vec<TroubleCode>, bool) {
        let (reply_service, permanant) = match service {
            "07" => (0x47, false),
            "0A" => (0x4A, true),
            _ => (0x43, false),
        };
        let raw = self.request_raw(service);
        OBD::check_trouble_codes(&raw, reply_service, permanant)
    }

    /// Which service 01 PIDs the car has, asked range by range. Each range's
    /// last bit says whether there is a next one.
    pub fn supported_pids(&mut self) -> crate::polling::SupportedPids {
        let mut supported = crate::polling::SupportedPids::default();
        for base in (0x00..=0xE0u8).step_by(0x20) {
            let Some(bits) = self
                .supported_bits(base)
                .or_else(|| self.supported_bits(base))
            else {
                break; // no answer: from here on, unknown
            };
            // A car with no PIDs at all is a bad reply, not an answer.
            if base == 0 && bits == 0 {
                break;
            }
            supported.record(base, bits);
            if bits & 1 == 0 {
                if let Some(next) = base.checked_add(0x20) {
                    supported.none_after(next);
                }
                break;
            }
        }
        supported
    }

    /// The bits of every ECU that answers `01<base>`, combined.
    fn supported_bits(&mut self, base: u8) -> Option<u32> {
        let raw = self.request_raw(&format!("01{base:02X}"));
        reassemble_iso_tp(&raw)
            .iter()
            .filter_map(|(_, payload, _)| match payload[..] {
                // Some replies keep their length byte in front.
                [0x41, pid, a, b, c, d, ..] | [0x06, 0x41, pid, a, b, c, d, ..] if pid == base => {
                    Some(u32::from_be_bytes([a, b, c, d]))
                }
                _ => None,
            })
            .reduce(|all, one| all | one)
    }

    /// Sends a request and returns the adapter's raw reply text (up to the
    /// `>` prompt), or an empty string on failure.
    ///
    /// In demo mode the reply comes from the recorded requests file, and
    /// while recording it is saved there, like every other request.
    pub(crate) fn request_raw(&mut self, request: &str) -> String {
        let mut command = Command::new_arb(request);
        if self.replay_requests {
            return self
                .get_recorded_response(&command)
                .raw_response
                .unwrap_or_default();
        }

        if let Err(err) = self.send_command(&mut command) {
            println!("when requesting {request}: {err}");
            return String::new();
        }
        let raw = self.read_until(b'>').unwrap_or_default();

        if self.record_requests {
            self.save_request(&command, &Response::text(raw.clone()));
        }
        raw
    }

    pub fn clear_trouble_codes(&mut self) -> Result<(), Error> {
        // The recording has no reply to this, and nothing to clear.
        if self.replay_requests {
            return Err(Error::DTCClearFailed(ClearFailure::DemoMode));
        }
        let raw = self.request_raw("04");
        clear_reply(&raw).map_err(Error::DTCClearFailed)
    }

    /// The monitor bytes of PID 01 (since codes were cleared) or 41 (this
    /// drive), from every computer together. The gearbox often answers too,
    /// with no monitors of its own, and must not hide the engine's.
    ///
    /// B: bits 0 to 2 are the monitors there are, bits 4 to 6 the ones still
    /// to finish, bit 3 a diesel. C: the engine's own monitors. D: which of
    /// those are still to finish.
    pub(crate) fn monitor_bytes(&mut self, pid: u8) -> Option<[u8; 3]> {
        let raw = self.request_raw(&format!("01{pid:02X}"));
        whole_messages(&raw)
            .into_iter()
            .filter_map(|(_, payload, framing)| {
                // Header-less single frames keep their length byte in front.
                let payload = match (framing, payload.first()) {
                    (Framing::Bare, Some(6)) if payload.len() >= 7 => &payload[1..],
                    _ => &payload[..],
                };
                match *payload {
                    // Only the ones there are can be unfinished.
                    [0x41, p, _, b, c, d, ..] if p == pid => {
                        Some([b & 0x0F | (b & (b & 0x07) << 4), c, d & c])
                    }
                    _ => None,
                }
            })
            .reduce(|all, one| [all[0] | one[0], all[1] | one[1], all[2] | one[2]])
    }

    /// Whether the monitor at `there` finished on this drive: `unfinished` is
    /// its other bit.
    fn this_drive(there: u8, unfinished: u8) -> Option<bool> {
        (there != 0).then_some(unfinished == 0)
    }

    // See https://en.wikipedia.org/wiki/OBD-II_PIDs#Service_01_PID_01
    //
    // Common tests are components, fuel system and misfire.
    // If a response is invalid, Tests will have the name "Unknown"
    pub fn get_common_tests_status(&mut self) -> [Test; 3] {
        let Some([b, ..]) = self.monitor_bytes(0x01) else {
            return [Test::no_data(); 3];
        };
        let drive = self.monitor_bytes(0x41).map(|[b, ..]| b);

        // A set bit means there, or still to finish.
        [("Components", 0x04), ("Fuel System", 0x02), ("Misfire", 0x01)].map(|(name, bit)| Test {
            this_drive: drive.and_then(|d| Self::this_drive(d & bit, d & bit << 4)),
            ..Test::new(name, b & bit != 0, b & bit << 4 == 0)
        })
    }

    // These tests are engine-type specific
    // Tests will differ if the engine type
    // is compression vs. spark ignition
    //
    // For Compression engines, two tests are reserved.
    // If a response is invalid, Tests will have the name "Unknown"
    pub fn get_advanced_tests_status(&mut self) -> [Test; 8] {
        let Some([b_byte, c_byte, d_byte]) = self.monitor_bytes(0x01) else {
            return [Test::no_data(); 8];
        };
        let engine_type = match b_byte & 0x08 {
            0 => EngineType::SparkIgnition,
            _ => EngineType::CompressionIgnition,
        };
        let drive = self.monitor_bytes(0x41);

        let mut tests: [Test; 8] = [Test::no_data(); 8];
        for (index, test) in tests.iter_mut().enumerate() {
            let bit = 1 << (7 - index);
            let available = (c_byte & bit) != 0;

            // Complete will only be able to be true if the test is available
            let complete = if available {
                (d_byte & bit) == 0
            } else {
                false
            };

            let name = match engine_type {
                EngineType::SparkIgnition => match index + 1 {
                    1 => "EGR and/or VVT System",
                    2 => "Oxygen Sensor Heater",
                    3 => "Oxygen Sensor",
                    4 => "Gasoline Particulate Filter",
                    5 => "Secondary Air System",
                    6 => "Evaporative System",
                    7 => "Heated Catalyst",
                    8 => "Catalyst",
                    _ => unreachable!(),
                },
                EngineType::CompressionIgnition => match index + 1 {
                    1 => "EGR and/or VVT System",
                    2 => "Particulate Filter",
                    3 => "Exhaust Gas Sensor",
                    4 | 6 => "Reserved",
                    5 => "Boost Pressure",
                    7 => "NOx/SCR Monitor",
                    8 => "NMHC Catalyst",
                    _ => unreachable!(),
                },
                _ => "Unknown",
            };

            *test = Test {
                this_drive: drive.and_then(|[_, c, d]| Self::this_drive(c & bit, d & bit)),
                ..Test::new(name, available, complete)
            };
        }

        tests
    }

    pub fn get_test_results(&mut self) {
        // TODO. Test and get a mode 06 response
        if let Err(err) = self.send_command(&mut Command::new_svc(b"06")) {
            println!("when sending test results. mode 06: {err}");
        }

        match self.read_until(b'>') {
            Ok(raw_response) => {
                println!("< {}", raw_response.escape_default());
            }
            Err(err) => {
                println!("when getting test results. mode 06: {err}");
            }
        }
    }

    pub fn has_check_engine_light(&mut self) -> bool {
        self.check_engine_light().unwrap_or(false)
    }

    /// The same, or None when the car didn't answer.
    pub fn check_engine_light(&mut self) -> Option<bool> {
        // Any computer can turn it on, not just the engine's.
        let raw = self.request_raw("0101");
        answers("0101", &raw).iter().map(|(_, data)| data[0] & 0x80 != 0).reduce(|all, one| all | one)
    }

    pub fn warm_ups_since_codes_cleared(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0130"))
            .map_no_data(|r| Scalar::new(r.a_value(), Unit::Unknown, Some(self.unit_preferences)))
    }

    pub fn distance_traveled_since_codes_cleared(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0131")).map_no_data(|r| {
            Scalar::new(
                (256.0 * r.a_value()) + r.b_value(),
                Unit::Kilometers,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn get_num_trouble_codes(&mut self) -> u32 {
        let raw = self.request_raw("0101");
        answers("0101", &raw).iter().map(|(_, data)| u32::from(data[0] & 0x7F)).sum()
    }

    /// Every stored, pending and permanent code, and whether the check engine
    /// light is on. `None` when the car didn't answer, which is not the same
    /// as having no codes.
    pub fn scan_codes(&mut self) -> Option<CodeScan> {
        // Every car answers 0101, also one without codes.
        let mut status = || {
            let raw = self.request_raw("0101");
            answers("0101", &raw).into_iter().map(|(_, data)| data[0]).reduce(|all, one| {
                all & 0x80 | one & 0x80 | (all & 0x7F).saturating_add(one & 0x7F).min(0x7F)
            })
        };
        let status = status().or_else(status);

        let counted = status.is_some_and(|status| status & 0x7F > 0);
        let mut incomplete = false;
        let mut read = |obd: &mut Self, service: &str| {
            let mut read = obd.read_trouble_codes(service);
            // A reply came back broken, or the car counts codes and none
            // came: the answer was lost on the way. Ask once more.
            if read.1 || (service == "03" && counted && read.0.is_empty()) {
                read = obd.read_trouble_codes(service);
            }
            incomplete |= read.1;
            read.0
        };
        let stored = read(self, "03");
        let pending = read(self, "07");
        let permanent = read(self, "0A");
        let codes: Vec<_> = [("STORED", stored), ("PENDING", pending), ("PERMANENT", permanent)]
            .into_iter()
            .flat_map(|(status, codes)| codes.into_iter().map(move |code| (status, code)))
            .collect();

        (status.is_some() || !codes.is_empty() || incomplete).then(|| CodeScan {
            check_engine_light: status.map(|status| status & 0x80 != 0),
            codes,
            incomplete,
        })
    }

    /// Stored (confirmed) DTCs, service 03. These are the codes that turn on
    /// the check engine light.
    ///
    /// Always asks every ECU: the MIL count in PID 0101 only reflects the
    /// first ECU to answer, so gating on it can hide e.g. transmission codes.
    pub fn get_trouble_codes(&mut self) -> Vec<TroubleCode> {
        self.read_trouble_codes("03").0
    }

    /// Decodes an ELM327 reply to service 03, 07 or 0A into trouble codes.
    ///
    /// `reply_service` is the positive reply byte (0x43, 0x47 or 0x4A).
    /// Handles CAN (11 and 29 bit headers, single and multi-frame ISO-TP,
    /// several ECUs answering at once) and the older J1850/ISO 9141/KWP
    /// format. Codes reported by several ECUs are listed once.
    pub fn decode_trouble_codes(raw: &str, reply_service: u8, permanant: bool) -> Vec<TroubleCode> {
        Self::check_trouble_codes(raw, reply_service, permanant).0
    }

    /// The same, and whether a computer's reply came back broken: a piece
    /// missing, repeated or out of order, or fewer codes than it counted.
    /// That computer's codes are left out rather than guessed.
    pub(crate) fn check_trouble_codes(raw: &str, reply_service: u8, permanant: bool) -> (Vec<TroubleCode>, bool) {
        let mut codes: Vec<TroubleCode> = Vec::new();
        let mut push = |a: u8, b: u8| {
            if let Some(code) = TroubleCode::from_bytes(a, b, permanant) {
                if !codes.iter().any(|c| c.dtc == code.dtc) {
                    codes.push(code);
                }
            }
        };

        let (messages, mut broken) = checked_messages(raw);
        let mut messages: Vec<_> = messages
            .into_iter()
            .filter(|(_, payload, _)| payload.first() == Some(&reply_service))
            .collect();

        // On CAN the byte after the service is the number of codes. Padding
        // (00 00) may follow them; anything else means bytes went missing.
        let count_ok = |p: &[u8]| match p {
            [_, count, pairs @ ..] => {
                let count = *count as usize;
                pairs.len() % 2 == 0
                    && pairs.len() >= 2 * count
                    && pairs[2 * count..].iter().all(|b| *b == 0)
            }
            _ => false,
        };
        for (ecu, payload, framing) in &messages {
            if *framing == Framing::IsoTp && !count_ok(payload) && !broken.contains(ecu) {
                broken.push(ecu.clone());
            }
        }
        // A computer with a broken reply has none of its codes shown.
        messages.retain(|(ecu, _, framing)| !(*framing == Framing::IsoTp && broken.contains(ecu)));
        let incomplete = !broken.is_empty();

        // Header-less lines: a 7 byte line can only be legacy (a CAN single
        // frame holds at most 6), so one is enough to decide the whole reply.
        // Otherwise treat them as CAN, but only accept lines whose count byte
        // matches their length, so a cut-off line is dropped, not guessed.
        let bare_is_legacy = messages
            .iter()
            .any(|(_, p, f)| *f == Framing::Bare && p.len() == 7);
        let can_count_ok = |p: &[u8]| p.len() >= 2 && p.len() == 2 + 2 * p[1] as usize;

        for (_ecu, payload, framing) in messages {
            // CAN replies: <service> <count> <A B>...
            // Legacy replies have no count byte: <service> <A B> <A B> <A B>,
            // always exactly 7 bytes; anything else was cut off.
            let skip = match framing {
                Framing::IsoTp => 2,
                Framing::Legacy if payload.len() == 7 => 1,
                Framing::Bare if bare_is_legacy && payload.len() == 7 => 1,
                Framing::Bare if !bare_is_legacy && can_count_ok(&payload) => 2,
                _ => continue,
            };
            let pairs = payload.get(skip..).unwrap_or(&[]);
            for pair in pairs.chunks_exact(2) {
                push(pair[0], pair[1]);
            }
        }

        (codes, incomplete)
    }

    pub fn obd_standards(&mut self) -> OBDStandard {
        let response = self.query(Command::new_pid(b"011C"));
        OBDStandard::from_u8(response.a_value() as u8)
    }

    pub fn aux_input_status(&mut self) -> AuxiliaryInputStatus {
        let response = self.query(Command::new_pid(b"011E"));
        let in_use = (response.a_value() as u32 & 1) != 0;

        if in_use {
            AuxiliaryInputStatus::InUse
        } else {
            AuxiliaryInputStatus::NotInUse
        }
    }

    pub fn distance_traveled_with_mil(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0121")).map_no_data(|r| {
            Scalar::new(
                (256.0 * r.a_value()) + r.b_value(),
                Unit::Kilometers,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn time_run_with_mil(&mut self) -> Scalar {
        self.query(Command::new_pid(b"014D")).map_no_data(|r| {
            Scalar::new(
                (256.0 * r.a_value()) + r.b_value(),
                Unit::Minutes,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn control_module_voltage(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0142")).map_no_data(|r| {
            Scalar::new(
                ((256.0 * r.a_value()) + r.b_value()) / 1000.0,
                Unit::Volts,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn time_since_codes_cleared(&mut self) -> Scalar {
        self.query(Command::new_pid(b"014E")).map_no_data(|r| {
            Scalar::new(
                (256.0 * r.a_value()) + r.b_value(),
                Unit::Minutes,
                Some(self.unit_preferences),
            )
        })
    }
}

impl TroubleCode {
    /// Builds a trouble code from its two raw bytes, e.g. `01 33` -> P0133.
    /// Returns `None` for the `00 00` padding ECUs use to fill frames.
    pub fn from_bytes(a: u8, b: u8, permanant: bool) -> Option<Self> {
        if a == 0 && b == 0 {
            return None;
        }
        let category = match a >> 6 {
            0 => TroubleCodeCategory::Powertrain,
            1 => TroubleCodeCategory::Chassis,
            2 => TroubleCodeCategory::Body,
            _ => TroubleCodeCategory::Network,
        };
        let dtc = format!(
            "{}{}{:X}{:02X}",
            category.system_letter(),
            (a >> 4) & 0b11,
            a & 0x0F,
            b
        );
        Some(TroubleCode::new(category, dtc, permanant))
    }
}

/// Response headers of the pre-CAN protocols, as the ELM327 prints them:
/// J1850 PWM `41 6B xx`, J1850 VPW / ISO 9141-2 `48 6B xx`,
/// ISO 14230 KWP `8x F1 xx` (x = length). None of these first bytes is an
/// OBD reply service byte, so a header-less data line cannot match.
fn is_legacy_header(first: &str, second: &str) -> bool {
    match second {
        "6B" => first == "41" || first == "48",
        "F1" => first.len() == 2 && first.starts_with('8'),
        _ => false,
    }
}

/// Why a request to clear codes (service 04) didn't fully work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ClearFailure {
    /// The car said no.
    Refused,
    /// The car said no because of its current state, usually a running engine.
    WrongConditions,
    /// Some of the car's computers cleared their codes, others refused.
    Partly,
    /// Nothing usable came back, so the codes may or may not be gone.
    NoAnswer,
    DemoMode,
}

impl fmt::Display for ClearFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused => "the car refused.",
            Self::WrongConditions => "the car refused in its current state. Turn the engine off, leave the ignition on, and try again.",
            Self::Partly => "some of the car's computers cleared their codes and others refused.",
            Self::NoAnswer => "the car did not answer, so they may or may not be gone. Scan again to check.",
            Self::DemoMode => "demo mode has no car to clear.",
        })
    }
}

/// Reads every computer's answer to service 04: `44` is yes, `7F 04 <reason>`
/// is no. Reason 78 means "still working on it", so it decides nothing.
pub(crate) fn clear_reply(raw: &str) -> Result<(), ClearFailure> {
    const PENDING: u8 = 0x78;
    const CONDITIONS_NOT_CORRECT: u8 = 0x22;

    let mut cleared = false;
    let mut refused = None;
    for (_, payload, _) in reassemble_iso_tp(raw) {
        match payload[..] {
            [0x44, ..] => cleared = true,
            [0x7F, 0x04, .., PENDING] => {}
            [0x7F, 0x04, .., reason] => refused = Some(reason),
            _ => {}
        }
    }
    match (cleared, refused) {
        (true, None) => Ok(()),
        (true, Some(_)) => Err(ClearFailure::Partly),
        (false, Some(CONDITIONS_NOT_CORRECT)) => Err(ClearFailure::WrongConditions),
        (false, Some(_)) => Err(ClearFailure::Refused),
        (false, None) => Err(ClearFailure::NoAnswer),
    }
}

/// How a reassembled message was framed on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Framing {
    /// CAN with headers, or header-less CAN multi-frame: DTC replies carry a
    /// count byte after the service byte.
    IsoTp,
    /// J1850 / ISO 9141 / KWP with headers: <svc> + 3 code pairs, no count.
    Legacy,
    /// A header-less single line. Could be CAN (<svc> <count> <pairs>) or
    /// legacy (<svc> + 3 pairs); the decoder decides per reply.
    Bare,
}

fn parse_hex_tokens(tokens: &[&str]) -> Option<Vec<u8>> {
    // The ELM327 always prints bytes as two hex digits. Anything else is a
    // cut-off line or adapter text, and must not be read as data.
    tokens
        .iter()
        .map(|t| {
            if t.len() == 2 {
                u8::from_str_radix(t, 16).ok()
            } else {
                None
            }
        })
        .collect()
}

/// Turns the ELM327's text reply into one payload per ECU message.
///
/// Understands, per line:
/// - CAN 11 bit with headers: `7E8 06 43 02 01 33 01 71` (ISO-TP framed)
/// - CAN 29 bit with headers: `18 DA F1 10 06 43 ...` (ISO-TP framed)
/// - J1850 / ISO 9141 / KWP with headers: `48 6B 10 43 01 33 00 00 00 00 CS`
/// - headers off: `43 01 01 33`, or multi-frame `00A` / `0: 43 ...` / `1: ...`
///
/// Lines that are not hex (`SEARCHING...`, `NO DATA`, `STOPPED`) are ignored.
/// Returns `(ecu, payload, framing)` with the ISO-TP PCI bytes removed.
pub(crate) fn reassemble_iso_tp(raw: &str) -> Vec<(String, Vec<u8>, Framing)> {
    join_frames(raw, false).0
}

/// The same, without messages that have a piece missing or out of order. For
/// measurements: after a lost piece, every byte is in the wrong place.
pub(crate) fn whole_messages(raw: &str) -> Vec<(String, Vec<u8>, Framing)> {
    join_frames(raw, true).0
}

/// Whole messages, and the ECUs whose message came back with a piece
/// missing, repeated, out of order or cut short.
pub(crate) fn checked_messages(raw: &str) -> (Vec<Message>, Vec<String>) {
    join_frames(raw, true)
}

/// (ecu, payload, framing)
pub(crate) type Message = (String, Vec<u8>, Framing);

fn join_frames(raw: &str, whole: bool) -> (Vec<Message>, Vec<String>) {
    // ecu -> the number its next piece must have
    let mut next: std::collections::HashMap<String, u8> = Default::default();
    // ecu -> (expected length, bytes so far)
    let mut partial: Vec<(String, usize, Vec<u8>)> = Vec::new();
    let mut done: Vec<(String, Vec<u8>, Framing)> = Vec::new();
    // ECUs with a message that had to be dropped
    let mut broken: Vec<String> = Vec::new();
    let mut drop_partial = |partial: &mut Vec<(String, usize, Vec<u8>)>, ecu: &str| {
        partial.retain(|(e, _, _)| e != ecu);
        if !broken.iter().any(|e| e == ecu) {
            broken.push(ecu.to_string());
        }
    };

    let finish_if_complete = |partial: &mut Vec<(String, usize, Vec<u8>)>,
                              done: &mut Vec<(String, Vec<u8>, Framing)>,
                              ecu: &str| {
        if let Some(i) = partial.iter().position(|(e, _, _)| e == ecu) {
            if partial[i].2.len() >= partial[i].1 {
                let (e, len, mut bytes) = partial.remove(i);
                bytes.truncate(len);
                done.push((e, bytes, Framing::IsoTp));
            }
        }
    };

    for line in raw.replace("SEARCHING...", "").split(['\r', '\n']) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

        // Headers off, multi-frame: "00A" then "0: 43 ..." "1: ..."
        if tokens.len() == 1 && tokens[0].len() == 3 {
            if let Ok(len) = usize::from_str_radix(tokens[0], 16) {
                if partial.iter().any(|(e, _, _)| e.is_empty()) {
                    drop_partial(&mut partial, "");
                }
                next.insert(String::new(), 0);
                partial.push((String::new(), len, Vec::new()));
            }
            continue;
        }
        if let Some(index) = tokens[0].strip_suffix(':') {
            if let Some(bytes) = parse_hex_tokens(&tokens[1..]) {
                // The line numbers count 0 to F and around again.
                let expected = next.entry(String::new()).or_default();
                let in_order = u8::from_str_radix(index, 16).ok() == Some(*expected);
                *expected = (*expected + 1) & 0x0F;
                let open = partial.iter().any(|(e, _, _)| e.is_empty());
                if whole && (!in_order || !open) {
                    drop_partial(&mut partial, "");
                    continue;
                }
                if let Some(p) = partial.iter_mut().find(|(e, _, _)| e.is_empty()) {
                    p.2.extend(bytes);
                }
                finish_if_complete(&mut partial, &mut done, "");
            }
            continue;
        }

        // Work out the header (if any) and the ISO-TP frame.
        let (ecu, frame, iso_tp): (String, &[&str], bool) = if tokens[0].len() == 3 {
            (tokens[0].to_string(), &tokens[1..], true)
        } else if tokens.len() >= 5 && tokens[0] == "18" && tokens[1] == "DA" {
            (tokens[3].to_string(), &tokens[4..], true)
        } else if tokens.len() >= 5 && is_legacy_header(tokens[0], tokens[1]) {
            // legacy header (3 bytes) + data + checksum. KWP says the length in
            // the first byte, or in a fourth one where that says 0.
            let start = if tokens[0] == "80" { 4 } else { 3 };
            (tokens[2].to_string(), &tokens[start..tokens.len() - 1], false)
        } else {
            (String::new(), &tokens[..], false)
        };

        let Some(bytes) = parse_hex_tokens(frame) else {
            continue; // not a data line
        };
        if bytes.is_empty() {
            continue;
        }

        if !iso_tp {
            let framing = if ecu.is_empty() {
                Framing::Bare
            } else {
                Framing::Legacy
            };
            done.push((ecu, bytes, framing));
            continue;
        }

        let pci = bytes[0];
        match pci >> 4 {
            // single frame
            0x0 => {
                let len = (pci & 0x0F) as usize;
                if whole && bytes.len() < 1 + len {
                    drop_partial(&mut partial, &ecu);
                    continue;
                }
                let end = (1 + len).min(bytes.len());
                done.push((ecu, bytes[1..end].to_vec(), Framing::IsoTp));
            }
            // first frame
            0x1 if bytes.len() >= 2 => {
                let len = (((pci & 0x0F) as usize) << 8) | bytes[1] as usize;
                // A new message before the last one ended: that one lost its end.
                if partial.iter().any(|(e, _, _)| *e == ecu) {
                    drop_partial(&mut partial, &ecu);
                }
                next.insert(ecu.clone(), 1);
                partial.push((ecu.clone(), len, bytes[2..].to_vec()));
                finish_if_complete(&mut partial, &mut done, &ecu);
            }
            // consecutive frame
            0x2 => {
                let expected = next.entry(ecu.clone()).or_default();
                let in_order = *expected == pci & 0x0F;
                *expected = (*expected + 1) & 0x0F;
                let open = partial.iter().any(|(e, _, _)| *e == ecu);
                // Out of order, repeated, or with no first frame: the bytes
                // can't be placed.
                if whole && (!in_order || !open) {
                    drop_partial(&mut partial, &ecu);
                    continue;
                }
                if let Some(p) = partial.iter_mut().find(|(e, _, _)| *e == ecu) {
                    p.2.extend_from_slice(&bytes[1..]);
                }
                finish_if_complete(&mut partial, &mut done, &ecu);
            }
            _ => {} // flow control or junk
        }
    }

    if whole {
        // Cut short: the end never came.
        for (ecu, _, _) in std::mem::take(&mut partial) {
            drop_partial(&mut partial, &ecu);
        }
    } else {
        // Keep whatever arrived of messages that were cut short.
        done.extend(partial.into_iter().map(|(e, _, b)| (e, b, Framing::IsoTp)));
    }
    (done, broken)
}

#[cfg(test)]
mod dtc_tests {
    use super::*;

    fn names(codes: &[TroubleCode]) -> Vec<String> {
        codes.iter().map(|c| c.dtc.clone()).collect()
    }

    #[test]
    fn real_golf_no_codes() {
        // Captured from a 2013 Golf 2.5 (engine 7E8 + transmission 7E9).
        let raw = "7E9 02 43 00 \r7E8 02 43 00 \r\r";
        assert!(OBD::decode_trouble_codes(raw, 0x43, false).is_empty());
        let raw = "7E9 02 4A 00 \r7E8 02 4A 00 \r\r";
        assert!(OBD::decode_trouble_codes(raw, 0x4A, true).is_empty());
    }

    #[test]
    fn one_code_single_frame() {
        let raw = "SEARCHING...\r7E8 04 43 01 01 33 \r7E9 02 43 00 \r";
        assert_eq!(
            names(&OBD::decode_trouble_codes(raw, 0x43, false)),
            ["P0133"]
        );
    }

    #[test]
    fn two_codes_with_43_inside_a_code() {
        // P0143 contains the byte 0x43, which the old decoder split on.
        let raw = "7E8 06 43 02 01 43 03 00 \r";
        assert_eq!(
            names(&OBD::decode_trouble_codes(raw, 0x43, false)),
            ["P0143", "P0300"]
        );
    }

    #[test]
    fn multi_frame_from_two_ecus_interleaved() {
        // Engine: 4 codes (10 bytes, multi-frame). Transmission: 1 code.
        let raw =
            "7E8 10 0A 43 04 01 71 01 72 \r7E9 04 43 01 07 30 \r7E8 21 03 00 C1 23 00 00 00 \r";
        assert_eq!(
            names(&OBD::decode_trouble_codes(raw, 0x43, false)),
            ["P0730", "P0171", "P0172", "P0300", "U0123"]
        );
    }

    #[test]
    fn categories_and_permanent_flag() {
        let raw = "7E8 08 4A 03 41 23 81 00 D0 01 \r";
        let codes = OBD::decode_trouble_codes(raw, 0x4A, true);
        assert_eq!(names(&codes), ["C0123", "B0100", "U1001"]);
        assert!(codes.iter().all(|c| c.permanant));
    }

    #[test]
    fn headers_off_formats() {
        assert_eq!(
            names(&OBD::decode_trouble_codes("43 01 01 33 \r", 0x43, false)),
            ["P0133"]
        );
        let raw = "00A \r0: 43 04 01 71 01 72 \r1: 03 00 C1 23 00 00 00 \r";
        assert_eq!(
            names(&OBD::decode_trouble_codes(raw, 0x43, false)),
            ["P0171", "P0172", "P0300", "U0123"]
        );
    }

    #[test]
    fn legacy_protocol_with_headers() {
        // J1850-style: 3 header bytes, 3 DTC slots, checksum.
        let raw = "48 6B 10 43 01 33 03 00 00 00 9A \r";
        assert_eq!(
            names(&OBD::decode_trouble_codes(raw, 0x43, false)),
            ["P0133", "P0300"]
        );
    }

    #[test]
    fn pending_and_errors_are_ignored() {
        assert!(OBD::decode_trouble_codes("NO DATA\r", 0x43, false).is_empty());
        assert!(OBD::decode_trouble_codes("CAN ERROR\r", 0x43, false).is_empty());
        assert!(OBD::decode_trouble_codes("", 0x43, false).is_empty());
        // a 07 reply is not mistaken for stored codes
        assert!(OBD::decode_trouble_codes("7E8 04 47 01 01 33 \r", 0x43, false).is_empty());
        assert_eq!(
            names(&OBD::decode_trouble_codes(
                "7E8 04 47 01 01 33 \r",
                0x47,
                false
            )),
            ["P0133"]
        );
    }
}

#[cfg(test)]
#[path = "dtc_rigorous_tests.rs"]
pub(crate) mod dtc_rigorous_tests;
