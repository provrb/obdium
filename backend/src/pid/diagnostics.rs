use serde::{Deserialize, Serialize};
use sqlite::State;
use std::{default, fmt};

use crate::{
    engine::EngineType,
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
        let con = match sqlite::Connection::open(CODE_DESC_DB_PATH) {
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
fn fuel_system_status(a: u8) -> Option<&'static str> {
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
        let code = self.get_freeze_frame_dtc().into_iter().next()?;
        let supported = self.freeze_frame_supported_pids();
        let preferences = self.unit_preferences;

        let mut readings = Vec::new();
        for (pid, name, reading) in FREEZE_FRAME_PIDS.iter() {
            if supported.as_ref().is_some_and(|s| !s.contains(pid)) {
                continue;
            }
            let Some(bytes) = self.freeze_frame_bytes(*pid) else {
                continue;
            };
            let (a, b) = (bytes[0], bytes.get(1).copied().unwrap_or(0));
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
    fn freeze_frame_supported_pids(&mut self) -> Option<Vec<u8>> {
        let mut supported = Vec::new();
        let mut base = 0x00u8;
        loop {
            let bytes = self.freeze_frame_bytes(base)?;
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

    /// The data bytes of a service 02 reply for `pid`, frame 0: the reply
    /// is `42 <pid> <frame> <data...>`.
    fn freeze_frame_bytes(&mut self, pid: u8) -> Option<Vec<u8>> {
        let raw = self.request_raw(&format!("02{pid:02X}00"));
        reassemble_iso_tp(&raw).into_iter().find_map(|(_, payload, framing)| {
            // Header-less single frames keep their length byte in front.
            let payload = match (framing, payload.first()) {
                (Framing::Bare, Some(len)) if *len as usize == payload.len() - 1 => &payload[1..],
                _ => &payload[..],
            };
            match payload {
                [0x42, p, _frame, data @ ..] if *p == pid && !data.is_empty() => Some(data.to_vec()),
                _ => None,
            }
        })
    }

    /// Get the DTC that caused the freeze frame.
    pub fn get_freeze_frame_dtc(&mut self) -> Vec<TroubleCode> {
        // Reply payload: 42 02 <frame no.> <A> <B>
        let raw = self.request_raw("020200");
        let mut codes = Vec::new();
        for (_, payload, _) in reassemble_iso_tp(&raw) {
            if let [0x42, 0x02, _frame, a, b, ..] = payload[..] {
                if let Some(code) = TroubleCode::from_bytes(a, b, false) {
                    codes.push(code);
                }
            }
        }
        codes
    }

    /// Permanent DTCs (service 0A). These stay until the car's own
    /// monitors confirm the fault is fixed, even after codes are cleared.
    pub fn get_permanant_trouble_codes(&mut self) -> Vec<TroubleCode> {
        let raw = self.request_raw("0A");
        OBD::decode_trouble_codes(&raw, 0x4A, true)
    }

    /// Pending DTCs (service 07): faults seen on the current or last drive
    /// cycle that have not been confirmed yet. They do not turn on the MIL.
    pub fn get_pending_trouble_codes(&mut self) -> Vec<TroubleCode> {
        let raw = self.request_raw("07");
        OBD::decode_trouble_codes(&raw, 0x47, false)
    }

    /// Sends a request and returns the adapter's raw reply text (up to the
    /// `>` prompt), or an empty string on failure.
    ///
    /// In demo mode the reply comes from the recorded requests file, and
    /// while recording it is saved there, like every other request.
    fn request_raw(&mut self, request: &str) -> String {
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
            self.save_request(&command, &Response::new(raw.clone(), raw.clone()));
        }
        raw
    }

    pub fn clear_trouble_codes(&mut self) -> Result<(), Error> {
        let response = self.query(Command::new_svc(b"04"));
        let raw = response.formatted_response.unwrap_or_default();

        // positive response
        if raw == "44" {
            Ok(())
        } else {
            Err(Error::DTCClearFailed(raw))
        }
    }

    // See https://en.wikipedia.org/wiki/OBD-II_PIDs#Service_01_PID_01
    //
    // Common tests include 'comprehensive component monitor, fuel system, misfire'
    // If a response is invalid, Tests will have the name "Unknown"
    pub fn get_common_tests_status(&mut self) -> [Test; 3] {
        let response = self.query(Command::new_pid(b"0101"));
        if *response.get_payload_size() == 0 {
            return [Test::no_data(); 3];
        }

        let byte = response.a_value() as u32;

        // "For bits indicating test availability a bit set to 1
        // indicates available, whilst for bits indicating test completeness
        // a bit set to 0 indicates complete. "

        let components = Test::new(
            "Comprehensive Component Monitor",
            (byte & 0b0000_0100) != 0,
            // '== 0' instead of '!= 0'
            // complete will be true if bit is equal to 0
            (byte & 0b0100_0000) == 0,
        );

        let fuel_system = Test::new(
            "Fuel System",
            (byte & 0b0000_0010) != 0,
            (byte & 0b0010_0000) == 0,
        );

        let misfire = Test::new(
            "Misfire",
            (byte & 0b0000_0001) != 0,
            (byte & 0b0001_0000) == 0,
        );

        [components, fuel_system, misfire]
    }

    // These tests are engine-type specific
    // Tests will differ if the engine type
    // is compression vs. spark ignition
    //
    // For Compression engines, two tests are reserved.
    // If a response is invalid, Tests will have the name "Unknown"
    pub fn get_advanced_tests_status(&mut self) -> [Test; 8] {
        let engine_type = self.get_engine_type();
        let response = self.query(Command::new_pid(b"0101"));
        if *response.get_payload_size() == 0 {
            return [Test::no_data(); 8];
        }

        let c_byte = response.c_value() as u32;
        let d_byte = response.d_value() as u32;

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
                    2 => "PM filter monitoring",
                    3 => "Exhaust Gas Sensor",
                    4 | 6 => "Reserved",
                    5 => "Boost Pressure",
                    7 => "NOx/SCR Monitor ",
                    8 => "NMHC Catalyst",
                    _ => unreachable!(),
                },
                _ => "Unknown",
            };

            *test = Test::new(name, available, complete);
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
        let response = self.query(Command::new_pid(b"0101"));
        (response.a_value() as u32 & 0x80) != 0
    }

    pub fn warm_ups_since_codes_cleared(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0130"))
            .map_no_data(|r| Scalar::new(r.a_value(), Unit::NoData, Some(self.unit_preferences)))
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
        let response = self.query(Command::new_pid(b"0101"));
        response.a_value() as u32 & 0x7F
    }

    /// Stored (confirmed) DTCs, service 03. These are the codes that turn on
    /// the check engine light.
    ///
    /// Always asks every ECU: the MIL count in PID 0101 only reflects the
    /// first ECU to answer, so gating on it can hide e.g. transmission codes.
    pub fn get_trouble_codes(&mut self) -> Vec<TroubleCode> {
        let raw = self.request_raw("03");
        OBD::decode_trouble_codes(&raw, 0x43, false)
    }

    /// The protocol the adapter is actually using (`ATDPN`), e.g. 6 for
    /// ISO 15765-4 CAN 11 bit @500k. After an automatic search the ELM327
    /// prefixes it with `A` (`A6`). `None` if the adapter did not say.
    pub fn active_protocol_number(&mut self) -> Option<u8> {
        let raw = self.request_raw("ATDPN");
        let reply = raw.trim().trim_start_matches(['A', 'a']);
        let digit = reply.chars().next()?;
        digit.to_digit(16).map(|d| d as u8)
    }

    /// Reads the codes of every module that answers UDS (ISO 14229)
    /// service 19 sub-function 02, "report DTCs by status mask".
    ///
    /// Unlike services 03/07/0A, which only cover emissions codes, this
    /// also reaches modules such as ABS, airbag, body or transmission on
    /// cars that speak UDS. It is sent to the functional (broadcast)
    /// address, so every such module answers on its own.
    ///
    /// UDS only exists on CAN (protocols 6 to 9, and the user CAN
    /// protocols B and C). On older cars (J1850, ISO 9141-2, KWP2000) the
    /// request is not sent at all and [`ModuleScanError::NotCan`] is
    /// returned. Read-only: nothing on the car is changed.
    pub fn get_module_trouble_codes(&mut self) -> Result<Vec<ModuleTroubleCode>, ModuleScanError> {
        match self.active_protocol_number() {
            Some(6..=9 | 0xB | 0xC) => {}
            other => return Err(ModuleScanError::NotCan(other)),
        }
        let raw = self.request_raw("1902FF");
        Ok(OBD::decode_uds_dtc_report(&raw))
    }

    /// Decodes replies to UDS `19 02 <mask>` into per-module codes.
    ///
    /// Positive reply: `59 02 <availability mask>` followed by one 4 byte
    /// record per code: `<DTC high> <DTC low> <failure type> <status>`.
    /// The first two bytes are the familiar SAE code (`01 71` = P0171); the
    /// failure type byte refines it (`P0171-00`). Negative replies
    /// (`7F 19 <reason>`) and records with no status bit set are skipped.
    pub fn decode_uds_dtc_report(raw: &str) -> Vec<ModuleTroubleCode> {
        let mut codes: Vec<ModuleTroubleCode> = Vec::new();
        for (ecu, payload, _) in reassemble_iso_tp(raw) {
            let [0x59, 0x02, _availability, records @ ..] = &payload[..] else {
                continue;
            };
            for record in records.chunks_exact(4) {
                let (failure_type, status) = (record[2], record[3]);
                if status == 0 {
                    continue;
                }
                let Some(code) = TroubleCode::from_bytes(record[0], record[1], false) else {
                    continue;
                };
                let duplicate = codes.iter().any(|c| {
                    c.ecu == ecu && c.code.dtc == code.dtc && c.failure_type == failure_type
                });
                if !duplicate {
                    codes.push(ModuleTroubleCode {
                        ecu: ecu.clone(),
                        code,
                        failure_type,
                        status,
                    });
                }
            }
        }
        codes
    }

    /// Decodes an ELM327 reply to service 03, 07 or 0A into trouble codes.
    ///
    /// `reply_service` is the positive reply byte (0x43, 0x47 or 0x4A).
    /// Handles CAN (11 and 29 bit headers, single and multi-frame ISO-TP,
    /// several ECUs answering at once) and the older J1850/ISO 9141/KWP
    /// format. Codes reported by several ECUs are listed once.
    pub fn decode_trouble_codes(raw: &str, reply_service: u8, permanant: bool) -> Vec<TroubleCode> {
        let mut codes: Vec<TroubleCode> = Vec::new();
        let mut push = |a: u8, b: u8| {
            if let Some(code) = TroubleCode::from_bytes(a, b, permanant) {
                if !codes.iter().any(|c| c.dtc == code.dtc) {
                    codes.push(code);
                }
            }
        };

        let messages: Vec<_> = reassemble_iso_tp(raw)
            .into_iter()
            .filter(|(_, payload, _)| payload.first() == Some(&reply_service))
            .collect();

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

        codes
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

/// A code read from one module over UDS (see
/// [`OBD::get_module_trouble_codes`]).
#[derive(Debug, Clone)]
pub struct ModuleTroubleCode {
    /// The module's CAN response address (`7E9`, or `10` in a 29 bit
    /// `18 DA F1 10` header). Empty if the adapter printed no headers.
    pub ecu: String,
    pub code: TroubleCode,
    /// ISO 14229 failure type byte: `00` = no detail, otherwise what kind
    /// of fault (e.g. `1C` = circuit voltage out of range).
    pub failure_type: u8,
    /// ISO 14229 DTC status byte.
    pub status: u8,
}

impl ModuleTroubleCode {
    /// Status bit 0: the last test of this fault failed.
    pub fn test_failed(&self) -> bool {
        self.status & 0x01 != 0
    }
    /// Status bit 2: failed this or the last operation cycle, not yet
    /// confirmed. The UDS counterpart of a service 07 pending code.
    pub fn pending(&self) -> bool {
        self.status & 0x04 != 0
    }
    /// Status bit 3: confirmed and stored. The UDS counterpart of a
    /// service 03 stored code.
    pub fn confirmed(&self) -> bool {
        self.status & 0x08 != 0
    }
    /// Status bit 7: the module asks for a warning light.
    pub fn warning_light(&self) -> bool {
        self.status & 0x80 != 0
    }
    /// `P0171-00` style: the SAE code plus the failure type byte.
    pub fn full_code(&self) -> String {
        format!("{}-{:02X}", self.code.dtc, self.failure_type)
    }
}

/// Why [`OBD::get_module_trouble_codes`] did not scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleScanError {
    /// The vehicle does not talk CAN, so it has no UDS. Holds the protocol
    /// number the adapter reported, if any.
    NotCan(Option<u8>),
}

impl fmt::Display for ModuleScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModuleScanError::NotCan(Some(p)) => write!(
                f,
                "this vehicle uses OBD protocol {p:X}, not CAN, so it has no UDS module scan; only emissions codes can be read"
            ),
            ModuleScanError::NotCan(None) => write!(
                f,
                "the adapter did not report a CAN protocol, so the UDS module scan was skipped"
            ),
        }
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

/// Whether a legacy message (header, data, check byte) arrived whole.
/// ISO 9141-2 and KWP end with the sum of all bytes, J1850 with a CRC-8.
fn legacy_check_ok(bytes: &[u8]) -> bool {
    let Some((check, message)) = bytes.split_last() else {
        return false;
    };
    let sum = message.iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
    sum == *check || j1850_crc(message) == *check
}

fn j1850_crc(message: &[u8]) -> u8 {
    !message.iter().fold(0xFFu8, |crc, byte| {
        (0..8).fold(crc ^ byte, |crc, _| {
            if crc & 0x80 != 0 {
                (crc << 1) ^ 0x1D
            } else {
                crc << 1
            }
        })
    })
}

/// Splits a reply into lines of tokens. Some ELM327 clones break a legacy
/// message over two lines (`48 6B 0A 41 05 88` then `8B`); those are joined
/// again, but only when the check byte proves that they belong together.
fn reply_lines(raw: &str) -> Vec<Vec<&str>> {
    let lines: Vec<Vec<&str>> = raw
        .split(['\r', '\n'])
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|tokens| !tokens.is_empty())
        .collect();
    let has_header = |t: &[&str]| t.len() >= 2 && is_legacy_header(t[0], t[1]);
    let is_whole = |t: &[&str]| parse_hex_tokens(t).is_some_and(|b| legacy_check_ok(&b));

    let mut result = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let mut line = lines[i].clone();
        i += 1;
        if has_header(&line) && !is_whole(&line) {
            let mut joined = line.clone();
            for (offset, next) in lines[i..].iter().enumerate() {
                if has_header(next) || parse_hex_tokens(next).is_none() {
                    break;
                }
                joined.extend(next);
                if is_whole(&joined) {
                    line = joined;
                    i += offset + 1;
                    break;
                }
            }
        }
        result.push(line);
    }
    result
}

