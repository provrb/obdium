//! Talking to one particular computer in the car, at an address that isn't
//! the standard one, and putting the adapter back afterwards.
//!
//! Ordinary requests expect an adapter in its usual state, so whatever was
//! changed is undone before the next one goes out (`OBD::send_command`).

use std::collections::BTreeMap;
use std::time::Duration;

use crate::diagnostics::whole_messages;
use crate::maker::Request;
use crate::response::answers;
use crate::OBD;

#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    /// The data, without service and identifier
    Data(Vec<u8>),
    /// The computer is there, but doesn't have this
    Refused,
    Silent,
    /// This adapter can only ask everyone, and this computer doesn't listen
    /// to that
    OutOfReach,
    /// The car doesn't talk CAN, or the adapter can't aim at one computer
    Impossible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Setting {
    Protocol,
    Priority,
    Tester,
    Extended,
    Header,
    Receive,
    Filter,
    Mask,
    FlowHeader,
    FlowData,
    FlowMode,
}

#[derive(Default)]
pub(crate) struct Aim {
    /// The protocol the car was found to talk, as ATDPN says it: a digit,
    /// with an A in front if the adapter chose it. None until asked.
    protocol: Option<String>,
    set: BTreeMap<Setting, String>,
    /// Some cheap adapters say OK to a header and still send everything to
    /// everyone, then show only the first reply. Which computer that is can
    /// be chosen with a filter. None until it was found out.
    to_everyone: Option<bool>,
    /// On cars with 29 bit addresses: whether a computer only answers what is sent to
    /// everyone (true), or what is sent to it alone. Empty until the engine's was tried.
    only_everyone: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct AimTest {
    /// The engine computer answered a standard request meant for it.
    pub works: bool,
    pub to_everyone: bool,
    pub steps: Vec<String>,
}

/// The standard request every engine computer answers.
const ENGINE_TEST: &str = "0100";
/// The VIN, asked the way makers do (UDS) rather than the standard one.
const VIN_UDS: &str = "22F190";

/// The VIN in an answer: the only 17 letters and digits in it.
pub(crate) fn vin_in(data: &[u8]) -> Option<String> {
    let vin: String = data.iter().filter(|b| b.is_ascii_alphanumeric()).map(|b| *b as char).collect();
    (vin.len() == 17).then_some(vin)
}

/// 11 bit and 29 bit ids at the same speed are separate adapter protocols.
fn protocol_for(current: char, id_length: usize) -> Option<char> {
    Some(match (current, id_length) {
        ('6' | '7', 3) => '6',
        ('6' | '7', 8) => '7',
        ('8' | '9', 3) => '8',
        ('8' | '9', 8) => '9',
        _ => return None,
    })
}

fn settings(request: &Request, protocol: char) -> Option<BTreeMap<Setting, String>> {
    use Setting::*;
    let mut set = BTreeMap::new();
    let wanted = protocol_for(protocol, request.to.len())?;
    if wanted != protocol {
        set.insert(Protocol, format!("ATTP{wanted}"));
    }
    if request.to.len() == 8 {
        set.insert(Priority, format!("ATCP{}", &request.to[..2]));
        set.insert(Header, format!("ATSH{}", &request.to[2..]));
    } else {
        set.insert(Header, format!("ATSH{}", request.to));
    }
    if !request.tester.is_empty() && request.tester != "F1" {
        set.insert(Tester, format!("ATTA{}", request.tester));
    }
    if !request.extended.is_empty() {
        set.insert(Extended, format!("ATCEA{}", request.extended));
    }
    set.insert(Receive, format!("ATCRA{}", request.from));
    // The adapter knows where to ask for the rest of a long reply only for
    // the standard addresses.
    let standard = ("7E0"..="7E7").contains(&request.to.as_str()) && request.extended.is_empty();
    if !standard {
        set.insert(FlowHeader, format!("ATFCSH{}", request.to));
        set.insert(FlowData, format!("ATFCSD{}300000", request.extended));
        set.insert(FlowMode, "ATFCSM1".into());
    }
    Some(set)
}

/// Whether this is a 29 bit address that also hears what is sent to everyone.
fn is_wide(request: &Request) -> bool {
    request.to.len() == 8
        && request.to.starts_with("18DA")
        && request.to.ends_with("F1")
        && request.extended.is_empty()
        && matches!(request.tester.as_str(), "" | "F1")
}

fn read_reply(raw: &str, request: &Request) -> Reply {
    let header = if request.from.len() == 8 { 4 } else { 1 };
    // Only this computer's lines, with its address written the short way and
    // the second address taken out.
    let mut lines = String::new();
    for line in raw.split(['\r', '\n']) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() <= header || tokens[..header].concat() != request.from {
            continue;
        }
        let skip = header + usize::from(!request.extended.is_empty());
        lines.push_str("7E8 ");
        lines.push_str(&tokens[skip.min(tokens.len())..].join(" "));
        lines.push('\r');
    }
    let code: Vec<u8> = (0..request.code.len() / 2)
        .filter_map(|i| u8::from_str_radix(&request.code[i * 2..i * 2 + 2], 16).ok())
        .collect();
    let mut reply = Reply::Silent;
    // What the answer repeats of the request. Faults (19) repeat only which
    // report it is: the mask asked for comes back as the one it has.
    let repeated = if code.first() == Some(&0x19) { 1 } else { code.len().saturating_sub(1) };
    for (_, payload, _) in whole_messages(&lines) {
        match payload.as_slice() {
            [0x7F, ..] => reply = Reply::Refused,
            [service, rest @ ..]
                if *service == code[0] + 0x40 && rest.starts_with(&code[1..1 + repeated]) =>
            {
                return Reply::Data(rest[repeated..].to_vec());
            }
            _ => {}
        }
    }
    reply
}

