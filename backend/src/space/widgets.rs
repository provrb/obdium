//! The widget catalog: for each kind, what it can bind to, how big it can
//! be, and the shape of its settings. The frontend has the matching views;
//! adding a widget means a spec and a config type here, and a view there.
//!
//! Configs are checked by deserializing into the kind's type with unknown
//! fields refused, so a document can't carry settings nothing reads.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::source_id::SourceKind;

pub struct Slot {
    pub key: &'static str,
    pub accepts: &'static [SourceKind],
    /// Most ids the slot holds: candidates for a single value, series for a
    /// graph.
    pub max: usize,
    /// Whether the widget is useless without it.
    pub required: bool,
}

pub struct WidgetSpec {
    pub kind: &'static str,
    pub version: u32,
    /// What it shows, for the agent tools.
    pub about: &'static str,
    pub slots: &'static [Slot],
    /// Width and height in grid cells.
    pub min: (u32, u32),
    pub default: (u32, u32),
    /// Checks a config against this kind's type.
    pub check_config: fn(&serde_json::Value) -> Result<(), String>,
    /// The JSON schema of this kind's settings.
    pub config_schema: fn() -> serde_json::Value,
}

fn schema<T: JsonSchema>() -> serde_json::Value {
    schemars::schema_for!(T).to_value()
}

const NUMBER: &[SourceKind] = &[SourceKind::Number];

fn check<T: for<'de> Deserialize<'de>>(config: &serde_json::Value) -> Result<(), String> {
    T::deserialize(config)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ValueConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Decimal places; never finer than the source resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = 4))]
    pub precision: Option<u8>,
    /// Whether the lowest and highest since it was opened show. On unless
    /// turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extremes: Option<bool>,
}

/// A gauge or a bar.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScaleConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Decimal places; never finer than the source resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = 4))]
    pub precision: Option<u8>,
    /// The ends of the scale, in the source's standard unit whatever unit
    /// it is shown in. Both or neither; without them, its usual range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VehicleConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Whether the connected car's VIN shows. The VIN itself is never in a
    /// document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vin: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GraphConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// How much history it shows, in seconds (30 s to 30 min).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 30, max = 1800))]
    pub window: Option<u32>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LabelConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotesConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Plain text. Shown as text, never as HTML.
    #[serde(default)]
    pub text: String,
    /// Notes are private unless marked shared: export leaves private notes
    /// out unless you choose to include them.
    #[serde(default)]
    pub shared: bool,
}

fn check_precision(precision: Option<u8>) -> Result<(), String> {
    match precision {
        Some(p) if p > 4 => Err("precision is at most 4".into()),
        _ => Ok(()),
    }
}

fn check_scale(config: &serde_json::Value) -> Result<(), String> {
    let parsed: ScaleConfig = serde_json::from_value(config.clone()).map_err(|e| e.to_string())?;
    check_precision(parsed.precision)?;
    match (parsed.min, parsed.max) {
        (None, None) => Ok(()),
        (Some(min), Some(max)) if min < max => Ok(()),
        (Some(_), Some(_)) => Err("min must be below max".into()),
        _ => Err("set both min and max, or neither".into()),
    }
}

fn check_value(config: &serde_json::Value) -> Result<(), String> {
    let parsed: ValueConfig = serde_json::from_value(config.clone()).map_err(|e| e.to_string())?;
    check_precision(parsed.precision)
}

fn check_graph(config: &serde_json::Value) -> Result<(), String> {
    let parsed: GraphConfig = serde_json::from_value(config.clone()).map_err(|e| e.to_string())?;
    match parsed.window {
        Some(w) if !(30..=1800).contains(&w) => Err("window is 30 to 1800 seconds".into()),
        _ => Ok(()),
    }
}

