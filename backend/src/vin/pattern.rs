use sqlite::State;

use crate::vin::{ElementId, Error, VIN};

impl VIN {
    pub(crate) fn get_lookup_table(&self, element_id: ElementId) -> Option<String> {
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

    pub(crate) fn match_pattern(key: &str, pattern: &str) -> bool {
        let mut key_chars = key.chars().peekable();
        let mut pat_chars = pattern.chars().peekable();

        while let Some(pc) = pat_chars.next() {
            match pc {
                '_' => {
                    if key_chars.next().is_none() {
                        return false;
                    }
                }
                '%' => {
                    return true;
                }
                '[' => {
                    let mut class = Vec::new();
                    let mut negated = false;
                    if let Some(&'^') = pat_chars.peek() {
                        pat_chars.next();
                        negated = true;
                    }

                    while let Some(c) = pat_chars.next() {
                        if c == ']' {
                            break;
                        }

                        if let Some(&'-') = pat_chars.peek() {
                            pat_chars.next();
                            if let Some(end) = pat_chars.next() {
                                for ch in c..=end {
                                    class.push(ch);
                                }
                            }
                        } else {
                            class.push(c);
                        }
                    }

                    match key_chars.next() {
                        Some(kc) => {
                            let contains = class.contains(&kc);
                            if (contains && negated) || (!contains && !negated) {
                                return false;
                            }
                        }
                        None => return false,
                    }
                }
                c => match key_chars.next() {
                    Some(kc) if kc == c => {}
                    _ => return false,
                },
            }
        }

        key_chars.next().is_none()
    }

    pub fn get_organization_id(&self) -> Result<i64, Error> {
        let con = self.vpic_connection()?;
        let query = "SELECT * FROM Wmi_VinSchema WHERE WmiId = ? and VinSchemaId = ?";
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

        if let Ok(State::Row) = statement.next() {
            statement
                .read::<i64, _>("OrgId")
                .map_err(|_| Error::VPICQueryError(query))
        } else {
            Err(Error::NoResultsFound(query))
        }
    }

    /// A row of the Pattern table, by schema, element and the pattern in 'Keys'.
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

        while let Ok(State::Row) = statement.next() {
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

                return Ok((
                    pattern_id,
                    vin_schema_id,
                    pattern,
                    element_id.as_i64(),
                    attribute_id,
                ));
            }
        }

        Err(Error::NoResultsFound("query pattern"))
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

        if let Ok(State::Row) = statement.next() {
            let pattern_id = statement
                .read::<i64, _>("Id")
                .map_err(|_| Error::VPICQueryError(query))?;

            let attribute_id = statement
                .read::<String, _>("AttributeId")
                .map_err(|_| Error::VPICQueryError(query))?;

            return Ok((
                pattern_id,
                vspec_pattern_id,
                element_id.as_i64(),
                attribute_id,
            ));
        }

        Err(Error::NoResultsFound(query))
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
        // One VSpecSchemaId can match several VSpecSchemaPatternIds, one for each
        // version of the model. They all have a row for the key element (often 38,
        // Trim), so the right one is the one whose AttributeId is what Pattern gives for
        // this VIN.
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

            // With only one row there is nothing to choose between.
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

                    if let Ok(element_id) = ElementId::try_from(key_element_id as u16) {
                        if let Ok(data) = self.query_pattern(element_id, vin_key) {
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
