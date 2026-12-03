//! Offline decoding of a deliberately restricted, normalized OEM read profile.
//! This is not a DDT file parser or a transport/session authorization boundary.

use serde::Deserialize;
use std::collections::BTreeSet;

const MAX_PROFILE_BYTES: usize = 64 * 1024;
const MAX_RESPONSE_BYTES: usize = 4095;
const MAX_FIELDS: usize = 128;
const MAX_TEXT_BYTES: usize = 128;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DecodeError {
    #[error("Profile exceeds the byte limit")]
    ProfileTooLarge,
    #[error("Invalid normalized profile JSON")]
    InvalidJson,
    #[error("Invalid or unsupported field definition")]
    InvalidField,
    #[error("Invalid response length")]
    ResponseLength,
    #[error("Unexpected response service or identifier")]
    ResponseIdentity,
    #[error("ECU response is pending")]
    ResponsePending,
    #[error("ECU negative response: {0:#04x}")]
    NegativeResponse(u8),
    #[error("Non-finite scaled measurement")]
    NonFinite,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ByteOrder {
    Big,
    Little,
}

/// Explicit normalized numeric bit window, after byte-order conversion.
/// Offset zero is the least significant bit of the assembled integer.
/// This is deliberately not the DDT source bitoffset convention.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BitWindow {
    lsb_offset: usize,
    bit_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    name: String,
    unit: String,
    first_byte: usize,
    byte_width: usize,
    endian: ByteOrder,
    signed: bool,
    #[serde(default)]
    bit_window: Option<BitWindow>,
    step: f64,
    offset: f64,
    divisor: f64,
}

/// Normalized read-only UDS single-DID profile. No command construction.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfile {
    did: u16,
    response_bytes: usize,
    fields: Vec<Field>,
}

#[derive(Debug)]
pub struct ReadProfile(RawProfile);

#[derive(Debug, PartialEq)]
pub struct Measurement<'a> {
    pub name: &'a str,
    pub unit: &'a str,
    pub raw: i64,
    pub value: f64,
}

fn valid_text(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_TEXT_BYTES
        && !value.chars().any(char::is_control)
}

impl Field {
    fn bit_range(&self) -> Option<(usize, usize)> {
        if !(1..=4).contains(&self.byte_width) {
            return None;
        }
        let container_bits = self.byte_width * 8;
        let (offset, count) = self
            .bit_window
            .as_ref()
            .map_or((0, container_bits), |window| {
                (window.lsb_offset, window.bit_count)
            });
        if count == 0 || offset.checked_add(count)? > container_bits {
            return None;
        }
        Some((offset, count))
    }

    fn valid(&self, response_bytes: usize) -> bool {
        self.first_byte >= 4
            && self.bit_range().is_some()
            && (!self.signed || self.byte_width <= 2)
            && self
                .first_byte
                .checked_sub(1)
                .and_then(|start| start.checked_add(self.byte_width))
                .is_some_and(|end| end <= response_bytes)
            && valid_text(&self.name)
            && valid_text(&self.unit)
            && self.step.is_finite()
            && self.offset.is_finite()
            && self.divisor.is_finite()
            && self.divisor != 0.0
    }

    fn decode(&self, response: &[u8]) -> Result<Measurement<'_>, DecodeError> {
        let start = self.first_byte - 1;
        let bytes = response
            .get(start..start + self.byte_width)
            .ok_or(DecodeError::ResponseLength)?;
        let unsigned = match self.endian {
            ByteOrder::Big => bytes
                .iter()
                .fold(0_i64, |raw, byte| (raw << 8) | i64::from(*byte)),
            ByteOrder::Little => bytes
                .iter()
                .rev()
                .fold(0_i64, |raw, byte| (raw << 8) | i64::from(*byte)),
        };
        let (offset, bits) = self.bit_range().ok_or(DecodeError::InvalidField)?;
        let unsigned = (unsigned >> offset) & ((1_i64 << bits) - 1);
        let raw = if self.signed && unsigned & (1_i64 << (bits - 1)) != 0 {
            unsigned - (1_i64 << bits)
        } else {
            unsigned
        };
        let numerator = raw as f64 * self.step + self.offset;
        let value = numerator / self.divisor;
        if !numerator.is_finite() || !value.is_finite() {
            return Err(DecodeError::NonFinite);
        }
        Ok(Measurement {
            name: &self.name,
            unit: &self.unit,
            raw,
            value,
        })
    }
}