pub static CATALOG: &[WidgetSpec] = &[
    WidgetSpec {
        kind: "value",
        version: 1,
        about: "One reading as a number. Extra readings are fallbacks: the first one the car has is shown.",
        slots: &[Slot {
            key: "value",
            accepts: NUMBER,
            max: 4,
            required: true,
        }],
        min: (2, 2),
        default: (3, 2),
        check_config: check_value,
        config_schema: schema::<ValueConfig>,
    },
    WidgetSpec {
        kind: "gauge",
        version: 1,
        about: "One reading on a dial. Extra readings are fallbacks.",
        slots: &[Slot {
            key: "value",
            accepts: NUMBER,
            max: 4,
            required: true,
        }],
        min: (3, 3),
        default: (3, 4),
        check_config: check_scale,
        config_schema: schema::<ScaleConfig>,
    },
    WidgetSpec {
        kind: "bar",
        version: 1,
        about: "One reading on a horizontal bar. Extra readings are fallbacks.",
        slots: &[Slot {
            key: "value",
            accepts: NUMBER,
            max: 4,
            required: true,
        }],
        min: (3, 2),
        default: (4, 2),
        check_config: check_scale,
        config_schema: schema::<ScaleConfig>,
    },
    WidgetSpec {
        kind: "list",
        version: 1,
        about: "Several readings in rows.",
        slots: &[Slot {
            key: "readings",
            accepts: NUMBER,
            max: 12,
            required: true,
        }],
        min: (3, 3),
        default: (4, 5),
        check_config: check::<LabelConfig>,
        config_schema: schema::<LabelConfig>,
    },
    WidgetSpec {
        kind: "graph",
        version: 1,
        about: "Up to 4 readings over time, one line each.",
        slots: &[Slot {
            key: "series",
            accepts: NUMBER,
            max: 4,
            required: true,
        }],
        min: (4, 3),
        default: (6, 5),
        check_config: check_graph,
        config_schema: schema::<GraphConfig>,
    },
    WidgetSpec {
        kind: "status",
        version: 1,
        about: "A yes or no reading, like whether the engine is running.",
        slots: &[Slot {
            key: "value",
            accepts: &[SourceKind::Status],
            max: 4,
            required: true,
        }],
        min: (2, 2),
        default: (3, 2),
        check_config: check::<LabelConfig>,
        config_schema: schema::<LabelConfig>,
    },
    WidgetSpec {
        kind: "codes",
        version: 1,
        about: "The car's trouble codes.",
        slots: &[Slot {
            key: "codes",
            accepts: &[SourceKind::Codes],
            max: 3,
            required: false,
        }],
        min: (4, 3),
        default: (6, 5),
        check_config: check::<LabelConfig>,
        config_schema: schema::<LabelConfig>,
    },
    WidgetSpec {
        kind: "readiness",
        version: 1,
        about: "The emissions self-tests and whether each is complete.",
        slots: &[Slot {
            key: "monitors",
            accepts: &[SourceKind::Readiness],
            max: 1,
            required: false,
        }],
        min: (4, 3),
        default: (5, 6),
        check_config: check::<LabelConfig>,
        config_schema: schema::<LabelConfig>,
    },
    WidgetSpec {
        kind: "vehicle",
        version: 1,
        about: "The connected car: make, model and year.",
        slots: &[],
        min: (3, 2),
        default: (4, 3),
        check_config: check::<VehicleConfig>,
        config_schema: schema::<VehicleConfig>,
    },
    WidgetSpec {
        kind: "tires",
        version: 1,
        about: "The pressure in each of the four tires. It finds the readings itself, on cars whose maker readings include them.",
        slots: &[],
        min: (3, 4),
        default: (4, 6),
        check_config: check::<LabelConfig>,
        config_schema: schema::<LabelConfig>,
    },
    WidgetSpec {
        kind: "notes",
        version: 1,
        about: "Plain text the user can read and edit.",
        slots: &[],
        min: (3, 2),
        default: (6, 2),
        check_config: check::<NotesConfig>,
        config_schema: schema::<NotesConfig>,
    },
];

pub fn spec(kind: &str) -> Option<&'static WidgetSpec> {
    CATALOG.iter().find(|spec| spec.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_default_size_fits_its_minimum_and_the_grid() {
        for spec in CATALOG {
            assert!(
                spec.default.0 >= spec.min.0 && spec.default.1 >= spec.min.1,
                "{}",
                spec.kind
            );
            assert!(
                spec.default.0 <= super::super::limits::COLUMNS,
                "{}",
                spec.kind
            );
        }
    }

    #[test]
    fn configs_refuse_unknown_and_out_of_range_settings() {
        let value = spec("value").unwrap();
        assert!((value.check_config)(&json!({ "label": "Adapter", "precision": 1 })).is_ok());
        assert!((value.check_config)(&json!({})).is_ok());
        assert!((value.check_config)(&json!({ "precision": 9 })).is_err());
        assert!((value.check_config)(&json!({ "onClick": "ATZ" })).is_err());
        assert!((value.check_config)(&json!({ "extremes": false })).is_ok());
        for kind in ["gauge", "bar"] {
            let scale = spec(kind).unwrap();
            assert!((scale.check_config)(&json!({ "min": 0, "max": 8000 })).is_ok());
            assert!((scale.check_config)(&json!({ "min": 10, "max": 10 })).is_err());
            assert!((scale.check_config)(&json!({ "min": 10 })).is_err());
            assert!((scale.check_config)(&json!({ "precision": 5 })).is_err());
        }
        // A document can say whether the VIN shows, never what it is.
        let vehicle = spec("vehicle").unwrap();
        assert!((vehicle.check_config)(&json!({ "vin": false })).is_ok());
        assert!((vehicle.check_config)(&json!({ "vin": "1M8GDM9AXKP042788" })).is_err());
        let graph = spec("graph").unwrap();
        assert!((graph.check_config)(&json!({ "window": 300 })).is_ok());
        assert!((graph.check_config)(&json!({ "window": 5 })).is_err());
        let notes = spec("notes").unwrap();
        assert!((notes.check_config)(&json!({ "text": "Parked 2 h", "shared": false })).is_ok());
        assert!((notes.check_config)(&json!({ "html": "<b>x</b>" })).is_err());
    }
}
