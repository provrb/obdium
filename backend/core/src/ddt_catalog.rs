//! Offline inspection of an already extracted DDT-style db.json index.
//! Catalog matches are candidates, never permission to contact an ECU.

use serde::de::{Error as _, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_INDEX_BYTES: usize = 16 * 1024 * 1024;
const MAX_TARGETS: usize = 20_000;
const MAX_ITEMS_PER_TARGET: usize = 256;
const MAX_TEXT_BYTES: usize = 256;

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("DDT index exceeds the byte limit")]
    TooLarge,
    #[error("Invalid DDT index JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid DDT target reference")]
    InvalidMember,
    #[error("Invalid or unsupported target definition: {0}")]
    InvalidTarget(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EcuIdentity {
    pub diagnostic_version: String,
    pub supplier_code: String,
    pub soft_version: String,
    pub version: String,
}

impl EcuIdentity {
    fn complete(&self) -> bool {
        [
            &self.diagnostic_version,
            &self.supplier_code,
            &self.soft_version,
            &self.version,
        ]
        .iter()
        .all(|text| complete_text(text))
            && self
                .diagnostic_version
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
    }

    fn bounded(&self) -> bool {
        [
            &self.diagnostic_version,
            &self.supplier_code,
            &self.soft_version,
            &self.version,
        ]
        .iter()
        .all(|text| valid_text(text))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTarget {
    group: String,
    protocol: String,
    #[serde(deserialize_with = "bounded_items")]
    projects: Vec<String>,
    address: String,
    ecuname: String,
    #[serde(deserialize_with = "bounded_items")]
    autoidents: Vec<EcuIdentity>,
}

fn bounded_items<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct ItemsVisitor<T>(std::marker::PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for ItemsVisitor<T> {
        type Value = Vec<T>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a bounded list of DDT target items")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while items.len() < MAX_ITEMS_PER_TARGET {
                match seq.next_element()? {
                    Some(item) => items.push(item),
                    None => return Ok(items),
                }
            }
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                return Err(A::Error::custom("too many DDT target items"));
            }
            Ok(items)
        }
    }

    deserializer.deserialize_seq(ItemsVisitor(std::marker::PhantomData))
}

// serde_json::Value or an ordinary map would silently replace duplicate keys.
struct RawIndex(BTreeMap<String, RawTarget>);

