//! Trouble code explanations.
//!
//! Three layers, from cheapest to richest:
//!
//! 1. [`offline_explanation`]: what can be read from the code itself (SAE
//!    J2012 structure) plus what its status means. No network, always there.
//! 2. The user's own AI agent over MCP: OBDium serves the prompt built by
//!    [`agent_prompt`] and the agent answers through the
//!    `show_code_explanation` tool.
//! 3. An AI service the user picks: an API with their own key, or an agent
//!    app they have installed (see `crate::ai_providers`).
//!
//! Both AI layers share [`ExplanationRequest::context`] and
//! [`INSTRUCTIONS`], so they see the same, deliberately small context: the
//! code, its status and offline description, other current codes, and the
//! decoded vehicle (never the VIN itself).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::vin::VIN;

// ------------------------------------------------------------------ vehicle

/// The parts of a decoded VIN that matter when explaining a code.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct VehicleContext {
    pub year: Option<i32>,
    pub make: Option<String>,
    pub model: Option<String>,
    /// e.g. "2.5 L 5-cylinder gasoline"
    pub engine: Option<String>,
    /// Manufacturer engine code, when the VIN database has one
    pub engine_code: Option<String>,
    pub transmission: Option<String>,
    pub drive: Option<String>,
}

fn clean(value: Result<String, impl std::fmt::Debug>) -> Option<String> {
    value
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("not applicable"))
}

impl VehicleContext {
    pub fn from_vin(vin: &VIN) -> Self {
        let displacement = vin.get_engine_displacement().ok().filter(|d| *d > 0.0);
        let cylinders = vin.get_cylinder_count().ok().filter(|c| *c > 0);
        let fuel = clean(vin.get_fuel_type()).map(|f| f.to_lowercase());

        let mut engine = Vec::new();
        if let Some(d) = displacement {
            engine.push(format!("{d:.1} L"));
        }
        if let Some(c) = cylinders {
            engine.push(format!("{c}-cylinder"));
        }
        if let Some(f) = fuel {
            engine.push(f);
        }

        let transmission = match (
            clean(vin.get_transmission_style()),
            vin.get_transmission_speeds().ok().filter(|s| *s > 0),
        ) {
            (Some(style), Some(speeds)) => Some(format!("{speeds}-speed {style}")),
            (Some(style), None) => Some(style),
            (None, Some(speeds)) => Some(format!("{speeds}-speed")),
            (None, None) => None,
        };

        Self {
            year: vin.get_model_year().ok(),
            make: clean(vin.get_vehicle_make()),
            model: clean(vin.get_vehicle_model()),
            engine: (!engine.is_empty()).then(|| engine.join(" ")),
            engine_code: clean(vin.get_engine_model()),
            transmission,
            drive: clean(vin.get_drive_type()),
        }
    }

    /// One line, e.g. "2013 Volkswagen Golf; engine 2.5 L 5-cylinder
    /// gasoline (CBUA); transmission 6-speed Automatic".
    pub fn describe(&self) -> Option<String> {
        let name = [
            self.year.map(|y| y.to_string()),
            self.make.clone(),
            self.model.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        if name.is_empty() {
            return None;
        }

        let mut parts = vec![name];
        match (&self.engine, &self.engine_code) {
            (Some(e), Some(c)) => parts.push(format!("engine {e} ({c})")),
            (Some(e), None) => parts.push(format!("engine {e}")),
            (None, Some(c)) => parts.push(format!("engine {c}")),
            (None, None) => {}
        }
        if let Some(t) = &self.transmission {
            parts.push(format!("transmission {t}"));
        }
        if let Some(d) = &self.drive {
            parts.push(format!("drive {d}"));
        }
        Some(parts.join("; "))
    }
}

// ------------------------------------------------------------------ offline

/// What OBDium can say about a code without any AI.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct OfflineExplanation {
    pub code: String,
    /// "Powertrain", "Chassis", "Body" or "Network"
    pub system: &'static str,
    /// True for SAE (generic) codes, which mean the same on every vehicle.
    pub generic: bool,
    /// The subsystem the code belongs to, for generic powertrain codes.
    pub area: Option<&'static str>,
}