impl OBD {
    /// Sends one adapter command as it is. Whether the adapter took it.
    pub(crate) fn adapter_command(&mut self, command: &str) -> bool {
        self.write_line(command.as_bytes()).is_ok()
            && self.read_until(b'>').is_ok_and(|reply| reply.contains("OK"))
    }

    pub(crate) fn is_aimed(&self) -> bool {
        !self.aim.set.is_empty() || self.channel.is_some()
    }

    pub(crate) fn aim_at_everyone(&mut self) {
        use Setting::*;
        self.close_channel();
        let set = std::mem::take(&mut self.aim.set);
        let protocol = self.aim.protocol.clone().unwrap_or_default();
        let wide = protocol.ends_with(['7', '9']);
        for (setting, undo) in [
            (FlowMode, "ATFCSM0".to_string()),
            // ATAR alone doesn't undo these on every adapter.
            (Filter, if wide { "ATCF18DAF100" } else { "ATCF7E8" }.into()),
            (Mask, if wide { "ATCM1FFFFF00" } else { "ATCM7F8" }.into()),
            (Extended, "ATCEA".into()),
            (Tester, "ATTAF1".into()),
            (Receive, "ATAR".into()),
            (Protocol, format!("ATTP{protocol}")),
            (Priority, "ATCP18".into()),
            (Header, if wide { "ATSHDB33F1" } else { "ATSH7DF" }.into()),
        ] {
            if set.contains_key(&setting) && !self.adapter_command(&undo) {
                println!("the adapter did not take {undo}");
            }
        }
    }

    /// The car's protocol, as a digit. None if it isn't CAN.
    fn can_protocol(&mut self) -> Option<char> {
        if self.aim.protocol.is_none() {
            self.write_line(b"ATDPN").ok()?;
            let reply = self.read_until(b'>').ok()?;
            self.aim.protocol = Some(reply.trim().to_uppercase());
        }
        let protocol = self.aim.protocol.clone()?;
        let last = protocol.chars().last();
        if !last.is_some_and(|c| c.is_ascii_hexdigit() && c != '0') {
            // It hasn't found the car yet. Ask again next time.
            self.aim.protocol = None;
        }
        last.filter(|c| ('6'..='9').contains(c))
    }

    /// `everyone`: send it to all of them, and listen only to this one.
    fn aim_at(&mut self, request: &Request, everyone: bool) -> bool {
        let Some(mut wanted) = self.can_protocol().and_then(|protocol| settings(request, protocol))
        else {
            return false;
        };
        if everyone || self.sends_to_everyone() {
            let mask = if request.from.len() == 8 { "ATCM1FFFFFFF" } else { "ATCM7FF" };
            wanted = BTreeMap::from([
                (Setting::Filter, format!("ATCF{}", request.from)),
                (Setting::Mask, mask.into()),
            ]);
        }
        // Anything set that this one doesn't set would still apply to it.
        if self.aim.set.keys().any(|setting| !wanted.contains_key(setting))
            || (self.is_aimed()
                && self.aim.set.get(&Setting::Protocol) != wanted.get(&Setting::Protocol))
        {
            self.aim_at_everyone();
        }
        for (setting, command) in wanted {
            if self.aim.set.get(&setting) == Some(&command) {
                continue;
            }
            // Noted before it is sent: if the reply is lost, it is undone.
            self.aim.set.insert(setting, command.clone());
            let needed = !matches!(
                setting,
                Setting::FlowHeader | Setting::FlowData | Setting::FlowMode
            );
            if !self.adapter_command(&command) && needed {
                self.aim_at_everyone();
                return false;
            }
        }
        true
    }