/// The messages of a J1850 / ISO 9141-2 / KWP reply as `(ecu, payload)`,
/// without header and check byte. Damaged messages are left out. `None` if
/// the reply has no such header at all, i.e. it is CAN or adapter text.
pub(crate) fn legacy_messages(raw: &str) -> Option<Vec<(String, Vec<u8>)>> {
    let raw = raw.replace("SEARCHING...", "");
    let lines: Vec<_> = reply_lines(&raw)
        .into_iter()
        .filter(|t| t.len() >= 2 && is_legacy_header(t[0], t[1]))
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(
        lines
            .iter()
            .filter_map(|tokens| {
                let bytes = parse_hex_tokens(tokens)?;
                (bytes.len() >= 5 && legacy_check_ok(&bytes))
                    .then(|| (tokens[2].to_string(), bytes[3..bytes.len() - 1].to_vec()))
            })
            .collect(),
    )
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
    // ecu -> (expected length, bytes so far)
    let mut partial: Vec<(String, usize, Vec<u8>)> = Vec::new();
    let mut done: Vec<(String, Vec<u8>, Framing)> = Vec::new();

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

    let raw = raw.replace("SEARCHING...", "");
    for tokens in reply_lines(&raw) {

        // Headers off, multi-frame: "00A" then "0: 43 ..." "1: ..."
        if tokens.len() == 1 && tokens[0].len() == 3 {
            if let Ok(len) = usize::from_str_radix(tokens[0], 16) {
                partial.retain(|(e, _, _)| !e.is_empty());
                partial.push((String::new(), len, Vec::new()));
            }
            continue;
        }
        if tokens[0].ends_with(':') {
            if let Some(bytes) = parse_hex_tokens(&tokens[1..]) {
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
            // legacy header (3 bytes) + data + checksum
            (tokens[2].to_string(), &tokens[3..tokens.len() - 1], false)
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
                let end = (1 + len).min(bytes.len());
                done.push((ecu, bytes[1..end].to_vec(), Framing::IsoTp));
            }
            // first frame
            0x1 if bytes.len() >= 2 => {
                let len = (((pci & 0x0F) as usize) << 8) | bytes[1] as usize;
                partial.retain(|(e, _, _)| *e != ecu);
                partial.push((ecu.clone(), len, bytes[2..].to_vec()));
                finish_if_complete(&mut partial, &mut done, &ecu);
            }
            // consecutive frame
            0x2 => {
                if let Some(p) = partial.iter_mut().find(|(e, _, _)| *e == ecu) {
                    p.2.extend_from_slice(&bytes[1..]);
                }
                finish_if_complete(&mut partial, &mut done, &ecu);
            }
            _ => {} // flow control or junk
        }
    }

    // Keep whatever arrived of messages that were cut short.
    done.extend(partial.into_iter().map(|(e, _, b)| (e, b, Framing::IsoTp)));
    done
}