/// Reads a code's structure per SAE J2012. Returns `None` for anything that
/// isn't a five character code like `P0300`.
pub fn offline_explanation(code: &str) -> Option<OfflineExplanation> {
    let code = code.trim().to_ascii_uppercase();
    let chars: Vec<char> = code.chars().collect();
    if chars.len() != 5 || !chars[1..].iter().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    let system = match chars[0] {
        'P' => "Powertrain",
        'C' => "Chassis",
        'B' => "Body",
        'U' => "Network",
        _ => return None,
    };

    // Manufacturer-specific ranges: P1xxx, P30xx-P33xx, and B/C/U 1xxx-2xxx.
    let generic = match (chars[0], chars[1]) {
        ('P', '1') => false,
        ('P', '3') => !matches!(chars[2], '0'..='3'),
        ('B' | 'C' | 'U', '1' | '2') => false,
        (_, '0'..='3') => true,
        _ => false,
    };

    let area = match (chars[0], chars[1], chars[2]) {
        ('P', '0', '0') => Some("fuel and air metering, auxiliary emission controls"),
        ('P', '0' | '2', '1' | '2') => Some("fuel and air metering"),
        ('P', '0' | '2', '3') => Some("ignition system or misfire"),
        ('P', '0' | '2', '4') => Some("auxiliary emission controls"),
        ('P', '0', '5') => Some("vehicle speed, idle control and auxiliary inputs"),
        ('P', '2', '5') => Some("auxiliary inputs"),
        ('P', '0' | '2', '6') => Some("computer and output circuits"),
        ('P', '0', '7'..='9') | ('P', '2', '7') => Some("transmission"),
        ('P', '0', 'A') => Some("hybrid propulsion"),
        ('P', '2', '0') => Some("fuel and air metering, auxiliary emission controls"),
        _ => None,
    };

    Some(OfflineExplanation {
        code,
        system,
        generic,
        area,
    })
}

/// The brands of each maker whose meaning a title can be labelled with.
/// Keep in step with `MAKER_BRANDS` in frontend/src/state/dtcs.ts.
const MAKER_BRANDS: [(&str, &[&str]); 2] = [
    ("Ford", &["FORD", "LINCOLN", "MERCURY"]),
    (
        "GM",
        &["CHEVROLET", "GMC", "BUICK", "CADILLAC", "PONTIAC", "OLDSMOBILE", "SATURN", "HUMMER", "HOLDEN", "OPEL", "VAUXHALL"],
    ),
];

/// A description like "Ford: SCP (J1850) Invalid or Missing Data for Engine
/// RPM" is one maker's meaning of a code that means something else on other
/// makes. Returns the maker and the meaning.
pub fn maker_meaning(description: &str) -> Option<(&'static str, &str)> {
    MAKER_BRANDS.iter().find_map(|(maker, _)| {
        let meaning = description.strip_prefix(maker)?.strip_prefix(": ")?;
        Some((*maker, meaning))
    })
}

/// Whether a make from the VIN ("LINCOLN", "Vauxhall / Opel") is one of the
/// maker's brands.
pub fn is_makers_car(maker: &str, make: &str) -> bool {
    let Some((_, brands)) = MAKER_BRANDS.iter().find(|(name, _)| *name == maker) else {
        return false;
    };
    make.to_ascii_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| brands.contains(&word))
}

/// How likely a cause is: "high", "medium" or "low".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct KnownCause {
    pub likelihood: String,
    pub cause: String,
}

/// What a standard code means, from the database that ships with OBDium. No
/// AI and no network. See data/import_codes.py for where the text is from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CodeGuide {
    pub summary: String,
    /// Most likely first
    pub causes: Vec<KnownCause>,
    pub symptoms: Vec<String>,
}

/// The built-in guide to a code. `None` for manufacturer-specific codes,
/// which mean something else on every make.
pub fn code_guide(code: &str) -> Option<CodeGuide> {
    let code = code.trim().to_ascii_uppercase();
    let con = crate::diagnostics::open_code_database().ok()?;
    let mut statement = con.prepare("SELECT guide FROM guides WHERE id = ?").ok()?;
    statement.bind((1, code.as_str())).ok()?;
    match statement.next() {
        Ok(sqlite::State::Row) => serde_json::from_str(&statement.read::<String, _>(0).ok()?).ok(),
        _ => None,
    }
}

