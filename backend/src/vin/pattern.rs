use sqlite::State;

use crate::vin::{ElementId, Error, VIN};

impl VIN {
    pub(crate) fn get_lookup_table(&self, element_id: ElementId) -> Option<String> {
        // try and find the lookup table name for Element Id
        let con = self.vpic_connection().ok()?;

        let query = "SELECT LookupTable FROM Element WHERE Id = ?";
        let mut statement = con.prepare(query).ok()?;
        statement.bind((1, element_id.as_i64())).ok()?;

        if let Ok(State::Row) = statement.next() {
            statement.read::<String, _>("LookupTable").ok()
        } else {
            None
        }
    }

    pub(crate) fn get_vspec_from_pattern(&self, element_id: ElementId) -> Result<String, Error> {
        let table_name = match self.get_lookup_table(element_id) {
            Some(name) => name,
            None => return Err(Error::VPICNoLookupTable(element_id)),
        };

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
        let con = self.vpic_connection()?;
        let query = format!("SELECT Name FROM {} WHERE Id = ?", lookup_table);
        let mut statement = con
            .prepare(query)
            .map_err(|_| Error::VPICQueryError("get_vehicle_spec: prepare statement"))?;

        statement
            .bind((1, spec_id))
            .map_err(|_| Error::VPICQueryError("get_vehicle_spec: bind statement"))?;

        if let Ok(State::Row) = statement.next() {
            return statement
                .read::<String, _>("Name")
                .map_err(|_| Error::VPICQueryError("get_vehicle_spec: parse response"));
        }

        Err(Error::NoResultsFound("get_vehicle_spec"))
    }

    pub fn get_vspec_pattern_id(&self) -> Result<i64, Error> {
        /*
            So apparently VSpecSchemaPatternIds have a row
            with ElementId 38 (for 'Trim'). If one VSpecSchemaId
            matches multiple VSpecSchemaPatternIds, you can differentiate
            to find the one that matches the correct model by looking at
            the ElementId 38 row's AttributeId. An example might be "Preferred".
            This will always be the same as querying 'Pattern' with ElementId 'Trim'.

            For example, querying ElementId::Trim with id '15103' will give:
            Ok((2080567, 15103, "*J[AE]", 38, "Preferred"))
            Notice the AttributeId, "Preferred".

            Let's get the VSpecSchemaId using get_vehicle_spec_schema_id.
            VSpecSchemaId will be 248 if WmiSchemaId is 15103.
            Now we try and search for the VSpecSchemaPatternId with
            VSpecSchemaId as 248. This query yields multiple VSpecSchemaPatternIds for 248.

            Results:
            VSpecSchemaPatternId - VSpecSchemaId
                            461 - 248
                            462 - 248
                            463 - 248
                            464 - 248
                            465 - 248

            This is an issue because we need the correct VSpecSchemaPatternId to get
            the respective information about the correct vehicle model.

            This is where querying the Trim element id will come in.
            Find expected Trim attribute:
            1. Query 'Pattern' with WmiSchemaId where ElementId = 38 (Trim)
            2. Store this in 'expected_trim'

            For every id (v_id) returned (VSpecSchemaPatternIds)
                1. Query VSpecSchemaPattern for AttributeId
                    where VSpecSchemaPatternId = v_id
                    and ElementId = 38 (Trim)
                2. If AttributeId == expected_trim
                    - Then we found our correct VSpecSchemaPatternId for our vehicle.
                3. Otherwise, continue

            Worst case: If there are no VSpecSchemaPatternIds found, we assume there is no
            VSpecSchemaPatternId for our VSpecSchemaId and return VinError::NoResultsFound.
        */
        let vspec_pattern_id = *self.vspec_pattern_id.get_or_init(|| {
            let vspec_schema_id = match self.get_vspec_schema_id() {
                Ok(id) => id,
                Err(_) => return -1,
            };
            let con = match self.vpic_connection() {
                Ok(c) => c,
                Err(_) => return -1,
            };
            let vin_key = self.as_key();
            let query = "SELECT Id FROM VSpecSchemaPattern WHERE SchemaId = ?";
            let mut statement = match con.prepare(query) {
                Ok(stmt) => stmt,
                Err(_) => return -1
            };

            if statement.bind((1, vspec_schema_id)).is_err() {
                return -1;
            }

            // Check if vspec_schema_id yields only one row.
            // If so, this is the only option, return it.
            let mut rows = 0;
            let mut last_pattern_id = 0;
            while let Ok(State::Row) = statement.next() {
                rows+=1;
                if rows > 1 {
                    break;
                } else {
                    last_pattern_id = match statement.read::<i64, _>("Id") {
                        Ok(id) => id,
                        Err(_) => continue,
                    };
                }
            }

            if rows == 1 {
                return last_pattern_id;
            } else {
                statement.reset().ok();
            }

            while let Ok(State::Row) = statement.next() {
                let pattern_id = match statement.read::<i64, _>("Id") {
                    Ok(id) => id,
                    Err(_) => continue,
                };

                // Check the key element id and find its attribute
                let mut pattern_query = match con.prepare(
                    "SELECT ElementId, AttributeId FROM VehicleSpecPattern WHERE IsKey = 1 AND VSpecSchemaPatternId = ?"
                ) {
                    Ok(stmt) => stmt,
                    Err(_) => continue,
                };

                if pattern_query.bind((1, pattern_id)).is_err() {
                    continue;
                }

                if let Ok(State::Row) = pattern_query.next() {
                    let key_element_id = match pattern_query.read::<i64, _>("ElementId") {
                        Ok(id) => id,
                        Err(_) => continue,
                    };

                    let key_attribute = match pattern_query.read::<String, _>("AttributeId") {
                        Ok(attr) => attr,
                        Err(_) => continue,
                    };

                    //println!("Key - pattern_id: {pattern_id} element_id: {key_element_id} key_attribute: {key_attribute}");

                    // query pattern with schema id and key_element_id
                    // compare key_attribute to the attribute from schema_id
                    if let Ok(element_id) = ElementId::try_from(key_element_id as u16) {
                        if let Ok(data) = self.query_pattern(element_id, vin_key) {
                            //println!("   -> query returned: {data:?}\n");
                            if data.4 == key_attribute {
                                return pattern_id;
                            }
                        }
                    }
                }
            }

            -1
        });

        if vspec_pattern_id == -1 {
            Err(Error::InvalidVSpecPatternId)
        } else {
            Ok(vspec_pattern_id)
        }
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
