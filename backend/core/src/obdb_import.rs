//! Restricted offline importer for OBDb v3 Mode 22 command definitions.
//! Selection is offline only, not a transport authorization boundary.

use crate::ddt_field::{DecodeError, ReadProfile};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_BYTES: usize = 64 * 1024;
const MAX_SIGNALS: usize = 128;
pub(crate) const MAX_SIGNALSET_BYTES: usize = 4 * 1024 * 1024;
const MAX_COMMANDS: usize = 4096;
const DEFAULT_PRIORITY: u8 = 0x18;
const DEFAULT_TESTER: u8 = 0xf1;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ObdbError {
    #[error("OBDb command exceeds byte limit")]
    TooLarge,
    #[error("Invalid or unsupported OBDb command JSON")]
    InvalidJson,
    #[error("Unsupported OBDb command or signal semantics")]
    Unsupported,
    #[error("No matching command in signalset")]
    NotFound,
    #[error("Ambiguous command selection in signalset")]
    Ambiguous,
    #[error("A verified model year is required to apply the source filter")]
    YearRequired,
    #[error("Unexpected response address")]
    SourceMismatch,
    #[error("Measurement outside declared range: {0}")]
    OutsideRange(String),
    #[error("Non-finite scaled measurement")]
    NonFinite,
    #[error("Normalized profile: {0}")]
    Profile(#[from] DecodeError),
}

/// 11-bit and 29-bit identifiers are distinct even when numerically equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanId {
    Standard(u16),
    Extended(u32),
}

/// CAN identifier plus the ISO-TP extended-addressing byte, when used.
/// Several ECUs can share one identifier and differ only by this byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EcuAddress {
    pub id: CanId,
    pub extension: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    hdr: String,
    rax: String,
    #[serde(default)]
    pri: Option<String>,
    #[serde(default)]
    tst: Option<String>,
    #[serde(default)]
    eax: Option<String>,
    cmd: Service,
    freq: f64,
    #[serde(default)]
    fcm1: bool,
    #[serde(default)]
    filter: Option<YearFilter>,
    #[serde(default)]
    dbg: bool,
    #[serde(default)]
    dbgfilter: Option<YearFilter>,
    signals: Vec<Signal>,
}

/// OBDb model years. `from` later than `to` means outside the gap between them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YearFilter {
    #[serde(default)]
    pub from: Option<u16>,
    #[serde(default)]
    pub to: Option<u16>,
    #[serde(default)]
    pub years: Vec<u16>,
}