/// A code from OBDium's own list, looked up rather than read from a car.
#[derive(Serialize, Clone, Debug)]
pub struct CodeMatch {
    pub name: String,
    pub description: String,
    pub offline: Option<OfflineExplanation>,
    pub guide: Option<CodeGuide>,
}

/// Finds codes by their start ("P017") or by words in the description
/// ("lean bank 2"). A whole code is always found, described or not.
pub fn look_up_codes(query: &str, limit: usize) -> Vec<CodeMatch> {
    let query = query.trim().to_ascii_uppercase();
    let bytes = query.as_bytes();
    let is_code = (2..=5).contains(&bytes.len())
        && b"PCBU".contains(&bytes[0])
        && (b'0'..=b'3').contains(&bytes[1])
        && bytes[2..].iter().all(u8::is_ascii_hexdigit);

    let escape = |text: &str| text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    let (column, patterns): (&str, Vec<String>) = if is_code {
        ("id", vec![format!("{query}%")])
    } else if query.len() >= 3 {
        ("desc", query.split_whitespace().take(8).map(|word| format!("%{}%", escape(word))).collect())
    } else {
        return Vec::new();
    };

    let filter = vec![format!("{column} LIKE ? ESCAPE '\\'"); patterns.len()].join(" AND ");
    let sql = format!(
        "SELECT id, desc FROM codes WHERE {filter} ORDER BY instr('PCBU', substr(id, 1, 1)), id LIMIT {limit}"
    );
    let mut found = Vec::new();
    let mut read = || -> sqlite::Result<()> {
        let con = crate::diagnostics::open_code_database()?;
        let mut statement = con.prepare(&sql)?;
        for (i, pattern) in patterns.iter().enumerate() {
            statement.bind((i + 1, pattern.as_str()))?;
        }
        while let sqlite::State::Row = statement.next()? {
            found.push((statement.read::<String, _>(0)?, statement.read::<String, _>(1)?));
        }
        Ok(())
    };
    if let Err(err) = read() {
        println!("when looking up codes: {err}");
    }
    if found.is_empty() && is_code && query.len() == 5 {
        found.push((query, "none".to_string()));
    }

    found
        .into_iter()
        .map(|(name, description)| CodeMatch {
            offline: offline_explanation(&name),
            guide: code_guide(&name),
            name,
            description,
        })
        .collect()
}

/// What a code's status means, in plain words.
pub fn status_meaning(status: &str) -> &'static str {
    match status.to_ascii_uppercase().as_str() {
        "STORED" => "Confirmed fault. Emissions faults turn on the check engine light. The code stays until the fault is fixed and the code is cleared.",
        "PENDING" => "Seen once, not confirmed. If it happens again on a later drive it becomes a stored code. If not, it usually clears itself.",
        "PERMANENT" => "A scan tool can't clear this code. It clears itself when the car re-runs the test and passes, which can take a few drives.",
        _ => "",
    }
}

// ------------------------------------------------------------------- prompt

/// One code to explain, with everything the AI is allowed to see.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ExplanationRequest {
    pub code: String,
    /// "STORED", "PENDING" or "PERMANENT"
    pub status: String,
    /// From OBDium's offline database ("none" if unknown)
    pub description: String,
    /// Other codes currently reported, e.g. ["P0171 (stored)"]
    pub other_codes: Vec<String>,
    pub check_engine_light: Option<bool>,
    pub vehicle: Option<VehicleContext>,
}

/// How the model should answer. Kept short: the schema field descriptions
/// carry the per-field guidance.
pub const INSTRUCTIONS: &str = "\
You explain OBD-II diagnostic trouble codes to a car owner who is reading them in OBDium, a scan tool app.

