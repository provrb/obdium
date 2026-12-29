//! Readings only one maker's cars have: which ones a car has, what to send,
//! and how to work out the reply.
//!
//! The definitions are OBDb's (see `data/import_maker_readings.py`). Only
//! requests listed there are ever sent, and the list holds nothing but
//! services 21 and 22, which read. The window and shared Spaces name a
//! reading by id, and an id that isn't in this car's list does nothing.

use serde::Serialize;
use sqlite::{ConnectionThreadSafe, OpenFlags, State};
use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;

use crate::blocks::{self, Field};
use crate::common::{self, Candidate, Filling};
use crate::honda;
use crate::idents::{self, Text};
use crate::polling::{Pace, Place, Wanted};
use crate::scalar::{Scalar, Unit, UnitPreferences};
use crate::sources::{Demand, BOOST_CARD, SOURCES};
use crate::space::readings;

const DB_PATH: &str = "./data/maker-readings.sqlite";
const FIRST_YEAR: i32 = 1996;
const LAST_YEAR: i32 = 2027;
/// Bit 0 is 1996.
const EVERY_YEAR: i64 = (1 << (LAST_YEAR - FIRST_YEAR + 1)) - 1;
pub const REQUEST: &str = "maker-request.";

/// What is sent, and the CAN ids it goes to and comes back from: three hex
/// digits for 11 bit ids, eight for 29 bit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub to: String,
    pub from: String,
    /// For makers that put a second address in the data. Empty for the rest.
    pub extended: String,
    /// Who the reply is addressed to. Empty for the usual F1.
    pub tester: String,
    pub code: String,
}

impl Request {
    /// To a computer whose 29 bit address has these two digits in it, as ISO 15765-2 has
    /// them.
    pub fn wide(address: &str, code: &str) -> Self {
        Request {
            to: format!("18DA{address}F1"),
            from: format!("18DAF1{address}"),
            extended: String::new(),
            tester: String::new(),
            code: code.into(),
        }
    }

    /// What tells it from every other request: "7E0 221940".
    pub fn key(&self) -> String {
        // All of these are sent to the same id.
        if let Some(computer) = self.tp20() {
            return format!("{}-{computer} {}", self.to, self.code);
        }
        let second = if self.extended.is_empty() { "" } else { "-" };
        format!("{}{second}{} {}", self.to, self.extended, self.code)
    }
}

/// How sure it is that a car has this and that it is worked out right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Confidence {
    Confirmed,
    OtherYears,
    OtherModel,
    RelatedMake,
    Unconfirmed,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub id: String,
    /// Unique in this car's list. Graphs and cards go by name.
    pub name: String,
    pub system: String,
    pub unit: String,
    pub decimals: usize,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub states: Option<BTreeMap<i64, String>>,
    pub confidence: Confidence,
    /// How a technician knows it: "7E0 22 1940".
    pub technical: String,
    /// Index into `CarReadings::requests`
    pub request: usize,
    #[serde(skip)]
    bits: Bits,
    /// One of the values of a block, which say themselves what unit they are
    /// in (`blocks.rs`).
    #[serde(skip)]
    pub in_block: bool,
    /// A text in place of a number: who the computer is, or its faults
    /// (`idents.rs`).
    #[serde(skip)]
    pub text: Option<Text>,
    /// Asked of computers a car may well not have, so the window only hears of it once
    /// it's answered.
    #[serde(skip)]
    pub hidden: bool,
    /// Another model's, from a computer this car has too (`find`).
    #[serde(skip)]
    pub borrowed: bool,
}

#[derive(Clone, Debug, Default)]
struct Bits {
    first: usize,
    length: usize,
    little: bool,
    signed: bool,
    mul: f64,
    div: f64,
    plus: f64,
    null_low: Option<f64>,
    null_high: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CarReadings {
    pub make: String,
    /// Empty when only the make is known: then it is everything that make has.
    pub model: String,
    pub year: Option<i32>,
    #[serde(skip)]
    pub requests: Vec<Request>,
    /// For each request, how many of the make's models are known to answer it in this
    /// model year
    #[serde(skip)]
    known: Vec<i64>,
    /// Those in blocks come last. The window isn't told about them until the car has
    /// answered: there are thousands.
    #[serde(serialize_with = "listed")]
    pub readings: Vec<Reading>,
    /// Honda and Acura readings surfaced only once the car answers them: the window keeps
    /// them aside, like the blocks it rebuilds itself, so a car's list isn't flooded.
    #[serde(rename = "hidden")]
    pub hidden: Vec<Reading>,
    /// Which of them can fill the readings every car shares, best first
    /// (`common.rs`). The window gets their places in `readings`.
    #[serde(serialize_with = "places")]
    pub common: BTreeMap<&'static str, Vec<Candidate>>,
}

fn places<S: serde::Serializer>(
    common: &BTreeMap<&'static str, Vec<Candidate>>,
    to: S,
) -> Result<S::Ok, S::Error> {
    to.collect_map(common.iter().map(|(id, found)| {
        (id, found.iter().map(|one| one.reading).collect::<Vec<_>>())
    }))
}

fn listed<S: serde::Serializer>(readings: &[Reading], to: S) -> Result<S::Ok, S::Error> {
    to.collect_seq(readings.iter().filter(|reading| !reading.hidden))
}

#[derive(Clone, Debug, Serialize)]
pub struct Make {
    pub make: String,
    pub models: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Value {
    pub value: f32,
    pub unit: String,
    pub text: Option<String>,
}

impl Bits {
    /// The same rules as OBDb's own decoder, except that a reply too short to
    /// hold the value is no value.
    fn decode(&self, data: &[u8], range: Option<(f64, f64)>) -> Option<f64> {
        let end = self.first + self.length;
        if self.length == 0 || self.length > 32 || end > data.len() * 8 {
            return None;
        }
        let mut bytes = data.to_vec();
        if self.little && self.length > 8 {
            let start = self.first / 8;
            let stop = (start + self.length.div_ceil(8)).min(bytes.len());
            bytes[start..stop].reverse();
        }
        let mut raw = (self.first..end).fold(0i64, |raw, bit| {
            (raw << 1) | i64::from((bytes[bit / 8] >> (7 - bit % 8)) & 1)
        });
        if self.signed && (raw >> (self.length - 1)) & 1 == 1 {
            raw -= 1 << self.length;
        }
        let mut value = raw as f64 * self.mul / self.div + self.plus;
        if let Some((low, high)) = range {
            value = value.clamp(low, high);
        }
        let none = self.null_low.is_some_and(|null| value <= null + 1e-9)
            || self.null_high.is_some_and(|null| value >= null - 1e-9);
        (!none && value.is_finite()).then_some(value)
    }
}

impl Reading {
    pub fn number(&self, data: &[u8]) -> Option<f64> {
        let range = self.low.zip(self.high).filter(|_| self.states.is_none());
        self.bits.decode(data, range)
    }