impl YearFilter {
    pub fn contains(&self, year: u16) -> bool {
        let in_range = match (self.from, self.to) {
            (Some(from), Some(to)) if from <= to => (from..=to).contains(&year),
            (Some(from), Some(to)) => year >= from || year <= to,
            (Some(from), None) => year >= from,
            (None, Some(to)) => year <= to,
            (None, None) => false,
        };
        in_range || self.years.contains(&year)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Service {
    #[serde(rename = "22")]
    did: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signal {
    id: String,
    name: String,
    #[serde(default, rename = "path")]
    _path: Option<String>,
    #[serde(default, rename = "description")]
    _description: Option<String>,
    #[serde(default, rename = "suggestedMetric")]
    _suggested_metric: Option<String>,
    #[serde(default)]
    hidden: bool,
    fmt: Format,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Format {
    #[serde(default)]
    bix: usize,
    len: usize,
    #[serde(default)]
    blsb: bool,
    #[serde(default)]
    sign: bool,
    #[serde(default)]
    min: f64,
    max: f64,
    #[serde(default = "one")]
    mul: f64,
    #[serde(default = "one")]
    div: f64,
    #[serde(default)]
    add: f64,
    #[serde(default)]
    nullmin: Option<f64>,
    #[serde(default)]
    nullmax: Option<f64>,
    unit: String,
}

fn one() -> f64 {
    1.0
}

fn hex<T: TryFrom<u32>>(text: &str, width: usize) -> Option<T> {
    if text.len() != width || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    T::try_from(value).ok()
}

/// Outer `None` is malformed; inner `None` is absent.
fn optional_byte(text: Option<&str>) -> Option<Option<u8>> {
    match text {
        None => Some(None),
        Some(text) => hex(text, 2).map(Some),
    }
}

fn standard_id(text: &str) -> Option<CanId> {
    let id: u16 = hex(text, 3)?;
    // 7DF is the functional broadcast, never a single ECU.
    (id <= 0x7ff && id != 0x7df).then_some(CanId::Standard(id))
}

fn extended_id(priority: u8, low: u32) -> CanId {
    CanId::Extended((u32::from(priority) << 24) | low)
}

#[derive(Clone, Copy)]
struct Routing {
    priority: Option<u8>,
    tester: Option<u8>,
    extension: Option<u8>,
}

impl Routing {
    fn parse(pri: Option<&str>, tst: Option<&str>, eax: Option<&str>) -> Option<Self> {
        let priority = optional_byte(pri)?;
        if priority.is_some_and(|value| value > 0x1f) {
            return None;
        }
        Some(Self {
            priority,
            tester: optional_byte(tst)?,
            extension: optional_byte(eax)?,
        })
    }

    fn request(self, hdr: &str) -> Option<EcuAddress> {
        let id = if hdr.len() == 3 {
            if self.priority.is_some() || (self.tester.is_some() && self.extension.is_none()) {
                return None;
            }
            standard_id(hdr)?
        } else {
            let middle: u32 = hex(hdr, 4)?;
            // DBxx is functional addressing, never a single ECU.
            if self.extension.is_some() || middle >> 8 == 0xdb {
                return None;
            }
            let tester = u32::from(self.tester.unwrap_or(DEFAULT_TESTER));
            let priority = self.priority.unwrap_or(DEFAULT_PRIORITY);
            extended_id(priority, (middle << 8) | tester)
        };
        Some(EcuAddress {
            id,
            extension: self.extension,
        })
    }

    fn response(self, hdr: &str, rax: &str) -> Option<EcuAddress> {
        if hdr.len() == 3 {
            // Extended-addressing replies carry the tester address.
            let tester = self.tester.unwrap_or(DEFAULT_TESTER);
            return Some(EcuAddress {
                id: standard_id(rax)?,
                extension: self.extension.map(|_| tester),
            });
        }
        let id = match rax.len() {
            2 if self.tester.unwrap_or(DEFAULT_TESTER) == DEFAULT_TESTER => {
                let ecu: u32 = hex(rax, 2)?;
                let priority = self.priority.unwrap_or(DEFAULT_PRIORITY);
                extended_id(priority, 0x00da_f100 | ecu)
            }
            // Without a priority the source means any priority: not one exact reply.
            6 => extended_id(self.priority?, hex(rax, 6)?),
            8 => {
                let id: u32 = hex(rax, 8)?;
                (id <= 0x1fff_ffff).then_some(CanId::Extended(id))?
            }
            _ => return None,
        };
        Some(EcuAddress {
            id,
            extension: None,
        })
    }
}

fn valid_name(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
}

/// Map an MSB-first OBDb bit position to a ReadProfile byte container.
/// Returns first data byte, container width and least significant bit offset.
fn container(format: &Format) -> Option<(usize, usize, usize)> {
    if !(1..=32).contains(&format.len) {
        return None;
    }
    let used = format.bix % 8 + format.len;
    let width = used.div_ceil(8);
    // Byte reversal covers only len bits; a field spilling past it is undefined.
    if width > 4 || (format.blsb && format.len > 8 && width != format.len.div_ceil(8)) {
        return None;
    }
    Some((format.bix / 8, width, width * 8 - used))
}

#[derive(Debug, Clone)]
struct Scale {
    name: String,
    min: f64,
    max: f64,
    mul: f64,
    div: f64,
    add: f64,
    null_min: Option<f64>,
    null_max: Option<f64>,
}

impl Scale {
    /// `None` is the source's explicit "no value" marker, never a measured zero.
    fn apply(&self, id: &str, raw: i64) -> Result<Option<f64>, ObdbError> {
        let value = raw as f64 * self.mul / self.div + self.add;
        if !value.is_finite() {
            return Err(ObdbError::NonFinite);
        }
        // The source compares null bounds after limiting the value to its range.
        let limited = if self.max > self.min {
            value.clamp(self.min, self.max)
        } else {
            value
        };
        let below = |bound: f64| limited <= bound + f64::EPSILON;
        let above = |bound: f64| limited >= bound - f64::EPSILON;
        if self.null_min.is_some_and(below) || self.null_max.is_some_and(above) {
            return Ok(None);
        }
        // Never publish a limited value as if the ECU had reported it.
        if limited != value {
            return Err(ObdbError::OutsideRange(id.to_owned()));
        }
        Ok(Some(value))
    }
}

/// One supported read definition. Metadata only; no command construction.
#[derive(Debug, Clone)]
pub struct ObdbRead {
    pub request: EcuAddress,
    pub response: EcuAddress,
    pub did: u16,
    /// A transport must enable CAN flow control or refuse the read.
    pub flow_control: bool,
    /// Marked for response debugging: treat as unconfirmed, not validated.
    pub debug: bool,
    /// Undocumented source metadata. Not evidence of model-year support.
    pub debug_years: Option<YearFilter>,
    /// Shortest payload holding every field, not the ECU's actual length.
    pub minimum_response_bytes: usize,
    fields: Vec<Value>,
    scales: Vec<Scale>,
}

impl ObdbRead {
    fn from_command(command: Command, model_year: Option<u16>) -> Result<Self, ObdbError> {
        if let Some(filter) = &command.filter {
            let year = model_year.ok_or(ObdbError::YearRequired)?;
            if !filter.contains(year) {
                return Err(ObdbError::NotFound);
            }
        }
        let routing = Routing::parse(
            command.pri.as_deref(),
            command.tst.as_deref(),
            command.eax.as_deref(),
        )
        .ok_or(ObdbError::Unsupported)?;
        let request = routing
            .request(&command.hdr)
            .ok_or(ObdbError::Unsupported)?;
        let response = routing
            .response(&command.hdr, &command.rax)
            .ok_or(ObdbError::Unsupported)?;
        let did: u16 = hex(&command.cmd.did, 4).ok_or(ObdbError::Unsupported)?;
        if request.id == response.id
            || did == 0xf190
            || !command.freq.is_finite()
            || command.freq <= 0.0
            || command.signals.is_empty()
            || command.signals.len() > MAX_SIGNALS
        {
            return Err(ObdbError::Unsupported);
        }

        let mut fields = Vec::new();
        let mut scales = Vec::new();
        let mut minimum_response_bytes = 0;
        for signal in command.signals {
            let f = signal.fmt;
            let numbers = [f.min, f.max, f.mul, f.div, f.add];
            let nulls = [f.nullmin, f.nullmax];
            if signal.hidden
                || !valid_name(&signal.name)
                || !numbers.iter().all(|number| number.is_finite())
                || !nulls.iter().flatten().all(|number| number.is_finite())
                || f.div == 0.0
            {
                return Err(ObdbError::Unsupported);
            }
            let (byte, width, lsb_offset) = container(&f).ok_or(ObdbError::Unsupported)?;
            // OBDb indexes data bytes after the positive service/DID.
            // ReadProfile uses one-based positions in the complete payload.
            let first_byte = byte.checked_add(4).ok_or(ObdbError::Unsupported)?;
            let end = byte.checked_add(3 + width).ok_or(ObdbError::Unsupported)?;
            minimum_response_bytes = minimum_response_bytes.max(end);
            let little = f.blsb && f.len > 8;
            fields.push(json!({
                "name": signal.id, "unit": f.unit,
                "first_byte": first_byte, "byte_width": width,
                "endian": if little { "little" } else { "big" },
                "bit_window": {"lsb_offset": lsb_offset, "bit_count": f.len},
                "signed": f.sign, "step": 1.0, "offset": 0.0, "divisor": 1.0
            }));
            scales.push(Scale {
                name: signal.name,
                min: f.min,
                max: f.max,
                mul: f.mul,
                div: f.div,
                add: f.add,
                null_min: f.nullmin,
                null_max: f.nullmax,
            });
        }
        let read = Self {
            request,
            response,
            did,
            flow_control: command.fcm1,
            debug: command.dbg,
            debug_years: command.dbgfilter,
            minimum_response_bytes,
            fields,
            scales,
        };
        // Reject fields the shared decoder cannot represent before offering them.
        read.profile(minimum_response_bytes)?;
        Ok(read)
    }

    fn profile(&self, response_bytes: usize) -> Result<ReadProfile, ObdbError> {
        let normalized = json!({
            "did": self.did, "response_bytes": response_bytes, "fields": self.fields
        });
        let encoded = serde_json::to_vec(&normalized).map_err(|_| ObdbError::InvalidJson)?;
        Ok(ReadProfile::from_json(&encoded)?)
    }

    /// Bind the independently verified length of the reassembled response.
    pub fn bind(self, exact_response_bytes: usize) -> Result<ObdbReadProfile, ObdbError> {
        let profile = self.profile(exact_response_bytes)?;
        Ok(ObdbReadProfile {
            read: self,
            profile,
        })
    }

    /// Bind the length of a complete payload reassembled by ISO-TP or DoIP.
    /// The transport proves the length; the source only bounds it from below,
    /// so this does not identify the ECU variant as an exact length would.
    pub fn bind_observed(self, response: &[u8]) -> Result<ObdbReadProfile, ObdbError> {
        let length = response.len().max(self.minimum_response_bytes);
        self.bind(length)
    }
}

/// Reads for one ECU, with the reason for every definition left out.
#[derive(Debug)]
pub struct ObdbSelection {
    pub reads: Vec<ObdbRead>,
    pub rejected: Vec<(u16, ObdbError)>,
}

/// Select the Mode 22 reads a v3 signalset defines for one ECU and model year.
/// The caller must choose the signalset from verified vehicle identity and
/// establish rights. Never pick the first variant or infer a missing year.
pub fn select_reads(
    bytes: &[u8],
    request: EcuAddress,
    model_year: Option<u16>,
) -> Result<ObdbSelection, ObdbError> {
    let mut candidates: BTreeMap<u16, Vec<Value>> = BTreeMap::new();
    for command in signalset_commands(bytes)? {
        let hdr = command
            .get("hdr")
            .and_then(Value::as_str)
            .ok_or(ObdbError::InvalidJson)?;
        if !matches!(hdr.len(), 3 | 4) || hex::<u32>(hdr, hdr.len()).is_none() {
            return Err(ObdbError::InvalidJson);
        }
        let text = |key: &str| command.get(key).and_then(Value::as_str);
        let target = Routing::parse(text("pri"), text("tst"), text("eax"))
            .and_then(|routing| routing.request(hdr));
        if target != Some(request) {
            continue;
        }
        let service = command
            .get("cmd")
            .and_then(Value::as_object)
            .ok_or(ObdbError::InvalidJson)?;
        // Other service commands cannot participate in this read.
        let Some(identifier) = service.get("22") else {
            continue;
        };
        let did: u16 = identifier
            .as_str()
            .and_then(|did| hex(did, 4))
            .ok_or(ObdbError::InvalidJson)?;
        // With an unknown year every variant remains a candidate.
        let excluded = command
            .get("filter")
            .and_then(|filter| YearFilter::deserialize(filter).ok())
            .zip(model_year)
            .is_some_and(|(filter, year)| !filter.contains(year));
        if !excluded {
            candidates.entry(did).or_default().push(command);
        }
    }

    let mut selection = ObdbSelection {
        reads: Vec::new(),
        rejected: Vec::new(),
    };
    for (did, mut variants) in candidates {
        let result = match (variants.pop(), variants.is_empty()) {
            (Some(command), true) => serde_json::from_value(command)
                .map_err(|_| ObdbError::InvalidJson)
                .and_then(|command| ObdbRead::from_command(command, model_year)),
            // Even an unsupported or differently routed duplicate is ambiguous.
            _ => Err(ObdbError::Ambiguous),
        };
        match result {
            Ok(read) => selection.reads.push(read),
            Err(error) => selection.rejected.push((did, error)),
        }
    }
    Ok(selection)
}

fn signalset_commands(bytes: &[u8]) -> Result<Vec<Value>, ObdbError> {
    if bytes.len() > MAX_SIGNALSET_BYTES {
        return Err(ObdbError::TooLarge);
    }
    // Value would otherwise collapse duplicate object keys before selection.
    serde_json::from_slice::<UniqueJson>(bytes).map_err(|_| ObdbError::InvalidJson)?;
    let root: Value = serde_json::from_slice(bytes).map_err(|_| ObdbError::InvalidJson)?;
    let Value::Object(mut root) = root else {
        return Err(ObdbError::InvalidJson);
    };
    // Never discard root session requirements or unknown context.
    for (key, value) in &root {
        match key.as_str() {
            "notice" if value.is_string() => {}
            "ecu" | "signalGroups" | "synthetics" | "commands" if value.is_array() => {}
            _ => return Err(ObdbError::Unsupported),
        }
    }
    let Some(Value::Array(commands)) = root.remove("commands") else {
        return Err(ObdbError::InvalidJson);
    };
    if commands.len() > MAX_COMMANDS {
        return Err(ObdbError::TooLarge);
    }
    Ok(commands)
}

/// A read bound to its verified response length, for offline correlation only.
#[derive(Debug)]
pub struct ObdbReadProfile {
    read: ObdbRead,
    profile: ReadProfile,
}

#[derive(Debug, PartialEq)]
pub struct ObdbMeasurement<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub unit: &'a str,
    pub raw: i64,
    /// `None` when the source defines the reported value as "no value".
    pub value: Option<f64>,
}

impl ObdbReadProfile {
    /// Import an isolated command object, not a whole signalset.
    /// The caller must independently verify enclosing signalset context,
    /// provenance, rights, ECU identity, and exact reassembled response length.
    /// Reject year filters, session changes, enumerations and other unsupported
    /// keys, rather than approximating.
    pub fn from_command_json(bytes: &[u8], exact_response_bytes: usize) -> Result<Self, ObdbError> {
        if bytes.len() > MAX_BYTES {
            return Err(ObdbError::TooLarge);
        }
        let command: Command = serde_json::from_slice(bytes).map_err(|_| ObdbError::InvalidJson)?;
        ObdbRead::from_command(command, None)?.bind(exact_response_bytes)
    }

    /// Select one explicit request/response/DID from a bounded v3 signalset.
    pub fn from_signalset_json(
        bytes: &[u8],
        request: EcuAddress,
        response: EcuAddress,
        did: u16,
        model_year: Option<u16>,
        exact_response_bytes: usize,
    ) -> Result<Self, ObdbError> {
        let selection = select_reads(bytes, request, model_year)?;
        let rejected = selection.rejected.into_iter().find(|(id, _)| *id == did);
        if let Some((_, error)) = rejected {
            return Err(error);
        }
        let read = selection
            .reads
            .into_iter()
            .find(|read| read.did == did)
            .ok_or(ObdbError::NotFound)?;
        if read.response != response {
            return Err(ObdbError::SourceMismatch);
        }
        read.bind(exact_response_bytes)
    }

    pub fn read(&self) -> &ObdbRead {
        &self.read
    }

    /// The source and bytes must be from the same complete reassembled reply.
    /// Range violations are errors, never clamped into plausible measurements.
    pub fn decode(
        &self,
        source: EcuAddress,
        response: &[u8],
    ) -> Result<Vec<ObdbMeasurement<'_>>, ObdbError> {
        if source != self.read.response {
            return Err(ObdbError::SourceMismatch);
        }
        let raw = self.profile.decode(response)?;
        raw.into_iter()
            .zip(&self.read.scales)
            .map(|(measurement, scale)| {
                Ok(ObdbMeasurement {
                    id: measurement.name,
                    name: &scale.name,
                    unit: measurement.unit,
                    raw: measurement.raw,
                    value: scale.apply(measurement.name, measurement.raw)?,
                })
            })
            .collect()
    }
}

// Validate uniqueness throughout the bounded JSON before building a Value.
// serde_json's normal recursion limit remains enabled.
struct UniqueJson;

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueVisitor)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = UniqueJson;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON without duplicate object keys")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
        Ok(UniqueJson)
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
        Ok(UniqueJson)
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
        Ok(UniqueJson)
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
        Ok(UniqueJson)
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
        Ok(UniqueJson)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(UniqueJson)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while seq.next_element::<UniqueJson>()?.is_some() {}
        Ok(UniqueJson)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate object key"));
            }
            map.next_value::<UniqueJson>()?;
        }
        Ok(UniqueJson)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: EcuAddress = EcuAddress {
        id: CanId::Standard(0x700),
        extension: None,
    };
    const REPLY: EcuAddress = EcuAddress {
        id: CanId::Standard(0x708),
        extension: None,
    };

    fn command() -> Value {
        json!({
            "hdr": "700", "rax": "708", "cmd": {"22": "1234"}, "freq": 1,
            "signals": [{
                "id": "SYNTHETIC_1", "name": "Synthetic measurement",
                "fmt": {"len": 16, "min": -100, "max": 1000, "mul": 2,
                    "div": 5, "add": 10, "unit": "scalar"}
            }]
        })
    }

    fn import(value: Value) -> Result<ObdbReadProfile, ObdbError> {
        ObdbReadProfile::from_command_json(&serde_json::to_vec(&value).unwrap(), 5)
    }

    #[test]
    fn scaling_is_obdb_order_not_ddt_order() {
        let p = import(command()).unwrap();
        assert_eq!(p.read().request, REQUEST);
        assert_eq!(p.read().response, REPLY);
        let values = p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 100]).unwrap();
        assert_eq!(values[0].raw, 100);
        assert_eq!(values[0].value, Some(50.0));
        assert_eq!(values[0].unit, "scalar");
        assert_eq!(values[0].id, "SYNTHETIC_1");
    }

    #[test]
    fn offset_endian_and_signed_data() {
        let mut c = command();
        c["signals"][0]["fmt"] = json!({
            "bix": 8, "len": 16, "blsb": true, "sign": true,
            "min": -32768, "max": 32767, "unit": "scalar"
        });
        let p = ObdbReadProfile::from_command_json(&serde_json::to_vec(&c).unwrap(), 6).unwrap();
        let values = p.decode(REPLY, &[0x62, 0x12, 0x34, 0xff, 0, 0x80]).unwrap();
        assert_eq!(values[0].raw, -32768);
        assert_eq!(values[0].value, Some(-32768.0));
    }

    #[test]
    fn exact_source_service_did_length_and_pending_are_preserved() {
        let p = import(command()).unwrap();
        assert_eq!(
            p.decode(REQUEST, &[0x62, 0x12, 0x34, 0, 100]),
            Err(ObdbError::SourceMismatch)
        );
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x35, 0, 100]),
            Err(ObdbError::Profile(DecodeError::ResponseIdentity))
        );
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x34, 0]),
            Err(ObdbError::Profile(DecodeError::ResponseLength))
        );
        assert_eq!(
            p.decode(REPLY, &[0x7f, 0x22, 0x78]),
            Err(ObdbError::Profile(DecodeError::ResponsePending))
        );
        assert_eq!(
            p.decode(REPLY, &[0x7f, 0x22, 0x31]),
            Err(ObdbError::Profile(DecodeError::NegativeResponse(0x31)))
        );
    }

    #[test]
    fn unsupported_semantics_never_get_silently_discarded() {
        for (key, value) in [
            ("cmd", json!({"2E": "1234"})),
            ("cmd", json!({"22": "1234", "2E": "1234"})),
            ("eax", json!("123")),
            ("pri", json!("18")),
            ("tst", json!("F1")),
            ("din", json!("03")),
            ("filter", json!({"from": 2025})),
            ("fcm1", json!("true")),
            ("dbg", json!(1)),
            ("dbgfilter", json!({"from": 2020, "unknown": 1})),
            ("dbgfilter", json!({"years": ["2020"]})),
            ("rax", json!("18DAF110")),
        ] {
            let mut c = command();
            c[key] = value;
            assert!(import(c).is_err(), "{key}");
        }
        for (key, value) in [
            ("bix", json!(1)),
            ("len", json!(0)),
            ("len", json!(33)),
            ("div", json!(0)),
            ("map", json!({"0": "off"})),
            ("nullmax", json!("255")),
            ("unit", json!("")),
        ] {
            let mut c = command();
            c["signals"][0]["fmt"][key] = value;
            assert!(import(c).is_err(), "{key}");
        }
    }

    #[test]
    fn zero_is_observed_but_out_of_range_is_not_clamped() {
        let mut c = command();
        c["signals"][0]["fmt"]["add"] = json!(0);
        c["signals"][0]["fmt"]["max"] = json!(40);
        let p = import(c).unwrap();
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 0]).unwrap()[0].value,
            Some(0.0)
        );
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 101]),
            Err(ObdbError::OutsideRange("SYNTHETIC_1".into()))
        );
    }

    #[test]
    fn duplicates_bounds_and_nonfinite_results_fail_closed() {
        let mut c = command();
        let signal = c["signals"][0].clone();
        c["signals"] = json!([signal.clone(), signal]);
        assert!(import(c).is_err());
        let duplicate = command()
            .to_string()
            .replace("\"hdr\":", "\"hdr\":\"701\",\"hdr\":");
        assert_eq!(
            ObdbReadProfile::from_command_json(duplicate.as_bytes(), 5).unwrap_err(),
            ObdbError::InvalidJson
        );
        assert_eq!(
            ObdbReadProfile::from_command_json(&vec![b' '; MAX_BYTES + 1], 5).unwrap_err(),
            ObdbError::TooLarge
        );
        let mut c = command();
        c["signals"][0]["fmt"]["mul"] = json!(1e308);
        let p = import(c).unwrap();
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 100]),
            Err(ObdbError::NonFinite)
        );
    }

    #[test]
    fn multiple_signals_keep_order_and_fail_atomically() {
        let mut c = command();
        c["signals"][0]["fmt"] = json!({"len": 8, "max": 255, "unit": "scalar"});
        let second = json!({"id": "SYNTHETIC_2", "name": "Second",
            "fmt": {"bix": 8, "len": 8, "max": 5, "unit": "scalar"}});
        c["signals"].as_array_mut().unwrap().push(second);
        let p = import(c).unwrap();
        let values = p.decode(REPLY, &[0x62, 0x12, 0x34, 42, 5]).unwrap();
        assert_eq!(values[0].value, Some(42.0));
        assert_eq!(values[1].value, Some(5.0));
        assert_eq!(values[1].id, "SYNTHETIC_2");
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x34, 42, 6]),
            Err(ObdbError::OutsideRange("SYNTHETIC_2".into()))
        );
    }

    fn signalset(commands: Vec<Value>) -> Value {
        json!({
            "notice": "synthetic",
            "ecu": [],
            "signalGroups": [],
            "synthetics": [],
            "commands": commands,
        })
    }

    fn select(value: Value) -> Result<ObdbReadProfile, ObdbError> {
        ObdbReadProfile::from_signalset_json(
            &serde_json::to_vec(&value).unwrap(),
            REQUEST,
            REPLY,
            0x1234,
            None,
            5,
        )
    }

    #[test]
    fn selects_unique_read_among_other_services_and_unsupported_commands() {
        let other = json!({"hdr": "700", "cmd": {"01": "0C"}, "signals": []});
        let unsupported = json!({
            "hdr": "701", "cmd": {"22": "1234"}, "din": "03", "signals": []
        });
        let p = select(signalset(vec![other, unsupported, command()])).unwrap();
        assert_eq!(
            p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 100]).unwrap()[0].value,
            Some(50.0)
        );
    }

    #[test]
    fn variants_are_ambiguous_even_when_one_is_unsupported() {
        let mut other = command();
        other["rax"] = json!("709");
        other["filter"] = json!({"from": 2025});
        assert_eq!(
            select(signalset(vec![command(), other])).unwrap_err(),
            ObdbError::Ambiguous
        );
    }

    #[test]
    fn source_mismatch_and_absent_command_are_distinct() {
        let mut other = command();
        other["rax"] = json!("709");
        assert_eq!(
            select(signalset(vec![other.clone()])).unwrap_err(),
            ObdbError::SourceMismatch
        );
        other["cmd"]["22"] = json!("1235");
        assert_eq!(
            select(signalset(vec![other])).unwrap_err(),
            ObdbError::NotFound
        );
    }

    #[test]
    fn root_session_requirement_and_unknown_context_are_rejected() {
        for key in ["diagnosticLevel", "unknown"] {
            let mut catalog = signalset(vec![command()]);
            catalog[key] = json!("03");
            assert_eq!(select(catalog).unwrap_err(), ObdbError::Unsupported);
        }
    }

    #[test]
    fn duplicate_json_keys_cannot_be_collapsed_during_selection() {
        let source = signalset(vec![command()]).to_string();
        for (old, new) in [
            ("\"hdr\":", "\"hdr\":\"701\",\"hdr\":"),
            ("\"unit\":", "\"unit\":\"unknown\",\"unit\":"),
            ("\"commands\":", "\"commands\":[],\"commands\":"),
        ] {
            let duplicate = source.replace(old, new);
            assert_eq!(
                ObdbReadProfile::from_signalset_json(
                    duplicate.as_bytes(),
                    REQUEST,
                    REPLY,
                    0x1234,
                    None,
                    5
                )
                .unwrap_err(),
                ObdbError::InvalidJson
            );
        }
    }

    #[test]
    fn bounded_catalog_size_and_command_count() {
        assert_eq!(
            ObdbReadProfile::from_signalset_json(
                &vec![b' '; MAX_SIGNALSET_BYTES + 1],
                REQUEST,
                REPLY,
                0x1234,
                None,
                5
            )
            .unwrap_err(),
            ObdbError::TooLarge
        );
        let commands = vec![json!({"hdr": "701", "cmd": {"22": "1234"}}); MAX_COMMANDS + 1];
        assert_eq!(
            select(signalset(commands)).unwrap_err(),
            ObdbError::TooLarge
        );
    }

    #[test]
    fn vin_did_excluded_by_obdb_schema() {
        let mut c = command();
        c["cmd"]["22"] = json!("f190");
        assert_eq!(import(c.clone()).unwrap_err(), ObdbError::Unsupported);
        let source = serde_json::to_vec(&signalset(vec![c])).unwrap();
        assert_eq!(
            ObdbReadProfile::from_signalset_json(&source, REQUEST, REPLY, 0xf190, None, 5)
                .unwrap_err(),
            ObdbError::Unsupported
        );
    }

    #[test]
    fn published_command_metadata_is_accepted_and_preserved() {
        // Same key structure as published signalsets, with synthetic values.
        let mut c = command();
        c["fcm1"] = json!(true);
        c["dbg"] = json!(true);
        c["dbgfilter"] = json!({"to": 2013, "years": [2018], "from": 2020});
        for p in [
            import(c.clone()).unwrap(),
            select(signalset(vec![c])).unwrap(),
        ] {
            assert!(p.read().flow_control);
            assert!(p.read().debug);
            assert_eq!(
                p.read().debug_years,
                Some(YearFilter {
                    from: Some(2020),
                    to: Some(2013),
                    years: vec![2018],
                })
            );
            let values = p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 100]).unwrap();
            assert_eq!(values[0].value, Some(50.0));
        }
    }

    #[test]
    fn absent_command_metadata_is_not_invented() {
        let p = import(command()).unwrap();
        assert!(!p.read().flow_control);
        assert!(!p.read().debug);
        assert_eq!(p.read().debug_years, None);
    }

    fn decode_one(format: Value, payload: &[u8]) -> Result<Option<f64>, ObdbError> {
        let mut c = command();
        c["signals"][0]["fmt"] = format;
        let bytes = serde_json::to_vec(&c).unwrap();
        let p = ObdbReadProfile::from_command_json(&bytes, payload.len())?;
        let value = p.decode(REPLY, payload)?[0].value;
        Ok(value)
    }

    #[test]
    fn bit_fields_are_indexed_from_the_most_significant_bit() {
        let payload = [0x62, 0x12, 0x34, 0b0010_0000, 0b1010_1100];
        for (bix, len, expected) in [(2, 1, 1.0), (3, 1, 0.0), (8, 3, 5.0), (6, 6, 10.0)] {
            let format = json!({"bix": bix, "len": len, "max": 255, "unit": "scalar"});
            assert_eq!(decode_one(format, &payload), Ok(Some(expected)), "{bix}");
        }
        let signed = json!({"bix": 8, "len": 4, "sign": true, "min": -8, "max": 7,
            "unit": "scalar"});
        assert_eq!(decode_one(signed, &payload), Ok(Some(-6.0)));
        let spilling = json!({"bix": 4, "len": 16, "blsb": true, "max": 65535, "unit": "scalar"});
        assert_eq!(
            decode_one(spilling, &[0x62, 0x12, 0x34, 0, 0, 0]),
            Err(ObdbError::Unsupported)
        );
    }

    #[test]
    fn null_markers_are_distinct_from_zero_and_from_range_errors() {
        let upper = json!({"len": 8, "max": 255, "nullmax": 255, "unit": "scalar"});
        let lower = json!({"len": 8, "min": -40, "max": 215, "add": -40, "nullmin": -40,
            "unit": "celsius"});
        let response = |byte| [0x62, 0x12, 0x34, byte];
        assert_eq!(decode_one(upper.clone(), &response(0xff)), Ok(None));
        assert_eq!(decode_one(upper.clone(), &response(0xfe)), Ok(Some(254.0)));
        assert_eq!(decode_one(upper, &response(0)), Ok(Some(0.0)));
        assert_eq!(decode_one(lower.clone(), &response(0)), Ok(None));
        assert_eq!(decode_one(lower, &response(40)), Ok(Some(0.0)));
    }

    #[test]
    fn omitted_minimum_is_zero() {
        let format = json!({"len": 8, "max": 255, "add": -10, "unit": "scalar"});
        assert_eq!(
            decode_one(format, &[0x62, 0x12, 0x34, 5]),
            Err(ObdbError::OutsideRange("SYNTHETIC_1".into()))
        );
    }

    fn routed(keys: &[(&str, &str)]) -> Result<(EcuAddress, EcuAddress), ObdbError> {
        let mut c = command();
        for (key, value) in keys {
            c[*key] = json!(value);
        }
        let p = import(c)?;
        Ok((p.read().request, p.read().response))
    }

    fn can29(id: u32) -> EcuAddress {
        EcuAddress {
            id: CanId::Extended(id),
            extension: None,
        }
    }

    #[test]
    fn can29_addresses_follow_priority_tester_and_reply_width() {
        let short = [("hdr", "DA10"), ("rax", "10")];
        let expected = (can29(0x18da_10f1), can29(0x18da_f110));
        assert_eq!(routed(&short), Ok(expected));
        let medium = [("hdr", "FC00"), ("rax", "FE007B"), ("pri", "17")];
        let expected = (can29(0x17fc_00f1), can29(0x17fe_007b));
        assert_eq!(routed(&medium), Ok(expected));
        let full = [
            ("hdr", "D016"),
            ("rax", "1EC60E80"),
            ("pri", "1D"),
            ("tst", "30"),
        ];
        let expected = (can29(0x1dd0_1630), can29(0x1ec6_0e80));
        assert_eq!(routed(&full), Ok(expected));
        for unsupported in [
            vec![("hdr", "DB33"), ("rax", "10")],
            vec![("hdr", "FC00"), ("rax", "FE007B")],
            vec![("hdr", "DA10"), ("rax", "FFFFFFFF")],
            vec![("hdr", "DA10"), ("rax", "10"), ("pri", "20")],
            vec![("hdr", "DA10"), ("rax", "10"), ("tst", "30")],
        ] {
            assert_eq!(routed(&unsupported), Err(ObdbError::Unsupported));
        }
    }

    #[test]
    fn extended_addressing_separates_ecus_sharing_one_identifier() {
        let mut first = command();
        first["hdr"] = json!("6F1");
        first["rax"] = json!("607");
        first["eax"] = json!("07");
        let mut second = first.clone();
        second["rax"] = json!("612");
        second["eax"] = json!("12");
        let catalog = serde_json::to_vec(&signalset(vec![first, second])).unwrap();
        let request = EcuAddress {
            id: CanId::Standard(0x6f1),
            extension: Some(0x12),
        };
        let selection = select_reads(&catalog, request, None).unwrap();
        assert_eq!(selection.reads.len(), 1);
        assert!(selection.rejected.is_empty());
        let reply = EcuAddress {
            id: CanId::Standard(0x612),
            extension: Some(0xf1),
        };
        assert_eq!(selection.reads[0].response, reply);
        let p = selection.reads[0].clone().bind(5).unwrap();
        let payload = [0x62, 0x12, 0x34, 0, 100];
        assert_eq!(p.decode(reply, &payload).unwrap()[0].value, Some(50.0));
        let unextended = EcuAddress {
            extension: None,
            ..reply
        };
        assert_eq!(
            p.decode(unextended, &payload),
            Err(ObdbError::SourceMismatch)
        );
    }

    #[test]
    fn year_filter_covers_ranges_gaps_and_single_years() {
        let filter = |value| serde_json::from_value::<YearFilter>(value).unwrap();
        let closed = filter(json!({"from": 2015, "to": 2018, "years": [2021]}));
        let gap = filter(json!({"to": 2013, "from": 2020}));
        let single = filter(json!({"from": 2017, "to": 2017}));
        for (year, in_closed, in_gap, in_single) in [
            (2013, false, true, false),
            (2015, true, false, false),
            (2017, true, false, true),
            (2019, false, false, false),
            (2021, true, true, false),
        ] {
            assert_eq!(closed.contains(year), in_closed, "{year}");
            assert_eq!(gap.contains(year), in_gap, "{year}");
            assert_eq!(single.contains(year), in_single, "{year}");
        }
        assert!(!filter(json!({})).contains(2020));
    }

    #[test]
    fn model_year_selects_one_variant_and_unknown_year_selects_none() {
        let mut old = command();
        old["filter"] = json!({"to": 2018});
        let mut new = command();
        new["filter"] = json!({"from": 2019});
        new["signals"][0]["id"] = json!("SYNTHETIC_NEW");
        let catalog = serde_json::to_vec(&signalset(vec![old.clone(), new])).unwrap();
        let chosen = select_reads(&catalog, REQUEST, Some(2020)).unwrap();
        assert_eq!(chosen.reads.len(), 1);
        let p = chosen.reads[0].clone().bind(5).unwrap();
        let values = p.decode(REPLY, &[0x62, 0x12, 0x34, 0, 100]).unwrap();
        assert_eq!(values[0].id, "SYNTHETIC_NEW");

        let unknown = select_reads(&catalog, REQUEST, None).unwrap();
        assert!(unknown.reads.is_empty());
        assert_eq!(unknown.rejected, [(0x1234, ObdbError::Ambiguous)]);
        let catalog = serde_json::to_vec(&signalset(vec![old])).unwrap();
        let unknown = select_reads(&catalog, REQUEST, None).unwrap();
        assert_eq!(unknown.rejected, [(0x1234, ObdbError::YearRequired)]);
    }

    #[test]
    fn observed_length_accepts_longer_but_never_truncated_responses() {
        let catalog = serde_json::to_vec(&signalset(vec![command()])).unwrap();
        let read = select_reads(&catalog, REQUEST, None)
            .unwrap()
            .reads
            .remove(0);
        let decode = |response: &[u8]| {
            let p = read.clone().bind_observed(response)?;
            let value = p.decode(REPLY, response)?[0].value;
            Ok(value)
        };
        assert_eq!(decode(&[0x62, 0x12, 0x34, 0, 100]), Ok(Some(50.0)));
        assert_eq!(decode(&[0x62, 0x12, 0x34, 0, 100, 7, 7]), Ok(Some(50.0)));
        assert_eq!(
            decode(&[0x62, 0x12, 0x34, 0]),
            Err(ObdbError::Profile(DecodeError::ResponseLength))
        );
        assert_eq!(
            decode(&[0x7f, 0x22, 0x31]),
            Err(ObdbError::Profile(DecodeError::NegativeResponse(0x31)))
        );
    }
}
