//! Read-only decoders for documented historical diesel aftertreatment layouts.
//! Acquisition must establish vehicle, profile, protocol and session provenance.

use crate::isotp::{parse_elm_classic_can_reply, CanId, IsoTpError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegenerationType {
    Passive,
    Active,
}

/// Exact encoded quantities; presentation conversion belongs to consumers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AftertreatmentData {
    DpfPressure {
        bank: u8,
        differential_centikpa: Option<i16>,
        inlet_centikpa: Option<u16>,
        outlet_centikpa: Option<u16>,
    },
    DpfTemperature {
        /// Bank 1 inlet/outlet, then bank 2 inlet/outlet.
        tenths_celsius: [Option<i32>; 4],
    },
    Reagent {
        /// Multiply by 0.005 to obtain L/h.
        average_rate_ticks: Option<u16>,
        demanded_rate_ticks: Option<u16>,
        /// Multiply by 100/255 to obtain percent.
        tank_level_raw: Option<u8>,
        warning_runtime_seconds: Option<u32>,
    },
    Regeneration {
        in_progress: Option<bool>,
        reported_type: Option<RegenerationType>,
        nox_adsorber_regenerating: Option<bool>,
        nox_adsorber_desulfurizing: Option<bool>,
        /// Multiply by 100/255 for normalized trigger, not soot mass.
        trigger_raw: Option<u8>,
        average_interval_minutes: Option<u16>,
        average_interval_km: Option<u16>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AftertreatmentReading {
    pub ecu: CanId,
    pub pid: u8,
    /// Original application data, excluding positive SID and PID.
    pub raw: Vec<u8>,
    pub data: AftertreatmentData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AftertreatmentError {
    #[error("Unsupported aftertreatment PID {0:#04x}")]
    UnsupportedPid(u8),
    #[error(transparent)]
    Transport(#[from] IsoTpError),
    #[error("Invalid aftertreatment payload from {0:?}")]
    InvalidPayload(CanId),
    #[error("Unverified support or status bits from {0:?}")]
    UnknownBits(CanId),
}

fn supported(mask: u8, bit: u8) -> bool {
    mask & (1 << bit) != 0
}

fn decode_data(
    pid: u8,
    ecu: CanId,
    data: &[u8],
) -> Result<AftertreatmentData, AftertreatmentError> {
    let invalid = || AftertreatmentError::InvalidPayload(ecu);
    let unknown = || AftertreatmentError::UnknownBits(ecu);

    match pid {
        0x7A | 0x7B => {
            let &[mask, b, c, d, e, f, g] = data else {
                return Err(invalid());
            };
            if mask & !0x07 != 0 {
                return Err(unknown());
            }
            Ok(AftertreatmentData::DpfPressure {
                bank: if pid == 0x7A { 1 } else { 2 },
                differential_centikpa: supported(mask, 0).then(|| i16::from_be_bytes([b, c])),
                inlet_centikpa: supported(mask, 1).then(|| u16::from_be_bytes([d, e])),
                outlet_centikpa: supported(mask, 2).then(|| u16::from_be_bytes([f, g])),
            })
        }
        0x7C => {
            let bytes: &[u8; 9] = data.try_into().map_err(|_| invalid())?;
            if bytes[0] & !0x0F != 0 {
                return Err(unknown());
            }
            Ok(AftertreatmentData::DpfTemperature {
                tenths_celsius: std::array::from_fn(|index| {
                    supported(bytes[0], index as u8).then(|| {
                        let offset = 1 + index * 2;
                        i32::from(u16::from_be_bytes([bytes[offset], bytes[offset + 1]])) - 400
                    })
                }),
            })
        }
        0x85 => {
            let &[mask, b, c, d, e, f, g, h, i, j] = data else {
                return Err(invalid());
            };
            if mask & !0x0F != 0 {
                return Err(unknown());
            }
            Ok(AftertreatmentData::Reagent {
                average_rate_ticks: supported(mask, 0).then(|| u16::from_be_bytes([b, c])),
                demanded_rate_ticks: supported(mask, 1).then(|| u16::from_be_bytes([d, e])),
                tank_level_raw: supported(mask, 2).then_some(f),
                warning_runtime_seconds: supported(mask, 3)
                    .then(|| u32::from_be_bytes([g, h, i, j])),
            })
        }
        0x8B => {
            let &[mask, status, c, d, e, f, g] = data else {
                return Err(invalid());
            };
            if mask & !0x7F != 0 || status & !0x0F != 0 {
                return Err(unknown());
            }
            Ok(AftertreatmentData::Regeneration {
                in_progress: supported(mask, 0).then(|| supported(status, 0)),
                reported_type: supported(mask, 1).then(|| {
                    if supported(status, 1) {
                        RegenerationType::Active
                    } else {
                        RegenerationType::Passive
                    }
                }),
                nox_adsorber_regenerating: supported(mask, 2).then(|| supported(status, 2)),
                nox_adsorber_desulfurizing: supported(mask, 3).then(|| supported(status, 3)),
                trigger_raw: supported(mask, 4).then_some(c),
                average_interval_minutes: supported(mask, 5).then(|| u16::from_be_bytes([d, e])),
                average_interval_km: supported(mask, 6).then(|| u16::from_be_bytes([f, g])),
            })
        }
        _ => Err(AftertreatmentError::UnsupportedPid(pid)),
    }
}

/// Decode complete normal-addressed classic CAN Mode 01 transactions.
/// Reject the entire batch if any source fails validation. No adapter I/O,
/// inferred soot loading, regeneration command, reset or actuator operation.
pub fn decode_can_aftertreatment(
    pid: u8,
    raw: &str,
) -> Result<Vec<AftertreatmentReading>, AftertreatmentError> {
    if !matches!(pid, 0x7A | 0x7B | 0x7C | 0x85 | 0x8B) {
        return Err(AftertreatmentError::UnsupportedPid(pid));
    }
    parse_elm_classic_can_reply(raw)?
        .into_iter()
        .map(|reply| {
            let [0x41, actual, data @ ..] = reply.payload.as_slice() else {
                return Err(AftertreatmentError::InvalidPayload(reply.ecu));
            };
            if *actual != pid {
                return Err(AftertreatmentError::InvalidPayload(reply.ecu));
            }
            let decoded = decode_data(pid, reply.ecu, data)?;
            Ok(AftertreatmentReading {
                ecu: reply.ecu,
                pid,
                raw: data.to_vec(),
                data: decoded,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ECU: CanId = CanId::Standard(0x7E8);

    #[test]
    fn dpf_pressure_keeps_signed_delta_and_unsigned_inlet_outlet_fields() {
        let raw = "7E8 10 09 41 7A 07 FF 9C FF\r7E8 21 FF 00 00";
        let values = decode_can_aftertreatment(0x7A, raw).unwrap();
        assert_eq!(values[0].ecu, ECU);
        assert_eq!(values[0].raw, [7, 0xFF, 0x9C, 0xFF, 0xFF, 0, 0]);
        assert_eq!(
            values[0].data,
            AftertreatmentData::DpfPressure {
                bank: 1,
                differential_centikpa: Some(-100),
                inlet_centikpa: Some(65535),
                outlet_centikpa: Some(0),
            }
        );
        assert_eq!(
            decode_data(0x7B, ECU, &[1, 0, 0, 255, 255, 255, 255]).unwrap(),
            AftertreatmentData::DpfPressure {
                bank: 2,
                differential_centikpa: Some(0),
                inlet_centikpa: None,
                outlet_centikpa: None,
            }
        );
        for (word, expected) in [(0x8000_u16, -32768), (0x7FFF, 32767)] {
            let [b, c] = word.to_be_bytes();
            assert!(matches!(
                decode_data(0x7A, ECU, &[1, b, c, 0, 0, 0, 0]),
                Ok(AftertreatmentData::DpfPressure {
                    differential_centikpa: Some(value),
                    ..
                }) if value == expected
            ));
        }
    }

    #[test]
    fn temperature_slots_have_explicit_bank_order_and_support() {
        let raw = "7E8 10 0B 41 7C 0D 00 00 FF\r7E8 21 FF 01 90 19 00";
        let values = decode_can_aftertreatment(0x7C, raw).unwrap();
        assert_eq!(
            values[0].data,
            AftertreatmentData::DpfTemperature {
                tenths_celsius: [Some(-400), None, Some(0), Some(6000)],
            }
        );
    }

    #[test]
    fn reagent_fields_keep_exact_counter_and_independent_support() {
        let raw = "7E8 10 0C 41 85 0F 00 C8 01\r7E8 21 90 FF FF FF FF FF";
        let values = decode_can_aftertreatment(0x85, raw).unwrap();
        assert_eq!(
            values[0].data,
            AftertreatmentData::Reagent {
                average_rate_ticks: Some(200),
                demanded_rate_ticks: Some(400),
                tank_level_raw: Some(255),
                warning_runtime_seconds: Some(u32::MAX),
            }
        );
        assert_eq!(
            decode_data(0x85, ECU, &[4, 255, 255, 255, 255, 0, 255, 255, 255, 255]).unwrap(),
            AftertreatmentData::Reagent {
                average_rate_ticks: None,
                demanded_rate_ticks: None,
                tank_level_raw: Some(0),
                warning_runtime_seconds: None,
            }
        );
    }

    #[test]
    fn regeneration_distinguishes_false_from_unavailable() {
        let raw = "7E8 10 09 41 8B 7F 03 80 00\r7E8 21 3C 01 2C";
        let values = decode_can_aftertreatment(0x8B, raw).unwrap();
        assert_eq!(
            values[0].data,
            AftertreatmentData::Regeneration {
                in_progress: Some(true),
                reported_type: Some(RegenerationType::Active),
                nox_adsorber_regenerating: Some(false),
                nox_adsorber_desulfurizing: Some(false),
                trigger_raw: Some(128),
                average_interval_minutes: Some(60),
                average_interval_km: Some(300),
            }
        );
        assert_eq!(
            decode_data(0x8B, ECU, &[1, 0, 0, 0, 0, 0, 0]).unwrap(),
            AftertreatmentData::Regeneration {
                in_progress: Some(false),
                reported_type: None,
                nox_adsorber_regenerating: None,
                nox_adsorber_desulfurizing: None,
                trigger_raw: None,
                average_interval_minutes: None,
                average_interval_km: None,
            }
        );
    }

    #[test]
    fn interleaved_sources_remain_separate_and_invalid_batches_fail() {
        let raw = "18DAF110 10 09 41 7B 01 00 64 00\r7E8 10 09 41 7B 01 FF 9C 00\r18DAF110 21 00 00 00\r7E8 21 00 00 00";
        let values = decode_can_aftertreatment(0x7B, raw).unwrap();
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].ecu, ECU);
        assert_eq!(values[1].ecu, CanId::Extended(0x18DAF110));
        for (reading, expected) in values.iter().zip([-100, 100]) {
            assert!(matches!(
                reading.data,
                AftertreatmentData::DpfPressure {
                    differential_centikpa: Some(value),
                    ..
                } if value == expected
            ));
        }
        let mixed = "7E8 10 09 41 7B 01 00 64 00\r7E9 10 09 41 7A 01 00 64 00\r7E8 21 00 00 00\r7E9 21 00 00 00";
        assert_eq!(
            decode_can_aftertreatment(0x7B, mixed),
            Err(AftertreatmentError::InvalidPayload(CanId::Standard(0x7E9)))
        );
    }

    #[test]
    fn unsupported_layouts_and_transport_errors_fail_closed() {
        for (pid, length, reserved) in [
            (0x7A, 7, 8),
            (0x7B, 7, 8),
            (0x7C, 9, 16),
            (0x85, 10, 16),
            (0x8B, 7, 128),
        ] {
            let mut bytes = vec![0; length];
            assert!(decode_data(pid, ECU, &bytes[..length - 1]).is_err());
            bytes.push(0);
            assert!(decode_data(pid, ECU, &bytes).is_err());
            bytes.pop();
            bytes[0] = reserved;
            assert_eq!(
                decode_data(pid, ECU, &bytes),
                Err(AftertreatmentError::UnknownBits(ECU))
            );
        }
        assert_eq!(
            decode_data(0x8B, ECU, &[1, 16, 0, 0, 0, 0, 0]),
            Err(AftertreatmentError::UnknownBits(ECU))
        );
        for raw in [
            "NO DATA",
            "7E8 03 7F 01 11",
            "7E8 10 09 41 7A 01 00 00 00",
            "7E8 10 09 41 7A 01 00 00 00\r7E8 22 00 00 00",
            "7E8 10 09 42 7A 01 00 00 00\r7E8 21 00 00 00",
        ] {
            assert!(decode_can_aftertreatment(0x7A, raw).is_err(), "{raw}");
        }
        assert_eq!(
            decode_can_aftertreatment(0x88, ""),
            Err(AftertreatmentError::UnsupportedPid(0x88))
        );
    }
}
