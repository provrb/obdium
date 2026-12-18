//! Building and changing a Space from a short description of its widgets, for
//! callers that don't lay it out by hand (the agent tools).
//!
//! This only makes a document. It is then checked by the same `validate` and
//! saved by the same `SpaceStore` as one made on screen. On top of that, an
//! agent may only use readings that exist, since the id grammar alone also
//! accepts PIDs nobody has defined.
//!
//! Every problem is reported at once, with a path into what the caller sent.

use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::limits::COLUMNS;
use super::model::{Accent, LayoutItem, SpaceDocument, WidgetDoc};
use super::readings::Car;
use super::validate::validate;
use super::widgets::{spec, WidgetSpec, CATALOG};

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Position {
    /// Column, 0 to 11.
    pub x: u32,
    /// Row, from 0 at the top.
    pub y: u32,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Size {
    /// Columns wide, up to 12.
    pub w: u32,
    /// Rows tall, up to 20.
    pub h: u32,
}

/// A new widget.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WidgetDraft {
    /// A kind from `list_widget_types`, e.g. "graph".
    pub kind: String,
    /// Reading ids from `list_readings`, e.g. `["obd.01.0C"]`.
    #[serde(default)]
    pub readings: Vec<String>,
    /// Settings for this kind, as `list_widget_types` describes them.
    #[serde(default)]
    pub settings: Map<String, Value>,
    /// Leave out to use the first free spot.
    #[serde(default)]
    pub position: Option<Position>,
    /// Leave out for the kind's usual size.
    #[serde(default)]
    pub size: Option<Size>,
}

/// A change to a widget that is already there. What is left out stays.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WidgetChange {
    /// The widget's id, from `get_space`.
    pub id: String,
    /// Replaces its readings. A value, gauge or bar then also loses its
    /// label, scale and precision, unless `settings` gives new ones.
    #[serde(default)]
    pub readings: Option<Vec<String>>,
    /// Only the settings to change. `null` puts one back to its default.
    #[serde(default)]
    pub settings: Map<String, Value>,
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub size: Option<Size>,
}

#[derive(Debug, Default)]
pub struct Changes {
    pub name: Option<String>,
    /// Empty removes it.
    pub description: Option<String>,
    pub accent: Option<Accent>,
    /// Widget ids
    pub remove: Vec<String>,
    pub change: Vec<WidgetChange>,
    pub add: Vec<WidgetDraft>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EditIssue {
    /// JSON pointer into what was sent, like `/add/0/readings/1`.
    pub path: String,
    /// Stable, like "unknown_reading".
    pub code: String,
    pub message: String,
}

fn issue(path: String, code: &str, message: impl Into<String>) -> EditIssue {
    EditIssue { path, code: code.into(), message: message.into() }
}

/// What changing a reading also clears, as the widget picker does.
const SET_FOR_THE_READING: [&str; 4] = ["label", "precision", "min", "max"];

/// The binding a kind's readings go in. None for kinds that take none.
fn slot(spec: &WidgetSpec) -> Option<&'static str> {
    takes_readings(spec).map(|slot| slot.key)
}

pub fn takes_readings(spec: &WidgetSpec) -> Option<&'static super::widgets::Slot> {
    spec.slots.iter().find(|slot| slot.required)
}

struct Editor<'a> {
    doc: SpaceDocument,
    car: &'a Car,
    /// Where each widget touched came from, for the paths in issues.
    from: HashMap<String, String>,
    issues: Vec<EditIssue>,
    next: usize,
}