    /// `data` is the reply without its service and identifier.
    pub fn decode(&self, data: &[u8], preferences: UnitPreferences) -> Option<Value> {
        if let Some(text) = self.text {
            return Some(Value { value: 0.0, unit: String::new(), text: Some(idents::decode(text, data)?) });
        }
        let (value, unit, decimals) = if self.in_block {
            match blocks::value(data, self.bits.first / 24)? {
                Field::Number(value, unit, decimals) => (value, unit, decimals),
                Field::Text(text) => return Some(Value { value: 0.0, unit: String::new(), text: Some(text) }),
            }
        } else {
            (self.number(data)?, self.unit.as_str(), self.decimals)
        };
        if let Some(states) = &self.states {
            // A state nobody has named yet means nothing to the reader.
            let text = states.get(&(value as i64))?.clone();
            return Some(Value { value: value as f32, unit: String::new(), text: Some(text) });
        }
        // Angles share a unit type with temperatures: leave them be.
        let known = Unit::from_str(unit).ok().filter(|unit| *unit != Unit::Degrees);
        let (value, shown) = match known {
            Some(unit) => {
                let scalar = Scalar::new(value as f32, unit, Some(preferences));
                (scalar.value as f64, scalar.unit.as_str().to_string())
            }
            None => (value, unit.to_string()),
        };
        // Whole units don't always stay whole when converted.
        let decimals = if shown == unit { decimals } else { decimals.max(1) };
        let scale = 10f64.powi(decimals as i32);
        Some(Value { value: ((value * scale).round() / scale) as f32, unit: shown, text: None })
    }

    fn pace(&self) -> Pace {
        if self.text.is_some() {
            return Pace::Rare;
        }
        let name = self.name.to_lowercase();
        // The sensors themselves only report every minute or so.
        if name.contains("tire") && name.contains("pressure") {
            return Pace::Rare;
        }
        match self.unit.as_str() {
            "°C" | "°F" | "%" => Pace::Slow,
            "km" | "mi" | "days" | "months" | "h" => Pace::Rare,
            _ => Pace::Normal,
        }
    }
}

fn open() -> sqlite::Result<ConnectionThreadSafe> {
    let mut db =
        sqlite::Connection::open_thread_safe_with_flags(DB_PATH, OpenFlags::new().with_read_only())?;
    db.set_busy_timeout(1000)?;
    Ok(db)
}

/// Lower case letters and digits, in words. "Citroën C4" is `citroen`, `c4`.
fn words(text: &str) -> Vec<String> {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'š' => 's',
            'ë' | 'é' | 'è' => 'e',
            'ö' => 'o',
            'ü' => 'u',
            c => c,
        })
        .collect();
    plain
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// Whether the VIN database's make is this one. One entry here can stand for
/// two makes, like "Vauxhall / Opel".
fn same_make(listed: &str, make: &str) -> bool {
    let make = words(make).concat();
    words(listed).concat() == make || listed.split('/').any(|one| words(one).concat() == make)
}

/// How well a listed model fits the car's, if at all. Higher is better.
fn fit(listed: &str, model: &str) -> Option<usize> {
    let (listed, model) = (words(listed), words(model));
    if listed.is_empty() {
        return None;
    }
    if listed.concat() == model.concat() {
        return Some(usize::MAX);
    }
    // "Golf" fits "Golf GTI". "Golf GTI" doesn't fit "Golf".
    if model.starts_with(&listed) {
        return Some(listed.concat().len());
    }
    // BMW: "328i" is a 3 Series.
    let digit = model.first()?.chars().next().filter(char::is_ascii_digit)?;
    (model[0].len() >= 3 && listed == [digit.to_string(), "series".into()]).then_some(1)
}

pub fn cars() -> sqlite::Result<Vec<Make>> {
    let db = open()?;
    let mut makes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rows = db.prepare("SELECT make, model FROM car ORDER BY model COLLATE NOCASE")?;
    while let State::Row = rows.next()? {
        let models = makes.entry(rows.read("make")?).or_default();
        let model: String = rows.read("model")?;
        if !model.is_empty() {
            models.push(model);
        }
    }
    let mut makes: Vec<Make> =
        makes.into_iter().map(|(make, models)| Make { make, models }).collect();
    makes.sort_by_key(|entry| words(&entry.make));
    Ok(makes)
}

/// Which of two ways to work out the same bits to keep, where a car sends
/// them one way in some model years and another way in others. Less is
/// better: the car's own, then one meant for its model year, the surest, the
/// nearest in years. With no year, the newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Choice {
    borrowed: bool,
    other_year: bool,
    newest: std::cmp::Reverse<u32>,
    confidence: Confidence,
    distance: u32,
}

impl Choice {
    fn new(borrowed: bool, confidence: Confidence, fits: i64, year_bit: Option<i64>) -> Self {
        let years = (0..=(LAST_YEAR - FIRST_YEAR) as u32).filter(|bit| fits >> bit & 1 == 1);
        let (other_year, newest, distance) = match year_bit {
            Some(bit) => {
                let year = bit.trailing_zeros();
                (fits & bit == 0, 0, years.map(|one| one.abs_diff(year)).min().unwrap_or(u32::MAX))
            }
            None => (false, years.max().unwrap_or(0), 0),
        };
        Choice { borrowed, other_year, newest: std::cmp::Reverse(newest), confidence, distance }
    }
}