impl ReadProfile {
    /// Parse only the normalized schema, not DDT XML or individual DDT JSON.
    /// The caller must independently verify provenance, rights and ECU identity.
    pub fn from_json(bytes: &[u8]) -> Result<Self, DecodeError> {
        if bytes.len() > MAX_PROFILE_BYTES {
            return Err(DecodeError::ProfileTooLarge);
        }
        let profile: RawProfile =
            serde_json::from_slice(bytes).map_err(|_| DecodeError::InvalidJson)?;
        if !(4..=MAX_RESPONSE_BYTES).contains(&profile.response_bytes)
            || profile.fields.is_empty()
            || profile.fields.len() > MAX_FIELDS
        {
            return Err(DecodeError::InvalidField);
        }
        let mut names = BTreeSet::new();
        for field in &profile.fields {
            if !field.valid(profile.response_bytes) || !names.insert(&field.name) {
                return Err(DecodeError::InvalidField);
            }
        }
        Ok(Self(profile))
    }

    /// Accept a single complete application payload after transport reassembly.
    /// No source/target/session correlation is performed here. The caller must
    /// establish that separately; a successful decode is not an ECU capability.
    /// Exact length is a normalized-profile constraint, not DDT minbytes.
    pub fn decode(&self, response: &[u8]) -> Result<Vec<Measurement<'_>>, DecodeError> {
        if response.len() > MAX_RESPONSE_BYTES {
            return Err(DecodeError::ResponseLength);
        }
        if response.first() == Some(&0x7f) {
            return match response {
                [0x7f, 0x22, 0x78] => Err(DecodeError::ResponsePending),
                [0x7f, 0x22, nrc] => Err(DecodeError::NegativeResponse(*nrc)),
                [0x7f, _, _] => Err(DecodeError::ResponseIdentity),
                _ => Err(DecodeError::ResponseLength),
            };
        }
        if response.len() != self.0.response_bytes {
            return Err(DecodeError::ResponseLength);
        }
        let [high, low] = self.0.did.to_be_bytes();
        if !response.starts_with(&[0x62, high, low]) {
            return Err(DecodeError::ResponseIdentity);
        }
        self.0
            .fields
            .iter()
            .map(|field| field.decode(response))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn field() -> Value {
        json!({
            "name": "synthetic", "unit": "g", "first_byte": 4,
            "byte_width": 2, "endian": "big", "signed": false,
            "step": 1.0, "offset": 0.0, "divisor": 1.0
        })
    }

    fn definition(field: Value) -> Value {
        json!({"did": 4660, "response_bytes": 5, "fields": [field]})
    }

    fn parse(value: Value) -> Result<ReadProfile, DecodeError> {
        ReadProfile::from_json(&serde_json::to_vec(&value).unwrap())
    }

    #[test]
    fn scaling_preserves_offset_order_and_raw_unit() {
        let mut f = field();
        f["step"] = json!(2.0);
        f["offset"] = json!(10.0);
        f["divisor"] = json!(5.0);
        let profile = parse(definition(f)).unwrap();
        let values = profile.decode(&[0x62, 0x12, 0x34, 0, 100]).unwrap();
        assert_eq!(values[0].raw, 100);
        assert_eq!(values[0].value, 42.0);
        assert_eq!(values[0].unit, "g");
    }

