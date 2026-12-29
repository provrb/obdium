use crate::{
    scalar::{Scalar, Unit},
    BankNumber, Command, SensorNumber, OBD,
};

impl OBD {
    pub fn commanded_egr(&mut self) -> Scalar {
        self.query(Command::new_pid(b"012C")).map_no_data(|r| {
            Scalar::new(
                (100.0 / 255.0) * r.a_value(),
                Unit::Percent,
                Some(self.unit_preferences),
            )
        })
    }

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

        // No data when the car leaves out either of them.
        (map - baro).convert(Unit::PSI).unwrap_or(Scalar::no_data())
    }

    pub fn turbocharger_rpm(&mut self) -> Scalar {
        let response = self.query(Command::new_pid(b"0174"));
        if response.payload_size() < 5 {
            return Scalar::no_data();
        }

        // The first byte says which turbos are measured. Shows the first one.
        let turbos = response.a_value() as u8;
        let (high, low) = if turbos & 0b01 != 0 {
            (response.b_value(), response.c_value())
        } else if turbos & 0b10 != 0 {
            (response.d_value(), response.e_value())
        } else {
            return Scalar::no_data();
        };
        Scalar::new(
            10.0 * ((256.0 * high) + low),
            Unit::RPM,
            Some(self.unit_preferences),
        )
    }

    // TODO
    pub fn exhaust_gas_temp(&self) -> Scalar {
        Scalar::no_data()
    }
}

#[cfg(test)]
mod tests {
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;
    use crate::scalar::{Unit, UnitPreferences};

    #[test]
    fn boost_needs_both_pressures() {
        let boost = |baro, pressure: Unit| {
            let mut preferences = serde_json::to_value(UnitPreferences::default()).unwrap();
            preferences["pressure"] = serde_json::to_value(pressure).unwrap();
            let (mut obd, _) = fake_obd(&[("010B", "7E8 03 41 0B C8 \r\r"), ("0133", baro)]);
            obd.set_unit_preferences(serde_json::from_value(preferences).unwrap());
            obd.boost_guage_pressure()
        };
        for unit in [Unit::KiloPascal, Unit::PSI] {
            let read = boost("7E8 03 41 33 64 \r\r", unit);
            assert!(read.unit == Unit::PSI && (read.value - 14.5).abs() < 0.05, "{}", read.value);
            assert!(boost("NO DATA\r\r", unit).unit == Unit::NoData);
        }
    }
}
