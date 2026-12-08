use std::fmt;

use crate::live_data::LivePid;

use crate::{
    scalar::{Scalar, Unit},
    Command, Service, OBD,
};

#[derive(Clone, Copy, Debug)]
pub enum CylinderNumber {
    Cylinder1,
    Cylinder2,
    Cylinder3,
    Cylinder4,
    Cylinder5,
    Cylinder6,
    Cylinder7,
    Cylinder8,
    Cylinder9,
    Cylinder10,
    Cylinder11,
    Cylinder12,
}

#[derive(PartialEq, Eq)]
pub enum EngineType {
    SparkIgnition,
    CompressionIgnition,
    Unknown,
}

impl EngineType {
    pub fn as_str(&self) -> &str {
        match self {
            EngineType::SparkIgnition => "Internal Combustion Engine",
            EngineType::CompressionIgnition => "Compression Ignition Engine",
            EngineType::Unknown => "Unkown",
        }
    }
}

impl fmt::Display for EngineType {
    #[inline(always)]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

fn rpm_from_response(
    response: &crate::Response,
    preferences: crate::scalar::UnitPreferences,
) -> Scalar {
    match response.checked_pid_data::<2>(&[0x41, 0x0C]) {
        Ok(bytes) => LivePid::EngineSpeed
            .decode_data(&bytes, Some(preferences))
            .unwrap_or_else(Scalar::no_data),
        Err(_) => Scalar::no_data(),
    }
}

fn engine_type_from_response(response: &crate::Response) -> EngineType {
    // Mode 01 PID 01: byte B bit 3 selects the ignition monitor family.
    match response.checked_pid_data::<4>(&[0x41, 0x01]) {
        Ok([_, flags, _, _]) if flags & 0x08 != 0 => EngineType::CompressionIgnition,
        Ok(_) => EngineType::SparkIgnition,
        Err(_) => EngineType::Unknown,
    }
}

fn percent_torque_from_response(response: &crate::Response, pid: u8) -> Scalar {
    response.map_checked_pid_data::<1>(&[0x41, pid], |[value]| {
        Scalar::new(f32::from(value) - 125.0, Unit::Percent, None)
    })
}

fn reference_torque_from_response(
    response: &crate::Response,
    preferences: crate::scalar::UnitPreferences,
) -> Scalar {
    response.map_checked_pid_data::<2>(&[0x41, 0x63], |bytes| {
        Scalar::new(
            f32::from(u16::from_be_bytes(bytes)),
            Unit::NewtonMeters,
            Some(preferences),
        )
    })
}

fn torque_points_from_response(response: &crate::Response) -> [Scalar; 5] {
    match response.checked_pid_data::<5>(&[0x41, 0x64]) {
        Ok(bytes) => bytes.map(|value| Scalar::new(f32::from(value) - 125.0, Unit::Percent, None)),
        Err(_) => std::array::from_fn(|_| Scalar::no_data()),
    }
}

/// PID 67 in the documented two-sensor, three-data-byte profile.
fn coolant_sensors_from_response(
    response: &crate::Response,
    preferences: crate::scalar::UnitPreferences,
) -> (Scalar, Scalar) {
    let Ok([support, first, second]) = response.checked_pid_data::<3>(&[0x41, 0x67]) else {
        return (Scalar::no_data(), Scalar::no_data());
    };
    if support & !0x03 != 0 {
        return (Scalar::no_data(), Scalar::no_data());
    }
    let temperature = |mask, raw| {
        if support & mask == 0 {
            Scalar::no_data()
        } else {
            Scalar::new(f32::from(raw) - 40.0, Unit::Celsius, Some(preferences))
        }
    };
    (temperature(0x01, first), temperature(0x02, second))
}

impl OBD {
    pub fn rpm(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"010C"));
        rpm_from_response(&response, self.unit_preferences)
    }

    pub fn engine_load(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0104"))
            .map_checked_pid_data::<1>(&[0x41, 0x04], |[a]| {
                LivePid::EngineLoad
                    .decode_data(&[a], Some(self.unit_preferences))
                    .unwrap_or_else(Scalar::no_data)
            })
    }

    pub fn coolant_temp(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0105"))
            .map_checked_pid_data::<1>(&[0x41, 0x05], |[a]| {
                LivePid::CoolantTemperature
                    .decode_data(&[a], Some(self.unit_preferences))
                    .unwrap_or_else(Scalar::no_data)
            })
    }

    pub fn coolant_temp_sensors(&mut self) -> (Scalar, Scalar) {
        let response = self.query(Command::new_pid(b"0167"));
        coolant_sensors_from_response(&response, self.unit_preferences)
    }

    pub fn engine_fuel_rate(&mut self) -> Scalar {
        self.query(Command::new_pid(b"019D")).map_no_data(|r| {
            Scalar::new(
                r.a_value(),
                Unit::GramsPerSecond,
                Some(self.unit_preferences),
            )
        })
    }

    pub fn engine_runtime(&mut self) -> Scalar {
        if self.get_engine_type() == EngineType::CompressionIgnition {
            return self.engine_runtime_diesel();
        }

        self.query(Command::new_pid(b"011F"))
            .map_checked_pid_data::<2>(&[0x41, 0x1F], |bytes| {
                Scalar::new(
                    f32::from(u16::from_be_bytes(bytes)),
                    Unit::Seconds,
                    Some(self.unit_preferences),
                )
            })
    }

    fn engine_runtime_diesel(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"017F"));
        if *response.get_payload_size() == 0 {
            return Scalar::no_data();
        }

        let b = response.b_value();
        let c = response.c_value();
        let d = response.d_value();
        let e = response.e_value();
        let b_power = f32::powf(2f32, 24f32);
        let c_power = f32::powf(2f32, 16f32);
        let d_power = f32::powf(2f32, 8f32);

        Scalar::new(
            (b * b_power) + (c * c_power) + (d * d_power) + e,
            Unit::Seconds,
            Some(self.unit_preferences),
        )
    }

    pub fn odometer(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"01A6"));
        if *response.get_payload_size() == 0 {
            return Scalar::no_data();
        }

        let a = response.a_value();
        let b = response.b_value();
        let c = response.c_value();
        let d = response.d_value();

        let a_power = f32::powf(2f32, 24f32);
        let b_power = f32::powf(2f32, 16f32);
        let c_power = f32::powf(2f32, 8f32);

        Scalar::new(
            ((a * a_power) + (b * b_power) + (c * c_power) + d) / 10.0,
            Unit::Kilometers,
            Some(self.unit_preferences),
        )
    }

    pub fn engine_oil_temp(&mut self, mode: Service) -> Scalar {
        match mode {
            Service::Mode01 => self
                .query(Command::new_pid(b"015C"))
                .map_checked_pid_data::<1>(&[0x41, 0x5C], |[a]| {
                    Scalar::new(
                        f32::from(a) - 40.0,
                        Unit::Celsius,
                        Some(self.unit_preferences),
                    )
                }),
            // No vehicle/ECU-specific definition has been verified here.
            Service::Mode22 => Scalar::no_data(),
        }
    }

    /// No generic dual oil-temperature PID has been validated for these channels.
    /// Keep the legacy event/API shape without querying coolant sensors as oil.
    pub fn engine_oil_temp_sensors(&mut self) -> (Scalar, Scalar) {
        (Scalar::no_data(), Scalar::no_data())
    }

    /// Legacy placeholder: no verified OEM oil-pressure profile is selected.
    /// NoData indicates an unavailable measurement, not ECU-reported non-support.
    pub fn engine_oil_pressure(&mut self) -> Scalar {
        Scalar::no_data()
    }

    /// Driver-demanded indicated torque, as a percentage of reference torque.
    pub fn drivers_demand_engine_torque(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0161"));
        percent_torque_from_response(&response, 0x61)
    }

    /// ECU-calculated indicated torque, not a measured wheel torque.
    pub fn actual_engine_torque(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0162"));
        percent_torque_from_response(&response, 0x62)
    }

    pub fn reference_engine_torque(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0163"));
        reference_torque_from_response(&response, self.unit_preferences)
    }

    /// Legacy placeholder: no verified OEM oil-life profile is selected.
    /// DID 1940 is not a universal oil-life percentage.
    pub fn engine_oil_life(&mut self) -> Scalar {
        Scalar::no_data()
    }

    /// Idle and four reference engine points; not a time series.
    pub fn engine_percent_torque_data(&mut self) -> (Scalar, Scalar, Scalar, Scalar, Scalar) {
        let response = self.query(Command::new_pid(b"0164"));
        let [idle, point1, point2, point3, point4] = torque_points_from_response(&response);
        (idle, point1, point2, point3, point4)
    }

    pub fn get_engine_type(&mut self) -> EngineType {
        let response = self.query(Command::new_pid(b"0101"));
        engine_type_from_response(&response)
    }
}