    #[test]
    fn byte_order_and_signed_boundaries() {
        for (endian, signed, bytes, expected) in [
            ("big", false, [0x34, 0x12], 13330),
            ("little", false, [0x34, 0x12], 4660),
            ("big", true, [0xff, 0xff], -1),
            ("little", true, [0x00, 0x80], -32768),
            ("big", true, [0x7f, 0xff], 32767),
        ] {
            let mut f = field();
            f["endian"] = json!(endian);
            f["signed"] = json!(signed);
            let profile = parse(definition(f)).unwrap();
            let response = [0x62, 0x12, 0x34, bytes[0], bytes[1]];
            assert_eq!(profile.decode(&response).unwrap()[0].raw, expected);
        }
    }

    #[test]
    fn response_identity_length_and_status_are_distinct() {
        let profile = parse(definition(field())).unwrap();
        assert_eq!(
            profile.decode(&[0x62, 0x12, 0x35, 0, 0]),
            Err(DecodeError::ResponseIdentity)
        );
        assert_eq!(
            profile.decode(&[0x63, 0x12, 0x34, 0, 0]),
            Err(DecodeError::ResponseIdentity)
        );
        assert_eq!(
            profile.decode(&[0x62, 0x12, 0x34, 0]),
            Err(DecodeError::ResponseLength)
        );
        assert_eq!(
            profile.decode(&[0x62, 0x12, 0x34, 0, 0, 0]),
            Err(DecodeError::ResponseLength)
        );
        assert_eq!(
            profile.decode(&[0x7f, 0x22, 0x78]),
            Err(DecodeError::ResponsePending)
        );
        assert_eq!(
            profile.decode(&[0x7f, 0x22, 0x31]),
            Err(DecodeError::NegativeResponse(0x31))
        );
        assert_eq!(
            profile.decode(&[0x7f, 0x2e, 0x78]),
            Err(DecodeError::ResponseIdentity)
        );
        assert_eq!(
            profile.decode(&[0x7f, 0x22]),
            Err(DecodeError::ResponseLength)
        );
        assert_eq!(profile.decode(&[0x62, 0x12, 0x34, 0, 0]).unwrap()[0].raw, 0);
    }

    #[test]
    fn invalid_fields_and_unknown_schema_fail_closed() {
        for (key, value) in [
            ("first_byte", json!(3)),
            ("first_byte", json!(usize::MAX)),
            ("byte_width", json!(0)),
            ("byte_width", json!(3)),
            ("divisor", json!(0.0)),
            ("unit", json!("")),
            ("endian", json!("unknown")),
            ("bit_offset", json!(1)),
            ("send", json!("2E")),
        ] {
            let mut f = field();
            f[key] = value;
            assert!(parse(definition(f)).is_err(), "{key}");
        }
        let mut f = field();
        f["signed"] = json!(true);
        f["byte_width"] = json!(3);
        let mut p = definition(f);
        p["response_bytes"] = json!(6);
        assert!(parse(p).is_err());
    }

    #[test]
    fn invalid_scale_never_becomes_a_measurement() {
        let mut f = field();
        f["step"] = json!(1e308);
        let profile = parse(definition(f)).unwrap();
        assert_eq!(
            profile.decode(&[0x62, 0x12, 0x34, 0, 100]),
            Err(DecodeError::NonFinite)
        );
        let invalid = definition(field()).to_string().replace("1.0", "1e999");
        assert!(ReadProfile::from_json(invalid.as_bytes()).is_err());
    }

    #[test]
    fn multiple_fields_are_atomic_and_names_unique() {
        let mut first = field();
        first["byte_width"] = json!(1);
        first["signed"] = json!(true);
        let mut second = first.clone();
        second["name"] = json!("second");
        second["first_byte"] = json!(5);
        let mut p = definition(first.clone());
        p["fields"] = json!([first.clone(), second.clone()]);
        let profile = parse(p.clone()).unwrap();
        let values = profile.decode(&[0x62, 0x12, 0x34, 0x80, 0x7f]).unwrap();
        assert_eq!(values[0].raw, -128);
        assert_eq!(values[1].raw, 127);
        second["step"] = json!(1e308);
        p["fields"] = json!([first.clone(), second]);
        let profile = parse(p.clone()).unwrap();
        assert_eq!(
            profile.decode(&[0x62, 0x12, 0x34, 0x80, 0x7f]),
            Err(DecodeError::NonFinite)
        );
        p["fields"] = json!([first.clone(), first]);
        assert!(parse(p).is_err());
    }

