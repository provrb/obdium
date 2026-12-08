//! Checked, ECU-specific readings of a small standard Mode 01 PID set.
//! No serial I/O, automatic polling, arbitrary commands or OEM assumptions.

use crate::isotp::{parse_elm_classic_can_reply, CanId, IsoTpError};
use crate::pid_support::{EcuSource, Pid00Inventory, PidSupport};
use crate::scalar::{Scalar, Unit, UnitPreferences};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LivePid {
    EngineLoad,
    CoolantTemperature,
    EngineSpeed,
    VehicleSpeed,
}

impl LivePid {
    pub(crate) fn number(self) -> u8 {
        match self {
            Self::EngineLoad => 0x04,
            Self::CoolantTemperature => 0x05,
            Self::EngineSpeed => 0x0C,
            Self::VehicleSpeed => 0x0D,
        }
    }

    pub(crate) fn command(self) -> &'static [u8; 4] {
        match self {
            Self::EngineLoad => b"0104",
            Self::CoolantTemperature => b"0105",
            Self::EngineSpeed => b"010C",
            Self::VehicleSpeed => b"010D",
        }
    }

    /// Shared scaling for validated data bytes; legacy callers retain their
    /// unit preferences, while native results initially use canonical units.
    pub(crate) fn decode_data(
        self,
        bytes: &[u8],
        preferences: Option<UnitPreferences>,
    ) -> Option<Scalar> {
        let (value, unit) = match (self, bytes) {
            (Self::EngineLoad, [a]) => (f32::from(*a) / 2.55, Unit::Percent),
            (Self::CoolantTemperature, [a]) => (f32::from(*a) - 40.0, Unit::Celsius),
            (Self::EngineSpeed, [a, b]) => {
                (f32::from(u16::from_be_bytes([*a, *b])) / 4.0, Unit::RPM)
            }
            (Self::VehicleSpeed, [a]) => (f32::from(*a), Unit::KilometersPerHour),
            _ => return None,
        };
        Some(Scalar::new(value, unit, preferences))
    }
}

#[derive(Debug)]
pub struct EcuLiveReading {
    pub source: EcuSource,
    pub value: Scalar,
    pub payload: Vec<u8>,
}

#[derive(Debug)]
pub struct LiveRead {
    pub pid: LivePid,
    pub readings: Vec<EcuLiveReading>,
    /// ECUs that reported support but did not respond to this transaction.
    pub missing_sources: Vec<EcuSource>,
}