/// The readings listed for a car. None if its make isn't there at all.
pub fn find(make: &str, model: &str, year: Option<i32>) -> sqlite::Result<Option<CarReadings>> {
    let db = open()?;
    let mut best: Option<(Option<usize>, i64, String, String)> = None;
    let mut rows = db.prepare("SELECT id, make, model FROM car")?;
    while let State::Row = rows.next()? {
        let (listed_make, listed): (String, String) = (rows.read("make")?, rows.read("model")?);
        let fits = fit(&listed, model);
        if !same_make(&listed_make, make) || (fits.is_none() && !listed.is_empty()) {
            continue;
        }
        if best.as_ref().is_none_or(|(found, ..)| fits > *found) {
            best = Some((fits, rows.read("id")?, listed_make, listed));
        }
    }
    let Some((_, car, make, model)) = best else {
        return Ok(None);
    };

    let year_bit = year
        .filter(|y| (FIRST_YEAR..=LAST_YEAR).contains(y))
        .map(|y| 1i64 << (y - FIRST_YEAR));
    let mut found = CarReadings { make, model, year, ..Default::default() };
    let mut requests: HashMap<i64, usize> = HashMap::new();
    // One reading per id, and the way of working it out that fits best.
    let mut ids: HashMap<String, (usize, Choice)> = HashMap::new();
    let mut signals: HashMap<i64, usize> = HashMap::new();
    // For a model that isn't listed, also what the make's other models have in that
    // year. For one that is, what they get from the computers this one has too, besides
    // the engine and gearbox: a dashboard or climate computer is often the same part
    // across models. They come last, so the model's own reading wins where both have
    // one.
    let mut rows = db.prepare(
        "SELECT r.id AS rid, s.id AS sid, r.to_id, r.from_id, r.extended, r.tester, r.code,
                s.name, s.system, s.first, s.length, s.little, s.signed, s.mul, s.div, s.plus,
                s.low, s.high, s.null_low, s.null_high, s.unit, s.decimals, s.states,
                CASE c.car WHEN ?1 THEN c.status ELSE 1 END AS status, c.years, c.fits,
                CASE WHEN c.car = ?1 OR ?4 = 0 THEN 0 ELSE 1 END AS borrowed
         FROM car_signal c JOIN signal s ON s.id = c.signal JOIN request r ON r.id = s.request
         WHERE c.car = ?1
            OR (c.status = 0 AND c.years & ?2 <> 0 AND c.car IN (SELECT id FROM car WHERE make = ?3))
            OR (?4 = 1 AND c.status = 0 AND c.car IN (SELECT id FROM car WHERE make = ?3)
                AND length(r.to_id) = 3 AND r.to_id NOT BETWEEN '7E0' AND '7E7'
                AND r.to_id IN (SELECT r2.to_id FROM car_signal c2 JOIN signal s2 ON s2.id = c2.signal
                                JOIN request r2 ON r2.id = s2.request WHERE c2.car = ?1))
         ORDER BY borrowed, s.system COLLATE NOCASE, s.name COLLATE NOCASE, s.id, status",
    )?;
    rows.bind((1, car))?;
    rows.bind((2, year_bit.filter(|_| found.model.is_empty()).unwrap_or(0)))?;
    rows.bind((3, found.make.as_str()))?;
    rows.bind((4, i64::from(!found.model.is_empty())))?;
    while let State::Row = rows.next()? {
        let request = Request {
            to: rows.read("to_id")?,
            from: rows.read("from_id")?,
            extended: rows.read("extended")?,
            tester: rows.read("tester")?,
            code: rows.read("code")?,
        };
        let bits = Bits {
            first: rows.read::<i64, _>("first")? as usize,
            length: rows.read::<i64, _>("length")? as usize,
            little: rows.read::<i64, _>("little")? != 0,
            signed: rows.read::<i64, _>("signed")? != 0,
            mul: rows.read("mul")?,
            div: rows.read("div")?,
            plus: rows.read("plus")?,
            null_low: rows.read("null_low")?,
            null_high: rows.read("null_high")?,
        };
        let years: i64 = rows.read("years")?;
        let fits = rows.read::<Option<i64>, _>("fits")?.unwrap_or(EVERY_YEAR);
        let confidence = match rows.read::<i64, _>("status")? {
            0 if year_bit.is_none_or(|bit| years & bit != 0) => Confidence::Confirmed,
            0 => Confidence::OtherYears,
            1 => Confidence::OtherModel,
            2 => Confidence::RelatedMake,
            _ => Confidence::Unconfirmed,
        };
        let (service, pid) = request.code.split_at(2);
        let second = match request.extended.as_str() {
            "" => String::new(),
            extended => format!("-{extended}"),
        };
        let id = format!(
            "mfr.{}-{}{second}.{}.{}-{}",
            request.to, request.from, request.code, bits.first, bits.length
        );
        let technical = format!("{}{second} {service} {pid}", request.to);
        let known = &mut found.requests;
        let index = *requests.entry(rows.read("rid")?).or_insert_with(|| {
            known.push(request);
            known.len() - 1
        });
        let borrowed = rows.read::<i64, _>("borrowed")? == 1;
        let choice = Choice::new(borrowed, confidence, fits, year_bit);
        let place = match ids.get(&id) {
            Some(&(place, kept)) if choice < kept => place,
            Some(_) => continue,
            None => found.readings.len(),
        };
        ids.insert(id.clone(), (place, choice));
        if place < found.readings.len() {
            signals.retain(|_, reading| *reading != place);
        }
        signals.insert(rows.read("sid")?, place);
        let reading = Reading {
            id,
            name: rows.read("name")?,
            system: rows.read("system")?,
            unit: rows.read("unit")?,
            decimals: rows.read::<i64, _>("decimals")? as usize,
            low: rows.read("low")?,
            high: rows.read("high")?,
            states: rows
                .read::<Option<String>, _>("states")?
                .and_then(|states| serde_json::from_str(&states).ok()),
            confidence,
            technical,
            request: index,
            bits,
            in_block: false,
            text: None,
            hidden: false,
            borrowed,
        };
        match found.readings.get_mut(place) {
            Some(kept) => *kept = reading,
            None => found.readings.push(reading),
        }
    }
    let copies = if honda::makes(&found.make) { found.add_honda(&db) } else { Vec::new() };
    found.add_identities();
    if blocks::may_have(&found.make, year) {
        found.add_blocks();
    }
    found.known = vec![0; found.requests.len()];
    let mut rows = db.prepare(
        "SELECT s.request AS rid, COUNT(DISTINCT c.car) AS cars
         FROM car_signal c JOIN signal s ON s.id = c.signal JOIN car ON car.id = c.car
         WHERE car.make = ? AND car.model <> '' AND c.status = 0 AND c.years & ? <> 0
         GROUP BY s.request",
    )?;
    rows.bind((1, found.make.as_str()))?;
    rows.bind((2, year_bit.unwrap_or(0)))?;
    while let State::Row = rows.next()? {
        if let Some(&index) = requests.get(&rows.read("rid")?) {
            found.known[index] = rows.read("cars")?;
        }
    }
    let mut ranked: BTreeMap<&'static str, Vec<(i64, Candidate)>> = BTreeMap::new();
    let mut rows = db.prepare("SELECT signal, id, rank, states FROM common")?;
    while let State::Row = rows.next()? {
        let Some(&reading) = signals.get(&rows.read("signal")?) else { continue };
        let Some(common) = common::find(&rows.read::<String, _>("id")?) else { continue };
        // Not sure enough to go by a plain name.
        if found.readings[reading].confidence == Confidence::Unconfirmed {
            continue;
        }
        let states = rows
            .read::<Option<String>, _>("states")?
            .and_then(|states| serde_json::from_str(&states).ok());
        let rank = rows.read("rank")?;
        let list = ranked.entry(common.id).or_default();
        for (_, copy) in copies.iter().filter(|(original, _)| *original == reading) {
            list.push((rank, Candidate { reading: *copy, states: states.clone() }));
        }
        list.push((rank, Candidate { reading, states }));
    }
    for (id, mut list) in ranked {
        list.sort_by_key(|(rank, one)| {
            let reading = &found.readings[one.reading];
            // Rank 2 is a last resort, however sure it is that the car has it.
            (*rank == 2, reading.confidence, *rank, -found.known[reading.request], one.reading)
        });
        found.common.insert(id, list.into_iter().map(|(_, one)| one).collect());
    }
    found.name_apart();
    found.hidden = found
        .readings
        .iter()
        .filter(|reading| reading.hidden && !reading.in_block && reading.technical.starts_with("18DA"))
        .cloned()
        .collect();
    Ok(Some(found))
}

