use sqlite::State;

use crate::vin::{ElementId, Error, VIN};

impl VIN {
    pub fn get_vin_schema_id(&self) -> Result<i64, Error> {
        if let Some(id) = self.vin_schema_id.get() {
            return Ok(*id);
        }
        let model_year = self.get_model_year()?;
        let wmi_id = self.get_wmi_id()?;
        let key = self.as_key();
        let con = self.vpic_connection()?;
        let query = "SELECT p.VinSchemaId, p.Keys FROM Pattern p WHERE p.ElementId = 28 AND EXISTS (SELECT 1 FROM Wmi_VinSchema w WHERE w.VinSchemaId = p.VinSchemaId AND w.WmiId = ? AND ? BETWEEN w.YearFrom AND IFNULL(w.YearTo, 2999))";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((1, wmi_id))
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((2, i64::from(model_year)))
            .map_err(|_| Error::VPICQueryError(query))?;
        let mut resolved = None;
        while statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            let pattern = statement
                .read::<String, _>("Keys")
                .map_err(|_| Error::VPICQueryError(query))?;
            let pattern_sql_like = pattern.replace("*", "_") + "%";
            if VIN::match_pattern(key, &pattern_sql_like) {
                let id = statement
                    .read::<i64, _>("VinSchemaId")
                    .map_err(|_| Error::VPICQueryError(query))?;
                if resolved.is_some_and(|previous| previous != id) {
                    return Err(Error::AmbiguousVehicleDefinition);
                }
                resolved = Some(id);
            }
        }
        let id = resolved.ok_or(Error::InvalidVinSchemaId)?;
        let _ = self.vin_schema_id.set(id);
        Ok(id)
    }

    pub fn get_model_id(&self) -> Result<i64, Error> {
        let key = self.as_key();
        let data = self.query_pattern(ElementId::VehicleModel, key)?;

        data.4.parse().map_err(|_| Error::ParseError)
    }

    /// Similiar means they have the same OrgId as each other
    pub fn get_similiar_vin_schema_ids(&self) -> Result<Vec<i64>, Error> {
        let org_id = self.get_organization_id()?;
        let wmi_id = self.get_wmi_id()?;

        let con = self.vpic_connection()?;
        let model_year = self.get_model_year()?;
        let query = "SELECT * FROM Wmi_VinSchema WHERE WmiId = ? and OrgId = ? AND ? BETWEEN YearFrom AND IFNULL(YearTo, 2999)";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((1, wmi_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((2, org_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((3, i64::from(model_year)))
            .map_err(|_| Error::VPICQueryError(query))?;
        let mut schema_ids = Vec::new();
        while statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            let vin_schema_id = statement
                .read::<i64, _>("VinSchemaId")
                .map_err(|_| Error::VPICQueryError(query))?;
            schema_ids.push(vin_schema_id);
        }

        schema_ids.sort_unstable();
        schema_ids.dedup();
        Ok(schema_ids)
    }

    pub fn get_vspec_schema_id(&self) -> Result<i64, Error> {
        if let Some(id) = self.vspec_schema_id.get() {
            return Ok(*id);
        }
        let con = self.vpic_connection()?;
        let make_id = self.get_make_id()?;
        let model_id = self.get_model_id()?;
        let query = "SELECT DISTINCT s.Id FROM VehicleSpecSchema s JOIN VehicleSpecSchema_Model m ON s.Id = m.VehicleSpecSchemaId WHERE s.MakeId = ? AND m.ModelId = ?";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((1, make_id))
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((2, model_id))
            .map_err(|_| Error::VPICQueryError(query))?;
        if statement.next().map_err(|_| Error::VPICQueryError(query))? != State::Row {
            return Err(Error::InvalidVSpecSchemaId);
        }
        let id = statement
            .read::<i64, _>("Id")
            .map_err(|_| Error::VPICQueryError(query))?;
        if statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            return Err(Error::AmbiguousVehicleDefinition);
        }
        let _ = self.vspec_schema_id.set(id);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_selection_filters_wmi_year_and_does_not_cache_failure() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE Wmi (Id INTEGER, Wmi TEXT);
                 INSERT INTO Wmi VALUES (1,'ABC');
                 CREATE TABLE Wmi_VinSchema (WmiId INTEGER, VinSchemaId INTEGER, YearFrom INTEGER, YearTo INTEGER);
                 INSERT INTO Wmi_VinSchema VALUES (1,10,1990,2000), (1,11,1990,2000), (1,12,2001,2005), (2,13,1990,2000);
                 CREATE TABLE Pattern (VinSchemaId INTEGER, ElementId INTEGER, Keys TEXT);
                 INSERT INTO Pattern VALUES (10,28,'12345'), (10,28,'12345'), (11,28,'12345'), (12,28,NULL), (13,28,NULL);",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let mut vin = VIN::default();
            vin.vin.set("ABC123456W1234567".into()).unwrap();
            vin.vpic_db_con = Some(con);
            assert!(matches!(
                vin.get_vin_schema_id(),
                Err(Error::AmbiguousVehicleDefinition)
            ));
            assert!(vin.vin_schema_id.get().is_none());
            vin.vpic_connection()
                .unwrap()
                .execute("DELETE FROM Pattern WHERE VinSchemaId = 11")
                .unwrap();
            assert_eq!(vin.get_vin_schema_id().unwrap(), 10);
        }
    }
}
