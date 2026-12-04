//! Restricted offline conversion of an individual DDT JSON definition.
//! No archive extraction, identity authorization, or transport access.

use crate::ddt_catalog::{CatalogMatch, DdtCatalog, EcuIdentity};
use crate::ddt_field::{DecodeError, ReadProfile};
use serde::de::{Error as _, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_FIELDS: usize = 128;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("DDT definition exceeds the byte limit")]
    TooLarge,
    #[error("Invalid individual DDT JSON")]
    InvalidJson,
    #[error("Requested definition was not found")]
    NotFound,
    #[error("Duplicate or invalid definition name")]
    InvalidName,
    #[error("Unsupported DDT request or data semantics")]
    Unsupported,
    #[error(
        "Selected DDT field has no explicit unit; dimensionless values require an explicit unit"
    )]
    MissingUnit,
    #[error("Incomplete catalog identity evidence")]
    IncompleteIdentity,
    #[error("No exact catalog match")]
    CatalogNotFound,
    #[error("Multiple exact catalog matches")]
    AmbiguousIdentity,
    #[error("Individual definition does not match the catalog evidence")]
    IdentityMismatch,
    #[error("Invalid normalized profile: {0}")]
    Profile(#[from] DecodeError),
}

// Ordinary serde maps replace duplicate keys. Reject them instead.
struct UniqueMap<T>(BTreeMap<String, T>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for UniqueMap<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for MapVisitor<T> {
            type Value = UniqueMap<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a bounded map with unique names")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, T>()? {
                    if entries.len() >= MAX_ENTRIES || !valid_name(&key) {
                        return Err(A::Error::custom("invalid or excessive names"));
                    }
                    if entries.insert(key, value).is_some() {
                        return Err(A::Error::custom("duplicate name"));
                    }
                }
                Ok(UniqueMap(entries))
            }
        }

        deserializer.deserialize_map(MapVisitor(PhantomData))
    }
}