impl Editor<'_> {
    fn check_readings(&mut self, path: &str, spec: &WidgetSpec, readings: &[String]) {
        if slot(spec).is_none() {
            if !readings.is_empty() {
                self.issues.push(issue(
                    format!("{path}/readings"),
                    "takes_no_readings",
                    format!("A {} widget takes no readings", spec.kind),
                ));
            }
            return;
        }
        if readings.is_empty() {
            self.issues.push(issue(
                format!("{path}/readings"),
                "missing_reading",
                format!("A {} widget needs at least one reading", spec.kind),
            ));
        }
        for (i, id) in readings.iter().enumerate() {
            if self.car.name_of(id).is_none() {
                let hint = if id.starts_with("mfr.") && self.car.maker.is_none() {
                    "OBDium doesn't know which car's maker readings to use. Connect to the car first"
                } else {
                    "Not a reading OBDium has. Use ids from list_readings"
                };
                self.issues.push(issue(format!("{path}/readings/{i}"), "unknown_reading", hint));
            }
        }
    }

    /// Only the person whose notes they are says which may be exported.
    fn check_shared(&mut self, path: &str, settings: &Map<String, Value>, now: bool) {
        if !now && settings.get("shared") == Some(&Value::Bool(true)) {
            self.issues.push(issue(
                format!("{path}/settings/shared"),
                "not_allowed",
                "Only the user can mark a note as shared, in OBDium",
            ));
        }
    }

    fn add(&mut self, path: String, draft: &WidgetDraft) -> Option<String> {
        let Some(spec) = spec(&draft.kind) else {
            let kinds: Vec<&str> = CATALOG.iter().map(|spec| spec.kind).collect();
            self.issues.push(issue(
                format!("{path}/kind"),
                "unknown_widget",
                format!("No widget \"{}\". There are: {}", draft.kind, kinds.join(", ")),
            ));
            return None;
        };
        self.check_readings(&path, spec, &draft.readings);
        self.check_shared(&path, &draft.settings, false);

        let id = format!("w{}", self.next);
        self.next += 1;
        let (w, h) = draft.size.map_or(spec.default, |size| (size.w, size.h));
        let (x, y) = match draft.position {
            Some(at) => (at.x, at.y),
            None => first_free(&self.doc.layout.items, w, h),
        };
        self.doc.layout.items.push(LayoutItem { i: id.clone(), x, y, w, h });
        let mut config = draft.settings.clone();
        config.retain(|_, value| !value.is_null());
        let bindings = match slot(spec) {
            Some(key) if !draft.readings.is_empty() => {
                BTreeMap::from([(key.to_string(), draft.readings.clone())])
            }
            _ => BTreeMap::new(),
        };
        self.doc.widgets.insert(
            id.clone(),
            WidgetDoc {
                kind: spec.kind.into(),
                version: spec.version,
                bindings,
                config: Value::Object(config),
            },
        );
        self.from.insert(id.clone(), path);
        Some(id)
    }

    /// Widgets with a position first, so the rest go around them.
    fn add_all(&mut self, under: &str, drafts: &[WidgetDraft]) {
        for fixed in [true, false] {
            for (i, draft) in drafts.iter().enumerate() {
                if draft.position.is_some() == fixed {
                    self.add(format!("{under}/{i}"), draft);
                }
            }
        }
        // Issues in the order things were sent.
        self.issues.sort_by(|a, b| a.path.cmp(&b.path));
    }

    fn change(&mut self, path: String, change: &WidgetChange) {
        let Some(mut widget) = self.doc.widgets.get(&change.id).cloned() else {
            self.issues.push(issue(
                format!("{path}/id"),
                "no_such_widget",
                format!("No widget \"{}\" in this Space", change.id),
            ));
            return;
        };
        let spec = spec(&widget.kind);
        if spec.is_none() && (change.readings.is_some() || !change.settings.is_empty()) {
            self.issues.push(issue(
                path,
                "unknown_widget",
                "Made by a newer OBDium. It can be moved or removed, not changed",
            ));
            return;
        }
        if let Value::Object(config) = &mut widget.config {
            let shared = config.get("shared") == Some(&Value::Bool(true));
            self.check_shared(&path, &change.settings, shared);
            if let (Some(spec), Some(readings)) = (spec, &change.readings) {
                self.check_readings(&path, spec, readings);
                if let Some(slot) = takes_readings(spec) {
                    let before = widget.bindings.insert(slot.key.into(), readings.clone());
                    let one = !["graph", "list"].contains(&spec.kind);
                    if one && before.as_ref() != Some(readings) {
                        config.retain(|key, _| !SET_FOR_THE_READING.contains(&key.as_str()));
                    }
                }
            }
            for (key, value) in &change.settings {
                if value.is_null() {
                    config.remove(key);
                } else {
                    config.insert(key.clone(), value.clone());
                }
            }
        }
        self.doc.widgets.insert(change.id.clone(), widget);
        if let Some(item) = self.doc.layout.items.iter_mut().find(|item| item.i == change.id) {
            if let Some(at) = change.position {
                (item.x, item.y) = (at.x, at.y);
            }
            if let Some(size) = change.size {
                (item.w, item.h) = (size.w, size.h);
            }
        }
        self.from.insert(change.id.clone(), path);
    }

    fn finish(mut self) -> Result<SpaceDocument, Vec<EditIssue>> {
        let report = validate(&self.doc);
        for found in report.errors() {
            let path = self.path_for(&found.path);
            // Said already, and better.
            if self.issues.iter().any(|known| known.path == path) {
                continue;
            }
            let mut message = found.message.clone();
            if let Some(index) = message
                .strip_prefix("Overlaps /layout/items/")
                .and_then(|index| index.parse::<usize>().ok())
            {
                let other = &self.doc.layout.items[index].i;
                let other = self.from.get(other).cloned().unwrap_or(format!("widget {other}"));
                message = format!("Overlaps {other}. Leave the position out to use a free spot");
            }
            let code = serde_json::to_value(found.code).unwrap_or_default();
            self.issues.push(issue(path, code.as_str().unwrap_or("invalid"), message));
        }
        if self.issues.is_empty() {
            Ok(self.doc)
        } else {
            Err(self.issues)
        }
    }

    /// Turns a path in the document into one in what the caller sent.
    fn path_for(&self, path: &str) -> String {
        let parts: Vec<&str> = path.split('/').skip(1).collect();
        let origin = |id: &str| self.from.get(id).cloned().unwrap_or(format!("/widget/{id}"));
        match parts[..] {
            ["layout", "items", index, ..] => {
                let item = index.parse().ok().and_then(|i: usize| self.doc.layout.items.get(i));
                let part = if path.ends_with("/h") { "size" } else { "position" };
                item.map_or(path.into(), |item| format!("{}/{part}", origin(&item.i)))
            }
            ["widgets", id, "bindings", _, index] => format!("{}/readings/{index}", origin(id)),
            ["widgets", id, "bindings", ..] => format!("{}/readings", origin(id)),
            ["widgets", id, "config", ..] => {
                let rest: String = parts[3..].iter().map(|part| format!("/{part}")).collect();
                format!("{}/settings{rest}", origin(id))
            }
            ["widgets", id, ..] => origin(id),
            ["meta", field] => format!("/{field}"),
            _ => path.into(),
        }
    }
}

