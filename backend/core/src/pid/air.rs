use crate::{
    scalar::{Scalar, Unit},
    Command, SensorNumber, OBD,
};

#[derive(Debug)]
pub enum SecondaryAirStatus {
    Status(&'static str),
}

impl SecondaryAirStatus {
    pub fn from_u8(num: u8) -> Self {
        match num {
            1u8 => Self::Status("Upstream"),
            2u8 => Self::Status("Downstream of catalytic converter"),
            4u8 => Self::Status("From the outside atmosphere or off"),
            8u8 => Self::Status("Pump commanded on for diagnostics"),
            _ => Self::Status("Unknown secondary air status"),
        }
    }
}

impl OBD {
    pub fn secondary_air_status(&mut self) -> SecondaryAirStatus {
        let response = self.query(Command::new_pid(b"0112"));
        SecondaryAirStatus::from_u8(response.a_value() as u8)
    }

    pub fn intake_air_temp(&mut self) -> Scalar {
        self.query(Command::new_pid(b"010F"))
            .map_checked_pid_data::<1>(&[0x41, 0x0F], |[a]| {
                Scalar::new(
                    f32::from(a) - 40.0,
                    Unit::Celsius,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn intake_manifold_abs_pressure(&mut self) -> Scalar {
        self.query(Command::new_pid(b"010B"))
            .map_checked_pid_data::<1>(&[0x41, 0x0B], |[a]| {
                Scalar::new(f32::from(a), Unit::KiloPascal, Some(self.unit_preferences))
            })
    }

    pub fn maf_air_flow_rate(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0110"))
            .map_checked_pid_data::<2>(&[0x41, 0x10], |bytes| {
                Scalar::new(
                    f32::from(u16::from_be_bytes(bytes)) / 100.0,
                    Unit::GramsPerSecond,
                    Some(self.unit_preferences),
                )
            })
    } // Mass airflow sensor

    pub fn ambient_air_temp(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0146"))
            .map_checked_pid_data::<1>(&[0x41, 0x46], |[a]| {
                Scalar::new(
                    f32::from(a) - 40.0,
                    Unit::Celsius,
                    Some(self.unit_preferences),
                )
            })
    }

    pub fn max_air_flow_rate_from_maf(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0150")).map_no_data(|r| {
            Scalar::new(
                r.a_value() * 10.0,
                Unit::GramsPerSecond,
                Some(self.unit_preferences),
            )
        })
    }

    // Returns 2 values
    // Voltage being given to the sensor
    // Short term fuel trim
    pub fn read_oxygen_sensor(&mut self, sensor: &SensorNumber) -> (Scalar, Scalar) {
        let command = match sensor {
            SensorNumber::Sensor1 => Command::new_pid(b"0114"),
            SensorNumber::Sensor2 => Command::new_pid(b"0115"),
            SensorNumber::Sensor3 => Command::new_pid(b"0116"),
            SensorNumber::Sensor4 => Command::new_pid(b"0117"),
            SensorNumber::Sensor5 => Command::new_pid(b"0118"),
            SensorNumber::Sensor6 => Command::new_pid(b"0119"),
            SensorNumber::Sensor7 => Command::new_pid(b"011A"),
            SensorNumber::Sensor8 => Command::new_pid(b"011B"),
        };

        let response = self.query(command);
        if *response.get_payload_size() == 0 {
            return (Scalar::no_data(), Scalar::no_data());
        }

        (
            Scalar::new(
                response.a_value() / 200.0,
                Unit::Volts,
                Some(self.unit_preferences),
            ),
            Scalar::new(
                ((100.0 / 128.0) * response.b_value()) - 100.0,
                Unit::Percent,
                Some(self.unit_preferences),
            ),
        )
    }

    // Returns 2 values
    // ABCD stands for the bytes in the payload and
    // what they represent.
    //
    // AB (AB Bytes) - Air-Fuel equivalance ratio
    // CD (CD Bytes) - Voltage
    //
    // Unlike read_oxygen_sensor, this doesn't return the
    // short term fuel trim.
    pub fn read_oxygen_sensor_abcd(&mut self, sensor: &SensorNumber) -> (Scalar, Scalar) {
        let command = match sensor {
            SensorNumber::Sensor1 => Command::new_pid(b"0124"),
            SensorNumber::Sensor2 => Command::new_pid(b"0125"),
            SensorNumber::Sensor3 => Command::new_pid(b"0126"),
            SensorNumber::Sensor4 => Command::new_pid(b"0127"),
            SensorNumber::Sensor5 => Command::new_pid(b"0128"),
            SensorNumber::Sensor6 => Command::new_pid(b"0129"),
            SensorNumber::Sensor7 => Command::new_pid(b"012A"),
            SensorNumber::Sensor8 => Command::new_pid(b"012B"),
        };

        let response = self.query(command);
        if *response.get_payload_size() == 0 {
            return (Scalar::no_data(), Scalar::no_data());
        }

        let ratio = (2.0 / 65536.0) * ((256.0 * response.a_value()) + response.b_value());
        let voltage = (8.0 / 65536.0) * ((256.0 * response.c_value()) + response.d_value());
        (
            Scalar::new(ratio, Unit::Ratio, Some(self.unit_preferences)),
            Scalar::new(voltage, Unit::Volts, Some(self.unit_preferences)),
        )
    }

    /// Independent MAF A/B readings; unsupported is not a measured zero.
    pub fn read_mass_air_flow_sensor(&mut self) -> (Scalar, Scalar) {
        let response = self.query(Command::new_pid(b"0166"));
        let Ok([support, b, c, d, e]) = response.checked_pid_data::<5>(&[0x41, 0x66]) else {
            return (Scalar::no_data(), Scalar::no_data());
        };
        if support & !0x03 != 0 {
            return (Scalar::no_data(), Scalar::no_data());
        }
        let flow = |mask, bytes| {
            if support & mask == 0 {
                Scalar::no_data()
            } else {
                Scalar::new(
                    f32::from(u16::from_be_bytes(bytes)) / 32.0,
                    Unit::GramsPerSecond,
                    None,
                )
            }
        };
        (flow(0x01, [b, c]), flow(0x02, [d, e]))
    }

    pub fn abs_barometric_pressure(&mut self) -> Scalar {
        self.query(Command::new_pid(b"0133"))
            .map_checked_pid_data::<1>(&[0x41, 0x33], |[a]| {
                Scalar::new(f32::from(a), Unit::KiloPascal, Some(self.unit_preferences))
            })
    }
}
