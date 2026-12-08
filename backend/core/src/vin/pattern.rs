use sqlite::State;

use crate::vin::{ElementId, Error, VIN};

impl VIN {
    pub(crate) fn get_lookup_table(&self, element_id: ElementId) -> Result<String, Error> {
        let con = self.vpic_connection()?;
        let query = "SELECT LookupTable FROM Element WHERE Id = ?";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((1, element_id.as_i64()))
            .map_err(|_| Error::VPICQueryError(query))?;
        let mut resolved = None;
        while statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            let name = statement
                .read::<String, _>("LookupTable")
                .map_err(|_| Error::VPICQueryError(query))?;
            if resolved.as_ref().is_some_and(|previous| previous != &name) {
                return Err(Error::AmbiguousVehicleDefinition);
            }
            resolved = Some(name);
        }
        resolved.ok_or(Error::VPICNoLookupTable(element_id))
    }

    pub(crate) fn get_vspec_from_pattern(&self, element_id: ElementId) -> Result<String, Error> {
        let table_name = self.get_lookup_table(element_id)?;
        let data = self.query_vspec_pattern(element_id)?;
        let id: i64 = data.3.parse().map_err(|_| Error::ParseError)?;
        self.get_vehicle_spec(&table_name, id)
    }

    /// Bounded ASCII vPIC pattern matching, including full percent suffixes.
    pub(crate) fn match_pattern(key: &str, pattern: &str) -> bool {
        // VIN descriptors are short; reject unsupported or oversized grammar.
        if !key.is_ascii() || !pattern.is_ascii() || key.len() > 17 || pattern.len() > 256 {
            return false;
        }
        let key = key.as_bytes();
        let mut pattern = pattern.bytes().peekable();
        let mut reachable = [false; 18];
        reachable[0] = true;
        while let Some(token) = pattern.next() {
            if token == b'%' {
                for index in 1..=key.len() {
                    reachable[index] |= reachable[index - 1];
                }
                continue;
            }

            let mut accepted = [false; 128];
            match token {
                b'_' => accepted.fill(true),
                b'[' => {
                    let negated = pattern.peek() == Some(&b'^');
                    if negated {
                        pattern.next();
                    }
                    let mut populated = false;
                    loop {
                        let Some(first) = pattern.next() else {
                            return false;
                        };
                        if first == b']' {
                            break;
                        }
                        populated = true;
                        if pattern.peek() == Some(&b'-') {
                            pattern.next();
                            let Some(last) = pattern.next() else {
                                return false;
                            };
                            if last == b']' || first > last {
                                return false;
                            }
                            accepted[usize::from(first)..=usize::from(last)].fill(true);
                        } else {
                            accepted[usize::from(first)] = true;
                        }
                    }
                    if !populated {
                        return false;
                    }
                    if negated {
                        for value in &mut accepted {
                            *value = !*value;
                        }
                    }
                }
                literal => accepted[usize::from(literal)] = true,
            }
            for index in (1..=key.len()).rev() {
                reachable[index] = reachable[index - 1] && accepted[usize::from(key[index - 1])];
            }
            reachable[0] = false;
        }
        reachable[key.len()]
    }

    pub fn get_organization_id(&self) -> Result<i64, Error> {
        let con = self.vpic_connection()?;
        let query = "SELECT OrgId FROM Wmi_VinSchema WHERE WmiId = ? AND VinSchemaId = ? AND ? BETWEEN YearFrom AND IFNULL(YearTo, 2999)";
        let wmi_id = self.get_wmi_id()?;
        let vin_schema_id = self.get_vin_schema_id()?;
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((1, wmi_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((2, vin_schema_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((3, i64::from(self.get_model_year()?)))
            .map_err(|_| Error::VPICQueryError(query))?;

        let mut resolved = None;
        while statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            let id = statement
                .read::<i64, _>("OrgId")
                .map_err(|_| Error::VPICQueryError(query))?;
            if resolved.is_some_and(|previous| previous != id) {
                return Err(Error::AmbiguousVehicleDefinition);
            }
            resolved = Some(id);
        }
        resolved.ok_or(Error::NoResultsFound(query))
    }

    /// Returns a row from Pattern table
    /// that matches conditions:
    /// 1. Schema ID
    /// 2. Element Id
    /// 3. Key matches pattern 'Keys'
    pub(crate) fn query_pattern(
        &self,
        element_id: ElementId,
        key: &str,
    ) -> Result<(i64, i64, String, i64, String), Error> {
        let con = self.vpic_connection()?;

        let possible_vin_schema_ids = self.get_similiar_vin_schema_ids()?;

        let placeholders = possible_vin_schema_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!(
            "SELECT * FROM Pattern WHERE VinSchemaId IN ({}) AND ElementId = ?",
            placeholders
        );
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError("query pattern"))?;

        for (i, id) in possible_vin_schema_ids.iter().enumerate() {
            statement
                .bind((i + 1, *id))
                .map_err(|_| Error::VPICQueryError("query pattern"))?;
        }

        statement
            .bind((possible_vin_schema_ids.len() + 1, element_id.as_i64()))
            .map_err(|_| Error::VPICQueryError("query pattern"))?;

        let mut matched: Option<(i64, i64, String, i64, String)> = None;
        while statement
            .next()
            .map_err(|_| Error::VPICQueryError("query pattern"))?
            == State::Row
        {
            let pattern = statement
                .read::<String, _>("Keys")
                .map_err(|_| Error::VPICQueryError("query pattern"))?;

            let pattern_sql_like = pattern.replace("*", "_") + "%"; // simulate MSSQL logic

            if VIN::match_pattern(key, &pattern_sql_like) {
                let pattern_id = statement
                    .read::<i64, _>("Id")
                    .map_err(|_| Error::VPICQueryError("query pattern"))?;

                let attribute_id = statement
                    .read::<String, _>("AttributeId")
                    .map_err(|_| Error::VPICQueryError("query pattern"))?;

                let vin_schema_id = statement
                    .read::<i64, _>("VinSchemaId")
                    .map_err(|_| Error::VPICQueryError("query pattern"))?;

                let candidate = (
                    pattern_id,
                    vin_schema_id,
                    pattern,
                    element_id.as_i64(),
                    attribute_id,
                );
                if let Some(previous) = &matched {
                    if previous.4 != candidate.4 {
                        return Err(Error::AmbiguousVehicleDefinition);
                    }
                    // Identical attributes may appear in multiple rows.
                    // Stable provenance choice is safe only after equality.
                    if candidate.0 < previous.0 {
                        matched = Some(candidate);
                    }
                } else {
                    matched = Some(candidate);
                }
            }
        }

        matched.ok_or(Error::NoResultsFound("query pattern"))
    }

    pub(crate) fn query_vspec_pattern(
        &self,
        element_id: ElementId,
    ) -> Result<(i64, i64, i64, String), Error> {
        let vspec_pattern_id = self.get_vspec_pattern_id()?;
        let con = self.vpic_connection()?;

        let query =
            "SELECT * FROM VehicleSpecPattern WHERE VSpecSchemaPatternId = ? and ElementId = ?";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((1, vspec_pattern_id))
            .map_err(|_| Error::VPICQueryError(query))?;

        statement
            .bind((2, element_id.as_i64()))
            .map_err(|_| Error::VPICQueryError(query))?;

        let mut matched: Option<(i64, i64, i64, String)> = None;
        while statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            let pattern_id = statement
                .read::<i64, _>("Id")
                .map_err(|_| Error::VPICQueryError(query))?;
            let attribute_id = statement
                .read::<String, _>("AttributeId")
                .map_err(|_| Error::VPICQueryError(query))?;
            let candidate = (
                pattern_id,
                vspec_pattern_id,
                element_id.as_i64(),
                attribute_id,
            );
            if let Some(previous) = &matched {
                if previous.3 != candidate.3 {
                    return Err(Error::AmbiguousVehicleDefinition);
                }
                if candidate.0 < previous.0 {
                    matched = Some(candidate);
                }
            } else {
                matched = Some(candidate);
            }
        }
        matched.ok_or(Error::NoResultsFound(query))
    }

    pub(crate) fn get_vehicle_spec(
        &self,
        lookup_table: &str,
        spec_id: i64,
    ) -> Result<String, Error> {
        self.lookup_name_from_id(lookup_table, spec_id)
    }

    pub fn get_vspec_pattern_id(&self) -> Result<i64, Error> {
        if let Some(id) = self.vspec_pattern_id.get() {
            return Ok(*id);
        }
        let schema_id = self.get_vspec_schema_id()?;
        let con = self.vpic_connection()?;
        let query = "SELECT DISTINCT Id FROM VSpecSchemaPattern WHERE SchemaId = ?";
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError(query))?;
        statement
            .bind((1, schema_id))
            .map_err(|_| Error::VPICQueryError(query))?;
        let mut ids = Vec::new();
        while statement.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
            ids.push(
                statement
                    .read::<i64, _>("Id")
                    .map_err(|_| Error::VPICQueryError(query))?,
            );
        }
        let mut resolved = None;
        for id in &ids {
            let query = "SELECT ElementId, AttributeId FROM VehicleSpecPattern WHERE IsKey = 1 AND VSpecSchemaPatternId = ?";
            let mut keys = con
                .prepare(query)
                .map_err(|_| Error::VPICQueryError(query))?;
            keys.bind((1, *id))
                .map_err(|_| Error::VPICQueryError(query))?;
            let mut has_key = false;
            let mut all_match = true;
            while keys.next().map_err(|_| Error::VPICQueryError(query))? == State::Row {
                has_key = true;
                let raw_id = keys
                    .read::<i64, _>("ElementId")
                    .map_err(|_| Error::VPICQueryError(query))?;
                let element_id = u16::try_from(raw_id)
                    .ok()
                    .and_then(|value| ElementId::try_from(value).ok())
                    .ok_or(Error::InvalidVSpecPatternId)?;
                let expected = keys
                    .read::<String, _>("AttributeId")
                    .map_err(|_| Error::VPICQueryError(query))?;
                // Missing or conflicting evidence must not select another candidate.
                let actual = self.query_pattern(element_id, self.as_key())?;
                all_match &= actual.4 == expected;
            }
            if !has_key && ids.len() > 1 {
                return Err(Error::AmbiguousVehicleDefinition);
            }
            if all_match {
                if resolved.is_some() {
                    return Err(Error::AmbiguousVehicleDefinition);
                }
                resolved = Some(*id);
            }
        }
        let id = resolved.ok_or(Error::InvalidVSpecPatternId)?;
        let _ = self.vspec_pattern_id.set(id);
        Ok(id)
    }
}