    pub fn ask_computer(&mut self, request: &Request) -> Reply {
        self.ask_computer_raw(request).0
    }

    /// Also what the adapter sent, as it came.
    pub fn ask_computer_raw(&mut self, request: &Request) -> (Reply, String) {
        self.ask_computer_line(request, &request.code)
    }

    /// Sends `line` where `request` would go, and reads the reply as one to
    /// `request`.
    pub(crate) fn ask_computer_line(&mut self, request: &Request, line: &str) -> (Reply, String) {
        if self.replay_requests || !self.is_connected() {
            return (Reply::Impossible, String::new());
        }
        if let Some(computer) = request.tp20() {
            // Ids of 11 bits at 500 kbit/s, like the car these are for.
            if self.can_protocol() != Some('6') {
                return (Reply::Impossible, String::new());
            }
            if self.channel.is_none() {
                if self.sends_to_everyone() {
                    return (Reply::OutOfReach, String::new());
                }
                self.aim_at_everyone();
            }
            return self.ask_block(request, computer);
        }
        // Only what `tp20` allows goes to the computers spoken to that way.
        if request.to == crate::tp20::OPEN {
            return (Reply::Refused, String::new());
        }
        self.close_channel();
        let hears_everyone = ("7E0"..="7E7").contains(&request.to.as_str())
            && request.to.len() == 3
            && request.extended.is_empty();
        if self.sends_to_everyone() && !hears_everyone {
            return (Reply::OutOfReach, String::new());
        }
        if !is_wide(request) || !matches!(self.can_protocol(), Some('7' | '9')) {
            return self.ask_aimed(request, line, false);
        }
        self.try_the_engine();
        if let Some(&everyone) = self.aim.only_everyone.get(&request.to) {
            return self.ask_aimed(request, line, everyone);
        }
        let alone = self.ask_aimed(request, line, false);
        let answered = |reply: &Reply| matches!(reply, Reply::Data(_) | Reply::Refused);
        // Where the engine's answers when asked alone, silence is only silence.
        if answered(&alone.0) || !self.aim.only_everyone.values().any(|everyone| *everyone) {
            return alone;
        }
        let everyone = self.ask_aimed(request, line, true);
        if !answered(&everyone.0) {
            return alone;
        }
        self.aim.only_everyone.insert(request.to.clone(), true);
        everyone
    }

    fn ask_aimed(&mut self, request: &Request, line: &str, everyone: bool) -> (Reply, String) {
        if !self.aim_at(request, everyone) {
            return (Reply::Impossible, String::new());
        }
        for attempt in 0..2 {
            if self.write_line(line.as_bytes()).is_err() {
                return (Reply::Silent, String::new());
            }
            let raw = self.read_until(b'>').unwrap_or_default();
            let reply = read_reply(&raw, request);
            // "7F 22 78" means it needs longer. Worth one more try.
            let busy = raw.contains(&format!("7F {} 78", &request.code[..2]));
            if attempt == 0 && reply == Reply::Refused && busy {
                std::thread::sleep(Duration::from_millis(300));
                continue;
            }
            return (reply, raw);
        }
        (Reply::Silent, String::new())
    }

    /// The engine's computer: on a car with 29 bit addresses, the first to answer a
    /// standard request. None if it's quiet, or isn't CAN.
    fn engine(&mut self) -> Option<Request> {
        match self.can_protocol()? {
            '6' | '8' => Some(Request {
                to: "7E0".into(),
                from: "7E8".into(),
                extended: String::new(),
                tester: String::new(),
                code: ENGINE_TEST.into(),
            }),
            _ => {
                self.aim_at_everyone();
                let raw = self.exchange(ENGINE_TEST);
                let (address, _) = answers(ENGINE_TEST, &raw).into_iter().find(|(address, _)| address.len() == 2)?;
                Some(Request::wide(&address, ENGINE_TEST))
            }
        }
    }

