//! Working through a car's maker requests: which are still worth sending, and
//! what each computer made of them.

use std::collections::BTreeMap;

use crate::computers::{tidy, Reply};
use crate::maker::Request;

/// A computer that has ignored this many requests and answered none is most
/// likely not in this car. The rest of what it would have is skipped.
const IGNORED: u32 = 3;
/// For one that is in the car. Some say nothing instead of refusing, so it
/// takes more to be sure that it has none of them.
const IGNORED_BUT_THERE: u32 = 40;

#[derive(Default)]
struct Computer {
    /// It answers standard requests.
    there: bool,
    replied: bool,
    answered: bool,
    ignored: u32,
    /// It ignored something at any time.
    silent: bool,
    impossible: bool,
}

/// How many computers did what.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Computers {
    /// Gave at least one value
    pub answered: usize,
    /// Replied, but only to say they don't have it
    pub refused: usize,
    pub silent: usize,
}

#[derive(Default)]
pub struct Survey {
    computers: BTreeMap<(String, String), Computer>,
    /// What was asked and what came of it, without the data.
    asked: Vec<String>,
}

/// What tells a computer from the others.
fn address(request: &Request) -> (String, String) {
    let second = request.tp20().map_or(request.extended.clone(), String::from);
    (request.to.clone(), second)
}

impl Survey {
    fn computer(&mut self, request: &Request) -> &mut Computer {
        let address = address(request);
        // Every car that answers at all has an engine computer.
        self.computers.entry(address).or_insert_with(|| Computer {
            there: request.to == "7E0",
            ..Default::default()
        })
    }

    /// Starts on another part of the list. What a computer ignored in the last
    /// part may have been unlikely there, so it gets its chances again.
    pub fn next_part(&mut self) {
        for computer in self.computers.values_mut() {
            computer.ignored = 0;
        }
    }

    /// A standard request that shows whether the computer `request` is for is
    /// in the car. None if there's no telling, or it's known already.
    pub fn knock(&self, request: &Request) -> Option<Request> {
        let standard = ("7E1"..="7E7").contains(&request.to.as_str()) && request.extended.is_empty();
        let new = !self.computers.contains_key(&address(request));
        (standard && new).then(|| Request { code: "0100".into(), ..request.clone() })
    }

    pub fn knocked(&mut self, request: &Request, reply: &Reply) {
        let there = matches!(reply, Reply::Data(_) | Reply::Refused);
        self.computer(request).there = there;
    }

    /// Whether it's no use to ask.
    pub fn skips(&mut self, request: &Request) -> bool {
        let computer = self.computer(request);
        let most = if computer.there { IGNORED_BUT_THERE } else { IGNORED };
        computer.impossible || (!computer.replied && computer.ignored >= most)
    }

    /// Whether the adapter can get a request to this computer at all.
    pub fn reaches(&self, request: &Request) -> bool {
        self.computers.get(&address(request)).is_none_or(|computer| !computer.impossible)
    }

    pub fn heard(&mut self, request: &Request, reply: &Reply, raw: &str) {
        let computer = self.computer(request);
        let word = match reply {
            Reply::Data(_) => {
                computer.replied = true;
                computer.answered = true;
                "answered"
            }
            Reply::Refused => {
                computer.replied = true;
                "refused"
            }
            Reply::Silent => {
                computer.ignored += 1;
                computer.silent = true;
                "silent"
            }
            Reply::OutOfReach | Reply::Impossible => {
                computer.impossible = true;
                if *reply == Reply::Impossible { "impossible" } else { "out of reach" }
            }
        };
        let mut line = format!("{} {word}", request.key());
        if matches!(reply, Reply::Refused | Reply::Silent) {
            line.push_str(&format!(": {}", tidy(raw)));
        }
        self.asked.push(line);
    }