- Explain the code for this specific vehicle. Use what is known about this make, model and engine; if you know nothing specific, give the generic explanation and leave vehicle_notes empty.
- Manufacturer-specific codes mean different things on different makes. If the description given may not match what this code means on this make, use the meaning for this make and say so in the summary. A description given as one maker's meaning is that maker's only. If you are unsure what the code means on this vehicle, say that and set confidence to low.
- Consider the other current codes: say when they point to a shared cause.
- Plain language, short sentences, no filler. Don't invent part numbers, service bulletin numbers or prices.
- For brakes, airbags, steering, or anything that could make the car unsafe, say to get it checked by a professional.";

impl ExplanationRequest {
    /// The facts about this code, as the message text both AI paths send.
    pub fn context(&self) -> String {
        let mut lines = vec![format!(
            "Trouble code: {} ({})",
            self.code,
            self.status.to_lowercase()
        )];

        let description = self.description.trim();
        let make = self.vehicle.as_ref().and_then(|v| v.make.as_deref());
        lines.push(match (maker_meaning(description), make) {
            // Another maker's meaning is not a description of this car's code.
            (Some((maker, meaning)), Some(make)) if !is_makers_car(maker, make) => format!(
                "Description from OBDium's offline database: none for this make. It only has {maker}'s meaning, which may not apply to this {make}: {meaning}"
            ),
            (Some((maker, meaning)), Some(_)) => {
                format!("Description from OBDium's offline database ({maker}'s meaning): {meaning}")
            }
            (Some((maker, meaning)), None) => format!(
                "Description from OBDium's offline database ({maker}'s meaning, may not apply to this vehicle): {meaning}"
            ),
            _ if !description.is_empty() && !description.eq_ignore_ascii_case("none") => {
                format!("Description from OBDium's offline database: {description}")
            }
            _ => "Description from OBDium's offline database: not found".into(),
        });

        if let Some(offline) = offline_explanation(&self.code) {
            let kind = if offline.generic {
                "generic SAE code (same meaning on every vehicle)"
            } else {
                "manufacturer-specific code (meaning depends on the make; the description above may not apply)"
            };
            lines.push(format!("Code type: {kind}"));
            match offline.area {
                Some(area) => lines.push(format!("System: {}, {area}", offline.system)),
                None => lines.push(format!("System: {}", offline.system)),
            }
        }

        match self.vehicle.as_ref().and_then(VehicleContext::describe) {
            Some(vehicle) => lines.push(format!("Vehicle: {vehicle}")),
            None => lines.push("Vehicle: unknown (the VIN could not be decoded)".into()),
        }

        if self.other_codes.is_empty() {
            lines.push("Other current codes: none".into());
        } else {
            lines.push(format!("Other current codes: {}", self.other_codes.join(", ")));
        }

        if let Some(mil) = self.check_engine_light {
            lines.push(format!(
                "Check engine light: {}",
                if mil { "on" } else { "off" }
            ));
        }

        lines.join("\n")
    }
}

/// The JSON schema of an explanation. Used as the Claude API's structured
/// output format and as the input schema of the MCP `show_code_explanation`
/// tool, so both paths produce the same shape.
pub fn explanation_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["summary", "severity", "drive_advice", "likely_causes", "checks", "vehicle_notes", "confidence"],
        "properties": {
            "summary": {
                "type": "string",
                "description": "What the code means on this vehicle, in one or two plain sentences."
            },
            "severity": {
                "type": "string",
                "enum": ["low", "moderate", "high"],
                "description": "high: risk of damage or unsafe to drive. moderate: fix soon. low: can wait."
            },
            "drive_advice": {
                "type": "string",
                "description": "One sentence: is it OK to keep driving, and with what limits."
            },
            "likely_causes": {
                "type": "array",
                "description": "Up to 5 causes, most likely first for this vehicle.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["cause", "detail"],
                    "properties": {
                        "cause": { "type": "string", "description": "A few words, e.g. 'Leaking intake boot'." },
                        "detail": { "type": "string", "description": "One sentence on why it causes this code." }
                    }
                }
            },
            "checks": {
                "type": "array",
                "description": "Up to 5 things to check first, cheapest and easiest first.",
                "items": { "type": "string" }
            },
            "vehicle_notes": {
                "type": "string",
                "description": "Known issues on this model or engine related to this code. Empty string if none you are confident about."
            },
            "confidence": {
                "type": "string",
                "enum": ["high", "medium", "low"],
                "description": "How sure you are about what this code means on this vehicle."
            }
        }
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Cause {
    pub cause: String,
    pub detail: String,
}

