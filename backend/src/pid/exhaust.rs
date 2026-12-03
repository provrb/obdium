use crate::isotp::{parse_elm_classic_can_reply, CanId, IsoTpError};
use crate::{
    scalar::{Scalar, Unit},
    BankNumber, Command, SensorNumber, OBD,
};

impl OBD {
    // Commanded exhaust gas recirculation
    pub fn commanded_egr(&mut self) -> Scalar {
        self.query(Command::new_pid(b"012C")).map_no_data(|r| {
            Scalar::new(
                (100.0 / 255.0) * r.a_value(),
                Unit::Percent,
                Some(self.unit_preferences),
            )
        })
    }

    // Exhaust gas recirculation error
    pub fn egr_error(&mut self) -> Scalar {
        self.query(Command::new_pid(b"012D")).map_no_data(|r| {
            Scalar::new(
                ((100.0 / 128.0) * r.a_value()) - 100.0,
                Unit::Percent,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn catalyst_temp(&mut self, bank: BankNumber, sensor: SensorNumber) -> Scalar {
        let command = match (bank, sensor) {
            (BankNumber::Bank1, SensorNumber::Sensor1) => Command::new_pid(b"013C"),
            (BankNumber::Bank2, SensorNumber::Sensor1) => Command::new_pid(b"013D"),
            (BankNumber::Bank1, SensorNumber::Sensor2) => Command::new_pid(b"013E"),
            (BankNumber::Bank2, SensorNumber::Sensor2) => Command::new_pid(b"013F"),
            _ => {
                println!("catalyst temperature only supports bank 1, bank 2, sensor 1, and sensor 2 queries.");
                return Scalar::no_data();
            }
        };

        self.query(command).map_no_data(|r| {
            Scalar::new(
                (((256.0 * r.a_value()) + r.b_value()) / 10.0) - 40.0,
                Unit::Celsius,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn boost_guage_pressure(&mut self) -> Scalar {
        let map = self.intake_manifold_abs_pressure();
        let baro = self.abs_barometric_pressure();

        // result in kPa, gets converted to PSI. if conversion fails, do no data
        // conversion never fail. map and baro will always be Unit::Kilopascal
        (map - baro).convert(Unit::PSI).unwrap_or(Scalar::no_data())
    }

    pub fn turbocharger_rpm(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0174")).map_no_data(|r| {
            Scalar::new(
                (256.0 * r.a_value()) + r.b_value(),
                Unit::RPM,
                Some(self.unit_preferences),
            )
        })
    }

    // TODO!
    pub fn exhaust_gas_temp(&self) -> Scalar {
        Scalar::no_data()
    }
}

/// Canonical exhaust temperature evidence for one responding ECU.
/// The sensor array is ordered 1 through 4; None means the support bit is clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExhaustTemperatureReading {
    pub ecu: CanId,
    pub pid: u8,
    pub raw: [u8; 9],
    /// Signed tenths of a degree Celsius; no floating-point rounding.
    pub tenths_celsius: [Option<i32>; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ExhaustTemperatureError {
    #[error("Unsupported exhaust temperature PID {0:#04x}")]
    UnsupportedPid(u8),
    #[error(transparent)]
    Transport(#[from] IsoTpError),
    #[error("Invalid exhaust temperature response from {0:?}")]
    InvalidPayload(CanId),
    #[error("Unknown exhaust temperature support bits from {0:?}")]
    UnknownSupportBits(CanId),
}

/// Decode a complete collected classic CAN Mode 01 transaction for the
/// historical nine-byte PID 78/79 profile. The caller establishes the
/// vehicle, session, protocol, addressing and request correlation.
/// No automatic requests, sensor location inference or freeze-frame fallback.
pub fn decode_can_exhaust_temperatures(
    pid: u8,
    raw: &str,
) -> Result<Vec<ExhaustTemperatureReading>, ExhaustTemperatureError> {
    if !matches!(pid, 0x78 | 0x79) {
        return Err(ExhaustTemperatureError::UnsupportedPid(pid));
    }
    parse_elm_classic_can_reply(raw)?
        .into_iter()
        .map(|reply| {
            let [0x41, actual, data @ ..] = reply.payload.as_slice() else {
                return Err(ExhaustTemperatureError::InvalidPayload(reply.ecu));
            };
            let data: [u8; 9] = data
                .try_into()
                .map_err(|_| ExhaustTemperatureError::InvalidPayload(reply.ecu))?;
            if *actual != pid {
                return Err(ExhaustTemperatureError::InvalidPayload(reply.ecu));
            }
            if data[0] & 0xF0 != 0 {
                return Err(ExhaustTemperatureError::UnknownSupportBits(reply.ecu));
            }
            let tenths_celsius = std::array::from_fn(|index| {
                (data[0] & (1 << index) != 0).then(|| {
                    let offset = 1 + index * 2;
                    i32::from(u16::from_be_bytes([data[offset], data[offset + 1]])) - 400
                })
            });
            Ok(ExhaustTemperatureReading {
                ecu: reply.ecu,
                pid,
                raw: data,
                tenths_celsius,
            })
        })
        .collect()
}

#[cfg(test)]
mod exhaust_temperature_tests {
    use super::*;

    #[test]
    fn interleaved_ecus_keep_independent_sensor_slots_and_raw_evidence() {
        let raw = "18DAF110 10 0B 41 78 02 00 00 01\r7E8 10 0B 41 78 05 01 90 FF\r18DAF110 21 91 FF FF 00 00\r7E8 21 FF 19 00 00 00";
        let readings = decode_can_exhaust_temperatures(0x78, raw).unwrap();
        assert_eq!(readings.len(), 2);
        assert_eq!(readings[0].ecu, CanId::Standard(0x7E8));
        assert_eq!(readings[0].pid, 0x78);
        assert_eq!(readings[0].raw, [5, 1, 0x90, 0xFF, 0xFF, 0x19, 0, 0, 0]);
        assert_eq!(
            readings[0].tenths_celsius,
            [Some(0), None, Some(6000), None]
        );
        assert_eq!(readings[1].ecu, CanId::Extended(0x18DAF110));
        assert_eq!(readings[1].tenths_celsius, [None, Some(1), None, None]);
    }

    #[test]
    fn bank_two_preserves_signed_and_fractional_temperature_boundaries() {
        let raw = "7E8 10 0B 41 79 0F 00 00 01\r7E8 21 8F 01 91 FF FF 00 00";
        let readings = decode_can_exhaust_temperatures(0x79, raw).unwrap();
        assert_eq!(readings[0].pid, 0x79);
        assert_eq!(
            readings[0].tenths_celsius,
            [Some(-400), Some(-1), Some(1), Some(65135)]
        );
        let absent = "7E8 10 0B 41 79 00 FF FF FF\r7E8 21 FF FF FF FF FF";
        assert_eq!(
            decode_can_exhaust_temperatures(0x79, absent).unwrap()[0].tenths_celsius,
            [None; 4]
        );
    }

    #[test]
    fn invalid_layouts_and_incomplete_transport_are_not_measurements() {
        for raw in [
            "7E8 10 0B 41 79 0F 00 00 01\r7E8 21 8F 01 91 FF FF",
            "7E8 10 0A 41 78 01 00 00 00\r7E8 21 00 00 00 00",
            "7E8 10 0C 41 78 01 00 00 00\r7E8 21 00 00 00 00 00 00",
            "7E8 10 0B 42 78 01 00 00 00\r7E8 21 00 00 00 00 00",
            "7E8 10 0B 41 78 01 00 00 00",
            "7E8 10 0B 41 78 01 00 00 00\r7E8 22 00 00 00 00 00",
            "7E8 03 7F 01 11",
            "NO DATA",
        ] {
            assert!(decode_can_exhaust_temperatures(0x78, raw).is_err(), "{raw}");
        }
        let unknown = "7E8 10 0B 41 78 81 00 00 00\r7E8 21 00 00 00 00 00";
        assert_eq!(
            decode_can_exhaust_temperatures(0x78, unknown),
            Err(ExhaustTemperatureError::UnknownSupportBits(
                CanId::Standard(0x7E8)
            ))
        );
        assert_eq!(
            decode_can_exhaust_temperatures(0x77, ""),
            Err(ExhaustTemperatureError::UnsupportedPid(0x77))
        );
    }
}