    pub fn computers(&self) -> Computers {
        let count = |is: fn(&Computer) -> bool| self.computers.values().filter(|one| is(one)).count();
        Computers {
            answered: count(|one| one.answered),
            refused: count(|one| one.replied && !one.answered),
            silent: count(|one| !one.replied && one.silent),
        }
    }

    /// One line for every request sent, for looking into a check that found
    /// less than it should. Never the data of an answer.
    pub fn asked(&self) -> &[String] {
        &self.asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maker::find;

    fn request(to: &str, code: &str) -> Request {
        Request {
            to: to.into(),
            from: String::new(),
            extended: String::new(),
            tester: String::new(),
            code: code.into(),
        }
    }

    /// Works through a whole list against a car that answers as `car` says.
    fn check(list: &crate::maker::CarReadings, car: impl Fn(&Request) -> Reply) -> (Survey, usize) {
        let mut survey = Survey::default();
        let mut found = 0;
        let (order, first) = list.to_try();
        for (place, index) in order.into_iter().enumerate() {
            if place == first {
                survey.next_part();
            }
            let request = &list.requests[index];
            if let Some(knock) = survey.knock(request) {
                let reply = car(&knock);
                survey.knocked(request, &reply);
            }
            if survey.skips(request) {
                continue;
            }
            let reply = car(request);
            found += usize::from(matches!(reply, Reply::Data(_)));
            survey.heard(request, &reply, "");
        }
        (survey, found)
    }

    #[test]
    fn a_computer_that_is_not_there_is_left_alone_soon() {
        let mut survey = Survey::default();
        let mut sent = 0;
        for code in 0..50 {
            let request = request("714", &format!("2210{code:02X}"));
            assert_eq!(survey.knock(&request), None);
            if !survey.skips(&request) {
                survey.heard(&request, &Reply::Silent, "NO DATA\r\r");
                sent += 1;
            }
        }
        assert_eq!(sent, 3);
        assert_eq!(survey.computers(), Computers { silent: 1, ..Default::default() });
        assert_eq!(survey.asked()[0], "714 221000 silent: NO DATA");
    }

    #[test]
    fn one_that_answers_standard_requests_gets_more_chances() {
        for (answers, chances) in [(Reply::Data(vec![0; 4]), 40), (Reply::Silent, 3)] {
            let mut survey = Survey::default();
            let first = request("7E1", "221000");
            assert_eq!(survey.knock(&first).unwrap().code, "0100");
            survey.knocked(&first, &answers);
            assert_eq!(survey.knock(&first), None);
            for _ in 0..chances {
                assert!(!survey.skips(&first));
                survey.heard(&first, &Reply::Silent, "");
            }
            assert!(survey.skips(&first));
        }
    }

    /// What OBDb has seen Volkswagens of about 2013 answer, with computers that
    /// say nothing to the rest instead of refusing.
    #[test]
    fn finds_what_a_2013_volkswagen_has_among_everything_the_make_has() {
        let has = [
            ("714", "221014"), ("714", "22202F"), ("714", "22224B"),
            ("714", "222294"), ("714", "222299"), ("714", "22229A"),
            ("7E0", "2211C4"), ("7E0", "2211C5"),
        ];
        let car = |request: &Request| match has.contains(&(&request.to, &request.code)) {
            true => Reply::Data(vec![0; 8]),
            false => Reply::Silent,
        };
        for model in ["Golf", "Not A Car"] {
            let list = find("Volkswagen", model, Some(2013)).unwrap().unwrap();
            let listed = list
                .requests
                .iter()
                .filter(|r| has.contains(&(&r.to, &r.code)))
                .count();
            let (survey, found) = check(&list, car);
            println!("{model}: {found} of {listed}, {} sent", survey.asked().len());
            assert_eq!(found, listed, "{model}");
            // The Golf's own list, and what other VWs' dashboards answer
            assert_eq!(found, if model == "Golf" { 7 } else { 6 }, "{model}");
        }
    }
}
