//! Sharing Spaces: export to a `.obdspace` file and import one.
//!
//! A document never holds the VIN, readings, recordings, file paths, device
//! ids or which car it's linked to; those live elsewhere. What a person
//! types can still contain them, so export reviews the document first:
//! private notes are left out unless the person chooses to include them, and
//! anything that looks like a VIN is pointed out by path.
//!
//! An imported file is untrusted: it goes through the same size, depth,
//! format and validation checks as everything else, any error refuses it,
//! and it gets a new id so it can't replace an existing Space.

use serde::Serialize;

use super::migrate::{parse, LoadError};
use super::model::{new_id, now, SpaceDocument};
use super::validate::Report;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReview {
    /// Notes widgets marked private that have text: left out unless chosen.
    pub private_notes: Vec<String>,
    /// Notes widgets marked shared: included.
    pub shared_notes: Vec<String>,
    /// JSON pointer paths to text that looks like a VIN.
    pub possible_vins: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ExportOptions {
    /// The person chose to include notes marked private.
    pub include_private_notes: bool,
}

/// 17 characters from the VIN alphabet (no I, O or Q), with at least one
/// letter and one digit, standing on its own.
fn looks_like_vin(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let is_vin_char =
        |c: char| c.is_ascii_digit() || (c.is_ascii_uppercase() && !matches!(c, 'I' | 'O' | 'Q'));
    let upper: Vec<char> = chars.iter().map(|c| c.to_ascii_uppercase()).collect();
    let n = upper.len();
    if n < 17 {
        return false;
    }
    (0..=n - 17).any(|start| {
        let window = &upper[start..start + 17];
        let bounded_left = start == 0 || !upper[start - 1].is_ascii_alphanumeric();
        let bounded_right = start + 17 == n || !upper[start + 17].is_ascii_alphanumeric();
        bounded_left
            && bounded_right
            && window.iter().all(|c| is_vin_char(*c))
            && window.iter().any(|c| c.is_ascii_digit())
            && window.iter().any(|c| c.is_ascii_alphabetic())
    })
}

fn find_vins(path: &str, value: &serde_json::Value, found: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) if looks_like_vin(text) => found.push(path.to_string()),
        serde_json::Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                find_vins(&format!("{path}/{i}"), item, found);
            }
        }
        serde_json::Value::Object(map) => {
            for (k, item) in map {
                find_vins(
                    &format!("{path}/{}", k.replace('~', "~0").replace('/', "~1")),
                    item,
                    found,
                );
            }
        }
        _ => {}
    }
}

fn notes_text(widget: &super::model::WidgetDoc) -> Option<(&str, bool)> {
    if widget.kind != "notes" {
        return None;
    }
    let text = widget.config.get("text")?.as_str()?;
    let shared = widget
        .config
        .get("shared")
        .and_then(|s| s.as_bool())
        .unwrap_or(false);
    Some((text, shared))
}

/// What an export would contain, for the person to check before saving.
pub fn review(doc: &SpaceDocument) -> ExportReview {
    let mut review = ExportReview::default();
    for (id, widget) in &doc.widgets {
        if let Some((text, shared)) = notes_text(widget) {
            if text.trim().is_empty() {
                continue;
            }
            if shared {
                review.shared_notes.push(id.clone());
            } else {
                review.private_notes.push(id.clone());
            }
        }
    }
    let value = serde_json::to_value(doc).unwrap_or_default();
    find_vins("", &value, &mut review.possible_vins);
    review
}

/// The bytes of an exported Space: a new id, revision 0, and private notes
/// emptied unless the person chose to include them.
pub fn export(doc: &SpaceDocument, options: ExportOptions) -> serde_json::Result<Vec<u8>> {
    let mut out = doc.clone();
    out.id = new_id();
    out.revision = 0;
    for widget in out.widgets.values_mut() {
        if let Some((_, shared)) = notes_text(widget) {
            if !shared && !options.include_private_notes {
                widget.config["text"] = serde_json::Value::String(String::new());
            }
        }
    }
    serde_json::to_vec_pretty(&out)
}