impl<'de> Deserialize<'de> for RawIndex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct IndexVisitor;

        impl<'de> Visitor<'de> for IndexVisitor {
            type Value = RawIndex;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a bounded map of unique DDT target references")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawIndex, A::Error> {
                let mut entries = BTreeMap::new();
                while let Some((key, target)) = map.next_entry::<String, RawTarget>()? {
                    if entries.len() >= MAX_TARGETS {
                        return Err(A::Error::custom("too many DDT targets"));
                    }
                    if entries.insert(key, target).is_some() {
                        return Err(A::Error::custom("duplicate DDT target reference"));
                    }
                }
                Ok(RawIndex(entries))
            }
        }

        deserializer.deserialize_map(IndexVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogTarget {
    pub member: String,
    pub name: String,
    pub group: String,
    /// Preserve the source protocol label. Never infer transport configuration.
    pub protocol: String,
    /// Catalog logical address, not a CAN arbitration identifier.
    pub logical_address: u16,
    pub projects: BTreeSet<String>,
    pub identities: BTreeSet<EcuIdentity>,
}

#[derive(Debug)]
pub struct DdtCatalog {
    targets: Vec<CatalogTarget>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CatalogMatch<'a> {
    IncompleteEvidence,
    NotFound,
    UniqueCandidate(&'a CatalogTarget),
    Ambiguous(Vec<&'a CatalogTarget>),
}

fn valid_text(value: &str) -> bool {
    value.len() <= MAX_TEXT_BYTES && !value.chars().any(char::is_control)
}

// Unknown identity markers may be retained for inventory, but not matched.
fn complete_text(value: &str) -> bool {
    valid_text(value) && !value.trim().is_empty() && !value.contains('?')
}

fn valid_member(value: &str) -> bool {
    // Inert flat JSON member names only. Do not resolve filesystem paths.
    valid_text(value)
        && value.ends_with(".json")
        && value.len() > 5
        && !value.contains(['/', '\\', ':', '\0'])
        && !value.starts_with('.')
        && value.trim() == value
        && !value
            .chars()
            .any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
}

fn logical_address(value: &str) -> Option<u16> {
    if value.is_empty() || value.len() > 4 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u16::from_str_radix(value, 16).ok()
}

impl DdtCatalog {
    /// Import the extracted index only; no archive, XML, network or filesystem I/O.
    pub fn from_json(bytes: &[u8]) -> Result<Self, CatalogError> {
        if bytes.len() > MAX_INDEX_BYTES {
            return Err(CatalogError::TooLarge);
        }
        let RawIndex(index) = serde_json::from_slice(bytes)?;
        let mut member_names = BTreeSet::new();
        let mut targets = Vec::with_capacity(index.len());
        for (member, raw) in index {
            if !valid_member(&member) {
                return Err(CatalogError::InvalidMember);
            }
            let invalid = || CatalogError::InvalidTarget(member.clone());
            if !member_names.insert(member.to_lowercase())
                || [&raw.group, &raw.protocol, &raw.ecuname]
                    .iter()
                    .any(|value| !valid_text(value) || value.trim().is_empty())
                || raw
                    .projects
                    .iter()
                    .any(|p| !valid_text(p) || p.trim().is_empty())
                || raw.autoidents.iter().any(|id| !id.bounded())
            {
                return Err(invalid());
            }
            let address = logical_address(&raw.address).ok_or_else(invalid)?;
            targets.push(CatalogTarget {
                member,
                name: raw.ecuname,
                group: raw.group,
                protocol: raw.protocol,
                logical_address: address,
                projects: raw.projects.into_iter().collect(),
                identities: raw.autoidents.into_iter().collect(),
            });
        }
        Ok(Self { targets })
    }

    pub fn targets(&self) -> &[CatalogTarget] {
        &self.targets
    }

    /// Exact match only, including the complete project code and identity.
    /// No approximate supplier/software match or fallback to a different address.
    /// Even a unique candidate requires independent profile/rights validation.
    pub fn match_target(
        &self,
        project: &str,
        protocol: &str,
        address: u16,
        identity: &EcuIdentity,
    ) -> CatalogMatch<'_> {
        if !complete_text(project) || !complete_text(protocol) || !identity.complete() {
            return CatalogMatch::IncompleteEvidence;
        }
        let matches: Vec<_> = self
            .targets
            .iter()
            .filter(|target| {
                target.projects.contains(project)
                    && target.protocol == protocol
                    && target.logical_address == address
                    && target.identities.contains(identity)
            })
            .collect();
        match matches.as_slice() {
            [] => CatalogMatch::NotFound,
            [target] => CatalogMatch::UniqueCandidate(target),
            _ => CatalogMatch::Ambiguous(matches),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn identity() -> EcuIdentity {
        EcuIdentity {
            diagnostic_version: "12".into(),
            supplier_code: "SYNTHETIC".into(),
            soft_version: "SW1".into(),
            version: "CAL1".into(),
        }
    }

    fn target() -> serde_json::Value {
        let id = json!({
            "diagnostic_version":"12", "supplier_code":"SYNTHETIC",
            "soft_version":"SW1", "version":"CAL1"
        });
        json!({
            "group":"Engine", "protocol":"CAN", "projects":["TESTPH2"],
            "address":"26", "ecuname":"Synthetic ECU",
            "autoidents":[id.clone(), id]
        })
    }

    fn catalog(value: serde_json::Value) -> DdtCatalog {
        DdtCatalog::from_json(&serde_json::to_vec(&value).unwrap()).unwrap()
    }

    #[test]
    fn exact_match_preserves_project_and_logical_address() {
        let c = catalog(json!({"synthetic.json":target()}));
        assert_eq!(c.targets()[0].identities.len(), 1);
        assert!(matches!(
            c.match_target("TESTPH2", "CAN", 0x26, &identity()),
            CatalogMatch::UniqueCandidate(_)
        ));
        assert_eq!(
            c.match_target("TEST", "CAN", 0x26, &identity()),
            CatalogMatch::NotFound
        );
        assert_eq!(
            c.match_target("TESTPH2", "KWP2000", 0x26, &identity()),
            CatalogMatch::NotFound
        );
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 26, &identity()),
            CatalogMatch::NotFound
        );
        let mut other = identity();
        other.version = "CAL2".into();
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 0x26, &other),
            CatalogMatch::NotFound
        );
    }

    #[test]
    fn ambiguous_members_are_not_selected_by_order() {
        let c = catalog(json!({"z.json":target(), "a.json":target()}));
        let CatalogMatch::Ambiguous(matches) = c.match_target("TESTPH2", "CAN", 0x26, &identity())
        else {
            panic!("ambiguous result required");
        };
        assert_eq!(
            matches
                .iter()
                .map(|t| t.member.as_str())
                .collect::<Vec<_>>(),
            ["a.json", "z.json"]
        );
    }

    #[test]
    fn incomplete_identity_is_not_an_exact_match() {
        let mut empty = target();
        empty["autoidents"] = json!([]);
        let c = catalog(json!({"empty.json":empty}));
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 0x26, &identity()),
            CatalogMatch::NotFound
        );
        let mut incomplete = identity();
        incomplete.version.clear();
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 0x26, &incomplete),
            CatalogMatch::IncompleteEvidence
        );
    }

    #[test]
    fn placeholders_cannot_authorize_an_exact_candidate() {
        let mut t = target();
        t["autoidents"][0]["supplier_code"] = json!("??????");
        t["autoidents"][1]["supplier_code"] = json!("??????");
        let c = catalog(json!({"unknown.json":t}));
        assert_eq!(c.targets()[0].identities.len(), 1);
        let mut unknown = identity();
        unknown.supplier_code = "??????".into();
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 0x26, &unknown),
            CatalogMatch::IncompleteEvidence
        );
        let mut malformed = identity();
        malformed.diagnostic_version = "GG".into();
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 0x26, &malformed),
            CatalogMatch::IncompleteEvidence
        );
        assert_eq!(
            c.match_target("?", "CAN", 0x26, &identity()),
            CatalogMatch::IncompleteEvidence
        );
        assert_eq!(
            c.match_target(
                "TESTPH2",
                &"X".repeat(MAX_TEXT_BYTES + 1),
                0x26,
                &identity()
            ),
            CatalogMatch::IncompleteEvidence
        );
    }

    #[test]
    fn distinct_identity_tuples_do_not_collide_when_concatenated() {
        let mut t = target();
        t["autoidents"] = json!([{
            "diagnostic_version":"12", "supplier_code":"AB",
            "soft_version":"C", "version":"D"
        }]);
        let c = catalog(json!({"synthetic.json":t}));
        let other = EcuIdentity {
            diagnostic_version: "12".into(),
            supplier_code: "A".into(),
            soft_version: "BC".into(),
            version: "D".into(),
        };
        assert_eq!(
            c.match_target("TESTPH2", "CAN", 0x26, &other),
            CatalogMatch::NotFound
        );
    }

    #[test]
    fn duplicate_json_keys_and_case_collisions_are_rejected() {
        let t = target().to_string();
        let duplicate = format!(r#"{{"a.json":{t},"a.json":{t}}}"#);
        assert!(DdtCatalog::from_json(duplicate.as_bytes()).is_err());
        let case_collision = json!({"a.json":target(), "A.json":target()});
        assert!(DdtCatalog::from_json(&serde_json::to_vec(&case_collision).unwrap()).is_err());
        let nested = t.replace(r#""address":"26""#, r#""address":"26","address":"27""#);
        let duplicate_field = format!(r#"{{"a.json":{nested}}}"#);
        assert!(DdtCatalog::from_json(duplicate_field.as_bytes()).is_err());
    }

    #[test]
    fn paths_bad_addresses_and_unsupported_schema_are_rejected() {
        for name in [
            "../a.json",
            "/a.json",
            "a\\b.json",
            "C:a.json",
            ".a.json",
            "a.xml",
        ] {
            let encoded = format!("{{{}:{}}}", json!(name), target());
            assert!(DdtCatalog::from_json(encoded.as_bytes()).is_err(), "{name}");
        }
        for address in ["0x26", "-1", "10000", "GG", ""] {
            let mut t = target();
            t["address"] = json!(address);
            let value = json!({"a.json":t});
            assert!(DdtCatalog::from_json(&serde_json::to_vec(&value).unwrap()).is_err());
        }
        let mut t = target();
        t["unexpected"] = json!("new schema");
        assert!(DdtCatalog::from_json(&serde_json::to_vec(&json!({"a.json":t})).unwrap()).is_err());
    }

    #[test]
    fn invalid_member_errors_do_not_echo_untrusted_names() {
        for name in [
            "x".repeat(MAX_TEXT_BYTES + 1) + ".json",
            "a\n\u{001b}[31m.json".to_string(),
        ] {
            let encoded = format!("{{{}:{}}}", json!(name), target());
            let error = DdtCatalog::from_json(encoded.as_bytes()).unwrap_err();
            assert!(matches!(&error, CatalogError::InvalidMember));
            assert_eq!(error.to_string(), "Invalid DDT target reference");
        }
    }

    #[test]
    fn target_lists_enforce_limit_during_deserialization() {
        for field in ["projects", "autoidents"] {
            let mut t = target();
            let item = t[field][0].clone();
            t[field] = json!(vec![item.clone(); MAX_ITEMS_PER_TARGET]);
            assert!(
                DdtCatalog::from_json(&serde_json::to_vec(&json!({"a.json":t})).unwrap()).is_ok()
            );
            t[field] = json!(vec![item; MAX_ITEMS_PER_TARGET + 1]);
            let error = DdtCatalog::from_json(&serde_json::to_vec(&json!({"a.json":t})).unwrap())
                .unwrap_err();
            assert!(matches!(&error, CatalogError::Json(_)));
            assert!(error.to_string().contains("too many DDT target items"));
        }
    }

    #[test]
    fn bounds_and_malformed_input_fail_closed() {
        assert!(matches!(
            DdtCatalog::from_json(&vec![b' '; MAX_INDEX_BYTES + 1]),
            Err(CatalogError::TooLarge)
        ));
        let mut t = target();
        t["projects"] = json!(vec!["TESTPH2"; MAX_ITEMS_PER_TARGET + 1]);
        assert!(DdtCatalog::from_json(&serde_json::to_vec(&json!({"a.json":t})).unwrap()).is_err());
        assert!(DdtCatalog::from_json(b"{} trailing").is_err());
        assert!(DdtCatalog::from_json(b"[]").is_err());
        assert!(DdtCatalog::from_json(b"{}").unwrap().targets().is_empty());
    }
}