/// An AI explanation, in the shape of [`explanation_schema`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AiExplanation {
    pub summary: String,
    pub severity: String,
    pub drive_advice: String,
    pub likely_causes: Vec<Cause>,
    pub checks: Vec<String>,
    pub vehicle_notes: String,
    pub confidence: String,
}

impl AiExplanation {
    /// Trims lists to the sizes the UI shows and rejects unknown enums.
    pub fn validated(mut self) -> Result<Self, String> {
        if !["low", "moderate", "high"].contains(&self.severity.as_str()) {
            return Err(format!("unknown severity '{}'", self.severity));
        }
        if !["high", "medium", "low"].contains(&self.confidence.as_str()) {
            return Err(format!("unknown confidence '{}'", self.confidence));
        }
        if self.summary.trim().is_empty() {
            return Err("summary is empty".into());
        }
        self.likely_causes.truncate(5);
        self.checks.truncate(5);
        Ok(self)
    }
}

/// The text of the MCP prompt the user runs in their agent. The agent gets
/// the same instructions and context as the Claude API path, and is told to
/// answer through the `show_code_explanation` tool so OBDium can show it.
pub fn agent_prompt(requests: &[ExplanationRequest]) -> String {
    let mut text = String::from(INSTRUCTIONS);
    text.push_str("\n\n");

    for (i, request) in requests.iter().enumerate() {
        if requests.len() > 1 {
            text.push_str(&format!("--- Code {} of {} ---\n", i + 1, requests.len()));
        }
        text.push_str(&request.context());
        text.push_str("\n\n");
    }

    text.push_str(
        "For each code, call the show_code_explanation tool once with your explanation \
         so it appears in OBDium. Use only the information above; you don't need to \
         call other OBDium tools. After the tool calls, reply in chat with one short \
         line per code.",
    );
    text
}

/// An explanation ready to show in the app, from either AI path.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ShownExplanation {
    pub code: String,
    /// "agent" or "claude-api"
    pub source: String,
    /// The agent's name ("claude-code", ...) or the model id.
    pub by: Option<String>,
    pub explanation: AiExplanation,
}

// ------------------------------------------------------------- shared state

/// A trouble code from the last scan.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ScannedCode {
    pub code: String,
    /// "STORED", "PENDING" or "PERMANENT"
    pub status: String,
    pub description: String,
}

#[derive(Default)]
struct Cache {
    codes: Vec<ScannedCode>,
    check_engine_light: Option<bool>,
    vehicle: Option<VehicleContext>,
}

static CACHE: std::sync::Mutex<Cache> = std::sync::Mutex::new(Cache {
    codes: Vec::new(),
    check_engine_light: None,
    vehicle: None,
});

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Remembers the result of the latest code scan (from the app or MCP), so
/// an explanation can be built without asking the car again.
pub fn remember_codes(codes: Vec<ScannedCode>, check_engine_light: Option<bool>) {
    let mut cache = cache();
    cache.codes = codes;
    cache.check_engine_light = check_engine_light;
}

pub fn remember_vehicle(vehicle: VehicleContext) {
    cache().vehicle = Some(vehicle);
}

pub fn cached_vehicle() -> Option<VehicleContext> {
    cache().vehicle.clone()
}

pub fn cached_codes() -> Vec<ScannedCode> {
    cache().codes.clone()
}

/// Forgets everything, for a new connection: it may be another car.
pub fn forget() {
    *cache() = Cache::default();
}

/// Builds the request for one code from the last scan. A code that wasn't
/// in the scan is still explained, with status "STORED" and no description.
pub fn request_for(code: &str) -> ExplanationRequest {
    let cache = cache();
    let code = code.trim().to_ascii_uppercase();
    let found = cache.codes.iter().find(|c| c.code == code);

    ExplanationRequest {
        code: code.clone(),
        status: found.map_or("STORED".into(), |c| c.status.clone()),
        description: found.map_or_else(|| offline_description(&code), |c| c.description.clone()),
        other_codes: cache
            .codes
            .iter()
            .filter(|c| c.code != code)
            .map(|c| format!("{} ({})", c.code, c.status.to_lowercase()))
            .collect(),
        check_engine_light: cache.check_engine_light,
        vehicle: cache.vehicle.clone(),
    }
}