#[derive(Debug)]
pub struct Imported {
    pub doc: SpaceDocument,
    /// Warnings worth showing: unknown widgets, missing readings.
    pub report: Report,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("{0}")]
    Load(#[from] LoadError),
    #[error("made by a newer OBDium; update to import it")]
    Newer,
    #[error("the Space has problems and wasn't imported")]
    Invalid(Report),
}

/// Reads an untrusted file into a new Space, ready to save with
/// `SpaceStore::create`. Nothing is written here.
pub fn import(bytes: &[u8]) -> Result<Imported, ImportError> {
    let parsed = parse(bytes)?;
    if parsed.read_only {
        return Err(ImportError::Newer);
    }
    if !parsed.report.is_ok() {
        return Err(ImportError::Invalid(parsed.report));
    }
    let mut doc = parsed.doc;
    doc.id = new_id();
    doc.revision = 0;
    doc.meta.updated_at = now();
    Ok(Imported {
        doc,
        report: parsed.report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::validate::tests::battery;
    use serde_json::json;

    #[test]
    fn spots_vins_but_not_ordinary_text() {
        assert!(looks_like_vin("3VW2K7AJ5FM230423"));
        assert!(looks_like_vin("VIN: 3vw2k7aj5fm230423, before the test"));
        assert!(!looks_like_vin("Resting voltage after 2 hours parked"));
        assert!(!looks_like_vin("ABCDEFGHJKLMNPRST")); // no digit
        assert!(!looks_like_vin("12345678901234567")); // no letter
        assert!(!looks_like_vin("3VW2K7AJ5FM2304239")); // 18 characters
        assert!(!looks_like_vin("3VW2K7AJ5FM23O423")); // O isn't used in VINs
    }

    #[test]
    fn export_leaves_private_notes_out_unless_chosen() {
        let mut doc = battery();
        doc.widgets.get_mut("w5").unwrap().config =
            json!({ "text": "Customer's car, VIN 3VW2K7AJ5FM230423" });
        let found = review(&doc);
        assert_eq!(found.private_notes, vec!["w5".to_string()]);
        assert_eq!(
            found.possible_vins,
            vec!["/widgets/w5/config/text".to_string()]
        );

        let out: SpaceDocument =
            serde_json::from_slice(&export(&doc, ExportOptions::default()).unwrap()).unwrap();
        assert_eq!(out.widgets["w5"].config["text"], "");
        assert_ne!(out.id, doc.id);
        assert_eq!(out.revision, 0);

        let kept: SpaceDocument = serde_json::from_slice(
            &export(
                &doc,
                ExportOptions {
                    include_private_notes: true,
                },
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            kept.widgets["w5"].config["text"],
            "Customer's car, VIN 3VW2K7AJ5FM230423"
        );
    }

    #[test]
    fn shared_notes_go_out_as_they_are() {
        let mut doc = battery();
        doc.widgets.get_mut("w5").unwrap().config =
            json!({ "text": "Check resting voltage first.", "shared": true });
        let out: SpaceDocument =
            serde_json::from_slice(&export(&doc, ExportOptions::default()).unwrap()).unwrap();
        assert_eq!(
            out.widgets["w5"].config["text"],
            "Check resting voltage first."
        );
    }

    #[test]
    fn import_gives_a_new_id_and_refuses_bad_files() {
        let doc = battery();
        let bytes = serde_json::to_vec(&doc).unwrap();
        let imported = import(&bytes).unwrap();
        assert_ne!(imported.doc.id, doc.id);
        assert_eq!(imported.doc.revision, 0);

        let mut hostile = serde_json::to_value(&doc).unwrap();
        hostile["widgets"]["w1"]["bindings"]["value"] = json!(["obd.04.00"]);
        assert!(matches!(
            import(&serde_json::to_vec(&hostile).unwrap()),
            Err(ImportError::Invalid(_))
        ));

        let mut newer = serde_json::to_value(&doc).unwrap();
        newer["formatVersion"] = 3.into();
        assert!(matches!(
            import(&serde_json::to_vec(&newer).unwrap()),
            Err(ImportError::Newer)
        ));
    }
}
