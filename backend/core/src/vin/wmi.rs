use sqlite::State;
use std::str::FromStr;

use crate::vin::{Error, VIN};

impl VIN {
    pub(crate) fn query_wmi<T: FromStr>(&self, column_name: &str) -> Result<T, Error>
    where
        T::Err: std::fmt::Debug,
    {
        let wmi = self.get_wmi();
        let con = self.vpic_connection()?;

        let query = format!("SELECT {} FROM Wmi WHERE Wmi = ?", column_name);
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError("query_wmi"))?;

        statement
            .bind((1, wmi))
            .map_err(|_| Error::VPICQueryError("query_wmi"))?;

        let mut resolved = None;
        while statement
            .next()
            .map_err(|_| Error::VPICQueryError("query_wmi"))?
            == State::Row
        {
            let data = statement
                .read::<String, _>(column_name)
                .map_err(|_| Error::VPICQueryError("query_wmi"))?;
            if resolved.as_ref().is_some_and(|previous| previous != &data) {
                return Err(Error::AmbiguousVehicleDefinition);
            }
            resolved = Some(data);
        }

        resolved
            .ok_or(Error::NoResultsFound("query_wmi"))?
            .parse::<T>()
            .map_err(|_| Error::ParseError)
    }

    pub fn get_wmi(&self) -> &str {
        self.wmi.get_or_init(|| {
            let vin = self.get_vin();
            let wmi = &vin[..3];
            let last = wmi.chars().last().unwrap_or('\0');

            // ISO 3780's WMI extended form
            if last == '9' {
                let extended_wmi = format!("{}{}", wmi, &vin[11..14]);
                return extended_wmi;
            }

            wmi.to_string()
        })
    }

    pub fn get_wmi_id(&self) -> Result<i64, Error> {
        if let Some(id) = self.wmi_id.get() {
            return Ok(*id);
        }
        let id = self.query_wmi("Id")?;
        let _ = self.wmi_id.set(id);
        Ok(id)
    }

    pub fn get_vehicle_type_id(&self) -> Result<i64, Error> {
        match self.query_wmi("VehicleTypeId") {
            Err(Error::NoResultsFound(_)) => Ok(-1),
            result => result,
        }
    }

    pub fn get_truck_type_id(&self) -> Result<i64, Error> {
        match self.query_wmi("TruckTypeId") {
            Err(Error::NoResultsFound(_)) => Ok(-1),
            result => result,
        }
    }

    pub fn get_make_id(&self) -> Result<i64, Error> {
        let wmi_id = self.get_wmi_id()?;
        let con = self.vpic_connection()?;
        let query = "SELECT DISTINCT MakeId FROM Wmi_Make WHERE WmiId = ?";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((1, wmi_id))
            .map_err(|_| Error::VPICQueryError(query))?;
        if statement.next().map_err(|_| Error::VPICQueryError(query))? != State::Row {
            return Err(Error::NoResultsFound(query));
        }
        let id = statement
            .read::<i64, _>("MakeId")
            .map_err(|_| Error::VPICQueryError(query))?;
        if statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            return Err(Error::AmbiguousVehicleDefinition);
        }
        Ok(id)
    }

    pub fn get_manufacturer_id(&self) -> Result<i64, Error> {
        self.query_wmi("ManufacturerId")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmi_and_make_conflicts_fail_closed() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE Wmi (Id INTEGER, Wmi TEXT, ManufacturerId INTEGER);
                 INSERT INTO Wmi VALUES (1,'ABC',5), (1,'ABC',5);
                 CREATE TABLE Wmi_Make (WmiId INTEGER, MakeId INTEGER);
                 INSERT INTO Wmi_Make VALUES (1,7), (1,7);",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let mut vin = VIN::default();
            vin.vin.set("ABC123456W1234567".into()).unwrap();
            vin.vpic_db_con = Some(con);
            assert_eq!(vin.get_wmi_id().unwrap(), 1);
            assert_eq!(vin.get_make_id().unwrap(), 7);
            assert_eq!(vin.get_manufacturer_id().unwrap(), 5);
            let con = vin.vpic_connection().unwrap();
            con.execute("INSERT INTO Wmi_Make VALUES (1,8); INSERT INTO Wmi VALUES (2,'ABC',6);")
                .unwrap();
            assert!(matches!(
                vin.get_make_id(),
                Err(Error::AmbiguousVehicleDefinition)
            ));
            assert!(matches!(
                vin.get_manufacturer_id(),
                Err(Error::AmbiguousVehicleDefinition)
            ));
            assert!(matches!(
                vin.query_wmi::<i64>("Id"),
                Err(Error::AmbiguousVehicleDefinition)
            ));
        }
    }
}
