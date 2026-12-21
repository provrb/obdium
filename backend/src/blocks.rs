//! Blocks of values ("measuring blocks"), which the older computers of the
//! Volkswagen group have in place of readings with a request each. A block
//! holds up to eight values. Each comes as three bytes: which formula, and two
//! numbers for it. So what a value is worth is known, but not what it is of.
//!
//! The formulas are the ones collected at blafusel.de/obd/obd2_kw1281.html.
//! Those whose meaning is in doubt there are left out, and so are codes and
//! texts that would mean nothing to the reader.

use crate::maker::Request;
use crate::tp20::OPEN;

/// The computers asked for blocks, by the number every Volkswagen of these
/// years gives them. A car has some of them, and each speaks either this way
/// or the newer one, so the rest go quiet and the check stops asking them
/// after a few tries.
pub const COMPUTERS: [(&str, &str); 28] = [
    ("01", "Engine"),
    ("02", "Transmission"),
    ("03", "Brakes"),
    ("08", "Climate"),
    ("09", "Body electrics"),
    ("15", "Airbag"),
    ("16", "Steering wheel"),
    ("17", "Instruments"),
    ("19", "Gateway"),
    ("22", "All-wheel drive"),
    ("25", "Immobilizer"),
    ("36", "Driver's seat"),
    ("37", "Navigation"),
    ("42", "Driver's door"),
    ("44", "Steering"),
    ("46", "Comfort"),
    ("52", "Passenger's door"),
    ("53", "Parking brake"),
    ("55", "Headlight range"),
    ("56", "Radio"),
    ("5F", "Infotainment"),
    ("62", "Rear left door"),
    ("65", "Tyre pressure"),
    ("69", "Trailer"),
    ("6C", "Rear camera"),
    ("72", "Rear right door"),
    ("76", "Parking aid"),
    ("77", "Phone"),
];
/// Blocks are numbered from 1 in one byte.
pub const LAST: u8 = 255;
/// The engine's blocks 80 to 82 say who the car is, not how it runs: 81 is
/// the VIN. They are never asked for (`Request::tp20`).
const ENGINE_IDENTITY: std::ops::RangeInclusive<u8> = 80..=82;
pub const VALUES: usize = 8;
/// The model years in which these computers were built.
const YEARS: std::ops::RangeInclusive<i32> = 2003..=2015;

/// Whether a car may have computers with blocks that are reached over CAN.
pub fn may_have(make: &str, year: Option<i32>) -> bool {
    ["Volkswagen", "Audi", "SEAT", "Škoda"].contains(&make) && year.is_none_or(|year| YEARS.contains(&year))
}

pub fn request(computer: &str, block: u8) -> Request {
    ask(computer, &format!("21{block:02X}"))
}

/// Whether a block says who the car is, so is never asked for.
pub fn identifies(computer: &str, block: u8) -> bool {
    computer == "01" && ENGINE_IDENTITY.contains(&block)
}

/// Any other request to a computer of these, over VW TP 2.0.
pub fn ask(computer: &str, code: &str) -> Request {
    Request { to: OPEN.into(), from: format!("2{computer}"), extended: String::new(), tester: String::new(), code: code.into() }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// The number, its unit, and how many decimals it is worth
    Number(f64, &'static str, usize),
    Text(String),
}

/// Formulas whose value is a text that says its own length, in place of the
/// two numbers. The Golf's transmission has one in its first block.
const SIZED: [u8; 2] = [63, 95];

/// The value at `index` (from 0) in a block's data: the reply without 61 and
/// the block's number. Most values take three bytes, but a sized text can
/// take any number, and moves every value after it.
pub fn value(data: &[u8], index: usize) -> Option<Field> {
    let mut rest = data;
    for place in 0..=index {
        let (&formula, after) = rest.split_first()?;
        let (bytes, next) = if SIZED.contains(&formula) {
            let (&length, text) = after.split_first()?;
            let length = usize::from(length);
            (text.get(..length)?, text.get(length..)?)
        } else {
            (after.get(..2)?, after.get(2..)?)
        };
        if place == index {
            return if SIZED.contains(&formula) { text(bytes) } else { decode([formula, bytes[0], bytes[1]]) };
        }
        rest = next;
    }
    None
}

/// Printable text, trimmed. None if it's empty or isn't text.
fn text(bytes: &[u8]) -> Option<Field> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    let printable = text.chars().all(|c| c.is_ascii_graphic() || c == ' ');
    (printable && !text.is_empty()).then(|| Field::Text(text.into()))
}