/// What a KWP 2000 computer says about itself (`5A 9B`, after those two).
const KWP_WHO: [(&str, &str, Text); 3] = [
    ("Part number", "Identification", Text::Part { first: 0, length: 12 }),
    ("Software version", "Identification", Text::Letters { first: 12, length: 4 }),
    ("Component", "Identification", Text::Letters { first: 26, length: 0 }),
];
const UDS_PART: [(&str, &str, Text); 1] = [("Part number", "Identification", Text::Part { first: 0, length: 0 })];
const UDS_VERSION: [(&str, &str, Text); 1] = [("Software version", "Identification", Text::Letters { first: 0, length: 0 })];
const UDS_NAME: [(&str, &str, Text); 1] = [("Component", "Identification", Text::Letters { first: 0, length: 0 })];
const HONDA_PART: [(&str, &str, Text); 1] = [("Part number", "Identification", Text::Letters { first: 0, length: 0 })];
const HONDA_FAULTS: [(&str, &str, Text); 1] = [("Stored faults", "Faults", Text::HondaFaults)];
const FAULTS: [(&str, &str, Text); 2] = [("Stored faults", "Faults", Text::KwpFaults), ("Stored faults", "Faults", Text::UdsFaults)];

/// "F187" as "F1 87".
fn spaced(hex: &str) -> String {
    hex.as_bytes().chunks(2).map(|pair| String::from_utf8_lossy(pair).into_owned()).collect::<Vec<_>>().join(" ")
}

impl CarReadings {
    pub fn is_gm(&self) -> bool {
        const GM: [&str; 6] = ["Buick", "Cadillac", "Chevrolet", "GMC", "Holden", "Vauxhall / Opel"];
        GM.contains(&self.make.as_str())
    }

    fn add_blocks(&mut self) {
        for (computer, name) in blocks::COMPUTERS {
            for block in (1..=blocks::LAST).filter(|&block| !blocks::identifies(computer, block)) {
                let request = blocks::request(computer, block);
                for place in 0..blocks::VALUES {
                    let bits = Bits { first: place * 24, length: 24, mul: 1.0, div: 1.0, ..Default::default() };
                    self.readings.push(Reading {
                        id: format!("mfr.{}-{}.{}.{}-24", request.to, request.from, request.code, bits.first),
                        name: format!("{name} block {block}, value {}", place + 1),
                        system: format!("{name} blocks"),
                        unit: String::new(),
                        decimals: 0,
                        low: None,
                        high: None,
                        states: None,
                        confidence: Confidence::Confirmed,
                        technical: format!("{computer} 21 {block:02X}"),
                        request: self.requests.len(),
                        bits,
                        in_block: true,
                        text: None,
                        hidden: true,
                        borrowed: false,
                    });
                }
                self.requests.push(request);
            }
            self.add_texts(&blocks::ask(computer, idents::KWP_WHO), computer, true, &KWP_WHO);
            self.add_texts(&blocks::ask(computer, idents::KWP_FAULTS), computer, true, &FAULTS[..1]);
        }
    }