/// Replies recorded from a 2003 Honda CR-V (ISO 9141-2) with an ELM327 v1.5
/// Wi-Fi clone.
#[cfg(test)]
mod legacy_reply_tests {
    use super::*;
    use crate::Response;

    fn parse(raw: &str) -> Response {
        OBD::new().parse_pid_response(raw).unwrap()
    }

    #[test]
    fn reads_live_values() {
        let rpm = parse("48 6B 0A 41 0C 0B 1B 30 \r\r");
        assert_eq!((rpm.a_value(), rpm.b_value()), (11.0, 27.0));
        assert_eq!(parse("BUS INIT: OK\r48 6B 0A 41 05 85 88 \r\r").a_value(), 133.0);
        assert_eq!(parse("48 6B 0A 41 0D 00 0B \r\r").get_payload_size(), &3);
    }

    #[test]
    fn joins_a_message_split_over_two_lines() {
        assert_eq!(parse("48 6B 0A 41 05 88 \r8B \r").a_value(), 136.0);
        // Leftovers of another reply after a whole message are ignored.
        let timing = parse("48 6B 0A 41 0E 90 9C \rA0 00 74 \r\r");
        assert_eq!(timing.get_payload().as_deref(), Some("41 0E 90"));
        // Also for trouble codes.
        let codes = OBD::decode_trouble_codes("48 6B 0A 43 12 14 00 00 00 00 \r26 \r", 0x43, false);
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0].dtc, "P1214");
    }

    #[test]
    fn damaged_or_refused_replies_are_no_data() {
        for raw in ["48 6B 0A 41 0C 0B 1B \r", "83 F1 11 7F 01 12 17 \r"] {
            assert_eq!(parse(raw).get_payload_size(), &0, "{raw}");
        }
    }

    #[test]
    fn supported_pids_leave_out_the_check_byte() {
        let response = parse("48 6B 0A 41 00 98 3E A0 00 74 \r\r");
        let pids = OBD::new().parse_supported_pids(&response, "4100", 0);
        assert_eq!(
            pids["0A"],
            ["01", "04", "05", "0B", "0C", "0D", "0E", "0F", "11", "13"]
        );
    }

    #[test]
    fn j1850_crc_matches_the_standard_check_value() {
        assert_eq!(j1850_crc(b"123456789"), 0x4B);
    }
}