/// What a value is. None if the place isn't used, or nobody is sure.
pub fn decode(value: [u8; 3]) -> Option<Field> {
    let [formula, first, second] = value;
    let (a, b) = (f64::from(first), f64::from(second));
    let both = a * 256.0 + b;
    // In these the first number is only a scale, and 0 means there is nothing.
    if first == 0 && matches!(formula, 1..=24 | 27 | 30 | 34 | 35 | 38 | 39 | 45..=47 | 49 | 51 | 52 | 55 | 65 | 66) {
        return None;
    }
    let (number, unit, decimals) = match formula {
        1 => (0.2 * a * b, "RPM", 0),
        2 => (0.002 * a * b, "%", 1),
        3 => (0.002 * a * b, "°", 1),
        // Before top dead centre is more, as in the standard reading.
        4 => ((127.0 - b) * 0.01 * a, "°", 1),
        5 => (0.1 * a * (b - 100.0), "°C", 1),
        6 | 21 => (0.001 * a * b, "V", 2),
        7 => (0.01 * a * b, "km/h", 0),
        9 => ((b - 127.0) * 0.02 * a, "°", 1),
        11 => (0.0001 * a * (b - 128.0) + 1.0, "", 3),
        12 => (0.001 * a * b, "Ω", 2),
        13 => ((b - 127.0) * 0.001 * a, "mm", 2),
        14 => (0.005 * a * b, "bar", 2),
        15 => (0.01 * a * b, "ms", 2),
        // It says mbar.
        18 => (0.004 * a * b, "kPa", 1),
        19 => (0.01 * a * b, "L", 1),
        20 => (a * (b - 128.0) / 128.0, "%", 1),
        22 => (0.001 * a * b, "ms", 2),
        23 => (b / 256.0 * a, "%", 1),
        24 => (0.001 * a * b, "A", 2),
        25 => (b * 1.421 + a / 182.0, "g/s", 1),
        26 => (b - a, "°C", 0),
        27 => ((128.0 - b) * 0.01 * a, "°", 1),
        28 => (b - a, "", 0),
        30 => (b / 12.0 * a, "°", 1),
        32 => (f64::from(second as i8), "", 0),
        33 => (if first == 0 { 100.0 * b } else { 100.0 * b / a }, "%", 1),
        34 => ((b - 128.0) * 0.01 * a, "kW", 1),
        35 => (0.01 * a * b, "L/h", 1),
        36 => (a * 2560.0 + b * 10.0, "km", 0),
        38 => ((b - 128.0) * 0.001 * a, "°", 2),
        39 => (b / 256.0 * a, "mg/stroke", 1),
        40 => (b * 0.1 + 25.5 * a - 400.0, "A", 1),
        41 => (b + a * 255.0, "Ah", 0),
        42 => (b * 0.1 + 25.5 * a - 400.0, "kW", 1),
        43 => (b * 0.1 + 25.5 * a, "V", 1),
        44 if first < 24 && second < 60 => return Some(Field::Text(format!("{first}:{second:02}"))),
        45 => (0.001 * a * b, "", 2),
        46 => ((a * b - 3200.0) * 0.0027, "°", 1),
        47 => ((b - 128.0) * a, "ms", 0),
        48 => (b + a * 255.0, "", 0),
        49 => (b / 4.0 * a * 0.1, "mg/stroke", 1),
        51 => ((b - 128.0) / 255.0 * a, "mg/stroke", 1),
        52 => (b * 0.02 * a - a, "Nm", 0),
        53 => ((b - 128.0) * 1.4222 + 0.006 * a, "g/s", 1),
        54 => (both, "", 0),
        55 => (a * b / 200.0, "s", 1),
        59 => (both / 32768.0, "", 3),
        60 => (both * 0.01, "s", 2),
        64 => (a + b, "Ω", 0),
        65 => (0.01 * a * (b - 127.0), "mm", 2),
        66 => (a * b / 511.12, "V", 2),
        68 => (both / 7.365, "°/s", 1),
        69 => (both * 0.3254, "bar", 1),
        70 => (both * 0.192, "m/s²", 1),
        _ => return None,
    };
    Some(Field::Number(number, unit, decimals))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_out_as_published() {
        for (value, number, unit) in [
            ([1, 200, 0], 0.0, "RPM"),
            ([1, 195, 20], 780.0, "RPM"),
            ([5, 10, 190], 90.0, "°C"),
            ([6, 70, 200], 14.0, "V"),
            // 900 mbar
            ([18, 250, 90], 90.0, "kPa"),
            ([33, 133, 133], 100.0, "%"),
            ([4, 75, 119], 6.0, "°"),
            ([32, 0, 254], -2.0, ""),
            ([54, 1, 2], 258.0, ""),
        ] {
            let Some(Field::Number(found, its, _)) = decode(value) else { panic!("{value:?}") };
            assert!((found - number).abs() < 1e-6 && its == unit, "{value:?}: {found} {its}");
        }
        assert_eq!(decode([44, 13, 5]), Some(Field::Text("13:05".into())));
    }

    #[test]
    fn places_without_a_value_stay_empty() {
        for value in [[37, 0, 0], [0, 0, 0], [5, 0, 0], [1, 0, 0], [16, 255, 3], [17, 65, 66], [44, 99, 99], [200, 1, 1]] {
            assert_eq!(decode(value), None, "{value:?}");
        }
        for formula in 0..=255 {
            for (a, b) in [(0, 0), (0, 255), (255, 0), (255, 255)] {
                if let Some(Field::Number(number, ..)) = decode([formula, a, b]) {
                    assert!(number.is_finite(), "{formula} {a} {b}");
                }
            }
        }
    }

    #[test]
    fn a_sized_text_does_not_move_the_values_after_it() {
        // A Golf's transmission, block 1: three speeds, two letters, then a
        // text of 13 characters
        let mut data = vec![1, 150, 23, 1, 150, 21, 1, 150, 0, 17, b'0', b' ', 95, 13];
        data.extend(b" 16151380 sec");
        data.extend([37, 0, 0, 37, 0, 0, 37, 0, 0]);
        let rpm = |index| match value(&data, index) {
            Some(Field::Number(number, "RPM", _)) => number.round(),
            other => panic!("{index}: {other:?}"),
        };
        assert_eq!([rpm(0), rpm(1)], [690.0, 630.0]);
        assert_eq!(value(&data, 3), None);
        assert_eq!(value(&data, 4), Some(Field::Text("16151380 sec".into())));
        assert_eq!(value(&data, 5), None);
        // Past the end, or a length longer than what came
        assert_eq!(value(&data, 8), None);
        assert_eq!(value(&[95, 20, b'a'], 0), None);
    }

    #[test]
    fn the_engine_blocks_with_the_vin_are_never_asked_for() {
        for block in 80..=82 {
            assert!(identifies("01", block));
            assert_eq!(request("01", block).tp20(), None, "{block}");
        }
        assert_eq!(request("01", 81).code, "2151");
        assert_eq!(request("01", 79).tp20(), Some("01"));
        assert_eq!(request("01", 83).tp20(), Some("01"));
        // Other computers' blocks of the same number are values.
        assert_eq!(request("02", 81).tp20(), Some("02"));
    }

    #[test]
    fn only_cars_of_the_group_from_those_years() {
        assert!(may_have("Volkswagen", Some(2013)) && may_have("Audi", None));
        assert!(!may_have("Volkswagen", Some(2021)) && !may_have("Buick", Some(2013)));
    }
}