    /// Finds out whether the engine's computer answers what is sent to it alone. A 2015
    /// Accord was seen to answer only what was sent to everyone
    /// (github.com/huhwhatbruh/HondaDiagnosticSuite). Tried once for each connection.
    fn try_the_engine(&mut self) {
        if !self.aim.only_everyone.is_empty() {
            return;
        }
        let Some(engine) = self.engine() else { return };
        // It may hear these and have no answer to the first, so both, and one again.
        for code in [ENGINE_TEST, VIN_UDS, ENGINE_TEST] {
            let request = Request { code: code.into(), ..engine.clone() };
            if matches!(self.ask_aimed(&request, code, false).0, Reply::Data(_) | Reply::Refused) {
                self.aim.only_everyone.insert(engine.to, false);
                return;
            }
        }
        // Unless the car has gone quiet since.
        if matches!(self.ask_aimed(&engine, ENGINE_TEST, true).0, Reply::Data(_)) {
            self.aim.only_everyone.insert(engine.to, true);
        }
    }

    /// The VIN, for a car that doesn't give it in the usual way: the maker's request for
    /// it, then both to the engine's computer alone. They only read.
    pub(crate) fn vin_another_way(&mut self) -> Option<String> {
        if self.replay_requests || self.can_protocol().is_none() {
            return None;
        }
        let raw = self.request_raw(VIN_UDS);
        if let Some(vin) = answers(VIN_UDS, &raw).iter().find_map(|(_, data)| vin_in(data)) {
            return Some(vin);
        }
        let engine = self.engine()?;
        ["0902", VIN_UDS].into_iter().find_map(|code| {
            match self.ask_computer(&Request { code: code.into(), ..engine.clone() }) {
                Reply::Data(data) => vin_in(&data),
                _ => None,
            }
        })
    }

    fn exchange(&mut self, line: &str) -> String {
        match self.write_line(line.as_bytes()) {
            Ok(()) => self.read_until(b'>').unwrap_or_default(),
            Err(_) => String::new(),
        }
    }

    /// Whether the adapter only pretends to take a header. Tried once for each
    /// connection: a request for 7E7 can only be answered by 7EF, so an answer
    /// from any other computer means that it went to all of them.
    fn sends_to_everyone(&mut self) -> bool {
        if let Some(known) = self.aim.to_everyone {
            return known;
        }
        // The other protocols haven't been seen to need it.
        if !matches!(self.can_protocol(), Some('6' | '8')) {
            return false;
        }
        self.aim_at_everyone();
        if !self.adapter_command("ATSH7E7") {
            return false;
        }
        let others = |raw: &str| {
            raw.split(['\r', '\n']).any(|line| {
                let mut words = line.split_whitespace();
                words.next().is_some_and(|from| from.len() == 3 && from.starts_with("7E") && from != "7EF")
                    && words.nth(1) == Some("41")
            })
        };
        let to_one = self.exchange("0100");
        if !self.adapter_command("ATSH7DF") {
            println!("the adapter did not take ATSH7DF");
        }
        if others(&to_one) {
            self.aim.to_everyone = Some(true);
        } else if others(&self.exchange("0100")) {
            self.aim.to_everyone = Some(false);
        }
        // Otherwise the car is quiet, and this shows nothing. Try again later.
        self.aim.to_everyone.unwrap_or(false)
    }

    /// Finds out how well this adapter can ask one computer, with a standard
    /// request that the engine computer is known to answer. Without this,
    /// silence could be the car or the adapter.
    pub fn test_aim(&mut self) -> AimTest {
        self.aim_at_everyone();
        self.aim.to_everyone = None;
        self.aim.only_everyone.clear();
        let mut steps: Vec<String> = ["ATI", "ATDPN", "0100"]
            .into_iter()
            .map(|line| format!("{line}: {}", tidy(&self.exchange(line))))
            .collect();
        let mut to_everyone = self.sends_to_everyone();
        steps.push(format!("sends to everyone: {:?}", self.aim.to_everyone));
        let Some(engine) = self.engine() else {
            return AimTest { works: false, to_everyone, steps };
        };
        let (reply, raw) = self.ask_computer_raw(&engine);
        steps.push(format!("{}: {}", engine.key(), tidy(&raw)));
        if let Some(&only) = self.aim.only_everyone.get(&engine.to) {
            steps.push(format!("only answers everyone: {only}"));
            to_everyone = only;
        }
        AimTest { works: matches!(reply, Reply::Data(_)), to_everyone, steps }
    }
}

