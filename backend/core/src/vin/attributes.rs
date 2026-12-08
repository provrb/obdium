use sqlite::State;
use std::str::FromStr;

use crate::vin::{ElementId, Error, VIN};

/// Historical 1980–2009 and 2010–2039 VIN model-year cycles.
fn model_year_candidates(code: char) -> Option<[i32; 2]> {
    let index = "ABCDEFGHJKLMNPRSTVWXY123456789"
        .chars()
        .position(|ch| ch == code)?;
    let first = 1980 + i32::try_from(index).ok()?;
    Some([first, first + 30])
}

impl VIN {
    pub(crate) fn get_attribute_id_from_pattern<T: FromStr>(
        &self,
        element_id: ElementId,
    ) -> Result<T, Error>
    where
        T::Err: std::fmt::Debug,
    {
        let key = self.as_key();
        let data = self.query_pattern(element_id, key)?;

        data.4.parse::<T>().map_err(|_| Error::ParseError)
    }

    pub(crate) fn lookup_name_from_id(&self, table_name: &str, id: i64) -> Result<String, Error> {
        const CONTEXT: &str = "lookup_name_from_id";
        if table_name.is_empty() || table_name.chars().any(char::is_control) {
            return Err(Error::VPICQueryError(CONTEXT));
        }
        let con = self.vpic_connection()?;
        // A catalogue-supplied table name is one identifier, never SQL syntax.
        let query = format!(
            "SELECT Name FROM \"{}\" WHERE Id = ?",
            table_name.replace('"', "\"\"")
        );
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(CONTEXT))?;
        statement
            .bind((1, id))
            .map_err(|_| Error::VPICQueryError(CONTEXT))?;
        let mut resolved = None;
        while statement
            .next()
            .map_err(|_| Error::VPICQueryError(CONTEXT))?
            == State::Row
        {
            let name = statement
                .read::<String, _>("Name")
                .map_err(|_| Error::VPICQueryError(CONTEXT))?;
            if resolved.as_ref().is_some_and(|previous| previous != &name) {
                return Err(Error::AmbiguousVehicleDefinition);
            }
            resolved = Some(name);
        }
        resolved.ok_or(Error::NoResultsFound(CONTEXT))
    }

    /// Possible years in the two historical cycles, without a clock heuristic.
    /// This does not establish that the VIN uses this regional encoding.
    pub fn get_model_year_candidates(&self) -> Result<[i32; 2], Error> {
        let code = self.get_vin().chars().nth(9).unwrap_or('\0');
        model_year_candidates(code).ok_or(Error::InvalidCharacter {
            ch: code,
            pos: 9,
            msg: "Invalid character for model year.",
        })
    }

    /// Resolve only a unique candidate supported by the local WMI year ranges.
    /// Catalogue evidence is not proof of manufacture date or VIN authenticity.
    pub fn get_model_year(&self) -> Result<i32, Error> {
        let candidates = self.get_model_year_candidates()?;
        let wmi_id = self.get_wmi_id()?;
        let con = self.vpic_connection()?;
        let query = "SELECT VinSchemaId FROM Wmi_VinSchema WHERE WmiId = ? AND ? BETWEEN YearFrom AND IFNULL(YearTo, 2999)";
        let mut resolved = None;
        for year in candidates {
            let mut statement = con
                .prepare(query)
                .map_err(|_| Error::VPICQueryError(query))?;
            statement
                .bind((1, wmi_id))
                .map_err(|_| Error::VPICQueryError(query))?;
            statement
                .bind((2, i64::from(year)))
                .map_err(|_| Error::VPICQueryError(query))?;
            if statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
                if resolved.is_some() {
                    return Err(Error::AmbiguousModelYear);
                }
                resolved = Some(year);
            }
        }
        resolved.ok_or(Error::InvalidModelYear)
    }

    pub fn get_vehicle_manufacturer(&self) -> Result<String, Error> {
        let manufactur_id = self.get_manufacturer_id()?;
        self.lookup_name_from_id("Manufacturer", manufactur_id)
    }

    pub fn get_engine_model(&self) -> Result<String, Error> {
        self.get_attribute_id_from_pattern::<String>(ElementId::EngineModel)
    }

    pub fn get_cylinder_count(&self) -> Result<i64, Error> {
        self.get_attribute_id_from_pattern::<i64>(ElementId::EngineCylinderCount)
    }

    pub fn get_engine_displacement(&self) -> Result<f64, Error> {
        self.get_attribute_id_from_pattern::<f64>(ElementId::EngineDisplacement)
    }

    pub fn get_fuel_type(&self) -> Result<String, Error> {
        let fuel_type_id = self.get_attribute_id_from_pattern::<i64>(ElementId::FuelType)?;
        self.lookup_name_from_id("FuelType", fuel_type_id)
    }

    pub fn get_valve_train_design(&self) -> Result<String, Error> {
        let id = self.get_attribute_id_from_pattern::<i64>(ElementId::ValveTrainDesign)?;
        self.lookup_name_from_id("ValvetrainDesign", id)
    }

    pub fn get_fuel_delivery_type(&self) -> Result<String, Error> {
        let id = self.get_attribute_id_from_pattern(ElementId::FuelDeliveryType)?;

        self.lookup_name_from_id("FuelDeliveryType", id)
    }

    pub fn has_turbo(&self) -> Result<bool, Error> {
        let turbo = self.get_attribute_id_from_pattern::<i64>(ElementId::HasTurbo)?;

        Ok(turbo == 1)
    }

    pub fn get_engine_manufacturer(&self) -> Result<String, Error> {
        self.get_attribute_id_from_pattern::<String>(ElementId::EngineManufacturer)
    }

    pub fn get_vehicle_door_count(&self) -> Result<String, Error> {
        self.get_attribute_id_from_pattern(ElementId::VehicleDoorCount)
    }

    pub fn get_vehicle_model(&self) -> Result<String, Error> {
        let model_id = self.get_model_id()?;
        self.lookup_name_from_id("Model", model_id)
    }

    pub fn get_vehicle_type(&self) -> Result<String, Error> {
        let type_id = self.get_vehicle_type_id()?;
        self.lookup_name_from_id("VehicleType", type_id)
    }

    pub fn get_plant_country(&self) -> Result<String, Error> {
        let country_id = self.get_attribute_id_from_pattern::<i64>(ElementId::PlantCountry)?;
        self.lookup_name_from_id("Country", country_id)
    }

    pub fn get_plant_city(&self) -> Result<String, Error> {
        self.get_attribute_id_from_pattern(ElementId::PlantCity)
    }

    pub fn get_vehicle_make(&self) -> Result<String, Error> {
        let make_id = self.get_make_id()?;
        self.lookup_name_from_id("Make", make_id)
    }

    pub fn get_body_class(&self) -> Result<String, Error> {
        let body_style_id = self.get_attribute_id_from_pattern::<i64>(ElementId::BodyClass)?;

        self.lookup_name_from_id("BodyStyle", body_style_id)
    }

    pub fn get_transmission_style(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::TransmissionStyle)
    }

    pub fn get_steering_location(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::SteeringLocation)
    }

    pub fn abs_availablility(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::ABS)
    }

    pub fn keyless_ignition_availability(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::KeylessIgnition)
    }

    pub fn airbag_locations_front(&self) -> Result<String, Error> {
        let airbag_id =
            self.get_attribute_id_from_pattern::<i64>(ElementId::AirbagLocationsFront)?;
        self.lookup_name_from_id("AirBagLocFront", airbag_id)
    }

    pub fn airbag_locations_knee(&self) -> Result<String, Error> {
        let airbag_id =
            self.get_attribute_id_from_pattern::<i64>(ElementId::AirbagLocationsKnee)?;

        self.lookup_name_from_id("AirBagLocKnee", airbag_id)
    }

    pub fn airbag_locations_side(&self) -> Result<String, Error> {
        let airbag_id =
            self.get_attribute_id_from_pattern::<i64>(ElementId::AirbagLocationsSide)?;
        self.lookup_name_from_id("AirBagLocations", airbag_id)
    }

    pub fn airbag_locations_curtain(&self) -> Result<String, Error> {
        let airbag_id =
            self.get_attribute_id_from_pattern::<i64>(ElementId::AirbagLocationsCurtain)?;

        self.lookup_name_from_id("AirBagLocations", airbag_id)
    }

    pub fn get_drive_type(&self) -> Result<String, Error> {
        let id = self.get_attribute_id_from_pattern::<i64>(ElementId::DriveType)?;
        self.lookup_name_from_id("DriveType", id)
    }

    pub fn get_axle_count(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::AxleCount)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    pub fn get_brake_system(&self) -> Result<String, Error> {
        let id = self.get_attribute_id_from_pattern(ElementId::BrakeSystem)?;
        self.lookup_name_from_id("BrakeSystem", id)
    }

    pub fn electronic_stability_control(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::ElectronicStabilityControl)
    }

    pub fn traction_control(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::TractionControl)
    }

    pub fn windows_auto_reverse(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::AutoReverseSystem)
    }

    pub fn get_vehicle_weight_rating(&self) -> Result<String, Error> {
        let id = self.get_attribute_id_from_pattern::<i64>(ElementId::VehicleWeightRating)?;
        self.lookup_name_from_id("GrossVehicleWeightRating", id)
    }

    pub fn get_plant_company(&self) -> Result<String, Error> {
        self.get_attribute_id_from_pattern::<String>(ElementId::PlantCompanyName)
    }

    pub fn get_plant_state(&self) -> Result<String, Error> {
        match self.get_attribute_id_from_pattern::<String>(ElementId::PlantState) {
            Ok(state) => Ok(state),
            Err(_) => Ok("Not Applicable".to_string()),
        }
    }

    /// MPH
    pub fn get_vehicle_top_speed(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::TopSpeedMPH)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    /// Inches
    pub fn get_front_wheel_size(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::WheelSizeFront)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    /// Inches
    pub fn get_rear_wheel_size(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::WheelSizeRear)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    pub fn dynamic_brake_support(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::DynamicBrakeSupport)
    }

    pub fn backup_camera(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::BackupCamera)
    }

    pub fn automatic_crash_notification(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::ACN)
    }

    pub fn daytime_running_light(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::DaytimeRunningLight)
    }

    pub fn semiauto_headlamp_beam_switching(&self) -> Result<String, Error> {
        self.get_vspec_from_pattern(ElementId::SemiAutoHeadlampBeamSwitching)
    }

    pub fn get_transmission_speeds(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::TransmissionSpeeds)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    pub fn get_vehicle_base_price(&self) -> Result<f64, Error> {
        let data = self.query_vspec_pattern(ElementId::VehicleBasePrice)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    pub fn vehicle_trim(&self) -> Result<String, Error> {
        self.get_attribute_id_from_pattern(ElementId::Trim)
    }

    pub fn seatbelt_type(&self) -> Result<String, Error> {
        let id = self.get_attribute_id_from_pattern::<i64>(ElementId::SeatbeltType)?;
        self.lookup_name_from_id("SeatBeltsAll", id)
    }

    pub fn number_of_seats(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::NumberOfSeats)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }

    pub fn number_of_rows(&self) -> Result<i64, Error> {
        let data = self.query_vspec_pattern(ElementId::NumberOfRows)?;
        data.3.parse().map_err(|_| Error::ParseError)
    }
}

