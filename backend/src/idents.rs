//! What a computer says about itself, and the faults it has stored: texts in
//! place of numbers. For the group's computers both ways they are spoken to,
//! VW TP 2.0 (KWP 2000) and UDS.
//!
//! Only reading: the requests are "who are you" (KWP 1A 9B, UDS 22 F187 and
//! its neighbours) and "what faults do you have" (KWP 18 02 FF 00, UDS 19 02
//! FF). Never 1A 90 or F190, which are the VIN.
//!
//! The layouts are those of open-source tools checked against real cars:
//! blafusel.de/obd/vag_kw2000.html, github.com/bbear3d/ovtsuite,
//! github.com/michaeldove/vag-diag-sim, the Ross-Tech wiki's fault pages
//! (wiki.ross-tech.com/wiki/index.php/16684/P0300/000768) and the DIDs in
//! github.com/secdev/scapy (contrib/automotive/volkswagen).

use crate::pid::diagnostics::open_code_database;

/// "Who are you", and "what faults do you have", in KWP 2000.
pub const KWP_WHO: &str = "1A9B";
pub const KWP_FAULTS: &str = "1802FF00";
/// The same in UDS: part number, software version, name, and faults.
pub const UDS_PART: &str = "22F187";
pub const UDS_VERSION: &str = "22F189";
pub const UDS_NAME: &str = "22F197";
pub const UDS_FAULTS: &str = "1902FF";
/// What Hondas give their part numbers to (github.com/commaai/opendbc, car/honda).
pub const HONDA_PART: &str = "22F181";
/// Only the faults that are shown (`SHOWN`). All of them can be more than an ELM327 holds.
pub const HONDA_FAULTS: &str = "19022D";
/// Failed now, pending, confirmed or failed since cleared. The rest are tests that
/// haven't run, not faults.
const SHOWN: u8 = 0x2D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// Letters, from a place, of up to a length (0 for "to the end")
    Letters { first: usize, length: usize },
    /// A VW part number, written the way it is on the part: 07K 906 055 CL
    Part { first: usize, length: usize },
    /// The faults in a KWP 2000 reply: how many, then three bytes each
    KwpFaults,
    /// The faults in a UDS reply: a mask, then four bytes each
    UdsFaults,
    /// The same, written Honda's way
    HondaFaults,
}

pub fn decode(text: Text, data: &[u8]) -> Option<String> {
    match text {
        Text::Letters { first, length } => letters(slice(data, first, length)?),
        Text::Part { first, length } => letters(slice(data, first, length)?).map(|part| part_number(&part)),
        Text::KwpFaults => kwp_faults(data),
        Text::UdsFaults => uds_faults(data, false),
        Text::HondaFaults => uds_faults(data, true),
    }
}

fn slice(data: &[u8], first: usize, length: usize) -> Option<&[u8]> {
    let rest = data.get(first..)?;
    Some(if length == 0 { rest } else { rest.get(..length.min(rest.len()))? })
}

