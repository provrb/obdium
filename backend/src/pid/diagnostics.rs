use serde::{Deserialize, Serialize};
use sqlite::State;
use std::{default, fmt};

use crate::{
    engine::EngineType,
    scalar::{Scalar, Unit},
    Command, Error, CODE_DESC_DB_PATH, OBD,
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

impl OBD {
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
    fn request_raw(&mut self, request: &str) -> String {
        if let Err(err) = self.send_command(&mut Command::new_arb(request)) {
            println!("when requesting {request}: {err}");
            return String::new();
        }
        self.read_until(b'>').unwrap_or_default()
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
    // Common tests incldue 'components, fuel system, misfire'"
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
            "Components",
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

    for line in raw.replace("SEARCHING...", "").split(['\r', '\n']) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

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
