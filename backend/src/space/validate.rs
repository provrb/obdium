//! Checks a parsed document against the limits, the widget catalog and the
//! source id grammar. Every problem is reported, each with a JSON pointer
//! path and a stable code, so a caller can point at the exact field.
//!
//! Errors make a document unusable (it is refused on import and save).
//! Warnings are kept and shown: an unknown widget from a newer app, a
//! widget with no reading chosen yet.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::limits::*;
use super::model::{is_valid_id, SpaceDocument};
use super::source_id::{SourceId, SourceIdError};
use super::widgets::spec;
use super::{FORMAT, FORMAT_VERSION};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IssueCode {
    WrongFormat,
    WrongFormatVersion,
    InvalidId,
    InvalidName,
    TooLong,
    InvalidIcon,
    InvalidTime,
    WrongColumns,
    TooManyWidgets,
    InvalidWidgetId,
    LayoutUnknownWidget,
    DuplicateLayoutItem,
    WidgetWithoutLayout,
    OutOfGrid,
    SizeBelowMin,
    SizeAboveMax,
    Overlap,
    UnknownWidget,
    NewerWidgetVersion,
    UnknownSlot,
    TooManyBindings,
    MissingBinding,
    MalformedSource,
    SourceNotSupportedYet,
    ServiceNotAllowed,
    EcuNotAllowed,
    WrongSourceKind,
    InvalidConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Issue {
    /// JSON pointer to the field, like `/widgets/w1/bindings/value/0`.
    pub path: String,
    pub code: IssueCode,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Report {
    pub issues: Vec<Issue>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        !self
            .issues
            .iter()
            .any(|issue| issue.severity == Severity::Error)
    }

    pub fn errors(&self) -> impl Iterator<Item = &Issue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
    }

    pub fn has(&self, code: IssueCode) -> bool {
        self.issues.iter().any(|issue| issue.code == code)
    }

    fn error(&mut self, path: impl Into<String>, code: IssueCode, message: impl Into<String>) {
        self.issues.push(Issue {
            path: path.into(),
            code,
            severity: Severity::Error,
            message: message.into(),
        });
    }

    fn warn(&mut self, path: impl Into<String>, code: IssueCode, message: impl Into<String>) {
        self.issues.push(Issue {
            path: path.into(),
            code,
            severity: Severity::Warning,
            message: message.into(),
        });
    }
}

/// Escapes a key for use in a JSON pointer (RFC 6901).
fn key(text: &str) -> String {
    text.replace('~', "~0").replace('/', "~1")
}

fn valid_widget_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn valid_icon(icon: &str) -> bool {
    !icon.is_empty()
        && icon.len() <= MAX_ID
        && icon
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn check_length(report: &mut Report, path: &str, text: &str, max: usize) {
    if text.chars().count() > max {
        report.error(
            path,
            IssueCode::TooLong,
            format!("Longer than {max} characters"),
        );
    }
}

fn check_time(report: &mut Report, path: &str, text: &str) {
    if chrono::DateTime::parse_from_rfc3339(text).is_err() {
        report.error(path, IssueCode::InvalidTime, "Not an RFC 3339 time");
    }
}

/// Every string in a config, wherever it sits, has a length limit.
fn check_strings(report: &mut Report, path: &str, value: &serde_json::Value, max: usize) {
    match value {
        serde_json::Value::String(text) => check_length(report, path, text, max),
        serde_json::Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                check_strings(report, &format!("{path}/{i}"), item, max);
            }
        }
        serde_json::Value::Object(map) => {
            for (k, item) in map {
                // Notes text has its own, larger limit.
                let limit = if k == "text" { MAX_NOTES } else { max };
                check_strings(report, &format!("{path}/{}", key(k)), item, limit);
            }
        }
        _ => {}
    }
}