impl<T> Default for UniqueMap<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    ecuname: String,
    #[serde(default)]
    endian: String,
    obd: Obd,
    requests: Vec<Request>,
    data: UniqueMap<Data>,
    // Identity metadata is evidence only, never authorization.
    #[serde(default)]
    autoidents: Vec<IndividualIdentity>,
    #[serde(default, rename = "devices")]
    _devices: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct Obd {
    protocol: String,
    #[serde(default)]
    funcaddr: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndividualIdentity {
    diagversion: String,
    supplier: String,
    soft: String,
    version: String,
}

impl IndividualIdentity {
    fn matches(&self, evidence: &EcuIdentity) -> bool {
        self.diagversion == evidence.diagnostic_version
            && self.supplier == evidence.supplier_code
            && self.soft == evidence.soft_version
            && self.version == evidence.version
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    name: String,
    #[serde(default)]
    sentbytes: String,
    #[serde(default)]
    replybytes: String,
    #[serde(default)]
    minbytes: usize,
    #[serde(default)]
    shiftbytescount: usize,
    #[serde(default)]
    manualsend: bool,
    #[serde(default)]
    deny_sds: Vec<String>,
    #[serde(default)]
    sendbyte_dataitems: UniqueMap<IgnoredAny>,
    #[serde(default)]
    receivebyte_dataitems: UniqueMap<Item>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    #[serde(default)]
    firstbyte: usize,
    #[serde(default)]
    bitoffset: usize,
    #[serde(default)]
    endian: String,
    #[serde(default, rename = "ref")]
    is_reference: bool,
}

fn eight() -> usize {
    8
}

fn one_byte() -> usize {
    1
}

fn one() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    #[serde(default = "eight")]
    bitscount: usize,
    #[serde(default = "one_byte")]
    bytescount: usize,
    #[serde(default)]
    scaled: bool,
    #[serde(default)]
    signed: bool,
    #[serde(default)]
    bytesascii: bool,
    #[serde(default)]
    binary: bool,
    #[serde(default, rename = "byte")]
    _byte: bool,
    #[serde(default = "one")]
    step: f64,
    #[serde(default)]
    offset: f64,
    #[serde(default = "one")]
    divideby: f64,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    lists: UniqueMap<String>,
    #[serde(default, rename = "format")]
    _format: String,
    #[serde(default, rename = "comment")]
    _comment: String,
}

#[derive(Debug)]
pub struct ImportedRead {
    pub ecu_name: String,
    pub request_name: String,
    pub profile: ReadProfile,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.trim() == name
        && !name.chars().any(char::is_control)
}

fn three_bytes(text: &str) -> Option<[u8; 3]> {
    if text.len() > 32 {
        return None;
    }
    let hex: Vec<_> = text.bytes().filter(|byte| *byte != b' ').collect();
    if hex.len() != 6 || !hex.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut result = [0; 3];
    let (pairs, remainder) = hex.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    for (out, pair) in result.iter_mut().zip(pairs) {
        let pair = std::str::from_utf8(pair).ok()?;
        *out = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(result)
}

/// Convert one explicitly selected request into an offline normalized profile.
/// The exact response length is independent fixture evidence, NOT DDT minbytes.
/// Only a narrow CAN single-DID, scaled, whole-byte subset is supported.
/// A successful import does not establish ECU identity, rights or compatibility.
pub fn import_read(
    bytes: &[u8],
    request_name: &str,
    exact_response_bytes: usize,
) -> Result<ImportedRead, ImportError> {
    let definition = parse_definition(bytes)?;
    convert_read(definition, request_name, exact_response_bytes)
}

fn parse_definition(bytes: &[u8]) -> Result<Definition, ImportError> {
    if bytes.len() > MAX_BYTES {
        return Err(ImportError::TooLarge);
    }
    let definition: Definition =
        serde_json::from_slice(bytes).map_err(|_| ImportError::InvalidJson)?;
    if definition.autoidents.len() > 256 {
        return Err(ImportError::Unsupported);
    }
    Ok(definition)
}

/// Supplied offline identity evidence; not a verified live session or source hash.
pub struct CatalogEvidence<'a> {
    pub project: &'a str,
    pub protocol: &'a str,
    pub logical_address: u16,
    pub identity: &'a EcuIdentity,
    pub member: &'a str,
}

/// Require an exact unique catalog candidate and matching individual metadata.
/// The member label and bytes are supplied by the caller; this is not proof
/// of their origin or integrity. No profile activation or transport access.
pub fn import_catalog_read(
    catalog: &DdtCatalog,
    evidence: &CatalogEvidence<'_>,
    bytes: &[u8],
    request_name: &str,
    exact_response_bytes: usize,
) -> Result<ImportedRead, ImportError> {
    let target = match catalog.match_target(
        evidence.project,
        evidence.protocol,
        evidence.logical_address,
        evidence.identity,
    ) {
        CatalogMatch::UniqueCandidate(target) => target,
        CatalogMatch::IncompleteEvidence => return Err(ImportError::IncompleteIdentity),
        CatalogMatch::NotFound => return Err(ImportError::CatalogNotFound),
        CatalogMatch::Ambiguous(_) => return Err(ImportError::AmbiguousIdentity),
    };
    if target.member != evidence.member {
        return Err(ImportError::IdentityMismatch);
    }
    let definition = parse_definition(bytes)?;
    let address = &definition.obd.funcaddr;
    if definition.ecuname != target.name
        || definition.obd.protocol != target.protocol
        || address.is_empty()
        || address.len() > 4
        || !address.bytes().all(|byte| byte.is_ascii_hexdigit())
        || u16::from_str_radix(address, 16).ok() != Some(target.logical_address)
        || !definition
            .autoidents
            .iter()
            .any(|identity| identity.matches(evidence.identity))
    {
        return Err(ImportError::IdentityMismatch);
    }
    convert_read(definition, request_name, exact_response_bytes)
}

fn convert_read(
    definition: Definition,
    request_name: &str,
    exact_response_bytes: usize,
) -> Result<ImportedRead, ImportError> {
    if !valid_name(request_name) {
        return Err(ImportError::InvalidName);
    }
    if !valid_name(&definition.ecuname) {
        return Err(ImportError::InvalidName);
    }
    if definition.obd.protocol != "CAN"
        || !(4..=4095).contains(&exact_response_bytes)
        || definition.requests.len() > MAX_ENTRIES
    {
        return Err(ImportError::Unsupported);
    }
    let mut names = BTreeSet::new();
    for request in &definition.requests {
        if !valid_name(&request.name) || !names.insert(&request.name) {
            return Err(ImportError::InvalidName);
        }
    }
    let request = definition
        .requests
        .iter()
        .find(|request| request.name == request_name)
        .ok_or(ImportError::NotFound)?;
    let Some([0x22, high, low]) = three_bytes(&request.sentbytes) else {
        return Err(ImportError::Unsupported);
    };
    if three_bytes(&request.replybytes) != Some([0x62, high, low])
        || request.minbytes < 3
        || request.minbytes > exact_response_bytes
        || request.shiftbytescount != 0
        || request.manualsend
        || !request.deny_sds.is_empty()
        || !request.sendbyte_dataitems.0.is_empty()
        || request.receivebyte_dataitems.0.is_empty()
        || request.receivebyte_dataitems.0.len() > MAX_FIELDS
    {
        return Err(ImportError::Unsupported);
    }
    let mut fields = Vec::new();
    for (name, item) in &request.receivebyte_dataitems.0 {
        let data = definition.data.0.get(name).ok_or(ImportError::NotFound)?;
        if item.bitoffset != 0
            || item.is_reference
            || !data.scaled
            || data.bytesascii
            || data.binary
            || !data.lists.0.is_empty()
            || !(1..=4).contains(&data.bytescount)
            || data.bitscount != data.bytescount * 8
        {
            return Err(ImportError::Unsupported);
        }
        if data.unit.trim().is_empty() {
            return Err(ImportError::MissingUnit);
        }
        let endian = match item.endian.as_str() {
            "" => definition.endian.as_str(),
            explicit => explicit,
        };
        let endian = match endian {
            "Big" => "big",
            "Little" => "little",
            _ => return Err(ImportError::Unsupported),
        };
        fields.push(json!({
            "name": name, "unit": data.unit, "first_byte": item.firstbyte,
            "byte_width": data.bytescount, "endian": endian, "signed": data.signed,
            "step": data.step, "offset": data.offset, "divisor": data.divideby
        }));
    }
    let normalized = json!({
        "did": u16::from_be_bytes([high, low]),
        "response_bytes": exact_response_bytes,
        "fields": fields
    });
    let encoded = serde_json::to_vec(&normalized).map_err(|_| ImportError::InvalidJson)?;
    let profile = ReadProfile::from_json(&encoded)?;
    Ok(ImportedRead {
        ecu_name: definition.ecuname,
        request_name: request.name.clone(),
        profile,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn definition() -> Value {
        json!({
            "ecuname": "Synthetic", "endian": "Big",
            "obd": {"protocol": "CAN"}, "devices": [], "autoidents": [],
            "data": {"measurement": {
                "bitscount": 16, "bytescount": 2, "scaled": true,
                "step": 2, "offset": 10, "divideby": 5, "unit": "g"
            }},
            "requests": [{
                "name": "Read synthetic", "sentbytes": "22 12 34",
                "replybytes": "62 12 34", "minbytes": 3,
                "receivebyte_dataitems": {"measurement": {"firstbyte": 4}}
            }]
        })
    }

    fn import(value: Value) -> Result<ImportedRead, ImportError> {
        import_read(&serde_json::to_vec(&value).unwrap(), "Read synthetic", 5)
    }

    #[test]
    fn converts_scaled_definition_without_treating_minimum_as_exact() {
        let imported = import(definition()).unwrap();
        let values = imported
            .profile
            .decode(&[0x62, 0x12, 0x34, 0, 100])
            .unwrap();
        assert_eq!(values[0].raw, 100);
        assert_eq!(values[0].value, 42.0);
        assert_eq!(values[0].unit, "g");
        assert_eq!(imported.ecu_name, "Synthetic");
        assert_eq!(
            imported.profile.decode(&[0x62, 0x12, 0x34]),
            Err(DecodeError::ResponseLength)
        );
    }

    #[test]
    fn item_endian_overrides_default_and_signed_value_is_preserved() {
        let mut d = definition();
        d["requests"][0]["receivebyte_dataitems"]["measurement"]["endian"] = json!("Little");
        d["data"]["measurement"]["signed"] = json!(true);
        let imported = import(d).unwrap();
        let response = [0x62, 0x12, 0x34, 0, 0x80];
        assert_eq!(imported.profile.decode(&response).unwrap()[0].raw, -32768);
    }

    #[test]
    fn unsupported_requests_and_access_rules_fail_closed() {
        for (key, value) in [
            ("sentbytes", json!("2E 12 34")),
            ("sentbytes", json!("22 12 34 00")),
            ("replybytes", json!("62 12 35")),
            ("replybytes", json!("62123")),
            ("minbytes", json!(6)),
            ("manualsend", json!(true)),
            ("shiftbytescount", json!(1)),
            ("deny_sds", json!(["nosds"])),
            ("sendbyte_dataitems", json!({"dynamic": {"firstbyte": 4}})),
        ] {
            let mut d = definition();
            d["requests"][0][key] = value;
            assert_eq!(import(d).unwrap_err(), ImportError::Unsupported, "{key}");
        }
    }

    #[test]
    fn unsupported_fields_and_missing_references_are_rejected() {
        for (key, value) in [
            ("bitscount", json!(12)),
            ("scaled", json!(false)),
            ("bytesascii", json!(true)),
            ("binary", json!(true)),
            ("lists", json!({"0":"off"})),
        ] {
            let mut d = definition();
            d["data"]["measurement"][key] = value;
            assert_eq!(import(d).unwrap_err(), ImportError::Unsupported, "{key}");
        }
        let mut d = definition();
        d["requests"][0]["receivebyte_dataitems"]["measurement"]["bitoffset"] = json!(1);
        assert_eq!(import(d).unwrap_err(), ImportError::Unsupported);
        let mut d = definition();
        d["data"] = json!({});
        assert_eq!(import(d).unwrap_err(), ImportError::NotFound);
    }

    #[test]
    fn decoder_validation_is_reused() {
        let mut d = definition();
        d["data"]["measurement"]["divideby"] = json!(0);
        assert_eq!(
            import(d).unwrap_err(),
            ImportError::Profile(DecodeError::InvalidField)
        );
        let mut d = definition();
        d["requests"][0]["receivebyte_dataitems"]["measurement"]["firstbyte"] = json!(3);
        assert_eq!(
            import(d).unwrap_err(),
            ImportError::Profile(DecodeError::InvalidField)
        );
    }

    #[test]
    fn omitted_optional_fields_do_not_block_unrelated_read() {
        let mut d = definition();
        d["requests"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"Unrelated", "sentbytes":"2E1234"}));
        assert!(import(d.clone()).is_ok());
        let bytes = serde_json::to_vec(&d).unwrap();
        assert_eq!(
            import_read(&bytes, "Unrelated", 5).unwrap_err(),
            ImportError::Unsupported
        );
        d["requests"][0]
            .as_object_mut()
            .unwrap()
            .remove("replybytes");
        assert_eq!(import(d).unwrap_err(), ImportError::Unsupported);
    }

    #[test]
    fn omitted_unrelated_firstbyte_does_not_invalidate_selected_read() {
        let mut d = definition();
        d["requests"].as_array_mut().unwrap().push(json!({
            "name": "Incomplete", "sentbytes": "22 12 34",
            "replybytes": "62 12 34", "minbytes": 3,
            "receivebyte_dataitems": {"measurement": {}}
        }));
        let imported = import(d.clone()).unwrap();
        assert_eq!(
            imported
                .profile
                .decode(&[0x62, 0x12, 0x34, 0, 100])
                .unwrap()[0]
                .value,
            42.0
        );
        let bytes = serde_json::to_vec(&d).unwrap();
        assert_eq!(
            import_read(&bytes, "Incomplete", 5).unwrap_err(),
            ImportError::Profile(DecodeError::InvalidField)
        );
    }

    #[test]
    fn omitted_unit_is_distinct_from_explicit_dimensionless_unit() {
        let mut d = definition();
        d["data"]["measurement"]
            .as_object_mut()
            .unwrap()
            .remove("unit");
        assert_eq!(import(d.clone()).unwrap_err(), ImportError::MissingUnit);
        d["data"]["measurement"]["unit"] = json!(" ");
        assert_eq!(import(d.clone()).unwrap_err(), ImportError::MissingUnit);
        d["data"]["measurement"]["unit"] = json!("1");
        let imported = import(d).unwrap();
        let values = imported
            .profile
            .decode(&[0x62, 0x12, 0x34, 0, 100])
            .unwrap();
        assert_eq!(values[0].unit, "1");
        assert_eq!(values[0].value, 42.0);
    }

    fn identity() -> EcuIdentity {
        EcuIdentity {
            diagnostic_version: "12".into(),
            supplier_code: "SYN".into(),
            soft_version: "SW".into(),
            version: "CAL".into(),
        }
    }

    fn catalog_entry() -> Value {
        json!({
            "group":"Engine", "protocol":"CAN", "projects":["TESTPH2"],
            "address":"26", "ecuname":"Synthetic",
            "autoidents":[{"diagnostic_version":"12", "supplier_code":"SYN",
                "soft_version":"SW", "version":"CAL"}]
        })
    }

    fn identified_definition() -> Value {
        let mut d = definition();
        d["obd"]["funcaddr"] = json!("26");
        d["autoidents"] = json!([{
            "diagversion":"12", "supplier":"SYN", "soft":"SW", "version":"CAL"
        }]);
        d
    }

    fn identified_import(
        catalog: Value,
        definition: Value,
        project: &str,
        member: &str,
        identity: &EcuIdentity,
    ) -> Result<ImportedRead, ImportError> {
        let catalog = DdtCatalog::from_json(&serde_json::to_vec(&catalog).unwrap()).unwrap();
        let evidence = CatalogEvidence {
            project,
            protocol: "CAN",
            logical_address: 0x26,
            identity,
            member,
        };
        import_catalog_read(
            &catalog,
            &evidence,
            &serde_json::to_vec(&definition).unwrap(),
            "Read synthetic",
            5,
        )
    }

    #[test]
    fn exact_catalog_identity_and_individual_schema_compose() {
        let imported = identified_import(
            json!({"a.json":catalog_entry()}),
            identified_definition(),
            "TESTPH2",
            "a.json",
            &identity(),
        )
        .unwrap();
        let response = [0x62, 0x12, 0x34, 0, 100];
        assert_eq!(imported.profile.decode(&response).unwrap()[0].value, 42.0);
    }

    #[test]
    fn catalog_ambiguity_and_incomplete_evidence_are_distinct() {
        let id = identity();
        let result = identified_import(
            json!({"a.json":catalog_entry(), "b.json":catalog_entry()}),
            identified_definition(),
            "TESTPH2",
            "a.json",
            &id,
        );
        assert_eq!(result.unwrap_err(), ImportError::AmbiguousIdentity);
        let result = identified_import(
            json!({"a.json":catalog_entry()}),
            identified_definition(),
            "TEST",
            "a.json",
            &id,
        );
        assert_eq!(result.unwrap_err(), ImportError::CatalogNotFound);
        let mut incomplete = id;
        incomplete.supplier_code = "????".into();
        let result = identified_import(
            json!({"a.json":catalog_entry()}),
            identified_definition(),
            "TESTPH2",
            "a.json",
            &incomplete,
        );
        assert_eq!(result.unwrap_err(), ImportError::IncompleteIdentity);
    }

    #[test]
    fn definition_substitution_and_identity_mismatch_are_rejected() {
        let id = identity();
        let catalog = json!({"a.json":catalog_entry()});
        let result = identified_import(
            catalog.clone(),
            identified_definition(),
            "TESTPH2",
            "b.json",
            &id,
        );
        assert_eq!(result.unwrap_err(), ImportError::IdentityMismatch);
        for (section, key, value) in [
            ("obd", "funcaddr", json!("27")),
            ("obd", "protocol", json!("KWP2000")),
        ] {
            let mut d = identified_definition();
            d[section][key] = value;
            let result = identified_import(catalog.clone(), d, "TESTPH2", "a.json", &id);
            assert_eq!(result.unwrap_err(), ImportError::IdentityMismatch);
        }
        let mut d = identified_definition();
        d["ecuname"] = json!("Other ECU");
        let result = identified_import(catalog.clone(), d, "TESTPH2", "a.json", &id);
        assert_eq!(result.unwrap_err(), ImportError::IdentityMismatch);
        let mut d = identified_definition();
        d["autoidents"][0]["soft"] = json!("OTHER");
        let result = identified_import(catalog.clone(), d, "TESTPH2", "a.json", &id);
        assert_eq!(result.unwrap_err(), ImportError::IdentityMismatch);
        let mut d = identified_definition();
        d["autoidents"] = json!([]);
        let result = identified_import(catalog, d, "TESTPH2", "a.json", &id);
        assert_eq!(result.unwrap_err(), ImportError::IdentityMismatch);
    }

    #[test]
    fn duplicates_and_size_limit_are_rejected() {
        let mut d = definition();
        let request = d["requests"][0].clone();
        d["requests"] = json!([request.clone(), request]);
        assert_eq!(import(d).unwrap_err(), ImportError::InvalidName);
        let encoded = definition().to_string().replace(
            "\"measurement\":{\"bitscount\":16",
            "\"measurement\":{},\"measurement\":{\"bitscount\":16",
        );
        assert_eq!(
            import_read(encoded.as_bytes(), "Read synthetic", 5).unwrap_err(),
            ImportError::InvalidJson
        );
        assert_eq!(
            import_read(&vec![b' '; MAX_BYTES + 1], "Read synthetic", 5).unwrap_err(),
            ImportError::TooLarge
        );
    }
}