fn letters(bytes: &[u8]) -> Option<String> {
    let text: String = bytes.iter().map(|&byte| if byte.is_ascii_graphic() { byte as char } else { ' ' }).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// "07K906055CL" as it's printed on the part: 07K 906 055 CL.
fn part_number(part: &str) -> String {
    let joined: String = part.chars().filter(|c| !c.is_whitespace()).collect();
    if joined.len() < 9 || !joined.is_ascii() {
        return part.to_string();
    }
    let (start, suffix) = joined.split_at(9);
    let mut shown = format!("{} {} {}", &start[..3], &start[3..6], &start[6..9]);
    if !suffix.is_empty() {
        shown.push(' ');
        shown.push_str(suffix);
    }
    shown
}

/// The standard code a VW fault number stands for, where it stands for one:
/// 16684 is P0300.
fn standard_code(number: u16) -> Option<String> {
    let offset = number.checked_sub(16384).filter(|offset| *offset < 4096)?;
    let (digit, rest) = (offset / 1024, offset % 1024);
    (rest < 1000).then(|| format!("P{digit}{rest:03}"))
}

/// What a standard code means, for the codes every maker shares. The rest
/// are each maker's own, so another maker's meaning would mislead.
fn meaning(code: &str) -> Option<String> {
    let shared = matches!(code.as_bytes(), [b'P', b'0' | b'2', ..] | [b'P', b'3', b'4', ..] | [b'C' | b'B' | b'U', b'0', ..]);
    if !shared {
        return None;
    }
    let db = open_code_database().ok()?;
    let mut rows = db.prepare("SELECT desc FROM codes WHERE id = ?").ok()?;
    rows.bind((1, code)).ok()?;
    match rows.next().ok()? {
        sqlite::State::Row => rows.read::<String, _>("desc").ok(),
        sqlite::State::Done => None,
    }
}

/// For a code whose meaning is VW's own and not published.
const VW_OWN: &str = "VW's own code";
/// The same for UDS, which other makes' computers are asked in too.
const MAKERS_OWN: &str = "The maker's own code";

/// What the low four bits of a KWP fault's state say went wrong, in the words
/// VCDS prints them with.
fn symptom(state: u8) -> Option<&'static str> {
    Some(match state & 0x0F {
        1 => "Upper limit exceeded",
        2 => "Lower limit exceeded",
        4 => "No signal or communication",
        5 => "No or incorrect basic setting or adaptation",
        7 => "Short to ground",
        8 => "Implausible signal",
        9 => "Open or short to ground",
        10 => "Open or short to plus",
        13 => "Check fault memory",
        14 => "Defective",
        _ => return None,
    })
}

fn kwp_faults(data: &[u8]) -> Option<String> {
    let (&count, records) = data.split_first()?;
    if records.len() != usize::from(count) * 3 {
        return None;
    }
    if count == 0 {
        return Some("None stored".into());
    }
    let lines: Vec<String> = records
        .chunks(3)
        .map(|record| {
            let number = u16::from_be_bytes([record[0], record[1]]);
            let state = record[2];
            let mut parts = vec![format!("{number:05}")];
            match standard_code(number) {
                Some(code) => parts.push(meaning(&code).map_or(code.clone(), |meaning| format!("{code} {meaning}"))),
                None => parts.push(VW_OWN.into()),
            }
            parts.extend(symptom(state).map(String::from));
            parts.push(if state & 0x40 != 0 { "present".into() } else { "intermittent".into() });
            if state & 0x80 != 0 {
                parts.push("warning light on".into());
            }
            parts.join(" · ")
        })
        .collect();
    Some(lines.join("\n"))
}

/// A UDS fault as VW tools write it: U1111 00.
fn uds_code(high: u8, middle: u8, low: u8) -> String {
    let letter = ['P', 'C', 'B', 'U'][usize::from(high >> 6)];
    format!("{letter}{:01X}{:03X} {low:02X}", (high >> 4) & 3, u16::from_be_bytes([high & 0x0F, middle]))
}