    #[test]
    fn explicit_bit_windows_decode_after_byte_order_conversion() {
        for (endian, offset, count, expected) in [
            ("big", 4, 8, 0xbc),
            ("little", 4, 8, 0x4a),
            ("big", 12, 4, 0xa),
            ("little", 0, 4, 0xb),
            ("big", 0, 16, 0xabc4),
        ] {
            let mut f = field();
            f["endian"] = json!(endian);
            f["bit_window"] = json!({"lsb_offset":offset, "bit_count":count});
            let profile = parse(definition(f)).unwrap();
            let response = [0x62, 0x12, 0x34, 0xab, 0xc4];
            assert_eq!(profile.decode(&response).unwrap()[0].raw, expected);
        }
    }

    #[test]
    fn signed_bit_window_uses_its_own_sign_bit() {
        let mut f = field();
        f["signed"] = json!(true);
        f["bit_window"] = json!({"lsb_offset":4, "bit_count":5});
        let profile = parse(definition(f)).unwrap();
        for (bytes, expected) in [
            ([0x01, 0x00], -16),
            ([0x00, 0xf0], 15),
            ([0xff, 0xff], -1),
            ([0xfe, 0x0f], 0),
        ] {
            let response = [0x62, 0x12, 0x34, bytes[0], bytes[1]];
            assert_eq!(profile.decode(&response).unwrap()[0].raw, expected);
        }
    }

    #[test]
    fn single_bit_and_full_unsigned_width_preserve_boundaries() {
        let mut f = field();
        f["byte_width"] = json!(4);
        f["bit_window"] = json!({"lsb_offset":31, "bit_count":1});
        let mut p = definition(f.clone());
        p["response_bytes"] = json!(7);
        let response = [0x62, 0x12, 0x34, 0xff, 0xff, 0xff, 0xff];
        let profile = parse(p.clone()).unwrap();
        assert_eq!(profile.decode(&response).unwrap()[0].raw, 1);
        assert_eq!(
            profile
                .decode(&[0x62, 0x12, 0x34, 0x7f, 0xff, 0xff, 0xff])
                .unwrap()[0]
                .raw,
            0
        );
        f["bit_window"] = json!({"lsb_offset":0, "bit_count":32});
        p["fields"] = json!([f]);
        let profile = parse(p).unwrap();
        assert_eq!(profile.decode(&response).unwrap()[0].raw, 0xffff_ffff);
    }

    #[test]
    fn invalid_bit_windows_fail_before_decoding() {
        for window in [
            json!({"lsb_offset":0, "bit_count":0}),
            json!({"lsb_offset":16, "bit_count":1}),
            json!({"lsb_offset":15, "bit_count":2}),
            json!({"lsb_offset":usize::MAX, "bit_count":2}),
            json!({"lsb_offset":1, "bit_count":usize::MAX}),
            json!({"lsb_offset":0, "bit_count":17}),
            json!({"lsb_offset":0, "bit_count":1, "bitoffset":0}),
        ] {
            let mut f = field();
            f["bit_window"] = window;
            assert!(parse(definition(f)).is_err());
        }
    }

    #[test]
    fn bounded_json_and_duplicate_fields_are_rejected() {
        assert_eq!(
            ReadProfile::from_json(&vec![b' '; MAX_PROFILE_BYTES + 1]).unwrap_err(),
            DecodeError::ProfileTooLarge
        );
        let mut p = definition(field());
        p["fields"] = json!(vec![field(); MAX_FIELDS + 1]);
        assert!(parse(p).is_err());
        let duplicate = definition(field())
            .to_string()
            .replace("\"did\":4660", "\"did\":4660,\"did\":4661");
        assert!(ReadProfile::from_json(duplicate.as_bytes()).is_err());
    }
}