#[derive(Debug, thiserror::Error)]
pub enum LiveReadError {
    #[error("No probed ECU reported support for the requested PID")]
    NotReportedSupported,
    #[error("Adapter explicitly reported no data")]
    NoData,
    #[error(transparent)]
    Framing(#[from] IsoTpError),
    #[error("Unexpected or unadvertised responding ECU: {0:?}")]
    UnexpectedSource(EcuSource),
    #[error("ECU {source_ecu:?} returned negative response {code:#04x}")]
    NegativeResponse { source_ecu: EcuSource, code: u8 },
    #[error("Invalid or mismatched PID payload from ECU {0:?}")]
    InvalidPayload(EcuSource),
}

pub(crate) fn expected_sources(inventory: &Pid00Inventory, pid: LivePid) -> Vec<EcuSource> {
    inventory
        .ecus()
        .iter()
        .filter(|ecu| ecu.support(pid.number()) == PidSupport::ReportedSupported)
        .map(|ecu| ecu.source())
        .collect()
}

pub(crate) fn decode_can_read(
    raw: &str,
    pid: LivePid,
    expected: &[EcuSource],
) -> Result<LiveRead, LiveReadError> {
    if expected.is_empty() {
        return Err(LiveReadError::NotReportedSupported);
    }
    if matches!(raw.trim_ascii(), "NO DATA" | "NODATA") {
        return Err(LiveReadError::NoData);
    }
    let mut readings = Vec::new();
    for reply in parse_elm_classic_can_reply(raw)? {
        let source = match reply.ecu {
            CanId::Standard(id) => EcuSource::Can11(id),
            CanId::Extended(id) => EcuSource::Can29(id),
        };
        if !expected.contains(&source) {
            return Err(LiveReadError::UnexpectedSource(source));
        }
        let value = match reply.payload.as_slice() {
            [0x7F, 0x01, code] => {
                return Err(LiveReadError::NegativeResponse {
                    source_ecu: source,
                    code: *code,
                });
            }
            [0x41, number, bytes @ ..] if *number == pid.number() => {
                pid.decode_data(bytes, None)
                    .ok_or(LiveReadError::InvalidPayload(source))?
            }
            _ => return Err(LiveReadError::InvalidPayload(source)),
        };
        readings.push(EcuLiveReading {
            source,
            value,
            payload: reply.payload,
        });
    }
    let missing_sources = expected
        .iter()
        .copied()
        .filter(|source| !readings.iter().any(|reading| reading.source == *source))
        .collect();
    Ok(LiveRead {
        pid,
        readings,
        missing_sources,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{confirm_automatic_probe, parse_reported_protocol};

    const ECU: EcuSource = EcuSource::Can11(0x7E8);
    const OTHER: EcuSource = EcuSource::Can11(0x7E9);

    #[test]
    fn four_standard_measurements_preserve_scaling_and_units() {
        for (pid, raw, value, unit) in [
            (LivePid::EngineLoad, "7E8 03 41 04 FF", 100.0, Unit::Percent),
            (
                LivePid::CoolantTemperature,
                "7E8 03 41 05 00",
                -40.0,
                Unit::Celsius,
            ),
            (
                LivePid::EngineSpeed,
                "7E8 04 41 0C 1A F8",
                1726.0,
                Unit::RPM,
            ),
            (
                LivePid::VehicleSpeed,
                "7E8 03 41 0D 64",
                100.0,
                Unit::KilometersPerHour,
            ),
        ] {
            let result = decode_can_read(raw, pid, &[ECU]).expect("reading");
            assert_eq!(result.pid, pid);
            assert_eq!(result.readings[0].source, ECU);
            assert!((result.readings[0].value.value - value).abs() < 0.001);
            assert_eq!(result.readings[0].value.unit, unit);
            assert!(result.missing_sources.is_empty());
        }
    }

    #[test]
    fn capability_bitmap_limits_dispatch_to_reported_sources() {
        let report = parse_reported_protocol("A6").unwrap();
        let raw = "7E8 06 41 00 00 10 00 00\r7E9 06 41 00 00 00 00 00";
        let inventory = Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap());
        assert_eq!(expected_sources(&inventory, LivePid::EngineSpeed), [ECU]);
        assert!(expected_sources(&inventory, LivePid::VehicleSpeed).is_empty());
    }

    #[test]
    fn zero_is_a_real_measurement_and_missing_ecus_are_explicit() {
        let result =
            decode_can_read("7E8 04 41 0C 00 00", LivePid::EngineSpeed, &[ECU, OTHER]).unwrap();
        assert_eq!(result.readings[0].value.value, 0.0);
        assert_eq!(result.readings[0].payload, [0x41, 0x0C, 0, 0]);
        assert_eq!(result.missing_sources, [OTHER]);
    }

    #[test]
    fn multi_ecu_readings_are_not_merged() {
        let raw = "7E8 03 41 0D 00\r7E9 03 41 0D 64";
        let result = decode_can_read(raw, LivePid::VehicleSpeed, &[ECU, OTHER]).unwrap();
        assert_eq!(result.readings.len(), 2);
        assert_eq!(result.readings[0].value.value, 0.0);
        assert_eq!(result.readings[1].value.value, 100.0);
    }

    #[test]
    fn absent_unsupported_and_negative_replies_are_distinct() {
        assert!(matches!(
            decode_can_read("NO DATA", LivePid::EngineSpeed, &[ECU]),
            Err(LiveReadError::NoData)
        ));
        assert!(matches!(
            decode_can_read("", LivePid::EngineSpeed, &[]),
            Err(LiveReadError::NotReportedSupported)
        ));
        assert!(matches!(
            decode_can_read("7E8 03 7F 01 12", LivePid::EngineSpeed, &[ECU]),
            Err(LiveReadError::NegativeResponse { code: 0x12, .. })
        ));
    }

    #[test]
    fn wrong_pid_service_length_or_source_rejects_entire_batch() {
        for raw in [
            "7E8 03 41 0D 00",
            "7E8 04 42 0C 00 00",
            "7E8 03 41 0C 00",
            "7E8 05 41 0C 00 00 00",
        ] {
            assert!(matches!(
                decode_can_read(raw, LivePid::EngineSpeed, &[ECU]),
                Err(LiveReadError::InvalidPayload(ECU))
            ));
        }
        assert!(matches!(
            decode_can_read("7E9 04 41 0C 00 00", LivePid::EngineSpeed, &[ECU]),
            Err(LiveReadError::UnexpectedSource(OTHER))
        ));
    }
}