    /// Honda's and Acura's own live-data readings, decoded from the maker's diagnostic
    /// tables (`data/import_honda.py`). A car may well not have a given computer, so they
    /// stay hidden until it answers. Engine ones go at the first engine address; the copy
    /// loop below puts them at the others.
    fn load_honda(&mut self, db: &ConnectionThreadSafe) -> sqlite::Result<()> {
        let mut request_of: HashMap<i64, Request> = HashMap::new();
        let mut reqs = db.prepare("SELECT id, to_id, from_id, code FROM honda_request")?;
        while let State::Row = reqs.next()? {
            request_of.insert(
                reqs.read("id")?,
                Request {
                    to: reqs.read("to_id")?,
                    from: reqs.read("from_id")?,
                    extended: String::new(),
                    tester: String::new(),
                    code: reqs.read("code")?,
                },
            );
        }
        let mut rows = db.prepare(
            "SELECT request, name, system, first, length, mul, div, plus, unit, decimals, states
             FROM honda_signal ORDER BY request, first",
        )?;
        while let State::Row = rows.next()? {
            let Some(request) = request_of.get(&rows.read::<i64, _>("request")?) else { continue };
            let bits = Bits {
                first: rows.read::<i64, _>("first")? as usize,
                length: rows.read::<i64, _>("length")? as usize,
                little: false,
                signed: false,
                mul: rows.read("mul")?,
                div: rows.read("div")?,
                plus: rows.read("plus")?,
                null_low: None,
                null_high: None,
            };
            let id = format!(
                "mfr.{}-{}.{}.{}-{}",
                request.to, request.from, request.code, bits.first, bits.length
            );
            if self.readings.iter().any(|known| known.id == id) {
                continue;
            }
            let index = self.requests.iter().position(|known| known == request).unwrap_or_else(|| {
                self.requests.push(request.clone());
                self.requests.len() - 1
            });
            let (service, pid) = request.code.split_at(2);
            self.readings.push(Reading {
                technical: format!("{} {service} {pid}", request.to),
                id,
                name: rows.read("name")?,
                system: rows.read("system")?,
                unit: rows.read("unit")?,
                decimals: rows.read::<i64, _>("decimals")? as usize,
                low: None,
                high: None,
                states: rows.read::<Option<String>, _>("states")?.and_then(|s| serde_json::from_str(&s).ok()),
                confidence: Confidence::OtherModel,
                request: index,
                bits,
                in_block: false,
                text: None,
                hidden: true,
                borrowed: false,
            });
        }
        Ok(())
    }

    /// What each engine address is known to answer, at the others too: which one this car
    /// has isn't known until it answers. And every computer's part number and faults.
    /// Gives the readings copied, and where each copy is.
    fn add_honda(&mut self, db: &ConnectionThreadSafe) -> Vec<(usize, usize)> {
        let _ = self.load_honda(db);
        let mut copies = Vec::new();
        for original in 0..self.readings.len() {
            let request = self.requests[self.readings[original].request].clone();
            let Some(at) = honda::engine(&request) else { continue };
            for address in honda::ENGINES.into_iter().filter(|address| *address != at) {
                let there = Request::wide(address, &request.code);
                let mut reading = self.readings[original].clone();
                reading.id = format!(
                    "mfr.{}-{}.{}.{}-{}",
                    there.to, there.from, there.code, reading.bits.first, reading.bits.length
                );
                if self.readings.iter().any(|known| known.id == reading.id) {
                    continue;
                }
                let (service, pid) = there.code.split_at(2);
                reading.technical = format!("{} {service} {pid}", there.to);
                reading.confidence = reading.confidence.max(Confidence::OtherModel);
                reading.borrowed = true;
                reading.request = self.requests.iter().position(|known| *known == there).unwrap_or_else(|| {
                    self.requests.push(there);
                    self.requests.len() - 1
                });
                copies.push((original, self.readings.len()));
                self.readings.push(reading);
            }
        }
        for address in honda::computers() {
            let part = Request::wide(address, idents::HONDA_PART);
            self.add_texts(&part, &part.to, false, &HONDA_PART);
            let faults = Request::wide(address, idents::HONDA_FAULTS);
            self.add_texts(&faults, &faults.to, false, &HONDA_FAULTS);
        }
        copies
    }

    fn add_identities(&mut self) {
        let mut computers: Vec<Request> = Vec::new();
        for request in &self.requests {
            let uds = request.code.starts_with("22") && request.to.len() == 3 && request.to.starts_with('7') && request.to != "7DF";
            if uds && !computers.iter().any(|known| known.to == request.to && known.extended == request.extended) {
                computers.push(Request { code: String::new(), ..request.clone() });
            }
        }
        for computer in computers {
            let address = computer.to.clone();
            for (code, texts) in [(idents::UDS_PART, &UDS_PART[..]), (idents::UDS_VERSION, &UDS_VERSION[..]), (idents::UDS_NAME, &UDS_NAME[..]), (idents::UDS_FAULTS, &FAULTS[1..])] {
                self.add_texts(&Request { code: code.into(), ..computer.clone() }, &address, false, texts);
            }
        }
    }

    fn add_texts(&mut self, request: &Request, computer: &str, hidden: bool, texts: &[(&str, &str, Text)]) {
        let (service, rest) = request.code.split_at(2);
        for (name, system, text) in texts {
            let first = match text {
                Text::Letters { first, .. } | Text::Part { first, .. } => *first,
                Text::KwpFaults | Text::UdsFaults | Text::HondaFaults => 0,
            };
            self.readings.push(Reading {
                id: format!("mfr.{}-{}.{}.{}-0", request.to, request.from, request.code, first * 8),
                name: (*name).into(),
                system: (*system).into(),
                unit: String::new(),
                decimals: 0,
                low: None,
                high: None,
                states: None,
                confidence: Confidence::Confirmed,
                technical: format!("{computer} {service} {}", spaced(rest)),
                request: self.requests.len(),
                bits: Bits::default(),
                in_block: false,
                text: Some(*text),
                hidden,
                borrowed: false,
            });
        }
        self.requests.push(request.clone());
    }

    /// Adds the request to names that another reading also has.
    fn name_apart(&mut self) {
        let mut seen: HashMap<String, usize> = SOURCES
            .iter()
            .flat_map(|source| source.cards)
            .chain([&BOOST_CARD])
            .copied()
            .chain(readings::all().iter().map(|reading| reading.name.as_str()))
            .map(|name| (name.to_lowercase(), 1))
            .collect();
        for reading in &self.readings {
            *seen.entry(reading.name.to_lowercase()).or_default() += 1;
        }
        let mut taken: HashMap<String, usize> = HashMap::new();
        for reading in &mut self.readings {
            if seen[&reading.name.to_lowercase()] > 1 {
                reading.name = format!("{} ({})", reading.name, reading.technical);
            }
            let count = taken.entry(reading.name.to_lowercase()).or_default();
            *count += 1;
            if *count > 1 {
                reading.name = format!("{} #{count}", reading.name);
            }
        }
    }

