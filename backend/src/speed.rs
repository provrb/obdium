//! Finds out which shortcuts this car and adapter would take, so checking a
//! car can be made faster. It only tries them: nothing uses them yet.
//!
//! Only lengths and times are kept, never what the car answered.

use std::time::{Duration, Instant};

use crate::computers::Reply;
use crate::maker::Request;
use crate::OBD;

/// The most that can be asked for in one message, which holds 7 bytes: the
/// service and two bytes for each.
const TOGETHER: usize = 3;
const TIMES: u32 = 3;

/// The same request as usual, and with the number of replies to wait for.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Counted {
    pub usual_ms: u64,
    pub counted_ms: u64,
    /// Every reply came back whole both ways.
    pub whole: bool,
}

/// Several readings asked for in one request.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Joined {
    pub asked: usize,
    /// How many of them were in the reply, in order
    pub got: usize,
    pub refused: bool,
    pub ms: u64,
}

#[derive(Debug, Default, serde::Serialize)]
pub struct SpeedTest {
    /// With a reply that fits in one message
    pub short: Option<Counted>,
    /// With one that takes several, where stopping early would cut it off
    pub long: Option<Counted>,
    pub joined: Option<Joined>,
}

/// A request the car answered, and how many bytes of data came back.
pub type Answered<'a> = (&'a Request, usize);

fn ask(obd: &mut OBD, request: &Request, ending: &str) -> (Reply, u64) {
    let start = Instant::now();
    let reply = obd.ask_computer_line(request, &format!("{}{ending}", request.code)).0;
    (reply, start.elapsed().as_millis() as u64)
}

fn counted(obd: &mut OBD, (request, length): Answered) -> Counted {
    // Choosing the computer takes time of its own.
    let _ = ask(obd, request, "");
    let mut whole = true;
    let mut time = |ending| {
        let mut sum = 0;
        for _ in 0..TIMES {
            let (reply, ms) = ask(obd, request, ending);
            whole &= matches!(reply, Reply::Data(data) if data.len() == length);
            sum += ms;
            if !ending.is_empty() {
                // What it didn't wait for may still be on its way.
                std::thread::sleep(Duration::from_millis(60));
            }
        }
        sum / u64::from(TIMES)
    };
    let usual_ms = time("");
    let counted_ms = time("1");
    Counted { usual_ms, counted_ms, whole }
}

fn joined(obd: &mut OBD, parts: &[Answered]) -> Joined {
    let first = parts[0].0;
    let code: String = parts[1..].iter().fold(first.code.clone(), |code, (one, _)| code + &one.code[2..]);
    let start = Instant::now();
    let reply = obd.ask_computer_line(first, &code).0;
    let ms = start.elapsed().as_millis() as u64;
    let mut got = 0;
    if let Reply::Data(data) = &reply {
        // The first one's code is gone already. The others still have theirs.
        let mut rest = data.as_slice();
        for (place, (one, length)) in parts.iter().enumerate() {
            let code: Vec<u8> = (2..one.code.len())
                .step_by(2)
                .filter_map(|i| u8::from_str_radix(one.code.get(i..i + 2)?, 16).ok())
                .collect();
            let body = if place == 0 { Some(rest) } else { rest.strip_prefix(code.as_slice()) };
            let Some(after) = body.and_then(|body| body.get(*length..)) else { break };
            rest = after;
            got += 1;
        }
    }
    Joined { asked: parts.len(), got, refused: reply == Reply::Refused, ms }
}

impl SpeedTest {
    /// Does the tests that can be done with what was answered so far, and
    /// weren't done before.
    pub fn run(&mut self, obd: &mut OBD, answered: &[Answered]) {
        let fits = |&&(request, length): &&Answered| request.code.len() / 2 + length <= 7;
        if self.short.is_none() {
            self.short = answered.iter().find(fits).map(|&one| counted(obd, one));
        }
        if self.long.is_none() {
            self.long = answered.iter().find(|one| !fits(one)).map(|&one| counted(obd, one));
        }
        if self.joined.is_none() {
            let can = |(request, _): &Answered| request.code.len() == 6 && request.code.starts_with("22");
            let parts = answered.iter().filter(|one| can(one)).find_map(|(first, _)| {
                let same = |one: &&Answered| can(one) && (&one.0.to, &one.0.extended) == (&first.to, &first.extended);
                let parts: Vec<Answered> = answered.iter().filter(same).take(TOGETHER).copied().collect();
                (parts.len() == TOGETHER).then_some(parts)
            });
            self.joined = parts.map(|parts| joined(obd, &parts));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;

    fn request(code: &str) -> Request {
        Request {
            to: "7E0".into(),
            from: "7E8".into(),
            extended: String::new(),
            tester: String::new(),
            code: code.into(),
        }
    }

    /// The Encore's adapter: it asks everyone and takes a filter.
    const ADAPTER: [(&str, &str); 6] = [
        ("ATDPN", "A6\r\r"),
        ("ATSH7E7", "OK\r\r"),
        ("ATSH7DF", "OK\r\r"),
        ("0100", "7E8 06 41 00 BE 7F B8 13 \r\r"),
        ("ATCF7E8", "OK\r\r"),
        ("ATCM7FF", "OK\r\r"),
    ];

    #[test]
    fn sees_what_works() {
        let mut script = ADAPTER.to_vec();
        script.extend([
            ("22000D", "7E8 04 62 00 0D 00 \r\r"),
            ("22000D1", "7E8 04 62 00 0D 00 \r\r"),
            ("222000", "7E8 10 09 62 20 00 01 02 03 \r7E8 21 04 05 06 00 00 00 00 \r\r"),
            // Stops after the first piece.
            ("2220001", "7E8 10 09 62 20 00 01 02 03 \r\r"),
            ("22000D00102000", "7E8 10 10 62 00 0D 00 00 10 \r7E8 21 AA BB 20 00 01 02 03 \r7E8 22 04 05 06 00 00 00 00 \r\r"),
        ]);
        let (mut obd, _) = fake_obd(&script);
        let (speed, air, long) = (request("22000D"), request("220010"), request("222000"));
        let mut test = SpeedTest::default();
        test.run(&mut obd, &[(&speed, 1)]);
        assert!(test.short.as_ref().unwrap().whole);
        assert!(test.long.is_none() && test.joined.is_none());
        test.run(&mut obd, &[(&speed, 1), (&air, 2), (&long, 6)]);
        assert!(!test.long.unwrap().whole);
        let joined = test.joined.unwrap();
        assert_eq!((joined.asked, joined.got, joined.refused), (3, 3, false));
    }

    #[test]
    fn sees_what_does_not() {
        for (reply, got, refused) in [
            ("7E8 03 7F 22 31 \r\r", 0, true),
            ("7E8 04 62 00 0D 00 \r\r", 1, false),
            ("NO DATA\r\r", 0, false),
        ] {
            let mut script = ADAPTER.to_vec();
            script.push(("22000D00100011", reply));
            let (mut obd, _) = fake_obd(&script);
            let all = [request("22000D"), request("220010"), request("220011")];
            let parts: Vec<Answered> = all.iter().zip([1, 2, 1]).collect();
            let joined = joined(&mut obd, &parts);
            assert_eq!((joined.got, joined.refused), (got, refused), "{reply}");
        }
    }
}