pub fn tidy(raw: &str) -> String {
    let lines: Vec<&str> = raw.split(['\r', '\n', '>']).map(str::trim).filter(|l| !l.is_empty()).collect();
    let text: String = lines.join(" | ").chars().take(120).collect();
    if text.is_empty() { "(nothing)".into() } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;

    fn request(to: &str, from: &str, extended: &str, tester: &str, code: &str) -> Request {
        Request {
            to: to.into(),
            from: from.into(),
            extended: extended.into(),
            tester: tester.into(),
            code: code.into(),
        }
    }

    const TAKES: [(&str, &str); 14] = [
        ("ATDPN", "A6\r\r"),
        ("ATSH7E0", "OK\r\r"),
        ("ATCRA7E8", "OK\r\r"),
        ("ATAR", "OK\r\r"),
        ("ATSH7DF", "OK\r\r"),
        ("ATSH6F1", "OK\r\r"),
        ("ATCEA12", "OK\r\r"),
        ("ATCRA612", "OK\r\r"),
        ("ATFCSH6F1", "OK\r\r"),
        ("ATFCSD12300000", "OK\r\r"),
        ("ATFCSM1", "OK\r\r"),
        ("ATFCSM0", "OK\r\r"),
        ("ATCEA", "OK\r\r"),
        ("010C", "7E8 04 41 0C 1A F8 \r\r"),
    ];

    #[test]
    fn aims_asks_and_puts_the_adapter_back() {
        let mut script = TAKES.to_vec();
        script.push(("221940", "7E8 04 62 19 40 5A \r\r"));
        let (mut obd, log) = fake_obd(&script);
        obd.aim.to_everyone = Some(false);
        let oil = request("7E0", "7E8", "", "", "221940");
        assert_eq!(obd.ask_computer(&oil), Reply::Data(vec![0x5A]));
        // The same computer again costs one request and nothing else.
        assert_eq!(obd.ask_computer(&oil), Reply::Data(vec![0x5A]));
        assert_eq!(obd.rpm().value, 1726.0);
        assert_eq!(
            *log.lock().unwrap(),
            ["ATDPN", "ATSH7E0", "ATCRA7E8", "221940", "221940", "ATAR", "ATSH7DF", "010C"]
        );
    }

    #[test]
    fn a_standard_request_can_go_to_one_computer() {
        let mut script = TAKES.to_vec();
        script.push(("0100", "7E8 06 41 00 BE 3F A8 13 \r\r"));
        let (mut obd, _) = fake_obd(&script);
        obd.aim.to_everyone = Some(false);
        let knock = request("7E0", "7E8", "", "", "0100");
        assert_eq!(obd.ask_computer(&knock), Reply::Data(vec![0xBE, 0x3F, 0xA8, 0x13]));
    }

    #[test]
    fn a_second_address_and_a_long_reply() {
        let mut script = TAKES.to_vec();
        script.push((
            "22D112",
            "612 F1 10 08 62 D1 12 01 02 \r612 F1 21 03 04 05 FF FF FF \r\r",
        ));
        let (mut obd, log) = fake_obd(&script);
        obd.aim.to_everyone = Some(false);
        let reply = obd.ask_computer(&request("6F1", "612", "12", "", "22D112"));
        assert_eq!(reply, Reply::Data(vec![1, 2, 3, 4, 5]));
        obd.rpm();
        assert_eq!(
            *log.lock().unwrap(),
            [
                "ATDPN", "ATCEA12", "ATSH6F1", "ATCRA612", "ATFCSH6F1", "ATFCSD12300000", "ATFCSM1",
                "22D112", "ATFCSM0", "ATCEA", "ATAR", "ATSH7DF", "010C"
            ]
        );
    }

    #[test]
    fn faults_come_with_the_mask_they_have() {
        let faults = request("714", "77E", "", "", "1902FF");
        let reply = "77E 07 59 02 FF D1 11 00 08 \r\r";
        assert_eq!(read_reply(reply, &faults), Reply::Data(vec![0xFF, 0xD1, 0x11, 0x00, 0x08]));
        let reply = "77E 03 59 02 7F \r\r";
        assert_eq!(read_reply(reply, &faults), Reply::Data(vec![0x7F]));
    }

    #[test]
    fn wide_addresses_on_a_car_found_with_narrow_ones() {
        let wide = request("17FC007B", "17FE007B", "", "7B", "221E2C");
        assert_eq!(
            settings(&wide, '6').unwrap().into_values().collect::<Vec<_>>(),
            [
                "ATTP7", "ATCP17", "ATTA7B", "ATSHFC007B", "ATCRA17FE007B", "ATFCSH17FC007B",
                "ATFCSD300000", "ATFCSM1"
            ]
        );
        let reply = "17 FE 00 7B 05 62 1E 2C 01 F4 \r\r";
        assert_eq!(read_reply(reply, &wide), Reply::Data(vec![1, 0xF4]));
        // Cars from before CAN can't be asked.
        assert_eq!(settings(&request("7E0", "7E8", "", "", "221940"), '3'), None);
    }

    #[test]
    fn only_the_asked_computer_and_the_asked_question_count() {
        let oil = request("7E0", "7E8", "", "", "221940");
        for (raw, reply) in [
            ("NO DATA\r\r", Reply::Silent),
            ("7E9 04 62 19 40 5A \r\r", Reply::Silent),
            ("7E8 04 62 19 41 5A \r\r", Reply::Silent),
            ("7E8 03 7F 22 31 \r\r", Reply::Refused),
            // The rest of a long reply never came.
            ("7E8 10 14 62 19 40 01 02 03 \r\r", Reply::Silent),
            // A piece in the middle got lost.
            ("7E8 10 14 62 19 40 01 02 03 \r7E8 22 04 05 06 07 08 09 0A \r7E8 23 0B 0C 0D 0E 0F 10 11 \r\r", Reply::Silent),
            ("7E8 03 7F 22 78 \r7E8 04 62 19 40 5A \r\r", Reply::Data(vec![0x5A])),
        ] {
            assert_eq!(read_reply(raw, &oil), reply, "{raw}");
        }
    }

    #[test]
    fn an_adapter_that_cannot_filter_is_put_back_and_left_alone() {
        let script = [
            ("ATDPN", "A6\r\r"),
            ("ATSH7E0", "OK\r\r"),
            ("ATCRA7E8", "?\r\r"),
            ("ATAR", "OK\r\r"),
            ("ATSH7DF", "OK\r\r"),
        ];
        let (mut obd, log) = fake_obd(&script);
        obd.aim.to_everyone = Some(false);
        let oil = request("7E0", "7E8", "", "", "221940");
        assert_eq!(obd.ask_computer(&oil), Reply::Impossible);
        assert_eq!(log.lock().unwrap().last().unwrap(), "ATSH7DF");
        assert!(!obd.is_aimed());
    }

    /// The Bluetooth adapter sold as "ELM327 v1.5" that was tried on a 2018
    /// Encore and a 2013 Golf. The replies are the Encore's.
    #[test]
    fn an_adapter_that_asks_everyone_listens_to_the_right_one() {
        let standard = "7E8 06 41 00 BE 7F B8 13 \r\r";
        let script = [
            ("ATDPN", "A6\r\r"),
            ("ATSH7E7", "OK\r\r"),
            ("ATSH7DF", "OK\r\r"),
            ("0100", standard),
            ("ATCF7EA", "OK\r\r"),
            ("ATCM7FF", "OK\r\r"),
            ("ATCF7E8", "OK\r\r"),
            ("ATCM7F8", "OK\r\r"),
            ("221940", "7EA 04 62 19 40 3A \r\r"),
            ("010C", "7E8 04 41 0C 0A EC \r\r"),
        ];
        let (mut obd, log) = fake_obd(&script);
        let fluid = request("7E2", "7EA", "", "", "221940");
        assert_eq!(obd.ask_computer(&fluid), Reply::Data(vec![0x3A]));
        assert_eq!(obd.ask_computer(&fluid), Reply::Data(vec![0x3A]));
        let tire = request("241", "641", "", "", "225005");
        assert_eq!(obd.ask_computer(&tire), Reply::OutOfReach);
        assert_eq!(obd.rpm().value, 699.0);
        assert_eq!(
            *log.lock().unwrap(),
            [
                "ATDPN", "ATSH7E7", "0100", "ATSH7DF", "ATCF7EA", "ATCM7FF", "221940", "221940",
                "ATCF7E8", "ATCM7F8", "010C"
            ]
        );
        let test = obd.test_aim();
        assert!(test.works && test.to_everyone, "{test:?}");
    }

    #[test]
    fn a_quiet_car_does_not_settle_it() {
        let script = [("ATDPN", "A6\r\r"), ("ATSH7E7", "OK\r\r"), ("ATSH7DF", "OK\r\r"), ("0100", "NO DATA\r\r")];
        let (mut obd, _) = fake_obd(&script);
        assert!(!obd.sends_to_everyone());
        assert_eq!(obd.aim.to_everyone, None);
    }

    const QUIET: &str = "NO DATA\r\r";
    const ENGINE_0E: &str = "18 DA F1 0E 06 41 00 BE 3F A8 13 \r\r";

    /// A Honda whose engine is at 0E, and what it says besides.
    fn honda(more: &[(&str, &str)]) -> (OBD, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let mut script = vec![("ATDPN", "A7\r\r"), ("0100", ENGINE_0E)];
        for command in [
            "ATCP18", "ATAR", "ATSHDB33F1", "ATFCSM0", "ATFCSM1", "ATCF18DAF100", "ATCM1FFFFF00", "ATCM1FFFFFFF",
            "ATSHDA0EF1", "ATCRA18DAF10E", "ATFCSH18DA0EF1", "ATCF18DAF10E",
            "ATSHDA60F1", "ATCRA18DAF160", "ATFCSH18DA60F1", "ATCF18DAF160",
            "ATSHDA53F1", "ATCRA18DAF153", "ATFCSH18DA53F1", "ATCF18DAF153", "ATFCSD300000",
        ] {
            script.push((command, "OK\r\r"));
        }
        script.extend(more);
        fake_obd(&script)
    }

    fn sent(log: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
        log.lock().unwrap().iter().filter(|line| !line.starts_with("AT")).cloned().collect()
    }

    const VIN: &str = "1HGCR2F3XEA000000";
    const VIN_USUAL: &str = "18 DA F1 0E 10 14 49 02 01 31 48 47 \r18 DA F1 0E 21 43 52 32 46 33 58 45 \r18 DA F1 0E 22 41 30 30 30 30 30 30 \r\r";
    const VIN_MAKERS: &str = "18 DA F1 0E 10 14 62 F1 90 31 48 47 \r18 DA F1 0E 21 43 52 32 46 33 58 45 \r18 DA F1 0E 22 41 30 30 30 30 30 30 \r\r";

    #[test]
    fn a_vin_is_asked_another_way_only_when_the_usual_one_fails() {
        // Cut short, as when the engine never hears that it may send the rest
        let cut = "18 DA F1 0E 10 14 49 02 01 31 48 47 \r\r";
        for (more, asked) in [
            (&[("0902", VIN_USUAL)][..], &["0902"][..]),
            (&[("0902", cut), ("22F190", VIN_MAKERS)], &["0902", "22F190"]),
            (
                &[("0902", QUIET), ("22F190", QUIET), ("DA0EF1>0100", ENGINE_0E), ("DA0EF1>0902", VIN_USUAL)],
                &["0902", "22F190", "0100", "0100", "0100", "0902"],
            ),
            (
                &[("0902", QUIET), ("22F190", QUIET), ("DA0EF1>0902", QUIET), ("DA0EF1>22F190", VIN_MAKERS)],
                &["0902", "22F190", "0100", "0100", "0100", "0902", "22F190"],
            ),
        ] {
            let (mut obd, log) = honda(more);
            let vin = obd.get_vin().map(|vin| vin.get_vin().to_string());
            assert_eq!(vin.as_deref(), Some(VIN), "{more:?}");
            assert_eq!(sent(&log), asked, "{more:?}");
        }
    }

    #[test]
    fn a_car_with_no_vin_is_left_as_it_was() {
        let (mut obd, log) = honda(&[("0902", QUIET), ("22F190", QUIET), ("010C", "18 DA F1 0E 04 41 0C 1A F8 \r\r")]);
        assert!(obd.get_vin().is_none());
        assert!(sent(&log).len() < 10, "{:?}", sent(&log));
        assert_eq!(obd.rpm().value, 1726.0);
        assert!(!obd.is_aimed());
        let log = log.lock().unwrap();
        assert_eq!(log.iter().rfind(|line| line.starts_with("ATSH")).unwrap(), "ATSHDB33F1");

        // Cars from before CAN are only asked the usual way.
        let (mut obd, log) = fake_obd(&[("ATDPN", "A5\r\r"), ("0902", QUIET)]);
        assert!(obd.get_vin().is_none());
        assert_eq!(sent(&log), ["0902"]);
    }

    #[test]
    fn a_vin_from_a_car_with_short_addresses() {
        let vin = VIN_USUAL.replace("18 DA F1 0E", "7E8");
        let mut script = TAKES.to_vec();
        script.extend([
            ("0100", "7E8 06 41 00 BE 3F A8 13 \r\r"), ("0902", QUIET), ("22F190", QUIET), ("ATSH7E7", "OK\r\r"),
            ("7E7>0100", QUIET), ("7E0>0902", vin.as_str()),
        ]);
        let (mut obd, _) = fake_obd(&script);
        assert_eq!(obd.get_vin().map(|vin| vin.get_vin().to_string()).as_deref(), Some(VIN));
        assert_eq!(obd.rpm().value, 1726.0);
    }

    /// A 2015 Accord: the engine's computer ignores what is sent to it alone.
    #[test]
    fn an_engine_that_only_answers_everyone() {
        let (mut obd, log) = honda(&[
            ("DA0EF1>0100", QUIET), ("DA0EF1>22F190", QUIET), ("DA0EF1>222660", QUIET),
            ("222660", "18 DA F1 0E 05 62 26 60 01 02 \r\r"),
            ("DA60F1>227028", "18 DA F1 60 04 62 70 28 50 \r\r"),
            ("19022D", QUIET),
            ("010C", "18 DA F1 0E 04 41 0C 1A F8 \r\r"),
        ]);
        let engine = Request::wide("0E", "222660");
        assert_eq!(obd.ask_computer(&engine), Reply::Data(vec![1, 2]));
        let before = log.lock().unwrap().len();
        // Known now, so it costs one request.
        assert_eq!(obd.ask_computer(&engine), Reply::Data(vec![1, 2]));
        assert_eq!(log.lock().unwrap()[before..], ["222660"]);
        // The dashboard answers when asked alone, and isn't asked any other way.
        let dashboard = Request::wide("60", "227028");
        assert_eq!(obd.ask_computer(&dashboard), Reply::Data(vec![0x50]));
        assert_eq!(obd.ask_computer(&dashboard), Reply::Data(vec![0x50]));
        // One that isn't there is tried both ways.
        assert_eq!(obd.ask_computer(&Request::wide("53", "19022D")), Reply::Silent);
        assert_eq!(obd.rpm().value, 1726.0);
        let log = log.lock().unwrap();
        assert!(log.contains(&"ATCF18DAF100".to_string()) && log.contains(&"ATCM1FFFFF00".to_string()));
        assert_eq!(log.iter().filter(|line| *line == "227028").count(), 2);
        assert_eq!(log.iter().filter(|line| *line == "19022D").count(), 2);
    }

    #[test]
    fn where_the_engine_answers_alone_nobody_is_asked_twice() {
        // It has nothing to say to 0100, but refusing shows that it hears.
        for engine in [("DA0EF1>0100", ENGINE_0E), ("DA0EF1>22F190", "18 DA F1 0E 03 7F 22 31 \r\r")] {
            let (mut obd, log) = honda(&[("DA0EF1>0100", QUIET), engine, ("19022D", QUIET)]);
            assert_eq!(obd.ask_computer(&Request::wide("53", "19022D")), Reply::Silent);
            assert_eq!(sent(&log).iter().filter(|line| *line == "19022D").count(), 1);
            assert!(!log.lock().unwrap().iter().any(|line| line.starts_with("ATCF")));
        }
        // A car that is quiet shows nothing, so it's tried again later.
        let (mut obd, _) = honda(&[("0100", QUIET), ("19022D", QUIET)]);
        assert_eq!(obd.ask_computer(&Request::wide("53", "19022D")), Reply::Silent);
        assert!(obd.aim.only_everyone.is_empty());
    }

    #[test]
    fn the_test_of_a_honda_says_where_its_engine_is() {
        let (mut obd, _) = honda(&[("ATI", "ELM327 v1.5\r\r")]);
        let test = obd.test_aim();
        assert!(test.works && !test.to_everyone, "{test:?}");
        assert!(test.steps.iter().any(|step| step.starts_with("18DA0EF1 0100: 18 DA F1 0E")), "{test:?}");
        let (mut obd, _) = honda(&[("DA0EF1>0100", QUIET), ("DA0EF1>22F190", QUIET)]);
        let test = obd.test_aim();
        assert!(test.works && test.to_everyone, "{test:?}");
        assert!(!test.steps.concat().contains("22F190"));
    }
}