pub fn validate(doc: &SpaceDocument) -> Report {
    let mut report = Report::default();

    if doc.format != FORMAT {
        report.error(
            "/format",
            IssueCode::WrongFormat,
            format!("Expected \"{FORMAT}\""),
        );
    }
    if doc.format_version != FORMAT_VERSION {
        report.error(
            "/formatVersion",
            IssueCode::WrongFormatVersion,
            format!("Expected {FORMAT_VERSION}"),
        );
    }
    if !is_valid_id(&doc.id) {
        report.error("/id", IssueCode::InvalidId, "Not a lower-case UUID");
    }

    // Meta
    let name = doc.meta.name.trim();
    if name.is_empty() {
        report.error("/meta/name", IssueCode::InvalidName, "A Space needs a name");
    }
    check_length(&mut report, "/meta/name", &doc.meta.name, MAX_NAME);
    for (field, text) in [
        ("description", &doc.meta.description),
        ("author", &doc.meta.author),
        ("license", &doc.meta.license),
    ] {
        if let Some(text) = text {
            check_length(&mut report, &format!("/meta/{field}"), text, MAX_STRING);
        }
    }
    if let Some(icon) = &doc.meta.icon {
        if !valid_icon(icon) {
            report.error(
                "/meta/icon",
                IssueCode::InvalidIcon,
                "An icon is a name like \"battery-charging\"",
            );
        }
    }
    check_time(&mut report, "/meta/createdAt", &doc.meta.created_at);
    check_time(&mut report, "/meta/updatedAt", &doc.meta.updated_at);
    if let Some(template) = &doc.meta.template {
        check_length(&mut report, "/meta/template/id", &template.id, MAX_ID);
    }

    // Layout
    if doc.layout.columns != COLUMNS {
        report.error(
            "/layout/columns",
            IssueCode::WrongColumns,
            format!("Spaces use {COLUMNS} columns"),
        );
    }
    if doc.widgets.len() > MAX_WIDGETS {
        report.error(
            "/widgets",
            IssueCode::TooManyWidgets,
            format!("At most {MAX_WIDGETS} widgets"),
        );
    }

    let mut placed = BTreeSet::new();
    for (index, item) in doc.layout.items.iter().enumerate() {
        let path = format!("/layout/items/{index}");
        let Some(widget) = doc.widgets.get(&item.i) else {
            report.error(
                format!("{path}/i"),
                IssueCode::LayoutUnknownWidget,
                format!("No widget \"{}\"", item.i),
            );
            continue;
        };
        if !placed.insert(item.i.as_str()) {
            report.error(
                format!("{path}/i"),
                IssueCode::DuplicateLayoutItem,
                "This widget is placed twice",
            );
            continue;
        }
        if item.w == 0
            || item.h == 0
            || item.x >= COLUMNS
            || item.w > COLUMNS - item.x
            || item.y > MAX_ROW
        {
            report.error(
                &path,
                IssueCode::OutOfGrid,
                format!("Outside the {COLUMNS}-column grid"),
            );
        }
        if item.h > MAX_HEIGHT {
            report.error(
                format!("{path}/h"),
                IssueCode::SizeAboveMax,
                format!("At most {MAX_HEIGHT} rows tall"),
            );
        }
        if let Some(spec) = spec(&widget.kind) {
            if item.w < spec.min.0 || item.h < spec.min.1 {
                report.error(
                    &path,
                    IssueCode::SizeBelowMin,
                    format!(
                        "A {} widget is at least {} by {}",
                        spec.kind, spec.min.0, spec.min.1
                    ),
                );
            }
        }
        for (other_index, other) in doc.layout.items.iter().enumerate().take(index) {
            if other.i != item.i && item.overlaps(other) {
                report.error(
                    &path,
                    IssueCode::Overlap,
                    format!("Overlaps /layout/items/{other_index}"),
                );
            }
        }
    }

    // Widgets
    for (id, widget) in &doc.widgets {
        let path = format!("/widgets/{}", key(id));
        if !valid_widget_id(id) {
            report.error(
                &path,
                IssueCode::InvalidWidgetId,
                "Widget ids are letters, digits, - and _, at most 40",
            );
        }
        if !placed.contains(id.as_str()) {
            report.error(
                &path,
                IssueCode::WidgetWithoutLayout,
                "Not placed on the grid",
            );
        }

        let Some(spec) = spec(&widget.kind) else {
            // From a newer app, probably: kept as it is and shown as a
            // placeholder that reads nothing. Still size-limited.
            report.warn(
                format!("{path}/kind"),
                IssueCode::UnknownWidget,
                format!("Unknown widget \"{}\"; kept but not shown", widget.kind),
            );
            check_strings(
                &mut report,
                &format!("{path}/config"),
                &widget.config,
                MAX_STRING,
            );
            continue;
        };
        if widget.version > spec.version {
            report.warn(
                format!("{path}/version"),
                IssueCode::NewerWidgetVersion,
                "Made by a newer version of OBDium",
            );
        }

        for (slot_key, ids) in &widget.bindings {
            let slot_path = format!("{path}/bindings/{}", key(slot_key));
            let Some(slot) = spec.slots.iter().find(|slot| slot.key == slot_key) else {
                report.error(
                    &slot_path,
                    IssueCode::UnknownSlot,
                    format!("A {} widget has no \"{slot_key}\" binding", spec.kind),
                );
                continue;
            };
            if ids.len() > slot.max {
                report.error(
                    &slot_path,
                    IssueCode::TooManyBindings,
                    format!("At most {}", slot.max),
                );
            }
            for (i, text) in ids.iter().enumerate() {
                let id_path = format!("{slot_path}/{i}");
                match SourceId::parse(text) {
                    Ok(source) if !slot.accepts.contains(&source.kind()) => report.error(
                        id_path,
                        IssueCode::WrongSourceKind,
                        format!("\"{text}\" can't be shown in a {} widget", spec.kind),
                    ),
                    Ok(_) => {}
                    Err(SourceIdError::NotYetSupported) => report.error(
                        id_path,
                        IssueCode::SourceNotSupportedYet,
                        format!("\"{text}\" isn't supported yet"),
                    ),
                    Err(SourceIdError::ServiceNotAllowed) => report.error(
                        id_path,
                        IssueCode::ServiceNotAllowed,
                        "A Space can only read live, freeze frame and vehicle data",
                    ),
                    Err(SourceIdError::EcuNotAllowed) => report.error(
                        id_path,
                        IssueCode::EcuNotAllowed,
                        "Only OBD readings come from a particular ECU",
                    ),
                    Err(SourceIdError::Malformed) => report.error(
                        id_path,
                        IssueCode::MalformedSource,
                        "Not a reading OBDium knows",
                    ),
                }
            }
        }
        for slot in spec.slots.iter().filter(|slot| slot.required) {
            if widget
                .bindings
                .get(slot.key)
                .is_none_or(|ids| ids.is_empty())
            {
                report.warn(
                    format!("{path}/bindings"),
                    IssueCode::MissingBinding,
                    "No reading chosen yet",
                );
            }
        }

        if let Err(message) = (spec.check_config)(&widget.config) {
            report.error(format!("{path}/config"), IssueCode::InvalidConfig, message);
        }
        check_strings(
            &mut report,
            &format!("{path}/config"),
            &widget.config,
            MAX_NAME,
        );
    }

    report
}