/// The first free spot, left to right and top to bottom, as the app picks it.
fn first_free(items: &[LayoutItem], w: u32, h: u32) -> (u32, u32) {
    let w = w.clamp(1, COLUMNS);
    let h = h.max(1);
    let mut y = 0;
    loop {
        for x in 0..=COLUMNS - w {
            let spot = LayoutItem { i: String::new(), x, y, w, h };
            if !items.iter().any(|item| item.overlaps(&spot)) {
                return (x, y);
            }
        }
        y += 1;
    }
}

/// A new Space.
pub fn build(
    name: &str,
    description: Option<String>,
    accent: Option<Accent>,
    widgets: &[WidgetDraft],
    car: &Car,
) -> Result<SpaceDocument, Vec<EditIssue>> {
    let mut doc = SpaceDocument::new(name.trim());
    doc.meta.description = description.filter(|text| !text.trim().is_empty());
    doc.meta.accent = accent.unwrap_or_default();
    let mut editor = Editor { doc, car, from: HashMap::new(), issues: Vec::new(), next: 1 };
    editor.add_all("/widgets", widgets);
    editor.finish()
}

/// `doc` with the changes made: removals, then changes, then new widgets.
pub fn apply(
    doc: SpaceDocument,
    changes: &Changes,
    car: &Car,
) -> Result<SpaceDocument, Vec<EditIssue>> {
    let next = doc
        .widgets
        .keys()
        .filter_map(|id| id.strip_prefix('w')?.parse::<usize>().ok())
        .filter(|n| *n < 1_000_000)
        .max()
        .unwrap_or(0)
        + 1;
    let mut editor = Editor { doc, car, from: HashMap::new(), issues: Vec::new(), next };
    if let Some(name) = &changes.name {
        editor.doc.meta.name = name.trim().into();
    }
    if let Some(description) = &changes.description {
        editor.doc.meta.description =
            Some(description.clone()).filter(|text| !text.trim().is_empty());
    }
    if let Some(accent) = changes.accent {
        editor.doc.meta.accent = accent;
    }
    for (i, id) in changes.remove.iter().enumerate() {
        if editor.doc.widgets.remove(id).is_none() {
            editor.issues.push(issue(
                format!("/remove/{i}"),
                "no_such_widget",
                format!("No widget \"{id}\" in this Space"),
            ));
        }
        editor.doc.layout.items.retain(|item| item.i != *id);
    }
    for (i, change) in changes.change.iter().enumerate() {
        editor.change(format!("/change/{i}"), change);
    }
    editor.add_all("/add", &changes.add);
    editor.finish()
}