#[cfg(test)]
mod checked_rpm_tests {
    use super::*;
    use crate::Response;

    fn fixture(payload: &str) -> Response {
        Response {
            payload: Some(payload.into()),
            payload_size: 4,
            ..Default::default()
        }
    }

    #[test]
    fn ignition_monitor_family_uses_bit_three_for_every_byte() {
        for flags in 0..=u8::MAX {
            let response = Response {
                payload: Some(format!("41 01 00 {flags:02X} 00 00")),
                payload_size: 6,
                ..Default::default()
            };
            let expected = if flags % 16 >= 8 {
                EngineType::CompressionIgnition
            } else {
                EngineType::SparkIgnition
            };
            assert!(
                engine_type_from_response(&response) == expected,
                "byte B: {flags:02X}"
            );
        }
    }

    #[test]
    fn incomplete_or_wrong_monitor_status_is_unknown() {
        assert!(matches!(
            engine_type_from_response(&Response::no_data()),
            EngineType::Unknown
        ));
        for payload in [
            "41 01 00 08",
            "41 01 00 GG 00 00",
            "41 01 00 08 00 00 00",
            "41 02 00 08 00 00",
            "42 01 00 08 00 00",
        ] {
            let response = Response {
                payload: Some(payload.into()),
                ..Default::default()
            };
            assert!(
                matches!(engine_type_from_response(&response), EngineType::Unknown),
                "payload: {payload}"
            );
        }
    }