#[cfg(test)]
mod calendar_remediation_tests {
    use super::*;

    #[test]
    fn model_year_candidates_preserve_both_cycles_without_calendar() {
        assert_eq!(model_year_candidates('W'), Some([1998, 2028]));
        assert_eq!(model_year_candidates('A'), Some([1980, 2010]));
        assert_eq!(model_year_candidates('9'), Some([2009, 2039]));
        for invalid in ['I', 'O', 'Q', 'U', 'Z', '0'] {
            assert_eq!(model_year_candidates(invalid), None);
        }
    }

    fn fixture(year_ranges: &str) -> VIN {
        let con = sqlite::Connection::open(":memory:").unwrap();
        con.execute(
            "CREATE TABLE Wmi (Id INTEGER, Wmi TEXT);
             INSERT INTO Wmi VALUES (1, 'ABC');
             CREATE TABLE Wmi_VinSchema (WmiId INTEGER, VinSchemaId INTEGER, YearFrom INTEGER, YearTo INTEGER);",
        )
        .unwrap();
        con.execute(year_ranges).unwrap();
        let mut vin = VIN::default();
        vin.vin.set("ABC123456W1234567".into()).unwrap();
        vin.vpic_db_con = Some(con);
        vin
    }

    #[test]
    fn catalogue_year_resolution_rejects_ambiguity_and_missing_evidence() {
        let old = fixture("INSERT INTO Wmi_VinSchema VALUES (1, 10, 1990, 2000)");
        assert_eq!(old.get_model_year().unwrap(), 1998);
        let new = fixture("INSERT INTO Wmi_VinSchema VALUES (1, 20, 2025, 2030)");
        assert_eq!(new.get_model_year().unwrap(), 2028);
        let both =
            fixture("INSERT INTO Wmi_VinSchema VALUES (1, 10, 1990, 2000), (1, 20, 2025, 2030)");
        assert!(matches!(
            both.get_model_year(),
            Err(Error::AmbiguousModelYear)
        ));
        let missing = fixture("");
        assert!(matches!(
            missing.get_model_year(),
            Err(Error::InvalidModelYear)
        ));
    }
}