/// The description from OBDium's offline code database ("none" if absent).
fn offline_description(code: &str) -> String {
    let mut lookup = crate::diagnostics::TroubleCode {
        dtc: code.to_string(),
        ..Default::default()
    };
    lookup.set_description();
    lookup.description
}

/// One request per code in the last scan (each code once, stored first).
pub fn requests_for_scan() -> Vec<ExplanationRequest> {
    let mut seen = Vec::new();
    for c in cached_codes() {
        if !seen.contains(&c.code) {
            seen.push(c.code);
        }
    }
    seen.iter().map(|code| request_for(code)).collect()
}

// -------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_reads_code_structure() {
        let p0300 = offline_explanation("p0300").unwrap();
        assert_eq!(p0300.code, "P0300");
        assert_eq!(p0300.system, "Powertrain");
        assert!(p0300.generic);
        assert_eq!(p0300.area, Some("ignition system or misfire"));

        assert_eq!(offline_explanation("P0171").unwrap().area, Some("fuel and air metering"));
        assert_eq!(offline_explanation("P0420").unwrap().area, Some("auxiliary emission controls"));
        assert_eq!(offline_explanation("P0730").unwrap().area, Some("transmission"));
        assert_eq!(offline_explanation("P2187").unwrap().area, Some("fuel and air metering"));

        let vw = offline_explanation("P1136").unwrap();
        assert!(!vw.generic);
        assert_eq!(vw.area, None);

        assert!(!offline_explanation("P3000").unwrap().generic);
        assert!(offline_explanation("P3400").unwrap().generic);
        assert!(offline_explanation("U0101").unwrap().generic);
        assert!(!offline_explanation("U1101").unwrap().generic);
        assert!(!offline_explanation("B2AAA").unwrap().generic);
        assert_eq!(offline_explanation("C0035").unwrap().system, "Chassis");

        for bad in ["", "P030", "P03000", "X0300", "P03G0"] {
            assert!(offline_explanation(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn descriptions_match_their_codes() {
        // P0001 to P0036 used to carry the next code's text, and codes for
        // different banks and sensors read the same.
        for (code, part) in [
            ("P0001", "Fuel Volume Regulator Control Circuit/Open"),
            ("P0011", "Over-Advanced"),
            ("P0012", "Over-Retarded"),
            ("P0030", "Heater Control Circuit (Bank 1 Sensor 1)"),
            ("P0036", "Heater Control Circuit (Bank 1 Sensor 2)"),
            ("P0171", "Too Lean (Bank 1)"),
            ("P0174", "Too Lean (Bank 2)"),
            ("P0420", "(Bank 1)"),
            ("P0430", "(Bank 2)"),
            ("P20EE", "SCR NOx Catalyst Efficiency"),
            ("P2463", "Soot Accumulation"),
            ("C0035", "GM: Left Front Wheel Speed Sensor"),
        ] {
            let description = offline_description(code);
            assert!(description.contains(part), "{code}: {description}");
        }
        assert_eq!(offline_description("P0000"), "none");
    }

    #[test]
    fn maker_titles_are_labelled() {
        assert_eq!(
            maker_meaning("Ford: ABS Inlet Valve Coil LF Circuit Short To Ground"),
            Some(("Ford", "ABS Inlet Valve Coil LF Circuit Short To Ground"))
        );
        assert_eq!(maker_meaning("GM: Rear Speed Sensor"), Some(("GM", "Rear Speed Sensor")));
        assert_eq!(maker_meaning("Right Front Wheel Speed Sensor Supply (GM: Left Front Wheel Speed Sensor)"), None);
        assert_eq!(maker_meaning("Fordable: x"), None);
        assert!(is_makers_car("Ford", "LINCOLN"));
        assert!(is_makers_car("GM", "Vauxhall / Opel"));
        assert!(is_makers_car("GM", "CHEVROLET"));
        assert!(!is_makers_car("Ford", "NISSAN"));
        assert!(!is_makers_car("GM", "GMCX"));
        assert!(!is_makers_car("Toyota", "TOYOTA"), "no titles are labelled Toyota");
    }

    #[test]
    fn database_titles_say_whose_meaning_they_are() {
        // Ford's network and chassis lists, not what these codes mean on every make.
        assert!(offline_description("U1026").starts_with("Ford: SCP (J1850) Invalid or Missing Data"));
        assert!(offline_description("C1201").starts_with("Ford: ABS Inlet Valve"));
        assert!(offline_description("P1135").starts_with("Ford: Lack Of HO2S"));
        // P1 titles that aren't in Ford's own terms, or join two meanings, aren't labelled.
        for code in ["P1100", "P1111", "P1880"] {
            assert!(!offline_description(code).starts_with("Ford: "), "{code}");
        }
        // Placeholders and fragments are gone: no title rather than a wrong one.
        for code in ["U1000", "U1001", "P1615", "B1992", "B1996", "B1232"] {
            assert_eq!(offline_description(code), "none", "{code}");
        }
        // GM's numbers in the generic range say so; C0050 means the same on all.
        assert_eq!(offline_description("C0300"), "GM: Rear Speed Sensor");
        assert_eq!(offline_description("C0110"), "GM: ABS Pump Motor Circuit");
        assert!(offline_description("C0561").ends_with("(GM: Stability System Disabled)"));
        assert_eq!(offline_description("C0050"), "Right Rear Wheel Speed Sensor Circuit");
        let c0300 = code_guide("C0300").unwrap();
        assert!(c0300.causes.iter().all(|c| !c.cause.contains("valve")) && !c0300.summary.contains("valve"));

        let con = crate::diagnostics::open_code_database().unwrap();
        let mut statement = con
            .prepare("SELECT count(*) FROM codes WHERE desc LIKE '%  %' OR desc LIKE '%Primary Id%' OR desc LIKE '%lntake%' OR desc != trim(desc)")
            .unwrap();
        statement.next().unwrap();
        assert_eq!(statement.read::<i64, _>(0).unwrap(), 0);
        assert!(offline_description("P3401").contains("Deactivation/Intake Valve"));
    }

    #[test]
    fn ignoring_a_code_is_one_makers_advice() {
        for (code, who) in [("P2539", "Ford says"), ("U031B", "Audi says"), ("P0CA4", "Audi's bulletin"), ("U0663", "GM says")] {
            let summary = code_guide(code).unwrap().summary;
            let advice = summary.split(". ").find(|s| s.contains("ignored")).unwrap_or_else(|| panic!("{code}"));
            assert!(advice.contains(who), "{code}: {advice}");
        }
        assert!(!code_guide("P0801").unwrap().summary.contains("The title"));
    }

    #[test]
    fn another_makers_meaning_is_not_the_description() {
        let car = |make: &str| {
            Some(VehicleContext {
                make: Some(make.into()),
                ..Default::default()
            })
        };
        let mut request = ExplanationRequest {
            code: "U1026".into(),
            status: "STORED".into(),
            description: "Ford: SCP (J1850) Invalid or Missing Data for Engine RPM".into(),
            vehicle: car("NISSAN"),
            ..Default::default()
        };
        let context = request.context();
        assert!(context.contains("database: none for this make"), "{context}");
        assert!(context.contains("Ford's meaning, which may not apply to this NISSAN: SCP"));

        request.vehicle = car("LINCOLN");
        assert!(request.context().contains("database (Ford's meaning): SCP"));
        request.vehicle = None;
        assert!(request.context().contains("(Ford's meaning, may not apply to this vehicle): SCP"));
    }

    #[test]
    fn codes_can_be_looked_up() {
        let names = |query: &str| look_up_codes(query, 20).into_iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names("p0174"), ["P0174"]);
        assert!(look_up_codes("P0174", 20)[0].guide.is_some());
        assert!(names("P017").contains(&"P0171".to_string()));
        assert!(names("too lean bank 2").contains(&"P0174".to_string()));
        assert_eq!(names("P0").len(), 20);
        // Not in the list, but still a code.
        let unknown = look_up_codes("P1FFF", 20);
        assert_eq!((unknown.len(), unknown[0].offline.as_ref().unwrap().generic), (1, false));
        for nothing in ["", "P", "ab", "%%%", "___", "' OR 1=1 --", "é", "Pé"] {
            assert!(names(nothing).is_empty(), "{nothing}");
        }
    }

    #[test]
    fn standard_codes_have_a_guide() {
        for code in ["P0171", "p0301", "P20EE", "C0035", "U0100", "B0001"] {
            let guide = code_guide(code).unwrap_or_else(|| panic!("{code} has no guide"));
            assert!(!guide.summary.is_empty() && !guide.causes.is_empty(), "{code}");
            let rank = |l: &str| ["high", "medium", "low"].iter().position(|x| *x == l).unwrap();
            assert!(guide.causes.windows(2).all(|w| rank(&w[0].likelihood) <= rank(&w[1].likelihood)));
        }
        // Manufacturer-specific, and not a code at all.
        assert_eq!(code_guide("P1136"), None);
        assert_eq!(code_guide("' OR 1=1 --"), None);
    }

    fn golf() -> VehicleContext {
        VehicleContext {
            year: Some(2013),
            make: Some("VOLKSWAGEN".into()),
            model: Some("Golf".into()),
            engine: Some("2.5 L 5-cylinder gasoline".into()),
            engine_code: None,
            transmission: Some("6-speed Automatic".into()),
            drive: Some("FWD/Front-Wheel Drive".into()),
        }
    }

    #[test]
    fn context_has_only_what_is_needed() {
        let request = ExplanationRequest {
            code: "P1136".into(),
            status: "STORED".into(),
            description: "Lack Of HO2S Switch - Sensor Indicates Lean".into(),
            other_codes: vec!["P0171 (stored)".into()],
            check_engine_light: Some(true),
            vehicle: Some(golf()),
        };
        let context = request.context();
        assert!(context.contains("Trouble code: P1136 (stored)"));
        assert!(context.contains("manufacturer-specific"));
        assert!(context.contains("Vehicle: 2013 VOLKSWAGEN Golf; engine 2.5 L 5-cylinder gasoline; transmission 6-speed Automatic"));
        assert!(context.contains("Other current codes: P0171 (stored)"));
        assert!(context.contains("Check engine light: on"));
        assert!(!context.to_lowercase().contains("vin:"), "never send the VIN");
    }

    #[test]
    fn context_without_vehicle_or_description() {
        let request = ExplanationRequest {
            code: "P0300".into(),
            status: "PENDING".into(),
            description: "none".into(),
            ..Default::default()
        };
        let context = request.context();
        assert!(context.contains("not found"));
        assert!(context.contains("Vehicle: unknown"));
        assert!(context.contains("Other current codes: none"));
        assert!(!context.contains("Check engine light"));
    }

    #[test]
    fn agent_prompt_asks_for_the_tool() {
        let prompt = agent_prompt(&[ExplanationRequest {
            code: "P0300".into(),
            status: "STORED".into(),
            ..Default::default()
        }]);
        assert!(prompt.starts_with(INSTRUCTIONS));
        assert!(prompt.contains("show_code_explanation"));
        assert!(!prompt.contains("Code 1 of"));
    }

    fn sample() -> Value {
        json!({
            "summary": "Random misfires.", "severity": "moderate",
            "drive_advice": "Drive gently.", "vehicle_notes": "",
            "confidence": "high", "checks": ["a","b","c","d","e","f"],
            "likely_causes": [{"cause": "Coil", "detail": "Weak spark."}]
        })
    }

    #[test]
    fn schema_requires_every_field() {
        let schema = explanation_schema();
        let required: Vec<&str> = schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let properties: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
        assert_eq!(required.len(), properties.len());
        // a sample built from the schema's fields parses
        assert!(serde_json::from_value::<AiExplanation>(sample()).is_ok());
    }
}
