//! Read-only decoders for documented historical diesel aftertreatment layouts.
//! Acquisition must establish vehicle, profile, protocol and session provenance.

use crate::isotp::{parse_elm_classic_can_reply, CanId, IsoTpError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegenerationType {
    Passive,
    Active,
}

/// The caller must select the documented NOx layout; do not infer it from data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoxLayout {
    ReservedUpperNibble,
    NoResultUpperNibble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoxSensorReading {
    Unsupported,
    NoResult,
    PartsPerMillion(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InducementLevel {
    Inactive,
    Enabled,
    Active,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterHours {
    Unsupported,
    Hours(u16),
    UnavailableEncoding,
}

/// The historical distance-block layout describes distances of at most 10,000 km.
/// Preserve unexpected encodings without publishing them as distances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrDistance {
    Kilometres(u16),
    OutsideDocumentedRange(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefType {
    UreaTooHigh,
    UreaTooLow,
    OtherFluid,
    ProperMixture,
    Unknown,
    SensorFault,
    OtherEncoding(u8),
}

/// Exact encoded quantities; presentation conversion belongs to consumers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AftertreatmentData {
    Nox {
        layout: NoxLayout,
        /// Bank 1 sensors 1/2, then bank 2 sensors 1/2.
        sensors: [NoxSensorReading; 4],
    },
    ScrHistory {
        active: bool,
        /// Bit 0 low level, 1 incorrect reagent, 2 consumption, 3 NOx.
        current_reasons: u8,
        /// Reasons in the four reported 10,000 km history blocks.
        history_reasons: [u8; 4],
        active_distance: [ScrDistance; 4],
        current_block_distance: ScrDistance,
    },
    NoxWarning {
        warning_active: Option<bool>,
        /// Levels one, two and three; enabled is distinct from active.
        levels: [InducementLevel; 3],
        /// Quality, consumption, dosing, EGR, monitoring, respectively.
        counters: [CounterHours; 5],
    },
    DefSensor {
        fluid_type: Option<DefType>,
        /// Quarter-percent units; not proof of laboratory reagent quality.
        concentration_quarter_percent: Option<u8>,
        temperature_celsius: Option<i16>,
        tank_level_raw: Option<u8>,
    },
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

fn scr_distance(raw: u16) -> ScrDistance {
    if raw <= 10_000 {
        ScrDistance::Kilometres(raw)
    } else {
        ScrDistance::OutsideDocumentedRange(raw)
    }
}

fn inducement_level(raw: u8) -> InducementLevel {
    match raw & 3 {
        0 => InducementLevel::Inactive,
        1 => InducementLevel::Enabled,
        2 => InducementLevel::Active,
        _ => InducementLevel::Unsupported,
    }
}

fn def_type(raw: u8) -> DefType {
    match raw {
        0 => DefType::UreaTooHigh,
        1 => DefType::UreaTooLow,
        2 => DefType::OtherFluid,
        3 => DefType::ProperMixture,
        13 => DefType::Unknown,
        14 => DefType::SensorFault,
        _ => DefType::OtherEncoding(raw),
    }
}

fn decode_nox_data(
    layout: NoxLayout,
    ecu: CanId,
    data: &[u8],
) -> Result<AftertreatmentData, AftertreatmentError> {
    let bytes: &[u8; 9] = data
        .try_into()
        .map_err(|_| AftertreatmentError::InvalidPayload(ecu))?;
    let mask = bytes[0];
    if layout == NoxLayout::ReservedUpperNibble && mask & 0xF0 != 0 {
        return Err(AftertreatmentError::UnknownBits(ecu));
    }
    Ok(AftertreatmentData::Nox {
        layout,
        sensors: std::array::from_fn(|index| {
            if !supported(mask, index as u8) {
                NoxSensorReading::Unsupported
            } else if layout == NoxLayout::NoResultUpperNibble
                && supported(mask, index as u8 + 4)
            {
                NoxSensorReading::NoResult
            } else {
                let offset = 1 + index * 2;
                NoxSensorReading::PartsPerMillion(u16::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                ]))
            }
        }),
    })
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
        0x88 => {
            let &[a, b, c, d, e, f, g, h, i, j, k, l, m] = data else {
                return Err(invalid());
            };
            if a & 0x70 != 0 {
                return Err(unknown());
            }
            Ok(AftertreatmentData::ScrHistory {
                active: supported(a, 7),
                current_reasons: a & 0x0F,
                history_reasons: [b & 0x0F, b >> 4, c & 0x0F, c >> 4],
                active_distance: [
                    scr_distance(u16::from_be_bytes([d, e])),
                    scr_distance(u16::from_be_bytes([h, i])),
                    scr_distance(u16::from_be_bytes([j, k])),
                    scr_distance(u16::from_be_bytes([l, m])),
                ],
                current_block_distance: scr_distance(u16::from_be_bytes([f, g])),
            })
        }
        0x94 => {
            let bytes: &[u8; 12] = data.try_into().map_err(|_| invalid())?;
            if bytes[0] & 0xC0 != 0 || bytes[1] & 0x80 != 0 {
                return Err(unknown());
            }
            Ok(AftertreatmentData::NoxWarning {
                warning_active: supported(bytes[0], 0).then(|| supported(bytes[1], 0)),
                levels: [
                    inducement_level(bytes[1] >> 1),
                    inducement_level(bytes[1] >> 3),
                    inducement_level(bytes[1] >> 5),
                ],
                counters: std::array::from_fn(|index| {
                    let offset = 2 + index * 2;
                    let raw = u16::from_be_bytes([bytes[offset], bytes[offset + 1]]);
                    if !supported(bytes[0], index as u8 + 1) {
                        CounterHours::Unsupported
                    } else if raw == u16::MAX {
                        CounterHours::UnavailableEncoding
                    } else {
                        CounterHours::Hours(raw)
                    }
                }),
            })
        }
        0x9B => {
            let &[a, b, c, d] = data else {
                return Err(invalid());
            };
            let fluid_type = supported(a, 0).then(|| def_type(a >> 4));
            Ok(AftertreatmentData::DefSensor {
                fluid_type,
                concentration_quarter_percent: (supported(a, 1)
                    && fluid_type != Some(DefType::SensorFault))
                    .then_some(b),
                temperature_celsius: supported(a, 2).then(|| i16::from(c) - 40),
                tank_level_raw: supported(a, 3).then_some(d),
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
    if !matches!(pid, 0x7A | 0x7B | 0x7C | 0x85 | 0x88 | 0x8B | 0x94 | 0x9B) {
        return Err(AftertreatmentError::UnsupportedPid(pid));
    }
    decode_batch(pid, raw, |ecu, data| decode_data(pid, ecu, data))
}

/// PID 83 requires an explicit layout from verified profile evidence.
pub fn decode_can_nox(
    layout: NoxLayout,
    raw: &str,
) -> Result<Vec<AftertreatmentReading>, AftertreatmentError> {
    decode_batch(0x83, raw, |ecu, data| decode_nox_data(layout, ecu, data))
}

fn decode_batch(
    pid: u8,
    raw: &str,
    decode: impl Fn(CanId, &[u8]) -> Result<AftertreatmentData, AftertreatmentError>,
) -> Result<Vec<AftertreatmentReading>, AftertreatmentError> {
    parse_elm_classic_can_reply(raw)?
        .into_iter()
        .map(|reply| {
            let [0x41, actual, data @ ..] = reply.payload.as_slice() else {
                return Err(AftertreatmentError::InvalidPayload(reply.ecu));
            };
            if *actual != pid {
                return Err(AftertreatmentError::InvalidPayload(reply.ecu));
            }
            let decoded = decode(reply.ecu, data)?;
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
            (0x88, 13, 16),
            (0x8B, 7, 128),
            (0x94, 12, 64),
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
            decode_can_aftertreatment(0x83, ""),
            Err(AftertreatmentError::UnsupportedPid(0x83))
        );
    }

    #[test]
    fn nox_profile_preserves_zero_no_result_and_absent_slots() {
        let raw = "7E8 10 0B 41 83 27 00 00 FF\r7E8 21 FF 01 2C 00 00";
        let values = decode_can_nox(NoxLayout::NoResultUpperNibble, raw).unwrap();
        assert_eq!(values[0].ecu, ECU);
        assert_eq!(values[0].pid, 0x83);
        assert_eq!(
            values[0].data,
            AftertreatmentData::Nox {
                layout: NoxLayout::NoResultUpperNibble,
                sensors: [
                    NoxSensorReading::PartsPerMillion(0),
                    NoxSensorReading::NoResult,
                    NoxSensorReading::PartsPerMillion(300),
                    NoxSensorReading::Unsupported,
                ],
            }
        );
        assert_eq!(
            decode_can_nox(NoxLayout::ReservedUpperNibble, raw),
            Err(AftertreatmentError::UnknownBits(ECU))
        );
        let legacy = "7E8 10 0B 41 83 01 FF FF 00\r7E8 21 00 00 00 00 00";
        assert_eq!(
            decode_can_nox(NoxLayout::ReservedUpperNibble, legacy).unwrap()[0].data,
            AftertreatmentData::Nox {
                layout: NoxLayout::ReservedUpperNibble,
                sensors: [
                    NoxSensorReading::PartsPerMillion(u16::MAX),
                    NoxSensorReading::Unsupported,
                    NoxSensorReading::Unsupported,
                    NoxSensorReading::Unsupported,
                ],
            }
        );
    }

    #[test]
    fn scr_history_uses_each_own_word_and_history_nibble() {
        let raw = "7E8 10 0F 41 88 82 21 84 00\r7E8 21 64 01 F4 00 C8 01 2C\r7E8 22 01 90";
        let values = decode_can_aftertreatment(0x88, raw).unwrap();
        assert_eq!(
            values[0].data,
            AftertreatmentData::ScrHistory {
                active: true,
                current_reasons: 2,
                history_reasons: [1, 2, 4, 8],
                active_distance: [100, 200, 300, 400].map(ScrDistance::Kilometres),
                current_block_distance: ScrDistance::Kilometres(500),
            }
        );
        assert_eq!(scr_distance(10_000), ScrDistance::Kilometres(10_000));
        assert_eq!(
            scr_distance(10_001),
            ScrDistance::OutsideDocumentedRange(10_001)
        );
        assert_eq!(
            scr_distance(u16::MAX),
            ScrDistance::OutsideDocumentedRange(u16::MAX)
        );
    }

    #[test]
    fn nox_warning_distinguishes_levels_and_counter_sentinels() {
        let raw = "7E8 10 0E 41 94 3F 65 00 00\r7E8 21 00 05 FF FE FF FF 00\r7E8 22 2A";
        let values = decode_can_aftertreatment(0x94, raw).unwrap();
        assert_eq!(
            values[0].data,
            AftertreatmentData::NoxWarning {
                warning_active: Some(true),
                levels: [
                    InducementLevel::Active,
                    InducementLevel::Inactive,
                    InducementLevel::Unsupported,
                ],
                counters: [
                    CounterHours::Hours(0),
                    CounterHours::Hours(5),
                    CounterHours::Hours(65534),
                    CounterHours::UnavailableEncoding,
                    CounterHours::Hours(42),
                ],
            }
        );
        assert_eq!(
            decode_data(0x94, ECU, &[0, 0x7E, 0xFF, 0xFF, 0, 1, 0, 2, 0, 3, 0, 4]).unwrap(),
            AftertreatmentData::NoxWarning {
                warning_active: None,
                levels: [InducementLevel::Unsupported; 3],
                counters: [CounterHours::Unsupported; 5],
            }
        );
        assert_eq!(inducement_level(1), InducementLevel::Enabled);
        assert_eq!(
            decode_data(0x94, ECU, &[1, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            Err(AftertreatmentError::UnknownBits(ECU))
        );
    }

    #[test]
    fn reagent_sensor_keeps_concentration_and_temperature_separate() {
        let raw = "7E8 06 41 9B 3F 82 28 FF";
        let values = decode_can_aftertreatment(0x9B, raw).unwrap();
        assert_eq!(
            values[0].data,
            AftertreatmentData::DefSensor {
                fluid_type: Some(DefType::ProperMixture),
                concentration_quarter_percent: Some(130),
                temperature_celsius: Some(0),
                tank_level_raw: Some(255),
            }
        );
        assert_eq!(
            decode_data(0x9B, ECU, &[0xE3, 130, 255, 255]).unwrap(),
            AftertreatmentData::DefSensor {
                fluid_type: Some(DefType::SensorFault),
                concentration_quarter_percent: None,
                temperature_celsius: None,
                tank_level_raw: None,
            }
        );
        assert_eq!(
            decode_data(0x9B, ECU, &[0xF1, 255, 255, 255]).unwrap(),
            AftertreatmentData::DefSensor {
                fluid_type: Some(DefType::OtherEncoding(15)),
                concentration_quarter_percent: None,
                temperature_celsius: None,
                tank_level_raw: None,
            }
        );
    }

    #[test]
    fn extended_diesel_layouts_reject_wrong_lengths_and_broken_transactions() {
        for (pid, len) in [(0x88, 13), (0x94, 12), (0x9B, 4)] {
            let data = vec![0; len];
            assert!(decode_data(pid, ECU, &data[..len - 1]).is_err());
            let mut excess = data;
            excess.push(0);
            assert!(decode_data(pid, ECU, &excess).is_err());
        }
        assert!(decode_nox_data(NoxLayout::NoResultUpperNibble, ECU, &[0; 8]).is_err());
        assert!(decode_nox_data(NoxLayout::ReservedUpperNibble, ECU, &[0; 10]).is_err());
        for raw in [
            "NO DATA",
            "7E8 10 0F 41 88 82 21 84 00\r7E8 21 64 01 F4 00 C8 01 2C",
            "7E8 10 0F 41 88 82 21 84 00\r7E8 22 64 01 F4 00 C8 01 2C\r7E8 23 01 90",
            "7E8 06 42 88 00 00 00 00",
        ] {
            assert!(decode_can_aftertreatment(0x88, raw).is_err(), "{raw}");
        }
        assert!(decode_can_aftertreatment(0x9B, "7E8 06 41 85 3F 82 28 FF").is_err());
    }
}
