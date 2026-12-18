//! The Space document: what a `.obdspace` file holds.
//!
//! ```json
//! {
//!   "format": "obdium.space",
//!   "formatVersion": 1,
//!   "id": "3f1c…",
//!   "revision": 14,
//!   "meta": { "name": "Battery & Charging", "accent": "amber", … },
//!   "layout": { "columns": 12, "items": [ { "i": "w1", "x": 0, "y": 0, "w": 3, "h": 3 } ] },
//!   "widgets": {
//!     "w1": { "kind": "value", "version": 1,
//!             "bindings": { "value": ["adapter.voltage"] },
//!             "config": { "label": "Adapter supply", "precision": 1 } }
//!   }
//! }
//! ```
//!
//! Local facts never go in a document: which car it's linked to, pins,
//! recents, file paths. Those live in the library index (see `store`), so a
//! document can be exported as it is.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpaceDocument {
    /// Always `obdium.space`.
    pub format: String,
    pub format_version: u32,
    /// Regenerated on import, so two copies never collide.
    pub id: String,
    /// Bumped on every save. A save naming an older revision is refused
    /// instead of overwriting a newer one (the editor and an agent at once).
    #[serde(default)]
    pub revision: u64,
    pub meta: Meta,
    pub layout: Layout,
    /// By widget id; each has exactly one layout item with the same id.
    pub widgets: BTreeMap<String, WidgetDoc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A name from the app's curated icon set, never a path or URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub accent: Accent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// RFC 3339.
    pub created_at: String,
    /// RFC 3339.
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<TemplateRef>,
}

/// A named colour. Documents never carry raw colour values: the app maps
/// each name to a dark and a light value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    #[default]
    Grey,
    Blue,
    Green,
    Amber,
    Red,
    Violet,
    Teal,
    Pink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TemplateRef {
    pub id: String,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Layout {
    /// Always 12. Narrow windows derive a 6-column layout at runtime and
    /// never save it.
    pub columns: u32,
    pub items: Vec<LayoutItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LayoutItem {
    /// The widget's id.
    pub i: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl LayoutItem {
    pub fn overlaps(&self, other: &LayoutItem) -> bool {
        // Wider than the fields: a file can say anything, and must not wrap.
        let end = |start: u32, length: u32| u64::from(start) + u64::from(length);
        u64::from(self.x) < end(other.x, other.w)
            && u64::from(other.x) < end(self.x, self.w)
            && u64::from(self.y) < end(other.y, other.h)
            && u64::from(other.y) < end(self.y, self.h)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WidgetDoc {
    /// A kind from the widget catalog. Unknown kinds (from a newer app) are
    /// kept as they are and shown as an inert placeholder.
    pub kind: String,
    pub version: u32,
    /// Slot name to source ids. For a single-value slot the ids are
    /// candidates in order: the first one the vehicle supports is used.
    #[serde(default)]
    pub bindings: BTreeMap<String, Vec<String>>,
    /// Checked against the kind's config type (see `widgets`).
    #[serde(default = "empty_object")]
    pub config: serde_json::Value,
}

fn empty_object() -> serde_json::Value {
    serde_json::Value::Object(Default::default())
}

impl SpaceDocument {
    /// A new, empty Space.
    pub fn new(name: &str) -> SpaceDocument {
        let now = now();
        SpaceDocument {
            format: crate::space::FORMAT.to_string(),
            format_version: crate::space::FORMAT_VERSION,
            id: new_id(),
            revision: 0,
            meta: Meta {
                name: name.to_string(),
                description: None,
                icon: None,
                accent: Accent::Grey,
                author: None,
                license: None,
                created_at: now.clone(),
                updated_at: now,
                template: None,
            },
            layout: Layout {
                columns: crate::space::limits::COLUMNS,
                items: Vec::new(),
            },
            widgets: BTreeMap::new(),
        }
    }

    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }
}

/// Current time, RFC 3339 in UTC, to the second.
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// A random version-4 UUID, lower case. Also what file names are made from,
/// so it is checked with [`is_valid_id`] before it's ever used as a path.
pub fn new_id() -> String {
    let mut bytes: [u8; 16] = rand::random();
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// A Space id as this app makes them: a lower-case UUID. Anything else is
/// refused before it can become part of a file name.
pub fn is_valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(b),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_uuids_and_safe_as_file_names() {
        let id = new_id();
        assert!(is_valid_id(&id), "{id}");
        assert_ne!(new_id(), id);
        for bad in [
            "",
            "../../etc/passwd",
            "3F1C0000-0000-4000-8000-000000000000",
            "3f1c0000-0000-4000-8000-00000000000/",
            "con",
        ] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn round_trips_through_json() {
        let mut doc = SpaceDocument::new("Battery & Charging");
        doc.meta.accent = Accent::Amber;
        doc.layout.items.push(LayoutItem {
            i: "w1".into(),
            x: 0,
            y: 0,
            w: 3,
            h: 3,
        });
        doc.widgets.insert(
            "w1".into(),
            WidgetDoc {
                kind: "value".into(),
                version: 1,
                bindings: BTreeMap::from([("value".into(), vec!["adapter.voltage".into()])]),
                config: serde_json::json!({ "label": "Adapter supply", "precision": 1 }),
            },
        );
        let text = serde_json::to_string_pretty(&doc).unwrap();
        assert!(text.contains("\"formatVersion\": 1"));
        assert!(text.contains("\"accent\": \"amber\""));
        let back: SpaceDocument = serde_json::from_str(&text).unwrap();
        assert_eq!(back, doc);
    }

    #[test]
    fn has_a_json_schema() {
        let schema = schemars::schema_for!(SpaceDocument);
        let text = serde_json::to_string(&schema).unwrap();
        assert!(text.contains("formatVersion"));
    }
}