    /// The requests that fill what is on screen. One reply can fill several
    /// readings, so it is the request that is asked for, once.
    pub fn plan(&self, demand: &Demand, common: &[Filling]) -> Vec<Wanted> {
        let mut wanted: BTreeMap<usize, (Pace, Place)> = BTreeMap::new();
        let mut want = |request, pace, place: Place| {
            let entry = wanted.entry(request).or_insert((pace, place));
            entry.1 = place.max(entry.1);
            if pace == Pace::Normal {
                entry.0 = pace;
            }
        };
        for filling in common {
            let pace = common::find(filling.id).map_or(Pace::Normal, |common| common.pace);
            want(self.readings[filling.candidate.reading].request, pace, filling.place);
        }
        for reading in &self.readings {
            let listed = demand.maker.contains(&reading.id);
            let Some(place) = demand.place(&reading.id, listed) else {
                continue;
            };
            want(reading.request, reading.pace(), place);
        }
        wanted
            .into_iter()
            .map(|(request, (pace, place))| Wanted {
                id: format!("{REQUEST}{request}"),
                pace,
                place,
            })
            .collect()
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        let index = id.strip_prefix(REQUEST)?.parse().ok()?;
        (index < self.requests.len()).then_some(index)
    }

    pub fn filled_by(&self, request: usize) -> impl Iterator<Item = &Reading> {
        self.readings.iter().filter(move |reading| reading.request == request)
    }

