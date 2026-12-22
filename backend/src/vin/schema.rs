use sqlite::State;

use crate::vin::{ElementId, Error, VIN};

impl VIN {
    pub fn get_vin_schema_id(&self) -> Result<i64, Error> {
        let model_year = self.get_model_year()?;
        let vin_schema_id = *self.vin_schema_id.get_or_init(|| {
            let key = self.as_key();
            let wmi_id = self.get_wmi_id().unwrap_or(-1); // This is okay because the query will return no results.

            // The schema is one with a pattern for the model (element 28) that fits this
            // VIN, for the right model year and WMI.

            let con = match self.vpic_connection() {
                Ok(c) => c,
                Err(_) => return -1,
            };

            let query = "SELECT * FROM Pattern WHERE ElementId = 28";
            let mut statement = match con.prepare(query) {
                Ok(stmt) => stmt,
                Err(_) => return -1,
            };

            let mut matched_schema_ids = Vec::new();

            while let Ok(State::Row) = statement.next() {
                let pattern = match statement.read::<String, _>("Keys") {
                    Ok(p) => p,
                    Err(_) => return -1,
                };

                let pattern_sql_like = pattern.replace("*", "_") + "%"; // simulate MSSQL logic

                if VIN::match_pattern(key, &pattern_sql_like) {
                    let vin_schema_id = match statement.read::<i64, _>("VinSchemaId") {
                        Ok(id) => id,
                        Err(_) => return -1,
                    };
                    matched_schema_ids.push(vin_schema_id);
                }
            }

            let query = "SELECT * FROM Wmi_VinSchema WHERE WmiId = ? and ? BETWEEN YearFrom and IFNULL(YearTo, 2999)";
            let mut statement = match con.prepare(query) {
                Ok(stmt) => stmt,
                Err(_) => return -1,
            };

            if statement.bind((1, wmi_id)).is_err() {
                return -1;
            }
            if statement.bind((2, model_year as i64)).is_err() {
                return -1;
            }

            while let Ok(State::Row) = statement.next() {
                let schema_id = match statement.read::<i64, _>("VinSchemaId") {
                    Ok(id) => id,
                    Err(_) => return -1,
                };

                if matched_schema_ids.contains(&schema_id) {
                    return schema_id;
                }
            }

            -1
        });

        if vin_schema_id == -1 {
            Err(Error::InvalidVinSchemaId)
        } else {
            Ok(vin_schema_id)
        }
    }

    pub fn get_model_id(&self) -> Result<i64, Error> {
        let key = self.as_key();
        let data = self.query_pattern(ElementId::VehicleModel, key)?;

        data.4.parse().map_err(|_| Error::ParseError)
    }

    /// Similar means they have the same OrgId.
    pub fn get_similiar_vin_schema_ids(&self) -> Result<Vec<i64>, Error> {
        let org_id = self.get_organization_id()?;
        let wmi_id = self.get_wmi_id()?;

        let con = self.vpic_connection()?;
        let query = "SELECT * FROM Wmi_VinSchema WHERE WmiId = ? and OrgId = ?";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((1, wmi_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((2, org_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        let mut schema_ids = Vec::new();
        while let Ok(State::Row) = statement.next() {
            let vin_schema_id = statement
                .read::<i64, _>("VinSchemaId")
                .map_err(|_| Error::VPICQueryError(query))?;
            schema_ids.push(vin_schema_id);
        }

        Ok(schema_ids)
    }

    pub fn get_vspec_schema_id(&self) -> Result<i64, Error> {
        let con = self.vpic_connection()?;
        let make_id = self.get_make_id()?;
        let model_id = self.get_model_id()?;
        println!("model id: {}", model_id);
        let mut matched_spec_schema_ids = Vec::new();

        let vspec_schema_id = *self.vspec_schema_id.get_or_init(|| {
            let query1 = "SELECT Id FROM VehicleSpecSchema WHERE MakeId = ?";
            let mut statement1 = match con.prepare(query1) {
                Ok(stmt) => stmt,
                Err(_) => return -1,
            };
            if statement1.bind((1, make_id)).is_err() {
                return -1;
            }

            while let Ok(State::Row) = statement1.next() {
                let id = match statement1.read::<i64, _>("Id") {
                    Ok(id) => id,
                    Err(_) => return -1,
                };
                matched_spec_schema_ids.push(id);
            }
            matched_spec_schema_ids.sort();

            let query2 =
                "SELECT VehicleSpecSchemaId FROM VehicleSpecSchema_Model WHERE ModelId = ?";
            let mut statement2 = match con.prepare(query2) {
                Ok(stmt) => stmt,
                Err(_) => return -1,
            };
            if statement2.bind((1, model_id)).is_err() {
                return -1;
            }

            while let Ok(State::Row) = statement2.next() {
                let spec_schema_id = match statement2.read::<i64, _>("VehicleSpecSchemaId") {
                    Ok(id) => id,
                    Err(_) => return -1,
                };

                match matched_spec_schema_ids.binary_search(&spec_schema_id) {
                    Ok(_) => return spec_schema_id,
                    Err(_) => continue,
                }
            }

            -1
        });

        if vspec_schema_id == -1 {
            Err(Error::InvalidVSpecSchemaId)
        } else {
            Ok(vspec_schema_id)
        }
    }
}
