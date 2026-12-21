//! What OBDium just asked the car during a check, and how it went, in plain
//! terms. The window shows it as a conversation while the check runs. This
//! only describes what the check already sent: it sends nothing itself.

use obdium::computers::Reply;
use obdium::idents;
use obdium::maker::CarReadings;
use serde::Serialize;

/// The requests that ask a computer who it is. Never the VIN (1A 90, F190).
const WHO: [&str; 4] = [idents::KWP_WHO, idents::UDS_PART, idents::UDS_VERSION, idents::UDS_NAME];
const FAULTS: [&str; 2] = [idents::KWP_FAULTS, idents::UDS_FAULTS];
/// How many fault codes to name before "…".
const CODES: usize = 2;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Said {
    /// The computer's address: "7E0", or "01" for one spoken to the VW way
    pub to: String,
    /// "who" (are you), "faults" (any stored), "block" (of values) or
    /// "reading" (one of its readings)
    pub ask: &'static str,
    /// For "block": which one
    pub block: Option<u8>,
    /// For "reading": its name
    pub reading: Option<String>,
    /// "answered", "refused" or "silent"
    pub outcome: &'static str,
    /// For who it is and its faults: what it said, short
    pub text: Option<String>,
}

/// What the request at `index` was, and what came of it. None where nothing
/// went to the car.
pub fn said(car: &CarReadings, index: usize, reply: &Reply) -> Option<Said> {
    let request = car.requests.get(index)?;
    let code = request.code.as_str();
    let (to, block) = match request.tp20() {
        Some(computer) => {
            let block = code.strip_prefix("21").and_then(|block| u8::from_str_radix(block, 16).ok());
            (computer.to_string(), block)
        }
        None => (request.to.clone(), None),
    };
    let ask = if WHO.contains(&code) {
        "who"
    } else if FAULTS.contains(&code) {
        "faults"
    } else if block.is_some() {
        "block"
    } else {
        "reading"
    };
    let outcome = match reply {
        Reply::Data(_) => "answered",
        Reply::Refused => "refused",
        Reply::Silent | Reply::OutOfReach => "silent",
        Reply::Impossible => return None,
    };
    let text = match reply {
        Reply::Data(data) if ask == "who" || ask == "faults" => car
            .filled_by(index)
            .filter_map(|reading| idents::decode(reading.text?, data))
            .next()
            .map(|text| if ask == "faults" { short_faults(&text) } else { text }),
        _ => None,
    };
    let reading = (ask == "reading").then(|| car.filled_by(index).next()).flatten().map(|reading| {
        // Names shared with another reading end with the request.
        let suffix = format!(" ({})", reading.technical);
        reading.name.strip_suffix(&suffix).unwrap_or(&reading.name).to_string()
    });
    Some(Said { to, ask, block: block.filter(|_| ask == "block"), reading, outcome, text })
}

/// The faults in a line: "None stored", or how many and the first codes.
fn short_faults(faults: &str) -> String {
    let lines: Vec<&str> = faults.lines().filter(|line| !line.trim().is_empty()).collect();
    if lines.is_empty() || faults == "None stored" {
        return "None stored".into();
    }
    let codes: Vec<String> = lines
        .iter()
        .take(CODES)
        .map(|line| {
            let mut parts = line.split(" · ");
            let first = parts.next().unwrap_or_default();
            // A VW number that stands for a standard code: show the code.
            let standard = parts.next().and_then(|next| next.split_whitespace().next()).filter(|word| {
                let bytes = word.as_bytes();
                bytes.len() == 5 && b"PCBU".contains(&bytes[0]) && bytes[1..].iter().all(u8::is_ascii_hexdigit)
            });
            standard.unwrap_or(first).to_string()
        })
        .collect();
    let more = if lines.len() > CODES { ", …" } else { "" };
    let count = if lines.len() == 1 { "1 fault".to_string() } else { format!("{} faults", lines.len()) };
    format!("{count}: {}{more}", codes.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use obdium::maker;

    fn index_of(car: &CarReadings, find: impl Fn(&obdium::maker::Request) -> bool) -> usize {
        car.requests.iter().position(find).expect("the car has it")
    }

    #[test]
    fn says_what_was_asked_in_plain_terms() {
        let car = maker::find("Volkswagen", "Passat", Some(2013)).unwrap().unwrap();
        let tp20 = |computer: &'static str, code: &'static str| {
            move |request: &obdium::maker::Request| request.tp20() == Some(computer) && request.code == code
        };

        // blafusel.de's capture of an engine computer saying who it is
        let mut who = b"022906032GK 6243".to_vec();
        who.extend([0x03, 0x00, 0x00, 0xAC, 0, 0, 0, 0, 0x19, 0x23]);
        who.extend(b"MOTRONIC ME7.1.*G   ");
        let engine = said(&car, index_of(&car, tp20("01", idents::KWP_WHO)), &Reply::Data(who)).unwrap();
        assert_eq!((engine.to.as_str(), engine.ask, engine.outcome), ("01", "who", "answered"));
        assert_eq!(engine.text.as_deref(), Some("022 906 032 GK"));

        let brakes = said(&car, index_of(&car, tp20("03", idents::KWP_FAULTS)), &Reply::Data(vec![0])).unwrap();
        assert_eq!((brakes.to.as_str(), brakes.ask, brakes.text.as_deref()), ("03", "faults", Some("None stored")));

        let block = said(&car, index_of(&car, tp20("17", "2103")), &Reply::Silent).unwrap();
        assert_eq!((block.ask, block.block, block.outcome, block.text), ("block", Some(3), "silent", None));

        // An ordinary reading goes by its name, and says nothing of its value.
        let index = index_of(&car, |request| request.tp20().is_none() && request.code.starts_with("22") && !WHO.contains(&request.code.as_str()));
        let reading = said(&car, index, &Reply::Data(vec![1, 2, 3, 4])).unwrap();
        assert_eq!((reading.ask, reading.outcome, reading.text), ("reading", "answered", None));
        let name = reading.reading.unwrap();
        assert!(!name.is_empty() && !name.ends_with(')'), "{name}");

        let refused = said(&car, index, &Reply::Refused).unwrap();
        assert_eq!(refused.outcome, "refused");
        assert_eq!(said(&car, index, &Reply::Impossible), None);
    }

    #[test]
    fn faults_in_a_line() {
        assert_eq!(short_faults("None stored"), "None stored");
        assert_eq!(short_faults("16684 · P0300 Random Misfire · present"), "1 fault: P0300");
        assert_eq!(
            short_faults("16684 · P0300 Misfire · present\n00285 · VW's own code · intermittent\nU1111 00 · VW's own code · stored · 1"),
            "3 faults: P0300, 00285, …"
        );
        assert_eq!(short_faults("U1111 00 · VW's own code · stored · 13701376"), "1 fault: U1111 00");
    }
}
