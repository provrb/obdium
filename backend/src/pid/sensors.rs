use crate::{
    scalar::{Scalar, Unit},
    Command, SensorNumber, OBD,
};

impl OBD {
    pub fn vehicle_speed(&mut self) -> Scalar {
        self.query(Command::new_pid(b"010D"))
            .map_checked_pid_data::<1>(&[0x41, 0x0D], |[a]| {
                Scalar::new(
                    f32::from(a),
                    Unit::KilometersPerHour,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn timing_advance(&mut self) -> Scalar {
        self.query(Command::new_pid(b"010E"))
            .map_checked_pid_data::<1>(&[0x41, 0x0E], |[a]| {
                Scalar::new(
                    (f32::from(a) / 2.0) - 64.0,
                    Unit::Degrees,
                    Some(self.unit_preferences),
                )
            })
    }

    /// Reported PID 4F configuration fields, not effective sensor scales.
    /// Zero is retained as a reported configuration value, not a missing reply.
    pub fn max_values_for(&mut self) -> (Scalar, Scalar, Scalar, Scalar) {
        let response = self.query(Command::new_pid(b"014F"));
        decode_sensor_maxima(&response, Some(self.unit_preferences))
    }

    pub fn throttle_position(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0111"))
            .map_checked_pid_data::<1>(&[0x41, 0x11], |[a]| {
                Scalar::new(
                    f32::from(a) * (100.0 / 255.0),
                    Unit::Percent,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn relative_throttle_pos(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0145"))
            .map_checked_pid_data::<1>(&[0x41, 0x45], |[a]| {
                Scalar::new(
                    (100.0 / 255.0) * f32::from(a),
                    Unit::Percent,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn abs_throttle_position_b(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0147"));
        decode_position(&response, 0x47)
    }

    pub fn abs_throttle_position_c(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0148"));
        decode_position(&response, 0x48)
    }

    // Accelerator pedal position d
    pub fn acc_pedal_position_d(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0149"));
        decode_position(&response, 0x49)
    }

    // Accelerator pedal position e
    pub fn acc_pedal_position_e(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"014A"));
        decode_position(&response, 0x4A)
    }

    // Accelerator pedal position f
    pub fn acc_pedal_position_f(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"014B"));
        decode_position(&response, 0x4B)
    }

    pub(crate) fn sensors_supported_for(&self, byte: u8) -> Vec<SensorNumber> {
        let s1_supported = (byte & 0b0000_0001) != 0;
        let s2_supported = (byte & 0b0000_0010) != 0;
        let s3_supported = (byte & 0b0000_0100) != 0;
        let s4_supported = (byte & 0b0000_1000) != 0;
        let s5_supported = (byte & 0b0001_0000) != 0;
        let s6_supported = (byte & 0b0010_0000) != 0;
        let s7_supported = (byte & 0b0100_0000) != 0;
        let s8_supported = (byte & 0b1000_0000) != 0;

        // FIXME: Refactor this terrible code
        let mut sensors_supported = Vec::new();
        if s1_supported {
            sensors_supported.push(SensorNumber::Sensor1);
        }
        if s2_supported {
            sensors_supported.push(SensorNumber::Sensor2);
        }
        if s3_supported {
            sensors_supported.push(SensorNumber::Sensor3);
        }
        if s4_supported {
            sensors_supported.push(SensorNumber::Sensor4);
        }
        if s5_supported {
            sensors_supported.push(SensorNumber::Sensor5);
        }
        if s6_supported {
            sensors_supported.push(SensorNumber::Sensor6);
        }
        if s7_supported {
            sensors_supported.push(SensorNumber::Sensor7);
        }
        if s8_supported {
            sensors_supported.push(SensorNumber::Sensor8);
        }

        sensors_supported
    }
}

fn decode_sensor_maxima(
    response: &crate::Response,
    preferences: Option<crate::scalar::UnitPreferences>,
) -> (Scalar, Scalar, Scalar, Scalar) {
    let Ok([ratio, voltage, current, pressure]) = response.checked_pid_data::<4>(&[0x41, 0x4F])
    else {
        return (
            Scalar::no_data(),
            Scalar::no_data(),
            Scalar::no_data(),
            Scalar::no_data(),
        );
    };
    (
        Scalar::new(f32::from(ratio), Unit::Ratio, preferences),
        Scalar::new(f32::from(voltage), Unit::Volts, preferences),
        Scalar::new(f32::from(current), Unit::Milliampere, preferences),
        Scalar::new(f32::from(pressure) * 10.0, Unit::KiloPascal, preferences),
    )
}

fn decode_position(response: &crate::Response, pid: u8) -> Scalar {
    response.map_checked_pid_data::<1>(&[0x41, pid], |[value]| {
        Scalar::new(f32::from(value) * (100.0 / 255.0), Unit::Percent, None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Response;

    fn fixture(payload: &str) -> Response {
        Response {
            payload: Some(payload.into()),
            ..Default::default()
        }
    }

    #[test]
    fn configuration_preserves_reported_zero_and_field_units() {
        let (ratio, voltage, current, pressure) =
            decode_sensor_maxima(&fixture("41 4F 00 05 80 FF"), None);
        assert_eq!(ratio.unit, Unit::Ratio);
        assert_eq!(ratio.value, 0.0);
        assert_eq!(voltage.unit, Unit::Volts);
        assert_eq!(voltage.value, 5.0);
        assert_eq!(current.unit, Unit::Milliampere);
        assert_eq!(current.value, 128.0);
        assert_eq!(pressure.unit, Unit::KiloPascal);
        assert_eq!(pressure.value, 2550.0);
    }

    #[test]
    fn malformed_configuration_never_supplies_partial_maxima() {
        for raw in [
            "NO DATA",
            "41 4F 01 02 03",
            "41 4F 01 GG 03 04",
            "41 50 01 02 03 04",
            "42 4F 01 02 03 04",
            "41 4F 01 02 03 04 00",
        ] {
            let (a, b, c, d) = decode_sensor_maxima(&fixture(raw), None);
            for field in [a, b, c, d] {
                assert_eq!(field.unit, Unit::NoData);
            }
        }
    }

    #[test]
    fn position_pids_preserve_actual_zero_and_full_scale() {
        for pid in 0x47..=0x4B {
            for (byte, expected) in [(0, 0.0), (128, 128.0 * 100.0 / 255.0), (255, 100.0)] {
                let response = fixture(&format!("41 {pid:02X} {byte:02X}"));
                let position = decode_position(&response, pid);
                assert_eq!(position.unit, Unit::Percent);
                assert!((position.value - expected).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn invalid_position_replies_are_not_zero_percent() {
        for pid in 0x47..=0x4B {
            for raw in [
                format!("41 {pid:02X}"),
                format!("41 {pid:02X} GG"),
                format!("41 {pid:02X} 00 00"),
                format!("42 {pid:02X} 00"),
                "NO DATA".into(),
                "41 46 00".into(),
            ] {
                assert_eq!(decode_position(&fixture(&raw), pid).unit, Unit::NoData);
            }
        }
    }

    #[test]
    fn parsed_configuration_and_position_require_exact_payload() {
        let obd = OBD::new();
        let reply = obd
            .parse_pid_response("7E8 06 41 4F 01 02 03 04\r")
            .unwrap();
        let (_, _, _, pressure) = decode_sensor_maxima(&reply, None);
        assert_eq!(pressure.value, 40.0);
        assert_eq!(pressure.unit, Unit::KiloPascal);
        let reply = obd.parse_pid_response("7E8 03 41 49 FF\r").unwrap();
        assert_eq!(decode_position(&reply, 0x49).value, 100.0);
        assert_eq!(decode_position(&reply, 0x4A).unit, Unit::NoData);
    }
}