/// How deeply nested a JSON value is: a scalar is 1.
pub fn depth(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        serde_json::Value::Object(map) => 1 + map.values().map(depth).max().unwrap_or(0),
        _ => 1,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::space::model::{LayoutItem, WidgetDoc};
    use serde_json::json;
    use std::collections::BTreeMap;

    pub fn widget(kind: &str, slot: &str, ids: &[&str], config: serde_json::Value) -> WidgetDoc {
        WidgetDoc {
            kind: kind.into(),
            version: 1,
            bindings: if slot.is_empty() {
                BTreeMap::new()
            } else {
                BTreeMap::from([(slot.into(), ids.iter().map(|s| s.to_string()).collect())])
            },
            config,
        }
    }

    pub fn battery() -> SpaceDocument {
        let mut doc = SpaceDocument::new("Battery & Charging");
        let mut place = |id: &str, x, y, w, h, widget: WidgetDoc| {
            doc.layout.items.push(LayoutItem {
                i: id.into(),
                x,
                y,
                w,
                h,
            });
            doc.widgets.insert(id.into(), widget);
        };
        place(
            "w1",
            0,
            0,
            3,
            3,
            widget(
                "value",
                "value",
                &["adapter.voltage"],
                json!({ "label": "Adapter supply", "precision": 1 }),
            ),
        );
        place(
            "w2",
            3,
            0,
            3,
            3,
            widget("value", "value", &["obd.01.42"], json!({})),
        );
        place(
            "w3",
            6,
            0,
            6,
            5,
            widget(
                "graph",
                "series",
                &["adapter.voltage", "obd.01.42"],
                json!({ "window": 300 }),
            ),
        );
        place(
            "w4",
            0,
            3,
            3,
            2,
            widget("status", "value", &["vehicle.engine_running"], json!({})),
        );
        place(
            "w5",
            0,
            5,
            12,
            2,
            widget(
                "notes",
                "",
                &[],
                json!({ "text": "Parked 2 h, lights off." }),
            ),
        );
        doc
    }

    #[test]
    fn a_good_document_passes() {
        let report = validate(&battery());
        assert!(report.is_ok(), "{report:#?}");
        assert!(report.issues.is_empty(), "{report:#?}");
    }

    #[test]
    fn reports_every_problem_with_a_path() {
        let mut doc = battery();
        doc.meta.name = "  ".into();
        doc.layout.items[1].x = 2; // overlaps w1
        doc.layout.items[2].w = 3; // below a graph's minimum width
        doc.widgets
            .get_mut("w1")
            .unwrap()
            .bindings
            .insert("value".into(), vec!["obd.04.00".into()]);
        doc.widgets
            .get_mut("w2")
            .unwrap()
            .bindings
            .insert("value".into(), vec!["dtc.stored".into()]);
        doc.widgets.get_mut("w3").unwrap().config =
            json!({ "window": 300, "script": "fetch('…')" });
        let report = validate(&doc);
        let codes: Vec<_> = report
            .errors()
            .map(|issue| (issue.code, issue.path.as_str()))
            .collect();
        assert!(
            codes.contains(&(IssueCode::InvalidName, "/meta/name")),
            "{codes:?}"
        );
        assert!(
            codes.contains(&(IssueCode::Overlap, "/layout/items/1")),
            "{codes:?}"
        );
        assert!(
            codes.contains(&(IssueCode::SizeBelowMin, "/layout/items/2")),
            "{codes:?}"
        );
        assert!(
            codes.contains(&(IssueCode::ServiceNotAllowed, "/widgets/w1/bindings/value/0")),
            "{codes:?}"
        );
        assert!(
            codes.contains(&(IssueCode::WrongSourceKind, "/widgets/w2/bindings/value/0")),
            "{codes:?}"
        );
        assert!(
            codes.contains(&(IssueCode::InvalidConfig, "/widgets/w3/config")),
            "{codes:?}"
        );
    }

    #[test]
    fn layout_and_widgets_must_match_one_to_one() {
        let mut doc = battery();
        doc.layout.items.push(LayoutItem {
            i: "ghost".into(),
            x: 0,
            y: 9,
            w: 3,
            h: 3,
        });
        doc.layout.items.retain(|item| item.i != "w4");
        let report = validate(&doc);
        assert!(report.has(IssueCode::LayoutUnknownWidget));
        assert!(report.has(IssueCode::WidgetWithoutLayout));
    }

    #[test]
    fn unknown_widgets_are_kept_as_warnings() {
        let mut doc = battery();
        doc.layout.items.push(LayoutItem {
            i: "w9".into(),
            x: 0,
            y: 7,
            w: 4,
            h: 3,
        });
        doc.widgets.insert(
            "w9".into(),
            widget("xy-plot", "x", &["obd.01.0C"], json!({ "anything": 1 })),
        );
        let report = validate(&doc);
        assert!(report.is_ok(), "{report:#?}");
        assert!(report.has(IssueCode::UnknownWidget));
    }

    #[test]
    fn limits_string_lengths_everywhere() {
        let mut doc = battery();
        doc.meta.name = "x".repeat(81);
        doc.widgets.get_mut("w5").unwrap().config = json!({ "text": "n".repeat(20_001) });
        doc.widgets.get_mut("w1").unwrap().config = json!({ "label": "l".repeat(81) });
        let report = validate(&doc);
        let too_long: Vec<_> = report
            .errors()
            .filter(|i| i.code == IssueCode::TooLong)
            .map(|i| i.path.clone())
            .collect();
        assert!(too_long.contains(&"/meta/name".to_string()), "{too_long:?}");
        assert!(
            too_long.contains(&"/widgets/w5/config/text".to_string()),
            "{too_long:?}"
        );
        assert!(
            too_long.contains(&"/widgets/w1/config/label".to_string()),
            "{too_long:?}"
        );
    }

    #[test]
    fn a_widget_with_no_reading_is_a_warning() {
        let mut doc = battery();
        doc.widgets.get_mut("w2").unwrap().bindings.clear();
        let report = validate(&doc);
        assert!(report.is_ok());
        assert!(report.has(IssueCode::MissingBinding));
    }

    #[test]
    fn measures_depth() {
        assert_eq!(depth(&json!(1)), 1);
        assert_eq!(depth(&json!({ "a": [1, { "b": 2 }] })), 4);
    }
}
