//! Restricted offline importer for one explicitly selected OBDb v3 command.
//! Bounded signalset selection is offline only, not a transport authorization boundary.

use crate::ddt_field::{DecodeError, ReadProfile};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fmt;

const MAX_BYTES: usize = 64 * 1024;
const MAX_SIGNALS: usize = 128;
const MAX_SIGNALSET_BYTES: usize = 4 * 1024 * 1024;
const MAX_COMMANDS: usize = 4096;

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
    #[error("Unexpected response CAN identifier")]
    SourceMismatch,
    #[error("Measurement outside declared range: {0}")]
    OutsideRange(String),
    #[error("Non-finite scaled measurement")]
    NonFinite,
    #[error("Normalized profile: {0}")]
    Profile(#[from] DecodeError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    hdr: String,
    rax: String,
    cmd: Service,
    freq: f64,
    #[serde(default)]
    fcm1: bool,
    #[serde(default)]
    dbg: bool,
    #[serde(default)]
    dbgfilter: Option<YearFilter>,
    signals: Vec<Signal>,
}

/// OBDb year metadata, preserved verbatim and never evaluated here.
/// Source data contains `from` later than `to`; do not assume a closed range.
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
    min: Option<f64>,
    max: f64,
    #[serde(default = "one")]
    mul: f64,
    #[serde(default = "one")]
    div: f64,
    #[serde(default)]
    add: f64,
    unit: String,
}

fn one() -> f64 {
    1.0
}

fn hex(text: &str, width: usize) -> Option<u16> {
    if text.len() != width || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u16::from_str_radix(text, 16).ok()
}

fn valid_name(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
}

#[derive(Debug)]
struct Scale {
    name: String,
    min: Option<f64>,
    max: f64,
    mul: f64,
    div: f64,
    add: f64,
}

/// Metadata for offline correlation only; no command construction.
#[derive(Debug)]
pub struct ObdbReadProfile {
    request_id: u16,
    response_id: u16,
    flow_control: bool,
    debug: bool,
    debug_years: Option<YearFilter>,
    profile: ReadProfile,
    scales: Vec<Scale>,
}

#[derive(Debug, PartialEq)]
pub struct ObdbMeasurement<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub unit: &'a str,
    pub raw: i64,
    pub value: f64,
}

impl ObdbReadProfile {
    /// Import an isolated command object, not a whole signalset.
    /// The caller must independently verify enclosing signalset context,
    /// provenance, rights, ECU identity, and exact reassembled response length.
    /// Reject session changes, filters, extended addressing, enum/null
    /// semantics and other unsupported keys, rather than approximating.
    pub fn from_command_json(bytes: &[u8], exact_response_bytes: usize) -> Result<Self, ObdbError> {
        if bytes.len() > MAX_BYTES {
            return Err(ObdbError::TooLarge);
        }
        let command: Command = serde_json::from_slice(bytes).map_err(|_| ObdbError::InvalidJson)?;
        let request_id = hex(&command.hdr, 3).ok_or(ObdbError::Unsupported)?;
        let response_id = hex(&command.rax, 3).ok_or(ObdbError::Unsupported)?;
        let did = hex(&command.cmd.did, 4).ok_or(ObdbError::Unsupported)?;
        if request_id > 0x7ff
            || response_id > 0x7ff
            || request_id == 0x7df
            || request_id == response_id
            || response_id == 0x7df
            || did == 0xf190
            || !command.freq.is_finite()
            || command.freq <= 0.0
            || !(4..=4095).contains(&exact_response_bytes)
            || command.signals.is_empty()
            || command.signals.len() > MAX_SIGNALS
        {
            return Err(ObdbError::Unsupported);
        }

        let mut fields = Vec::new();
        let mut scales = Vec::new();
        for signal in command.signals {
            let f = signal.fmt;
            if signal.hidden
                || !valid_name(&signal.name)
                || !f.bix.is_multiple_of(8)
                || !matches!(f.len, 8 | 16 | 24 | 32)
                || !f.mul.is_finite()
                || !f.div.is_finite()
                || f.div == 0.0
                || !f.add.is_finite()
                || !f.max.is_finite()
                || f.min.is_some_and(|min| !min.is_finite() || min > f.max)
            {
                return Err(ObdbError::Unsupported);
            }
            // OBDb indexes data bytes after the positive service/DID.
            // ReadProfile uses one-based positions in the complete payload.
            let first_byte = (f.bix / 8).checked_add(4).ok_or(ObdbError::Unsupported)?;
            fields.push(json!({
                "name": signal.id, "unit": f.unit,
                "first_byte": first_byte, "byte_width": f.len / 8,
                "endian": if f.blsb { "little" } else { "big" },
                "signed": f.sign, "step": 1.0, "offset": 0.0, "divisor": 1.0
            }));
            scales.push(Scale {
                name: signal.name,
                min: f.min,
                max: f.max,
                mul: f.mul,
                div: f.div,
                add: f.add,
            });
        }
        let normalized = json!({
            "did": did, "response_bytes": exact_response_bytes, "fields": fields
        });
        let encoded = serde_json::to_vec(&normalized).map_err(|_| ObdbError::InvalidJson)?;
        let profile = ReadProfile::from_json(&encoded)?;
        Ok(Self {
            request_id,
            response_id,
            flow_control: command.fcm1,
            debug: command.dbg,
            debug_years: command.dbgfilter,
            profile,
            scales,
        })
    }