#[cfg(test)]
mod vin_pattern_integrity_tests {
    use super::*;

    #[test]
    fn wildcard_requires_the_complete_suffix_and_valid_class() {
        for (key, pattern, expected) in [
            ("ABXYZCD", "AB%CD", true),
            ("ABXYZ", "AB%CD", false),
            ("ABCD", "AB%CD", true),
            ("ABXYZ", "AB%", true),
            ("AB7", "AB[0-9]", true),
            ("ABX", "AB[^0-9]", true),
            ("AB7", "AB[^0-9]", false),
            ("ABX", "AB[X", false),
            ("ABX", "AB[^", false),
            ("ABX", "AB[Z-A]", false),
            ("ABX", "AB[]", false),
            ("ABX", "AB_", true),
        ] {
            assert_eq!(
                VIN::match_pattern(key, pattern),
                expected,
                "{key} / {pattern}"
            );
        }
        assert!(!VIN::match_pattern("ABC", &"%".repeat(257)));
    }

    #[test]
    fn organization_resolution_is_year_scoped_and_rejects_conflicts() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE Wmi (Id INTEGER, Wmi TEXT);
                 INSERT INTO Wmi VALUES (1, 'ABC');
                 CREATE TABLE Wmi_VinSchema (WmiId INTEGER, VinSchemaId INTEGER, OrgId INTEGER, YearFrom INTEGER, YearTo INTEGER);
                 INSERT INTO Wmi_VinSchema VALUES (1, 10, 1, 1990, 2000), (1, 10, 2, 2001, 2005);
                 CREATE TABLE Pattern (Id INTEGER, VinSchemaId INTEGER, ElementId INTEGER, Keys TEXT, AttributeId TEXT);
                 INSERT INTO Pattern VALUES (1,10,28,'12345','100');",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let mut vin = VIN::default();
            vin.vin.set("ABC123456W1234567".into()).unwrap();
            vin.vpic_db_con = Some(con);
            assert_eq!(vin.get_organization_id().unwrap(), 1);
            let con = vin.vpic_connection().unwrap();
            con.execute("INSERT INTO Wmi_VinSchema VALUES (1, 10, 1, 1990, 2000)")
                .unwrap();
            assert_eq!(vin.get_organization_id().unwrap(), 1);
            con.execute("INSERT INTO Wmi_VinSchema VALUES (1, 10, 3, 1990, 2000)")
                .unwrap();
            assert!(matches!(
                vin.get_organization_id(),
                Err(Error::AmbiguousVehicleDefinition)
            ));
        }
    }

    #[test]
    fn conflicting_spec_attributes_are_rejected_independent_of_row_order() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE VehicleSpecPattern (Id INTEGER, VSpecSchemaPatternId INTEGER, ElementId INTEGER, AttributeId TEXT);
                 INSERT INTO VehicleSpecPattern VALUES (2,10,28,'100'), (1,10,28,'100');",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let mut vin = VIN::default();
            vin.vspec_pattern_id.set(10).unwrap();
            vin.vpic_db_con = Some(con);
            let matched = vin.query_vspec_pattern(ElementId::VehicleModel).unwrap();
            assert_eq!(matched.0, 1);
            assert_eq!(matched.3, "100");
            vin.vpic_connection()
                .unwrap()
                .execute("INSERT INTO VehicleSpecPattern VALUES (3,10,28,'200')")
                .unwrap();
            assert!(matches!(
                vin.query_vspec_pattern(ElementId::VehicleModel),
                Err(Error::AmbiguousVehicleDefinition)
            ));
        }
    }

    #[test]
    fn specification_candidates_require_every_key_and_unique_match() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE Wmi (Id INTEGER, Wmi TEXT);
                 INSERT INTO Wmi VALUES (1,'ABC');
                 CREATE TABLE Wmi_VinSchema (WmiId INTEGER, VinSchemaId INTEGER, OrgId INTEGER, YearFrom INTEGER, YearTo INTEGER);
                 INSERT INTO Wmi_VinSchema VALUES (1,10,1,1990,2000);
                 CREATE TABLE Pattern (Id INTEGER, VinSchemaId INTEGER, ElementId INTEGER, Keys TEXT, AttributeId TEXT);
                 INSERT INTO Pattern VALUES (1,10,28,'12345','100'), (2,10,38,'12345','A');
                 CREATE TABLE VSpecSchemaPattern (Id INTEGER, SchemaId INTEGER);
                 INSERT INTO VSpecSchemaPattern VALUES (1,50), (2,50);
                 CREATE TABLE VehicleSpecPattern (VSpecSchemaPatternId INTEGER, IsKey INTEGER, ElementId INTEGER, AttributeId TEXT);
                 INSERT INTO VehicleSpecPattern VALUES (1,1,28,'100'), (1,1,38,'B'), (2,1,28,'100'), (2,1,38,'A');",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let mut vin = VIN::default();
            vin.vin.set("ABC123456W1234567".into()).unwrap();
            vin.vspec_schema_id.set(50).unwrap();
            vin.vpic_db_con = Some(con);
            assert_eq!(vin.get_vspec_pattern_id().unwrap(), 2);
            let _ = vin.vspec_pattern_id.take();
            vin.vpic_connection().unwrap().execute("UPDATE VehicleSpecPattern SET AttributeId = 'A' WHERE VSpecSchemaPatternId = 1 AND ElementId = 38").unwrap();
            assert!(matches!(
                vin.get_vspec_pattern_id(),
                Err(Error::AmbiguousVehicleDefinition)
            ));
        }
    }

    #[test]
    fn lookup_tables_and_names_reject_conflicts_and_treat_names_as_identifiers() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE Element (Id INTEGER, LookupTable TEXT);
                 INSERT INTO Element VALUES (28,'Model'), (28,'Model');
                 CREATE TABLE Model (Id INTEGER, Name TEXT);
                 INSERT INTO Model VALUES (1,'A'), (1,'A');
                 CREATE TABLE \"Model With Spaces\" (Id INTEGER, Name TEXT);
                 INSERT INTO \"Model With Spaces\" VALUES (1,'B');",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let vin = VIN {
                vpic_db_con: Some(con),
                ..VIN::default()
            };
            assert_eq!(
                vin.get_lookup_table(ElementId::VehicleModel).unwrap(),
                "Model"
            );
            assert_eq!(vin.get_vehicle_spec("Model", 1).unwrap(), "A");
            assert_eq!(vin.get_vehicle_spec("Model With Spaces", 1).unwrap(), "B");
            assert!(vin.get_vehicle_spec("Model WHERE 1=1 --", 1).is_err());
            let con = vin.vpic_connection().unwrap();
            con.execute(
                "INSERT INTO Element VALUES (28,'Other');
                 INSERT INTO Model VALUES (1,'C');",
            )
            .unwrap();
            assert!(matches!(
                vin.get_lookup_table(ElementId::VehicleModel),
                Err(Error::AmbiguousVehicleDefinition)
            ));
            assert!(matches!(
                vin.get_vehicle_spec("Model", 1),
                Err(Error::AmbiguousVehicleDefinition)
            ));
        }
    }

    #[test]
    fn conflicting_patterns_are_rejected_independent_of_row_order() {
        for reversed in [false, true] {
            let con = sqlite::Connection::open(":memory:").unwrap();
            con.execute(
                "CREATE TABLE Wmi (Id INTEGER, Wmi TEXT);
                 INSERT INTO Wmi VALUES (1, 'ABC');
                 CREATE TABLE Wmi_VinSchema (WmiId INTEGER, VinSchemaId INTEGER, OrgId INTEGER, YearFrom INTEGER, YearTo INTEGER);
                 INSERT INTO Wmi_VinSchema VALUES (1, 10, 1, 1990, 2000);
                 CREATE TABLE Pattern (Id INTEGER, VinSchemaId INTEGER, ElementId INTEGER, Keys TEXT, AttributeId TEXT);
                 INSERT INTO Pattern VALUES (1,10,28,'12345','100'), (2,10,28,'12345','200');",
            )
            .unwrap();
            if reversed {
                con.execute("PRAGMA reverse_unordered_selects=ON").unwrap();
            }
            let mut vin = VIN::default();
            vin.vin.set("ABC123456W1234567".into()).unwrap();
            vin.vpic_db_con = Some(con);
            assert!(matches!(
                vin.get_model_id(),
                Err(Error::AmbiguousVehicleDefinition)
            ));
        }
    }
}
