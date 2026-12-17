//! Reading a Space file: bytes to a validated document, migrated to the
//! current format.
//!
//! Order matters, because the bytes may come from anyone: size first, then
//! JSON, then nesting depth, then the format and version, and only then the
//! typed document and its validation.
//!
//! A file from a newer OBDium opens read-only (if it still parses) and is
//! never rewritten down to this version.

use super::limits::{MAX_FILE_BYTES, MAX_JSON_DEPTH};
use super::model::SpaceDocument;
use super::validate::{depth, validate, Report};
use super::{FORMAT, FORMAT_VERSION};

#[derive(Debug)]
pub struct Parsed {
    pub doc: SpaceDocument,
    /// The version it was migrated from, if it wasn't current.
    pub migrated_from: Option<u32>,
    /// Made by a newer OBDium: show it, never save over it.
    pub read_only: bool,
    pub report: Report,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LoadError {
    #[error("the file is larger than 1 MB")]
    TooLarge,
    #[error("the file isn't valid JSON: {0}")]
    NotJson(String),
    #[error("the file is nested too deeply")]
    TooDeep,
    #[error("the file isn't an OBDium Space")]
    NotASpace,
    #[error("the file has no format version")]
    NoVersion,
    #[error("format version {0} is from before Spaces existed")]
    TooOld(u32),
    #[error("made by a newer OBDium (format {0}) and can't be read by this version")]
    Newer(u32),
    #[error("the file doesn't match the Space format: {0}")]
    Invalid(String),
}

/// Migrations, one per version step: `STEPS[n]` takes a version `n + 1`
/// document to version `n + 2`. Pure functions on JSON. There are none yet:
/// version 1 is the first.
type Step = fn(serde_json::Value) -> serde_json::Value;
const STEPS: &[Step] = &[];

pub fn parse(bytes: &[u8]) -> Result<Parsed, LoadError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge);
    }
    let mut value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| LoadError::NotJson(e.to_string()))?;
    if depth(&value) > MAX_JSON_DEPTH {
        return Err(LoadError::TooDeep);
    }
    if value.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(LoadError::NotASpace);
    }
    let version = value
        .get("formatVersion")
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok())
        .ok_or(LoadError::NoVersion)?;

    if version == 0 {
        return Err(LoadError::TooOld(version));
    }

    if version > FORMAT_VERSION {
        // Show what this version understands; unknown fields are ignored.
        let mut doc: SpaceDocument =
            serde_json::from_value(value).map_err(|_| LoadError::Newer(version))?;
        // Validate as if current, so the issues are about content, not
        // about the version number.
        doc.format_version = FORMAT_VERSION;
        let report = validate(&doc);
        doc.format_version = version;
        return Ok(Parsed {
            doc,
            migrated_from: None,
            read_only: true,
            report,
        });
    }

    let mut migrated_from = None;
    for step in &STEPS[(version as usize - 1)..] {
        migrated_from.get_or_insert(version);
        value = step(value);
    }
    if migrated_from.is_some() {
        value["formatVersion"] = FORMAT_VERSION.into();
    }

    let doc: SpaceDocument =
        serde_json::from_value(value).map_err(|e| LoadError::Invalid(e.to_string()))?;
    let report = validate(&doc);
    Ok(Parsed {
        doc,
        migrated_from,
        read_only: false,
        report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::validate::tests::battery;

    #[test]
    fn has_one_step_per_version() {
        assert_eq!(STEPS.len() as u32, FORMAT_VERSION - 1);
    }

    #[test]
    fn reads_a_current_document() {
        let bytes = serde_json::to_vec(&battery()).unwrap();
        let parsed = parse(&bytes).unwrap();
        assert!(parsed.report.is_ok());
        assert!(!parsed.read_only);
        assert_eq!(parsed.migrated_from, None);
    }

    #[test]
    fn refuses_what_isnt_a_space() {
        assert!(matches!(parse(b"not json"), Err(LoadError::NotJson(_))));
        assert_eq!(
            parse(br#"{"format":"something.else","formatVersion":1}"#).unwrap_err(),
            LoadError::NotASpace
        );
        assert_eq!(
            parse(br#"{"format":"obdium.space"}"#).unwrap_err(),
            LoadError::NoVersion
        );
        assert_eq!(
            parse(br#"{"format":"obdium.space","formatVersion":0}"#).unwrap_err(),
            LoadError::TooOld(0)
        );
        assert!(matches!(
            parse(br#"{"format":"obdium.space","formatVersion":1}"#),
            Err(LoadError::Invalid(_))
        ));
    }

    #[test]
    fn refuses_huge_and_deeply_nested_files_before_parsing_them() {
        let huge = vec![b' '; MAX_FILE_BYTES + 1];
        assert_eq!(parse(&huge).unwrap_err(), LoadError::TooLarge);
        let deep = format!(
            r#"{{"format":"obdium.space","formatVersion":1,"x":{}1{}}}"#,
            "[".repeat(20),
            "]".repeat(20)
        );
        assert_eq!(parse(deep.as_bytes()).unwrap_err(), LoadError::TooDeep);
    }

    #[test]
    fn opens_newer_files_read_only() {
        let mut value = serde_json::to_value(battery()).unwrap();
        value["formatVersion"] = 7.into();
        value["somethingNew"] = serde_json::json!({ "x": 1 });
        let parsed = parse(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(parsed.read_only);
        assert_eq!(parsed.doc.format_version, 7);
        assert!(parsed.report.is_ok(), "{:#?}", parsed.report);

        // A newer file this version can't make sense of at all.
        let bytes = br#"{"format":"obdium.space","formatVersion":9,"spaces":[]}"#;
        assert_eq!(parse(bytes).unwrap_err(), LoadError::Newer(9));
    }
}
