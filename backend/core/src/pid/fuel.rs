use std::fmt;

use crate::{
    scalar::{Scalar, Unit},
    BankNumber, Command, OBD,
};

#[derive(Debug)]
pub enum FuelType {
    Type(&'static str),
}

impl fmt::Display for FuelType {
    #[inline(always)]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FuelType::Type(s) => write!(f, "{}", s),
        }
    }
}

impl FuelType {
    pub fn from_u8(num: u8) -> Self {
        match num {
            0x01 => Self::Type("Gasoline"),
            0x02 => Self::Type("Methanol"),
            0x03 => Self::Type("Ethanol"),
            0x04 => Self::Type("Diesel"),
            0x05 => Self::Type("LPG"),
            0x06 => Self::Type("CNG"),
            0x07 => Self::Type("Propane"),
            0x08 => Self::Type("Electric"),
            0x09 => Self::Type("Bifuel Gasoline"),
            0x0A => Self::Type("Bifuel Methanol"),
            0x0B => Self::Type("Bifuel Ethanol"),
            0x0C => Self::Type("Bifuel LPG"),
            0x0D => Self::Type("Bifuel CNG"),
            0x0E => Self::Type("Bifuel Propane"),
            0x0F => Self::Type("Bifuel Electric"),
            0x10 => Self::Type("Bifuel ElectricEngine"),
            0x11 => Self::Type("Hybrid Gasoline"),
            0x12 => Self::Type("Hybrid Ethanol"),
            0x13 => Self::Type("Hybrid Diesel"),
            0x14 => Self::Type("Hybrid Electric"),
            0x15 => Self::Type("Hybrid ElectricEngine"),
            0x16 => Self::Type("Hybrid Regenerative"),
            0x17 => Self::Type("Bifuel Diesel"),
            _ => Self::Type("Unknown"),
        }
    }
}

#[derive(Debug)]
pub enum FuelSystemStatus {
    Status(&'static str),
}

impl FuelSystemStatus {
    pub fn from_u8(num: u8) -> Self {
        match num {
            0u8 => Self::Status("No active fuel system status reported"),
            1u8 => Self::Status("Open loop due to insufficient engine temperature"),
            2u8 => Self::Status("Closed loop, using O2 sensor feedback for fuel mix"),
            4u8 => Self::Status("Open loop due to engine load, or fuel cut due to deceleration"),
            8u8 => Self::Status("Open loop due to system failure"),
            16u8 => Self::Status("Closed loop. Feedback system fault. Using atleast one O2 sensor"),
            _ => Self::Status("Unknown fuel system status"),
        }
    }
}

/// Historical one- or two-byte primary fuel-trim layouts.
fn primary_fuel_trim(response: &crate::Response, pid: u8) -> Scalar {
    let header = [0x41, pid];
    let raw = match response.checked_pid_data::<1>(&header) {
        Ok([a]) => a,
        Err(_) => match response.checked_pid_data::<2>(&header) {
            Ok([a, _secondary]) => a,
            Err(_) => return Scalar::no_data(),
        },
    };
    // A second byte is validated but not exposed as a bank without topology evidence.
    Scalar::new(
        (f32::from(raw) - 128.0) * (100.0 / 128.0),
        Unit::Percent,
        None,
    )
}

fn fuel_percentage(response: &crate::Response, pid: u8) -> Scalar {
    response.map_checked_pid_data::<1>(&[0x41, pid], |[raw]| {
        Scalar::new(f32::from(raw) * (100.0 / 255.0), Unit::Percent, None)
    })
}

fn fuel_type_from_response(response: &crate::Response) -> FuelType {
    match response.checked_pid_data::<1>(&[0x41, 0x51]) {
        Ok([raw]) => FuelType::from_u8(raw),
        Err(_) => FuelType::Type("Unavailable"),
    }
}

fn injection_timing_from_response(response: &crate::Response) -> Scalar {
    response.map_checked_pid_data::<2>(&[0x41, 0x5D], |bytes| {
        Scalar::new(
            f32::from(u16::from_be_bytes(bytes)) / 128.0 - 210.0,
            Unit::Degrees,
            None,
        )
    })
}

fn cylinder_mass_from_response(response: &crate::Response) -> Scalar {
    response.map_checked_pid_data::<2>(&[0x41, 0xA2], |bytes| {
        Scalar::new(
            f32::from(u16::from_be_bytes(bytes)) / 32.0,
            Unit::MiligramsPerStroke,
            None,
        )
    })
}

impl OBD {
    pub fn short_term_fuel_trim(&mut self, bank: &BankNumber) -> Scalar {
        let (command, pid) = match bank {
            BankNumber::Bank1 => (b"0106", 0x06),
            BankNumber::Bank2 => (b"0108", 0x08),
        };
        primary_fuel_trim(&self.query(Command::new_pid(command)), pid)
    }