    /// Requests in the order to try them, and how many of them come first because they
    /// can fill a reading every car shares. The surest go first, and one computer at a
    /// time, since changing computer costs several commands.
    pub fn to_try(&self) -> (Vec<usize>, usize) {
        let mut main = vec![false; self.requests.len()];
        for one in self.common.values().flatten() {
            main[self.readings[one.reading].request] = true;
        }
        let mut surest = vec![Confidence::Unconfirmed; self.requests.len()];
        for reading in &self.readings {
            surest[reading.request] = surest[reading.request].min(reading.confidence);
        }
        let mut order: Vec<usize> = (0..self.requests.len()).collect();
        order.sort_by(|&a, &b| {
            let key = |i: usize| {
                let r = &self.requests[i];
                let round = if self.known[i] > 0 { Confidence::Confirmed } else { surest[i] };
                let computer = (r.to.len(), &r.to, &r.extended);
                // Blocks are many, and few people need them.
                (!main[i], r.tp20().is_some(), round, computer, &r.from, surest[i], -self.known[i], &r.code)
            };
            key(a).cmp(&key(b))
        });
        (order, main.iter().filter(|main| **main).count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::source_id::SourceId;
    use std::collections::HashSet;

    fn bits(first: usize, length: usize) -> Bits {
        Bits { first, length, mul: 1.0, div: 1.0, ..Default::default() }
    }

    #[test]
    fn knows_gm() {
        let gm = |make| find(make, "", None).unwrap().unwrap().is_gm();
        for make in ["CHEVROLET", "GMC", "Opel", "Vauxhall", "Buick", "Cadillac", "Holden"] {
            assert!(gm(make), "{make}");
        }
        assert!(!gm("Toyota") && !gm("BMW"));
        assert!(find("", "", None).unwrap().is_none());
    }

    #[test]
    fn reads_bits_the_way_obdb_does() {
        let data = [0x12, 0x34, 0xFF, 0x9C];
        assert_eq!(bits(0, 16).decode(&data, None), Some(0x1234 as f64));
        assert_eq!(bits(4, 8).decode(&data, None), Some(0x23 as f64));
        assert_eq!(bits(3, 1).decode(&data, None), Some(1.0));
        let little = Bits { little: true, ..bits(0, 16) };
        assert_eq!(little.decode(&data, None), Some(0x3412 as f64));
        let signed = Bits { signed: true, div: 10.0, plus: 1.0, ..bits(16, 16) };
        assert_eq!(signed.decode(&data, None), Some(-9.0));
        let long = Bits { signed: true, ..bits(0, 32) };
        assert_eq!(long.decode(&[0xFF; 4], None), Some(-1.0));
    }

    #[test]
    fn what_the_car_marks_as_nothing_is_nothing() {
        let sensor =
            Bits { plus: -40.0, null_low: Some(-40.0), null_high: Some(215.0), ..bits(0, 8) };
        assert_eq!(sensor.decode(&[0x00], None), None);
        assert_eq!(sensor.decode(&[0xFF], None), None);
        assert_eq!(sensor.decode(&[0x50], None), Some(40.0));
        assert_eq!(bits(0, 16).decode(&[0x12], None), None);
        assert_eq!(bits(0, 8).decode(&[], None), None);
    }

    #[test]
    fn finds_a_car_by_what_its_vin_says() {
        let name = |make, model| {
            find(make, model, Some(2019)).unwrap().map(|car| (car.make, car.model))
        };
        let is = |make: &str, model: &str| Some((make.to_string(), model.to_string()));
        assert_eq!(name("TOYOTA", "Camry"), is("Toyota", "Camry"));
        assert_eq!(name("VOLKSWAGEN", "Golf GTI"), is("Volkswagen", "Golf"));
        assert_eq!(name("FORD", "F-150"), is("Ford", "F-150"));
        // A model it doesn't have still gets what the make has.
        assert_eq!(name("TOYOTA", "Not A Car"), is("Toyota", ""));
        assert_eq!(name("NOBODY", "Camry"), None);
        assert_eq!(fit("3 Series", "328i"), Some(1));
        assert_eq!(fit("Golf GTI", "Golf"), None);
    }

    #[test]
    fn every_id_is_one_a_space_may_name_and_every_request_only_reads() {
        let mut checked = 0;
        let makes = cars().unwrap();
        let lists = makes.iter().flat_map(|make| {
            let model = make.models.first().map_or("", |model| model);
            [(&make.make, model, None), (&make.make, "Not A Car", Some(2013))]
        });
        // A make can have no list for a model that isn't listed.
        for car in lists.filter_map(|(make, model, year)| find(make, model, year).unwrap()) {
            let mut ids = HashSet::new();
            let mut names = HashSet::new();
            for reading in &car.readings {
                let parsed = SourceId::parse(&reading.id).map(|id| id.to_string());
                assert_eq!(parsed.as_ref(), Ok(&reading.id));
                assert!(ids.insert(&reading.id), "{} twice", reading.id);
                assert!(names.insert(reading.name.to_lowercase()), "{} twice", reading.name);
                checked += 1;
            }
            for r in &car.requests {
                let text = [idents::KWP_WHO, idents::KWP_FAULTS, idents::UDS_FAULTS, idents::HONDA_FAULTS].contains(&r.code.as_str());
                assert!(text || r.code.starts_with("21") || r.code.starts_with("22"), "{r:?}");
                assert!(r.code.len() <= 8 && r.code.bytes().all(|b| b.is_ascii_hexdigit()));
                // Never the VIN
                assert!(!["1A90", "1A88", "1A80", "22F190", "0902"].contains(&r.code.as_str()), "{r:?}");
                // Nor the engine's blocks that hold it, and nothing for TP 2.0
                // that it would refuse
                assert!(!(r.from == "201" && ["2150", "2151", "2152"].contains(&r.code.as_str())), "{r:?}");
                assert!(r.to != crate::tp20::OPEN || r.tp20().is_some(), "{r:?}");
            }
        }
        assert!(checked > 5000, "{checked}");
    }

    #[test]
    fn one_reply_is_asked_for_once() {
        let car = find("Toyota", "Camry", Some(2019)).unwrap().unwrap();
        let index = (0..car.requests.len()).find(|&i| car.filled_by(i).count() > 1).unwrap();
        let sources: Vec<String> = car.filled_by(index).map(|r| r.id.clone()).collect();
        let plan = car.plan(&Demand { all: false, sources, ..Default::default() }, &[]);
        assert_eq!(plan.len(), 1);
        assert_eq!(car.index_of(&plan[0].id), Some(index));
        assert!(car.plan(&Demand { all: true, ..Default::default() }, &[]).is_empty());
    }

    #[test]
    fn an_encores_values_make_sense() {
        let car = find("Buick", "Encore", Some(2018)).unwrap().unwrap();
        let metric = UnitPreferences::default();
        let value = |technical: &str, data: &[u8]| {
            let reading = car.readings.iter().find(|r| r.technical == technical).unwrap();
            reading.decode(data, metric).map(|value| value.value)
        };
        let word = |technical: &str, data: &[u8]| {
            let reading = car.readings.iter().find(|r| r.technical == technical).unwrap();
            reading.decode(data, metric).and_then(|value| value.text).unwrap_or_default()
        };
        assert_eq!(word("7E2 22 199A", &[0x01]), "1st, or not driving");
        assert_eq!(word("7E2 22 199A", &[0x06]), "6th");
        assert_eq!(word("7E0 22 3201", &[0x00]), "No forward gear");
        assert_eq!(word("7E0 22 1124", &[0x51]), "Released");
        assert_eq!(word("7E0 22 1124", &[0xDD]), "Pressed");
        assert_eq!(word("7E0 22 1124", &[0xFD]), "Pressed");
        assert_eq!(word("7E2 22 1124", &[0x08]), "Pressed");
        assert_eq!(word("7E2 22 1124", &[0x00]), "Released");
        assert_eq!(word("7E0 22 207E", &[0x02]), "On");
        assert_eq!(word("7E0 22 2020", &[0x00]), "Off");
        let unexplained = car.readings.iter().find(|r| r.technical == "7E0 22 135F").unwrap();
        assert!(unexplained.name.contains("meaning unknown"), "{}", unexplained.name);
        // Idling in park at 700 rpm
        assert_eq!(value("7E2 22 1941", &[0x14, 0x62]), Some(652.3));
        assert_eq!(value("7E2 22 1942", &[0x3A, 0xF3]), Some(1886.4));
        // Fourth, fifth and sixth gear, then nothing
        assert_eq!(value("7E2 22 19A1", &[0x5C]), Some(1.44));
        assert_eq!(value("7E2 22 19A1", &[0x40]), Some(1.0));
        assert_eq!(value("7E2 22 19A1", &[0x2F]), Some(0.73));
        assert_eq!(value("7E2 22 19A1", &[0xFF]), None);
        assert_eq!(value("7E2 22 19A1", &[0x00]), None);
        assert_eq!(value("7E0 22 1145", &[0xD5]), Some(946.0));
        // It has no oil pressure sensor. Others send 24 with the engine off.
        assert_eq!(value("7E0 22 115C", &[0x00]), None);
        assert_eq!(value("7E0 22 115C", &[0x24]), Some(0.0));
        assert_eq!(value("7E0 22 2344", &[0x00]), None);
        assert_eq!(value("7E0 22 232C", &[0x98]), None);
        assert_eq!(value("7E0 22 232C", &[0x00]), None);
        assert_eq!(value("7E0 22 232C", &[0x3A]), Some(18.0));
    }

    #[test]
    fn a_gear_is_named_by_what_was_sent() {
        let word = |make, model, technical: &str, sent: u8| {
            let car = find(make, model, Some(2023)).unwrap().unwrap();
            let reading = car.readings.iter().find(|r| r.technical == technical).unwrap();
            reading.decode(&[sent], UnitPreferences::default()).and_then(|value| value.text).unwrap()
        };
        for (sent, name) in [(1, "Neutral"), (2, "Park"), (3, "Reverse"), (4, "Drive, 1st gear")] {
            assert_eq!(word("Chevrolet", "Equinox", "7E2 22 1B30", sent), name);
        }
        // OBDb's own words, for a car that has them
        assert_eq!(word("Cadillac", "CT4", "14DA18F1 22 1B30", 2), "Park");
        assert_eq!(word("Cadillac", "CT4", "14DA18F1 22 1B30", 4), "Drive, first gear");
    }

    /// Where a car sends the same bits one way up to some model year and
    /// another way after, each year gets its own, and with no year the newest.
    #[test]
    fn each_model_year_gets_its_own_way() {
        let reading = |make, model, year, id: &str| {
            let car = find(make, model, year).unwrap().unwrap();
            assert_eq!(car.readings.iter().filter(|r| r.id == id).count(), 1, "{id}");
            car.readings.into_iter().find(|r| r.id == id).unwrap()
        };
        let value = |make, model, year, id: &str, data: &[u8]| reading(make, model, year, id).number(data).unwrap();
        // Tenths of a km/h up to 2020, hundredths after
        let wheel = "mfr.713-77D.221800.0-16";
        assert_eq!(value("Volkswagen", "Golf", Some(2018), wheel, &[0x03, 0xE8]), 100.0);
        assert_eq!(value("Volkswagen", "Golf", Some(2022), wheel, &[0x03, 0xE8]), 10.0);
        assert_eq!(value("Volkswagen", "Golf", None, wheel, &[0x03, 0xE8]), 10.0);
        assert_eq!(reading("Volkswagen", "Golf", Some(2022), wheel).confidence, Confidence::Confirmed);
        // Signed halves, then unsigned halves less 50
        let outside = "mfr.746-7B0.222609.0-8";
        assert_eq!(value("Volkswagen", "Golf", Some(2018), outside, &[0xF6]), -5.0);
        assert_eq!(value("Volkswagen", "Golf", Some(2022), outside, &[0x6E]), 5.0);
        // Signed tenths of a °C, then tenths of a kelvin
        let ecm = "mfr.7E0-7E8.22028D.0-16";
        assert_eq!(value("Audi", "A3", Some(2016), ecm, &[0x01, 0x90]), 40.0);
        assert!((value("Audi", "A3", Some(2019), ecm, &[0x0C, 0x8B]) - 48.0).abs() < 1e-6);
        // The same byte is the coolant from 2012, and the air pressure before.
        for model in ["Camry", "RAV4"] {
            let byte = "mfr.7E0-7E8.2101.56-8";
            assert_eq!(reading("Toyota", model, Some(2014), byte).unit, "°C", "{model}");
            assert_eq!(reading("Toyota", model, Some(2009), byte).unit, "kPa", "{model}");
        }
    }

    /// Copying a reading to another engine address is only right while Honda lays them out
    /// the same.
    #[test]
    fn honda_engines_answer_alike_wherever_they_are() {
        let db = open().unwrap();
        let mut rows = db
            .prepare(
                "SELECT DISTINCT r.to_id, r.code, s.first, s.length, s.signed, s.little, s.mul / s.div AS scale, s.plus
                 FROM car_signal c JOIN signal s ON s.id = c.signal JOIN request r ON r.id = s.request
                 JOIN car ON car.id = c.car WHERE car.make IN ('Honda', 'Acura') AND c.status = 0",
            )
            .unwrap();
        let mut known = HashMap::new();
        let mut shared = HashSet::new();
        while let State::Row = rows.next().unwrap() {
            let to: String = rows.read("to_id").unwrap();
            if !honda::ENGINES.iter().any(|address| to == Request::wide(address, "").to) {
                continue;
            }
            let number = |column| rows.read::<i64, _>(column).unwrap();
            let place = (rows.read::<String, _>("code").unwrap(), number("first"), number("length"));
            let scale: f64 = rows.read("scale").unwrap();
            let rest = (rows.read::<f64, _>("plus").unwrap(), number("signed"), number("little"));
            if let Some((other, others)) = known.insert(place.clone(), (scale, rest)) {
                assert!((scale / other - 1.0f64).abs() < 0.01, "{place:?} {scale} {other}");
                assert_eq!(rest, others, "{place:?}");
                shared.insert(place);
            }
        }
        assert!(shared.len() > 20, "{}", shared.len());
    }

    #[test]
    fn an_accord_is_asked_wherever_its_engine_is() {
        let car = find("HONDA", "Accord", Some(2014)).unwrap().unwrap();
        let named = |technical: &str| car.readings.iter().filter(|r| r.technical == technical).collect::<Vec<_>>();
        for address in honda::ENGINES {
            let misfires = named(&format!("18DA{address}F1 22 2663"));
            assert!(misfires.len() >= 4, "{address}");
            assert!(!named(&format!("18DA{address}F1 22 2660")).is_empty(), "{address}");
        }
        // Its own stay as sure as they were.
        assert!(named("18DA10F1 22 2660").iter().any(|r| r.confidence == Confidence::Confirmed && !r.borrowed));
        assert!(named("18DA0EF1 22 2660").iter().all(|r| r.confidence == Confidence::OtherModel));
        for address in honda::computers() {
            assert_eq!(named(&format!("18DA{address}F1 19 02 2D")).len(), 1, "{address}");
            assert_eq!(named(&format!("18DA{address}F1 22 F1 81")).len(), 1, "{address}");
        }
        // A plain reading can be filled from any of them.
        let from: HashSet<&str> = car
            .common
            .values()
            .flatten()
            .filter_map(|one| honda::engine(&car.requests[car.readings[one.reading].request]))
            .collect();
        assert_eq!(from.len(), honda::ENGINES.len(), "{from:?}");
        for make in cars().unwrap().iter().filter(|make| honda::makes(&make.make)) {
            for model in &make.models {
                let car = find(&make.make, model, Some(2014)).unwrap().unwrap();
                let ids: HashSet<&str> = car.readings.iter().map(|r| r.id.as_str()).collect();
                let names: HashSet<String> = car.readings.iter().map(|r| r.name.to_lowercase()).collect();
                assert_eq!((ids.len(), names.len()), (car.readings.len(), car.readings.len()), "{model}");
            }
        }
        // Nobody else gets any of it.
        let other = find("Toyota", "Camry", Some(2014)).unwrap().unwrap();
        assert!(!other.requests.iter().any(|r| [idents::HONDA_PART, idents::HONDA_FAULTS].contains(&r.code.as_str())));
    }

    #[test]
    fn plain_readings_take_nothing_away() {
        for (make, model) in [("Buick", "Encore"), ("Volkswagen", "Golf"), ("Toyota", "Camry"), ("Honda", "Accord")] {
            let car = find(make, model, Some(2018)).unwrap().unwrap();
            let db = open().unwrap();
            let mut rows = db
                .prepare(
                    "SELECT COUNT(DISTINCT s.request || '.' || s.first || '-' || s.length) AS n
                     FROM car_signal c JOIN signal s ON s.id = c.signal JOIN car ON car.id = c.car
                     WHERE car.make = ? AND car.model = ?",
                )
                .unwrap();
            rows.bind((1, car.make.as_str())).unwrap();
            rows.bind((2, car.model.as_str())).unwrap();
            rows.next().unwrap();
            let plain = car.readings.iter().filter(|reading| reading.text.is_none() && !reading.borrowed && !reading.hidden).count();
            assert_eq!(plain as i64, rows.read::<i64, _>("n").unwrap(), "{make}");
            assert!(!car.common.is_empty(), "{make}");
        }
    }
}