/// Whether a widget holds text that wouldn't be exported either.
fn private_note(widget: &WidgetDoc) -> bool {
    widget.kind == "notes"
        && widget.config.get("shared") != Some(&Value::Bool(true))
        && widget.config.get("text").and_then(Value::as_str).is_some_and(|text| !text.is_empty())
}

/// A Space as the agent tools show it. The text of private notes is left out,
/// as it is from an export.
pub fn describe(doc: &SpaceDocument, car: &Car) -> Value {
    let widgets: Vec<Value> = doc
        .layout
        .items
        .iter()
        .filter_map(|item| {
            let widget = doc.widgets.get(&item.i)?;
            let readings: Vec<Value> = widget
                .bindings
                .values()
                .flatten()
                .map(|id| {
                    json!({
                        "id": id,
                        "name": car.name_of(id),
                        "on_this_car": car.supports(id).as_str(),
                    })
                })
                .collect();
            let mut settings = widget.config.clone();
            let private = private_note(widget);
            if let (true, Value::Object(settings)) = (private, &mut settings) {
                settings.remove("text");
            }
            let mut shown = json!({
                "id": item.i,
                "kind": widget.kind,
                "settings": settings,
                "position": { "x": item.x, "y": item.y },
                "size": { "w": item.w, "h": item.h },
            });
            if !readings.is_empty() {
                shown["readings"] = readings.into();
            }
            if private {
                shown["private_note"] = "Has text only the user can see.".into();
            }
            Some(shown)
        })
        .collect();
    json!({
        "id": doc.id,
        "revision": doc.revision,
        "name": doc.meta.name,
        "description": doc.meta.description,
        "accent": doc.meta.accent,
        "updated_at": doc.meta.updated_at,
        "widgets": widgets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(value: Value) -> WidgetDraft {
        serde_json::from_value(value).unwrap()
    }

    fn change(value: Value) -> WidgetChange {
        serde_json::from_value(value).unwrap()
    }

    fn codes(result: Result<SpaceDocument, Vec<EditIssue>>) -> Vec<(String, String)> {
        result.unwrap_err().into_iter().map(|issue| (issue.path, issue.code)).collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected.iter().map(|(path, code)| (path.to_string(), code.to_string())).collect()
    }

    fn engine() -> SpaceDocument {
        let widgets = [
            draft(json!({ "kind": "gauge", "readings": ["obd.01.0C"], "settings": { "label": "RPM", "min": 0, "max": 8000 } })),
            draft(json!({ "kind": "graph", "readings": ["obd.01.0C", "obd.01.04"], "position": { "x": 0, "y": 0 } })),
            draft(json!({ "kind": "notes", "settings": { "text": "Parked at 12 Hill Road" } })),
        ];
        build("Engine", None, Some(Accent::Blue), &widgets, &Car::default()).unwrap()
    }

    #[test]
    fn a_whole_space_is_laid_out_around_what_has_a_place() {
        let doc = engine();
        assert_eq!(doc.widgets.len(), 3);
        assert!(validate(&doc).issues.is_empty());
        let place = |kind: &str| {
            let item = doc.layout.items.iter().find(|i| doc.widgets[&i.i].kind == kind).unwrap();
            (item.x, item.y)
        };
        assert_eq!(place("graph"), (0, 0));
        assert_eq!(place("gauge"), (6, 0));
    }

    #[test]
    fn every_problem_is_reported_against_what_was_sent() {
        let widgets = [
            draft(json!({ "kind": "dial", "readings": ["obd.01.0C"] })),
            // In the grammar, but nobody has defined it.
            draft(json!({ "kind": "value", "readings": ["obd.01.FF"] })),
            draft(json!({ "kind": "value" })),
            draft(json!({ "kind": "graph", "readings": ["obd.01.0C"], "settings": { "window": 5 } })),
            draft(json!({ "kind": "vehicle", "readings": ["obd.01.0C"] })),
            draft(json!({ "kind": "value", "readings": ["adapter.connection"] })),
            draft(json!({ "kind": "notes", "settings": { "text": "x", "shared": true } })),
            draft(json!({ "kind": "value", "readings": ["mfr.7E0-7E8.221940.0-8"] })),
        ];
        let found = codes(build("", None, None, &widgets, &Car::default()));
        let expected = [
            ("/widgets/0/kind", "unknown_widget"),
            ("/widgets/1/readings/0", "unknown_reading"),
            ("/widgets/2/readings", "missing_reading"),
            ("/widgets/4/readings", "takes_no_readings"),
            ("/widgets/6/settings/shared", "not_allowed"),
            ("/widgets/7/readings/0", "unknown_reading"),
            ("/name", "invalid_name"),
            ("/widgets/3/settings", "invalid_config"),
            ("/widgets/5/readings/0", "wrong_source_kind"),
        ];
        assert_eq!(found, pairs(&expected));
    }

    #[test]
    fn overlaps_name_the_other_widget() {
        let at = json!({ "x": 0, "y": 0 });
        let widgets = [
            draft(json!({ "kind": "vehicle", "position": at })),
            draft(json!({ "kind": "vehicle", "position": at })),
        ];
        let issues = build("Two", None, None, &widgets, &Car::default()).unwrap_err();
        assert_eq!(issues[0].path, "/widgets/1/position");
        assert!(issues[0].message.starts_with("Overlaps /widgets/0."), "{}", issues[0].message);
        // Far out enough to wrap around.
        let widgets = [draft(json!({ "kind": "vehicle", "position": { "x": u32::MAX, "y": u32::MAX } }))];
        let found = codes(build("Far", None, None, &widgets, &Car::default()));
        assert_eq!(found, pairs(&[("/widgets/0/position", "out_of_grid")]));
    }

    #[test]
    fn changes_keep_what_they_do_not_mention() {
        let doc = engine();
        let id = |kind: &str| doc.widgets.iter().find(|(_, w)| w.kind == kind).unwrap().0.clone();
        let (gauge, note) = (id("gauge"), id("notes"));
        let changes = Changes {
            change: vec![
                change(json!({ "id": gauge, "settings": { "max": 9000 } })),
                change(json!({ "id": note, "size": { "w": 12, "h": 2 } , "position": { "x": 0, "y": 30 } })),
            ],
            add: vec![draft(json!({ "kind": "value", "readings": ["obd.01.05"] }))],
            ..Default::default()
        };
        let after = apply(doc.clone(), &changes, &Car::default()).unwrap();
        assert_eq!(after.widgets[&gauge].config, json!({ "label": "RPM", "min": 0, "max": 9000 }));
        assert_eq!(after.widgets[&note].config["text"], "Parked at 12 Hill Road");
        assert_eq!(after.meta, doc.meta);
        assert!(after.widgets.contains_key("w4"));

        // Another reading on a gauge leaves the old one's scale behind.
        let changes = Changes {
            change: vec![change(json!({ "id": gauge, "readings": ["obd.01.05"] }))],
            ..Default::default()
        };
        let after = apply(doc.clone(), &changes, &Car::default()).unwrap();
        assert_eq!(after.widgets[&gauge].config, json!({}));

        let changes = Changes { remove: vec!["nope".into(), gauge.clone()], ..Default::default() };
        let found = codes(apply(doc, &changes, &Car::default()));
        assert_eq!(found, pairs(&[("/remove/0", "no_such_widget")]));
    }

    #[test]
    fn private_notes_are_not_shown() {
        let doc = engine();
        let shown = describe(&doc, &Car::default()).to_string();
        assert!(!shown.contains("Hill Road") && shown.contains("private_note"), "{shown}");
    }
}