    pub fn long_term_fuel_trim(&mut self, bank: &BankNumber) -> Scalar {
        let (command, pid) = match bank {
            BankNumber::Bank1 => (b"0107", 0x07),
            BankNumber::Bank2 => (b"0109", 0x09),
        };
        primary_fuel_trim(&self.query(Command::new_pid(command)), pid)
    }

    pub fn fuel_system_status(&mut self) -> (FuelSystemStatus, FuelSystemStatus) {
        let response = self.query(Command::new_pid(b"0103"));
        match response.checked_pid_data::<2>(&[0x41, 0x03]) {
            Ok([a, b]) => (FuelSystemStatus::from_u8(a), FuelSystemStatus::from_u8(b)),
            Err(_) => (
                FuelSystemStatus::Status("Fuel system status unavailable"),
                FuelSystemStatus::Status("Fuel system status unavailable"),
            ),
        }
    }

    pub fn fuel_pressure(&mut self) -> Scalar {
        self.query(Command::new_pid(b"010A"))
            .map_checked_pid_data::<1>(&[0x41, 0x0A], |[a]| {
                Scalar::new(
                    f32::from(a) * 3.0,
                    Unit::KiloPascal,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn fuel_tank_level(&mut self) -> Scalar {
        self.query(Command::new_pid(b"012F"))
            .map_checked_pid_data::<1>(&[0x41, 0x2F], |[a]| {
                Scalar::new(
                    (100.0 / 255.0) * f32::from(a),
                    Unit::Percent,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn fuel_rail_pressure(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0122"))
            .map_checked_pid_data::<2>(&[0x41, 0x22], |bytes| {
                Scalar::new(
                    0.079 * f32::from(u16::from_be_bytes(bytes)),
                    Unit::KiloPascal,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn fuel_rail_guage_pressure(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0123"))
            .map_checked_pid_data::<2>(&[0x41, 0x23], |bytes| {
                Scalar::new(
                    10.0 * f32::from(u16::from_be_bytes(bytes)),
                    Unit::KiloPascal,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn fuel_type(&mut self) -> FuelType {
        fuel_type_from_response(&self.query(Command::new_pid(b"0151")))
    }

    /// Alcohol content reported by the ECU, not necessarily ethanol alone.
    pub fn alcohol_fuel_percentage(&mut self) -> Scalar {
        fuel_percentage(&self.query(Command::new_pid(b"0152")), 0x52)
    }

    /// Compatibility accessor; PID 52 also applies to methanol fuel.
    pub fn ethanol_fuel_percentage(&mut self) -> Scalar {
        self.alcohol_fuel_percentage()
    }

    /// Reported start of main injection relative to TDC, not spark advance.
    pub fn fuel_injection_timing(&mut self) -> Scalar {
        injection_timing_from_response(&self.query(Command::new_pid(b"015D")))
    }

    pub fn commanded_evap_purge(&mut self) -> Scalar {
        fuel_percentage(&self.query(Command::new_pid(b"012E")), 0x2E)
    }

    pub fn evap_system_vapor_pressure(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0132")).map_no_data(|r| {
            Scalar::new(
                ((256.0 * r.a_value()) + r.b_value()) / 4.0,
                Unit::Pascal,
                Some(self.unit_preferences),
            )
        })
    }

    /// Per-cylinder fuel mass per stroke, not engine-wide mass flow.
    pub fn cylinder_fuel_rate(&mut self) -> Scalar {
        cylinder_mass_from_response(&self.query(Command::new_pid(b"01A2")))
    }
}

#[cfg(test)]
mod fuel_measurement_tests {
    use super::*;
    use crate::Response;

    fn fixture(payload: &str) -> Response {
        Response {
            payload: Some(payload.into()),
            ..Default::default()
        }
    }

    #[test]
    fn primary_trims_preserve_sign_and_optional_second_field() {
        for pid in [0x06, 0x07, 0x08, 0x09] {
            for (raw, expected) in [(0, -100.0), (128, 0.0), (255, 99.21875)] {
                for suffix in ["", " 80"] {
                    let payload = format!("41 {pid:02X} {raw:02X}{suffix}");
                    let trim = primary_fuel_trim(&fixture(&payload), pid);
                    assert_eq!(trim.unit, Unit::Percent);
                    assert_eq!(trim.value, expected);
                }
            }
        }
        for payload in [
            "41 06",
            "41 06 80 GG",
            "41 06 80 00 00",
            "41 07 80",
            "42 06 80",
            "NO DATA",
        ] {
            assert_eq!(
                primary_fuel_trim(&fixture(payload), 0x06).unit,
                Unit::NoData
            );
        }
    }

    #[test]
    fn fuel_percentage_requires_exact_payload_and_preserves_endpoints() {
        for pid in [0x52, 0x2E] {
            for (raw, expected) in [(0, 0.0), (255, 100.0)] {
                let payload = format!("41 {pid:02X} {raw:02X}");
                let value = fuel_percentage(&fixture(&payload), pid);
                assert_eq!(value.unit, Unit::Percent);
                assert!((value.value - expected).abs() < 0.0001);
            }
            for suffix in ["", " GG", " 00 00"] {
                let payload = format!("41 {pid:02X}{suffix}");
                assert_eq!(fuel_percentage(&fixture(&payload), pid).unit, Unit::NoData);
            }
        }
        assert_eq!(
            fuel_percentage(&fixture("41 2E FF"), 0x52).unit,
            Unit::NoData
        );
    }

    #[test]
    fn fuel_type_distinguishes_unavailable_and_unknown_codes() {
        assert_eq!(
            fuel_type_from_response(&fixture("41 51 02")).to_string(),
            "Methanol"
        );
        assert_eq!(
            fuel_type_from_response(&fixture("41 51 03")).to_string(),
            "Ethanol"
        );
        assert_eq!(
            fuel_type_from_response(&fixture("41 51 00")).to_string(),
            "Unknown"
        );
        for payload in ["41 51", "41 51 GG", "41 51 03 00", "41 52 03", "NO DATA"] {
            assert_eq!(
                fuel_type_from_response(&fixture(payload)).to_string(),
                "Unavailable"
            );
        }
    }

    #[test]
    fn injection_timing_preserves_tdc_sign_and_rejects_bad_data() {
        for (payload, expected) in [
            ("41 5D 00 00", -210.0),
            ("41 5D 68 80", -1.0),
            ("41 5D 69 00", 0.0),
            ("41 5D 69 80", 1.0),
            ("41 5D FF FF", 301.9921875),
        ] {
            let value = injection_timing_from_response(&fixture(payload));
            assert_eq!(value.unit, Unit::Degrees);
            assert!((f64::from(value.value) - expected).abs() < 0.0001);
        }
        for payload in [
            "41 5D 69",
            "41 5D 69 GG",
            "41 5D 69 00 00",
            "41 0E 69 00",
            "NO DATA",
        ] {
            assert_eq!(
                injection_timing_from_response(&fixture(payload)).unit,
                Unit::NoData
            );
        }
    }

    #[test]
    fn cylinder_mass_preserves_both_bytes_and_fractional_resolution() {
        for (payload, expected) in [
            ("41 A2 00 00", 0.0),
            ("41 A2 00 01", 0.03125),
            ("41 A2 04 00", 32.0),
            ("41 A2 FF FF", 2047.96875),
        ] {
            let value = cylinder_mass_from_response(&fixture(payload));
            assert_eq!(value.unit, Unit::MiligramsPerStroke);
            assert_eq!(f64::from(value.value), expected);
        }
        for payload in [
            "41 A2 04",
            "41 A2 04 GG",
            "41 A2 04 00 00",
            "41 9D 04 00",
            "NO DATA",
        ] {
            assert_eq!(
                cylinder_mass_from_response(&fixture(payload)).unit,
                Unit::NoData
            );
        }
    }
}