    #[test]
    fn actual_zero_rpm_is_distinct_from_missing_data() {
        let zero = rpm_from_response(&fixture("41 0C 00 00"), Default::default());
        assert_eq!(zero.value, 0.0);
        assert_eq!(zero.unit, Unit::RPM);
        let missing = rpm_from_response(&Response::no_data(), Default::default());
        assert_eq!(missing.unit, Unit::NoData);
    }

    #[test]
    fn rpm_scaling_uses_both_bytes() {
        let rpm = rpm_from_response(&fixture("41 0C 1A F8"), Default::default());
        assert_eq!(rpm.value, 1726.0);
        assert_eq!(rpm.unit, Unit::RPM);
    }

    #[test]
    fn incomplete_or_invalid_rpm_is_not_a_measurement() {
        for payload in [
            "41 0C 1A",
            "41 0C GG F8",
            "41 0C +1 F8",
            "41 0C é F8",
            "41 0D 1A F8",
            "42 0C 1A F8",
            "41 0C 1A F8 41 0C 00 00",
        ] {
            let result = rpm_from_response(&fixture(payload), Default::default());
            assert_eq!(result.unit, Unit::NoData, "payload: {payload}");
        }
    }
}

#[cfg(test)]
mod torque_decoding_tests {
    use super::*;
    use crate::Response;

    fn fixture(payload: &str) -> Response {
        Response {
            payload: Some(payload.into()),
            ..Default::default()
        }
    }

    #[test]
    fn percent_torque_preserves_signed_values_and_arithmetic_endpoints() {
        for pid in [0x61, 0x62] {
            for (raw, expected) in [
                (0, -125.0),
                (100, -25.0),
                (125, 0.0),
                (225, 100.0),
                (255, 130.0),
            ] {
                let response = fixture(&format!("41 {pid:02X} {raw:02X}"));
                let torque = percent_torque_from_response(&response, pid);
                assert_eq!(torque.unit, Unit::Percent);
                assert_eq!(torque.value, expected);
            }
        }
        for payload in [
            "41 61",
            "41 61 GG",
            "41 61 7D 00",
            "41 62 7D",
            "42 61 7D",
            "NO DATA",
        ] {
            assert_eq!(
                percent_torque_from_response(&fixture(payload), 0x61).unit,
                Unit::NoData
            );
        }
        assert_eq!(
            percent_torque_from_response(&Response::no_data(), 0x62).unit,
            Unit::NoData
        );
    }