#[cfg(test)]
mod uds_module_tests {
    use super::*;

    fn summary(codes: &[ModuleTroubleCode]) -> Vec<(String, String, u8)> {
        codes
            .iter()
            .map(|c| (c.ecu.clone(), c.full_code(), c.status))
            .collect()
    }

    #[test]
    fn single_frame_from_one_module() {
        // Engine: P0171-00, confirmed + test failed + warning light.
        let raw = "7E8 07 59 02 FF 01 71 00 89 \r";
        let codes = OBD::decode_uds_dtc_report(raw);
        assert_eq!(summary(&codes), [("7E8".into(), "P0171-00".into(), 0x89)]);
        assert!(codes[0].confirmed() && codes[0].test_failed() && codes[0].warning_light());
        assert!(!codes[0].pending());
    }

    #[test]
    fn several_modules_multi_frame_and_a_refusal() {
        // Module 7E9: 3 codes (15 bytes) over ISO-TP multi-frame, while
        // module 7EA refuses (7F 19 11 = service not supported).
        let raw = "7E9 10 0F 59 02 FF 41 21 1C \r\
                   7EA 03 7F 19 11 \r\
                   7E9 21 08 50 16 00 04 D0 01 \r\
                   7E9 22 13 09 00 00 00 00 00 \r";
        let codes = OBD::decode_uds_dtc_report(raw);
        assert_eq!(
            summary(&codes),
            [
                ("7E9".into(), "C0121-1C".into(), 0x08),
                ("7E9".into(), "C1016-00".into(), 0x04),
                ("7E9".into(), "U1001-13".into(), 0x09),
            ]
        );
        assert!(codes[0].confirmed());
        assert!(codes[1].pending() && !codes[1].confirmed());
    }

    #[test]
    fn twenty_nine_bit_headers() {
        let raw = "18 DA F1 10 07 59 02 FF 07 30 00 08 \r";
        assert_eq!(
            summary(&OBD::decode_uds_dtc_report(raw)),
            [("10".into(), "P0730-00".into(), 0x08)]
        );
    }

    #[test]
    fn no_codes_and_adapter_text_give_nothing() {
        for raw in ["7E8 03 59 02 FF \r", "NO DATA\r", "CAN ERROR\r", "7E8 03 7F 19 31 \r", ""] {
            assert!(OBD::decode_uds_dtc_report(raw).is_empty(), "{raw:?}");
        }
    }

    #[test]
    fn records_without_status_or_padding_are_skipped() {
        let raw = "7E8 0B 59 02 FF 01 71 00 00 00 00 00 08 \r";
        assert!(OBD::decode_uds_dtc_report(raw).is_empty());
    }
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
mod dtc_rigorous_tests;