fn uds_faults(data: &[u8], honda: bool) -> Option<String> {
    let (_, records) = data.split_first()?;
    if records.len() % 4 != 0 {
        return None;
    }
    let lines: Vec<String> = records
        .chunks(4)
        .filter(|record| record[3] & SHOWN != 0)
        .map(|record| {
            let code = uds_code(record[0], record[1], record[2]);
            let state = record[3];
            let number = u32::from_be_bytes([0, record[0], record[1], record[2]]);
            let shown = if honda { code.replace(' ', "-") } else { code.clone() };
            let mut parts = vec![shown, meaning(&code[..5]).unwrap_or_else(|| MAKERS_OWN.into())];
            parts.push(if state & 0x01 != 0 { "present".into() } else if state & 0x04 != 0 { "pending".into() } else { "stored".into() });
            if state & 0x80 != 0 {
                parts.push("warning light on".into());
            }
            if !honda {
                // The number VCDS shows it by, to look it up
                parts.push(format!("{number}"));
            }
            parts.join(" · ")
        })
        .collect();
    Some(if lines.is_empty() { "None stored".into() } else { lines.join("\n") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_a_kwp_computer_says_it_is() {
        // blafusel.de's capture, after 5A 9B
        let mut data = b"022906032GK ".to_vec();
        data.extend(b"6243");
        data.extend([0x03, 0x00, 0x00, 0xAC, 0, 0, 0, 0, 0x19, 0x23]);
        data.extend(b"MOTRONIC ME7.1.*G   ");
        assert_eq!(decode(Text::Part { first: 0, length: 12 }, &data).as_deref(), Some("022 906 032 GK"));
        assert_eq!(decode(Text::Letters { first: 12, length: 4 }, &data).as_deref(), Some("6243"));
        assert_eq!(decode(Text::Letters { first: 26, length: 0 }, &data).as_deref(), Some("MOTRONIC ME7.1.*G"));
        assert_eq!(decode(Text::Letters { first: 60, length: 4 }, &data), None);
        // A UDS part number, after 62 F1 87
        assert_eq!(decode(Text::Part { first: 0, length: 0 }, b"5K0920871B ").as_deref(), Some("5K0 920 871 B"));
    }

    #[test]
    fn kwp_faults_read_as_vcds_writes_them() {
        assert_eq!(decode(Text::KwpFaults, &[0]).as_deref(), Some("None stored"));
        // 16684 misfires, present, lamp on; 00285 implausible, intermittent
        let faults = decode(Text::KwpFaults, &[2, 0x41, 0x2C, 0xE8, 0x01, 0x1D, 0x28]).unwrap();
        let lines: Vec<&str> = faults.lines().collect();
        assert!(lines[0].starts_with("16684 · P0300"), "{}", lines[0]);
        assert!(lines[0].ends_with("Implausible signal · present · warning light on"), "{}", lines[0]);
        assert_eq!(lines[1], "00285 · VW's own code · Implausible signal · intermittent");
        assert_eq!(decode(Text::KwpFaults, &[2, 0x41, 0x2C, 0xE8]), None);
    }

    #[test]
    fn vw_numbers_that_are_standard_codes() {
        assert_eq!(standard_code(16684).as_deref(), Some("P0300"));
        assert_eq!(standard_code(17544).as_deref(), Some("P1136"));
        assert_eq!(standard_code(285), None);
        assert_eq!(standard_code(16384 + 1000), None);
    }

    #[test]
    fn uds_faults_read_as_vw_tools_write_them() {
        assert_eq!(uds_code(0xD1, 0x11, 0x00), "U1111 00");
        assert_eq!(uds_code(0x03, 0x00, 0x00), "P0300 00");
        // A stored one, and a test that hasn't run that isn't a fault
        let faults = decode(Text::UdsFaults, &[0xFF, 0xD1, 0x11, 0x00, 0x08, 0x03, 0x00, 0x00, 0x50]).unwrap();
        assert_eq!(faults, "U1111 00 · The maker's own code · stored · 13701376");
        assert_eq!(decode(Text::UdsFaults, &[0xFF]).as_deref(), Some("None stored"));
        assert_eq!(decode(Text::UdsFaults, &[0xFF, 1, 2]), None);
        // B2A60-99, as Honda writes it
        let faults = decode(Text::HondaFaults, &[0xFF, 0xAA, 0x60, 0x99, 0x09]).unwrap();
        assert_eq!(faults, "B2A60-99 · The maker's own code · present");
        assert_eq!(decode(Text::Letters { first: 0, length: 0 }, b"39990-TVA-A150\0\0").as_deref(), Some("39990-TVA-A150"));
    }
}