    #[test]
    fn reference_torque_requires_both_bytes_and_preserves_zero() {
        for (payload, expected) in [
            ("41 63 00 00", 0.0),
            ("41 63 01 2C", 300.0),
            ("41 63 FF FF", 65535.0),
        ] {
            let torque = reference_torque_from_response(&fixture(payload), Default::default());
            assert_eq!(torque.unit, Unit::NewtonMeters);
            assert_eq!(torque.value, expected);
        }
        for payload in [
            "41 63 01",
            "41 63 01 GG",
            "41 63 01 2C 00",
            "41 64 01 2C",
            "NO DATA",
        ] {
            assert_eq!(
                reference_torque_from_response(&fixture(payload), Default::default()).unit,
                Unit::NoData
            );
        }
    }

    #[test]
    fn torque_points_preserve_order_and_reject_incomplete_sets() {
        let points = torque_points_from_response(&fixture("41 64 64 7D 96 E1 FF"));
        assert_eq!(
            points.each_ref().map(|value| value.unit),
            [Unit::Percent; 5]
        );
        assert_eq!(
            points.map(|value| value.value),
            [-25.0, 0.0, 25.0, 100.0, 130.0]
        );
        for payload in [
            "41 64 64 7D 96 E1",
            "41 64 64 7D 96 E1 FF 00",
            "41 64 64 7D GG E1 FF",
            "42 64 64 7D 96 E1 FF",
            "NO DATA",
        ] {
            assert!(torque_points_from_response(&fixture(payload))
                .iter()
                .all(|value| value.unit == Unit::NoData));
        }
    }
}

#[cfg(test)]
mod coolant_sensor_tests {
    use super::*;
    use crate::Response;

    fn fixture(payload: &str) -> Response {
        Response {
            payload: Some(payload.into()),
            ..Default::default()
        }
    }

    #[test]
    fn coolant_sensor_slots_use_independent_support_and_values() {
        for (payload, expected) in [
            ("41 67 03 78 82", [Some(80.0), Some(90.0)]),
            ("41 67 01 28 FF", [Some(0.0), None]),
            ("41 67 02 FF 00", [None, Some(-40.0)]),
            ("41 67 03 00 FF", [Some(-40.0), Some(215.0)]),
            ("41 67 00 FF FF", [None, None]),
        ] {
            let (first, second) =
                coolant_sensors_from_response(&fixture(payload), Default::default());
            for (reading, expected) in [first, second].into_iter().zip(expected) {
                if let Some(expected) = expected {
                    assert_eq!(reading.unit, Unit::Celsius);
                    assert_eq!(reading.value, expected);
                } else {
                    assert_eq!(reading.unit, Unit::NoData);
                }
            }
        }
    }

    #[test]
    fn coolant_sensor_payload_rejects_malformed_and_unverified_layouts() {
        for payload in [
            "41 67 03 78",
            "41 67 03 GG 82",
            "41 67 03 78 82 00",
            "41 67 04 78 82",
            "41 67 83 78 82",
            "41 68 03 78 82",
            "42 67 03 78 82",
            "NO DATA",
        ] {
            let (first, second) =
                coolant_sensors_from_response(&fixture(payload), Default::default());
            assert_eq!(first.unit, Unit::NoData, "{payload}");
            assert_eq!(second.unit, Unit::NoData, "{payload}");
        }
    }

    #[test]
    fn coolant_sensor_preferences_convert_only_available_readings() {
        let mut preferences = crate::scalar::UnitPreferences::default();
        preferences.set_temp(Unit::Fahrenheit);
        let (first, second) =
            coolant_sensors_from_response(&fixture("41 67 02 FF 28"), preferences);
        assert_eq!(first.unit, Unit::NoData);
        assert_eq!(second.unit, Unit::Fahrenheit);
        assert_eq!(second.value, 32.0);
    }
}