    /// Select a unique explicit CAN11 request/DID from a bounded v3 signalset.
    /// The caller must establish vehicle/ECU identity and rights independently.
    /// Never pick the first variant or discard root session requirements.
    pub fn from_signalset_json(
        bytes: &[u8],
        request_id: u16,
        response_id: u16,
        did: u16,
        exact_response_bytes: usize,
    ) -> Result<Self, ObdbError> {
        if bytes.len() > MAX_SIGNALSET_BYTES {
            return Err(ObdbError::TooLarge);
        }
        // Value would otherwise collapse duplicate object keys before selection.
        serde_json::from_slice::<UniqueJson>(bytes).map_err(|_| ObdbError::InvalidJson)?;
        let root: Value = serde_json::from_slice(bytes).map_err(|_| ObdbError::InvalidJson)?;
        let root = root.as_object().ok_or(ObdbError::InvalidJson)?;
        for (key, value) in root {
            match key.as_str() {
                "notice" if value.is_string() => {}
                "ecu" | "signalGroups" | "synthetics" | "commands" if value.is_array() => {}
                _ => return Err(ObdbError::Unsupported),
            }
        }
        if request_id > 0x7ff
            || response_id > 0x7ff
            || request_id == 0x7df
            || response_id == 0x7df
            || request_id == response_id
            || did == 0xf190
            || !(4..=4095).contains(&exact_response_bytes)
        {
            return Err(ObdbError::Unsupported);
        }
        let commands = root
            .get("commands")
            .and_then(Value::as_array)
            .ok_or(ObdbError::InvalidJson)?;
        if commands.len() > MAX_COMMANDS {
            return Err(ObdbError::TooLarge);
        }
        let mut selected = None;
        for command in commands {
            let hdr = command
                .get("hdr")
                .and_then(Value::as_str)
                .ok_or(ObdbError::InvalidJson)?;
            if !matches!(hdr.len(), 3 | 4) || hex(hdr, hdr.len()).is_none() {
                return Err(ObdbError::InvalidJson);
            }
            if hex(hdr, 3) != Some(request_id) {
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
            let identifier = identifier
                .as_str()
                .and_then(|text| hex(text, 4))
                .ok_or(ObdbError::InvalidJson)?;
            if identifier != did {
                continue;
            }
            // Even an unsupported or differently routed duplicate is ambiguous.
            // Filter/year/session semantics must not be used by guesswork.
            if selected.replace(command).is_some() {
                return Err(ObdbError::Ambiguous);
            }
        }
        let command = selected.ok_or(ObdbError::NotFound)?;
        let encoded = serde_json::to_vec(command).map_err(|_| ObdbError::InvalidJson)?;
        let profile = Self::from_command_json(&encoded, exact_response_bytes)?;
        if profile.response_id() != response_id {
            return Err(ObdbError::SourceMismatch);
        }
        Ok(profile)
    }

    pub fn request_id(&self) -> u16 {
        self.request_id
    }

    pub fn response_id(&self) -> u16 {
        self.response_id
    }

    /// The source declares that this read needs CAN flow control enabled.
    /// A transport must honour this or refuse the read; nothing is sent here.
    pub fn requires_flow_control(&self) -> bool {
        self.flow_control
    }

    /// The source marks the command for response debugging. Its effect is not
    /// documented, so treat the definition as unconfirmed, not as validated.
    pub fn is_debug(&self) -> bool {
        self.debug
    }

    /// Undocumented source metadata. Not evidence of model-year support.
    pub fn debug_years(&self) -> Option<&YearFilter> {
        self.debug_years.as_ref()
    }

    /// The source and bytes must be from the same complete reassembled reply.
    /// Range violations are errors, never clamped into plausible measurements.
    pub fn decode(
        &self,
        source: u16,
        response: &[u8],
    ) -> Result<Vec<ObdbMeasurement<'_>>, ObdbError> {
        if source != self.response_id {
            return Err(ObdbError::SourceMismatch);
        }
        let raw = self.profile.decode(response)?;
        raw.into_iter()
            .zip(&self.scales)
            .map(|(measurement, scale)| {
                let value = measurement.raw as f64 * scale.mul / scale.div + scale.add;
                if !value.is_finite() {
                    return Err(ObdbError::NonFinite);
                }
                if value > scale.max || scale.min.is_some_and(|min| value < min) {
                    return Err(ObdbError::OutsideRange(measurement.name.to_owned()));
                }
                Ok(ObdbMeasurement {
                    id: measurement.name,
                    name: &scale.name,
                    unit: measurement.unit,
                    raw: measurement.raw,
                    value,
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
        assert_eq!(p.request_id(), 0x700);
        assert_eq!(p.response_id(), 0x708);
        let values = p.decode(0x708, &[0x62, 0x12, 0x34, 0, 100]).unwrap();
        assert_eq!(values[0].raw, 100);
        assert_eq!(values[0].value, 50.0);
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
        let values = p.decode(0x708, &[0x62, 0x12, 0x34, 0xff, 0, 0x80]).unwrap();
        assert_eq!(values[0].raw, -32768);
        assert_eq!(values[0].value, -32768.0);
    }

    #[test]
    fn exact_source_service_did_length_and_pending_are_preserved() {
        let p = import(command()).unwrap();
        assert_eq!(
            p.decode(0x709, &[0x62, 0x12, 0x34, 0, 100]),
            Err(ObdbError::SourceMismatch)
        );
        assert_eq!(
            p.decode(0x708, &[0x62, 0x12, 0x35, 0, 100]),
            Err(ObdbError::Profile(DecodeError::ResponseIdentity))
        );
        assert_eq!(
            p.decode(0x708, &[0x62, 0x12, 0x34, 0]),
            Err(ObdbError::Profile(DecodeError::ResponseLength))
        );
        assert_eq!(
            p.decode(0x708, &[0x7f, 0x22, 0x78]),
            Err(ObdbError::Profile(DecodeError::ResponsePending))
        );
        assert_eq!(
            p.decode(0x708, &[0x7f, 0x22, 0x31]),
            Err(ObdbError::Profile(DecodeError::NegativeResponse(0x31)))
        );
    }

    #[test]
    fn unsupported_semantics_never_get_silently_discarded() {
        for (key, value) in [
            ("cmd", json!({"2E": "1234"})),
            ("cmd", json!({"22": "1234", "2E": "1234"})),
            ("eax", json!("12")),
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
            ("len", json!(12)),
            ("div", json!(0)),
            ("map", json!({"0": "off"})),
            ("nullmax", json!(255)),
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
            p.decode(0x708, &[0x62, 0x12, 0x34, 0, 0]).unwrap()[0].value,
            0.0
        );
        assert_eq!(
            p.decode(0x708, &[0x62, 0x12, 0x34, 0, 101]),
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
            p.decode(0x708, &[0x62, 0x12, 0x34, 0, 100]),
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
        let values = p.decode(0x708, &[0x62, 0x12, 0x34, 42, 5]).unwrap();
        assert_eq!(values[0].value, 42.0);
        assert_eq!(values[1].value, 5.0);
        assert_eq!(values[1].id, "SYNTHETIC_2");
        assert_eq!(
            p.decode(0x708, &[0x62, 0x12, 0x34, 42, 6]),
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
            0x700,
            0x708,
            0x1234,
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
            p.decode(0x708, &[0x62, 0x12, 0x34, 0, 100]).unwrap()[0].value,
            50.0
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
                ObdbReadProfile::from_signalset_json(duplicate.as_bytes(), 0x700, 0x708, 0x1234, 5)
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
                0x700,
                0x708,
                0x1234,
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
            ObdbReadProfile::from_signalset_json(&source, 0x700, 0x708, 0xf190, 5).unwrap_err(),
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
            assert!(p.requires_flow_control());
            assert!(p.is_debug());
            assert_eq!(
                p.debug_years(),
                Some(&YearFilter {
                    from: Some(2020),
                    to: Some(2013),
                    years: vec![2018],
                })
            );
            let values = p.decode(0x708, &[0x62, 0x12, 0x34, 0, 100]).unwrap();
            assert_eq!(values[0].value, 50.0);
        }
    }

    #[test]
    fn absent_command_metadata_is_not_invented() {
        let p = import(command()).unwrap();
        assert!(!p.requires_flow_control());
        assert!(!p.is_debug());
        assert_eq!(p.debug_years(), None);
    }
}
