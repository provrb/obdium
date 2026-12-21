//! Volkswagen's own transport protocol, TP 2.0. Cars of the group from about
//! 2003 to 2013 have computers, the engine's usually among them, that answer
//! maker requests only this way.
//!
//! It is a conversation: a channel is opened by asking on CAN id 200, the
//! computer names the ids to go on with, and every few frames are confirmed.
//! Inside it goes KWP 2000, of which only the requests in `READS` are ever
//! sent: starting a session to read in, reading one block of values, the
//! computer's part number and its stored faults. Nothing here can write,
//! clear or test anything, and the VIN (1A 90, or the engine's block 81) is
//! never asked for.
//!
//! The adapter has to send frames as they are, at their own length, and to
//! the id it is told. Whatever was set for that is undone by
//! `OBD::close_channel`.

use std::time::Duration;

use crate::computers::Reply;
use crate::maker::Request;
use crate::OBD;

/// Everything that is sent inside a channel, besides blocks (21 and their
/// number). Anything else is refused before it reaches the adapter.
const READS: [&str; 3] = ["1089", crate::idents::KWP_WHO, crate::idents::KWP_FAULTS];

fn reads(code: &str) -> bool {
    READS.contains(&code) || (code.len() == 4 && code.starts_with("21") && u8::from_str_radix(&code[2..], 16).is_ok())
}

/// The id every channel is asked for on. Who answers adds its own number.
pub const OPEN: &str = "200";
/// The id we tell the computer to send to.
const RECEIVE: &str = "300";
/// What the adapter waits for another frame, in units of 4 ms: 100 ms. The
/// computer repeats itself when a confirmation takes longer.
const WAIT: &str = "ATST19";
/// The same while asking for a channel: 16 ms. A computer that says yes hangs
/// up within about 200 ms unless the channel's timing follows at once, so the
/// adapter mustn't sit listening after the yes.
const SETUP_WAIT: &str = "ATST04";
/// How often to ask for a channel that is busy, and for one that is silent. A
/// Golf's engine just asked something the standard way refuses for about five
/// seconds, so a busy one is asked for up to eight.
const BUSY_TRIES: u32 = 16;
const SILENT_TRIES: u32 = 2;
const BUSY_PAUSE: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 500 });
/// How often to listen on when a reply isn't there or isn't whole yet.
const MOST_ROUNDS: u32 = 24;

/// An open channel.
#[derive(Debug)]
pub(crate) struct Channel {
    /// The computer's number, "01" for the engine
    computer: String,
    /// The number of the next frame we send, and of the next we expect
    sending: u8,
    expecting: u8,
    /// The computer agreed, and the adapter now sends to it.
    opened: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Failed {
    /// Nothing came back, or the channel was closed.
    Silent,
    /// The adapter can't do this.
    Adapter,
}

impl Request {
    /// For a computer that is spoken to this way: its number, like "01".
    pub fn tp20(&self) -> Option<&str> {
        let number = self.from.strip_prefix('2').filter(|rest| rest.len() == 2)?;
        let block = self.code.strip_prefix("21").and_then(|block| u8::from_str_radix(block, 16).ok());
        if block.is_some_and(|block| crate::blocks::identifies(number, block)) {
            return None;
        }
        (self.to == OPEN && self.code != "1089" && reads(&self.code)).then_some(number)
    }
}

/// The data of the frames from one id, in order.
fn frames(raw: &str, from: &str) -> Vec<Vec<u8>> {
    raw.split(['\r', '\n'])
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            if words.next()? != from {
                return None;
            }
            words.map(|word| u8::from_str_radix(word, 16).ok()).collect()
        })
        .filter(|frame: &Vec<u8>| !frame.is_empty() && frame.len() <= 8)
        .collect()
}

/// Replies as they come in.
#[derive(Default)]
struct Incoming {
    data: Vec<u8>,
    /// Those that are whole.
    messages: Vec<Vec<u8>>,
    closed: bool,
}

impl Incoming {
    /// Takes in what came. Returns the confirmation it asks for, if it does.
    fn take(&mut self, channel: &mut Channel, raw: &str) -> Option<String> {
        let mut confirm = None;
        let mut asked = false;
        for frame in frames(raw, RECEIVE) {
            match frame[0] >> 4 {
                // Data. Bit 0 set: the last frame. Bit 1 clear: confirm it.
                kind @ 0..=3 => {
                    let number = frame[0] & 0xF;
                    if number == channel.expecting {
                        channel.expecting = (number + 1) & 0xF;
                        self.data.extend(&frame[1..]);
                        if kind & 1 == 1 {
                            self.messages.extend(whole(&std::mem::take(&mut self.data)));
                        }
                    }
                    // Also one that came before: our confirmation was late.
                    if kind & 2 == 0 {
                        confirm = Some(());
                    }
                }
                // Are you still there?
                0xA if frame[0] == 0xA3 => asked = true,
                0xA if frame[0] == 0xA8 => self.closed = true,
                // Confirmations of ours, and answers to A0 and A3
                _ => {}
            }
        }
        match confirm {
            Some(()) => Some(format!("B{:X}", channel.expecting)),
            None => asked.then(|| "A10F8AFF32FF".into()),
        }
    }
}

/// A message without the two bytes of length in front. None if it isn't all
/// there.
fn whole(data: &[u8]) -> Option<Vec<u8>> {
    let (length, rest) = data.split_first_chunk::<2>()?;
    let length = usize::from(u16::from_be_bytes([length[0] & 0x7F, length[1]]));
    rest.get(..length).map(<[u8]>::to_vec)
}

impl OBD {
    /// Asks a computer for a block of values. Opens a channel to it first if
    /// there is none, and leaves it open for the next one.
    pub(crate) fn ask_block(&mut self, request: &Request, computer: &str) -> (Reply, String) {
        let mut raw = String::new();
        // A channel closes by itself after a moment without a word.
        for _ in 0..2 {
            let reused = self.channel.as_ref().is_some_and(|open| open.computer == computer);
            if !reused {
                self.close_channel();
                if let Err(failed) = self.open_channel(computer, &mut raw) {
                    self.close_channel();
                    let reply = if failed == Failed::Adapter { Reply::Impossible } else { Reply::Silent };
                    return (reply, raw);
                }
            }
            match self.talk(&request.code, &mut raw) {
                Ok(answer) => return (read_answer(&answer, &request.code), raw),
                Err(failed) => {
                    self.close_channel();
                    if failed == Failed::Adapter {
                        return (Reply::Impossible, raw);
                    }
                    if !reused {
                        break;
                    }
                }
            }
        }
        (Reply::Silent, raw)
    }

    /// Sends a line. What came back also goes in `raw`, in place of what did
    /// before.
    fn say(&mut self, line: &str, raw: &mut String) -> Result<String, Failed> {
        self.write_line(line.as_bytes()).map_err(|_| Failed::Silent)?;
        let reply = self.read_until(b'>').map_err(|_| Failed::Silent)?;
        raw.clone_from(&reply);
        if reply.contains('?') {
            // It doesn't know the command.
            Err(Failed::Adapter)
        } else if reply.contains("ERROR") {
            // It couldn't send it this once.
            Err(Failed::Silent)
        } else {
            Ok(reply)
        }
    }

    fn open_channel(&mut self, computer: &str, raw: &mut String) -> Result<(), Failed> {
        // Noted first: if any of this fails, all of it is undone.
        self.channel = Some(Channel { computer: computer.into(), sending: 0, expecting: 0, opened: false });
        // Hears 2xx (the yes) and 3xx (the channel) alike, so between the yes
        // and the channel's timing only where we send has to change.
        for setting in ["ATV1", "ATCAF0", "ATAT0", SETUP_WAIT, &format!("ATSH{OPEN}"), "ATCF200", "ATCM600"] {
            self.say(setting, raw)?;
        }
        let (mut silent, mut busy) = (0, 0);
        let ours = loop {
            let reply = self.say(&format!("{computer}C00010000301"), raw)?;
            let answer = frames(&reply, &format!("2{computer}")).pop();
            match answer.as_deref() {
                // Its id to listen on, then the one to send to
                Some([_, 0xD0, _, _, low, high, ..]) if high & 0xF0 == 0 => {
                    break format!("{:03X}", u16::from_be_bytes([*high, *low]));
                }
                Some(_) => {
                    busy += 1;
                    if busy == BUSY_TRIES {
                        return Err(Failed::Silent);
                    }
                    std::thread::sleep(BUSY_PAUSE);
                }
                None => {
                    silent += 1;
                    if silent == SILENT_TRIES {
                        return Err(Failed::Silent);
                    }
                }
            }
        };
        // Diagnostic ids start at 700. Anything lower could be the car's own
        // messages.
        if !("700"..="7FF").contains(&ours.as_str()) {
            return Err(Failed::Silent);
        }
        self.say(&format!("ATSH{ours}"), raw)?;
        if let Some(channel) = &mut self.channel {
            channel.opened = true;
        }
        // Up to 15 frames at a time, confirmed within 100 ms
        let reply = self.say("A00F8AFF32FF", raw)?;
        if !frames(&reply, RECEIVE).iter().any(|frame| frame[0] == 0xA1) {
            return Err(Failed::Silent);
        }
        self.say(WAIT, raw)?;
        // A session to read in. Some read without one, so a refusal is fine.
        self.talk("1089", raw)?;
        Ok(())
    }

    /// Sends a KWP 2000 request in the open channel and waits for its answer.
    fn talk(&mut self, request: &str, raw: &mut String) -> Result<Vec<u8>, Failed> {
        let mut channel = self.channel.take().ok_or(Failed::Silent)?;
        let answer = self.talk_in(&mut channel, request, raw);
        self.channel = Some(channel);
        answer
    }

    fn talk_in(&mut self, channel: &mut Channel, request: &str, raw: &mut String) -> Result<Vec<u8>, Failed> {
        if !reads(request) {
            return Err(Failed::Silent);
        }
        // One frame, the last one, to be confirmed.
        let mut line = format!("1{:X}{:04X}{request}", channel.sending, request.len() / 2);
        channel.sending = (channel.sending + 1) & 0xF;
        let mut incoming = Incoming::default();
        let mut answer = None;
        for _ in 0..MOST_ROUNDS {
            let reply = self.say(&line, raw)?;
            let confirm = incoming.take(channel, &reply);
            for message in incoming.messages.drain(..) {
                // "7F 21 78" means it needs longer.
                if !matches!(message[..], [0x7F, _, 0x78]) {
                    answer = Some(message);
                }
            }
            if incoming.closed {
                break;
            }
            line = match confirm {
                Some(confirm) => confirm,
                None if answer.is_some() => break,
                // The adapter only listens after it has sent something, and
                // "are you there" is always welcome.
                None => "A3".into(),
            };
        }
        answer.ok_or(Failed::Silent)
    }

    /// Ends the conversation and puts the adapter back.
    pub(crate) fn close_channel(&mut self) {
        let Some(channel) = self.channel.take() else { return };
        let mut raw = String::new();
        if channel.opened {
            let _ = self.say("A8", &mut raw);
        }
        for line in ["ATCAF1", "ATV0", "ATAT1", "ATST32", "ATAR", "ATCF7E8", "ATCM7F8", "ATSH7DF"] {
            if self.say(line, &mut raw).is_err() || !raw.contains("OK") {
                println!("the adapter did not take {line}");
            }
        }
    }
}

/// The data of a positive answer: after its service and what it repeats of
/// the request (the block's number, 9B; nothing for faults).
fn read_answer(answer: &[u8], code: &str) -> Reply {
    let asked: Vec<u8> = (0..code.len() / 2).filter_map(|i| u8::from_str_radix(&code[i * 2..i * 2 + 2], 16).ok()).collect();
    let Some((&service, rest)) = asked.split_first() else { return Reply::Silent };
    let repeated = if service == 0x18 { 0 } else { rest.len().min(1) };
    match answer {
        [answered, data @ ..] if *answered == service + 0x40 && data.starts_with(&rest[..repeated]) => {
            Reply::Data(data[repeated..].to_vec())
        }
        [0x7F, ..] => Reply::Refused,
        _ => Reply::Silent,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    /// The adapter and the two computers of a 2013 Golf 2.5. How channels are
    /// opened is what that car really answered, with the first two tries for
    /// the engine turned down. The rest follows the protocol.
    pub struct Golf {
        pub log: Arc<Mutex<Vec<String>>>,
        line: Vec<u8>,
        out: VecDeque<u8>,
        header: String,
        raw: bool,
        own_length: bool,
        /// Turns down this many requests for a channel.
        pub busy: u32,
        /// Doesn't know this adapter command.
        pub lacks: &'static str,
        /// The bus fails once, in the middle of a conversation.
        pub glitch: bool,
        /// Loses the first confirmation.
        pub loses_one: bool,
        /// Says nothing until asked whether it's there.
        pub slow: bool,
        session: bool,
        open: bool,
        /// Said yes to a channel and waits for its timing
        waiting: bool,
        number: u8,
        expects: u8,
        /// Frames not sent yet, and the last one until it's confirmed
        queue: VecDeque<Vec<u8>>,
        unconfirmed: Option<Vec<u8>>,
    }

    impl Golf {
        pub fn new() -> Self {
            Golf {
                log: Default::default(),
                line: vec![],
                out: VecDeque::new(),
                header: "7DF".into(),
                raw: false,
                own_length: false,
                busy: 2,
                lacks: "",
                glitch: false,
                loses_one: false,
                slow: false,
                session: false,
                open: false,
                waiting: false,
                number: 0,
                expects: 0,
                queue: VecDeque::new(),
                unconfirmed: None,
            }
        }

        fn queue_message(&mut self, message: &[u8]) {
            let mut data = (message.len() as u16).to_be_bytes().to_vec();
            data.extend(message);
            let count = data.len().div_ceil(7);
            for (place, piece) in data.chunks(7).enumerate() {
                let last = place + 1 == count;
                // Every third frame is to be confirmed, to have some.
                let kind = if last { 1 } else if place % 3 == 2 { 0 } else { 2 };
                let mut frame = vec![kind << 4 | self.number];
                frame.extend(piece);
                self.number = (self.number + 1) & 0xF;
                self.queue.push_back(frame);
            }
        }

        /// What it sends before it wants to hear something.
        fn send_queue(&mut self) -> Vec<Vec<u8>> {
            let mut sent = vec![];
            if let Some(frame) = &self.unconfirmed {
                return vec![frame.clone()];
            }
            while let Some(frame) = self.queue.pop_front() {
                sent.push(frame.clone());
                if frame[0] & 0x20 == 0 {
                    self.unconfirmed = Some(frame);
                    break;
                }
            }
            sent
        }

        fn kwp(&mut self, request: &[u8]) {
            match request {
                [0x10, 0x89] => {
                    self.session = true;
                    self.queue_message(&[0x50, 0x89]);
                }
                [0x21, _] if !self.session => self.queue_message(&[0x7F, 0x21, 0x80]),
                // 780 rpm, 90 degrees, and two fields it doesn't use
                [0x21, 1] => self.queue_message(&[0x61, 1, 1, 195, 20, 5, 10, 190, 37, 0, 0, 37, 0, 0]),
                [0x21, 3] => {
                    self.queue_message(&[0x7F, 0x21, 0x78]);
                    let mut long = vec![0x61, 3];
                    long.extend((0..48).map(|byte| byte as u8));
                    self.queue_message(&long);
                }
                [0x1A, 0x9B] => {
                    let mut who = vec![0x5A, 0x9B];
                    who.extend(b"07K906055CL 0010");
                    who.extend([3, 0, 0, 0x7B, 0, 0, 0, 0, 0, 0]);
                    who.extend(b"2.5l R5/4V    ");
                    self.queue_message(&who);
                }
                // One fault, misfires, stored but not present
                [0x18, 0x02, 0xFF, 0x00] => self.queue_message(&[0x58, 1, 0x41, 0x2C, 0x28]),
                _ => self.queue_message(&[0x7F, request[0], 0x31]),
            }
        }

        fn frame(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
            match data {
                [computer @ 1..=2, 0xC0, 0, 0x10, 0, 3, 1] if self.header == "200" => {
                    let (from, to) = ([1u8, 2][usize::from(computer - 1)], [0x40, 0x60][usize::from(computer - 1)]);
                    if self.busy > 0 {
                        self.busy -= 1;
                        return vec![vec![from, 0, 0xD7, 0, 0, to, 7, 1]];
                    }
                    (self.open, self.session, self.number, self.expects) = (true, false, 0, 0);
                    self.waiting = true;
                    self.queue.clear();
                    self.unconfirmed = None;
                    vec![vec![from, 0, 0xD0, 0, 3, to, 7, 1]]
                }
                _ if !self.open || !["740", "760"].contains(&self.header.as_str()) => vec![],
                [0xA0, ..] => vec![vec![0xA1, 0x0F, 0x8A, 0xFF, 0x4A, 0xFF]],
                [0xA3] => {
                    let mut all = vec![vec![0xA1, 0x0F, 0x8A, 0xFF, 0x4A, 0xFF]];
                    all.extend(self.send_queue());
                    all
                }
                [0xA8] => {
                    self.open = false;
                    vec![vec![0xA8]]
                }
                [confirm] if confirm >> 4 == 0xB => {
                    let right = self.unconfirmed.as_ref().is_some_and(|f| (f[0] + 1) & 0xF == confirm & 0xF);
                    if right && !std::mem::take(&mut self.loses_one) {
                        self.unconfirmed = None;
                    }
                    self.send_queue()
                }
                [head, 0, length, request @ ..] if head >> 4 == 1 => {
                    assert_eq!(head & 0xF, self.expects, "the frames we send are numbered");
                    assert_eq!(usize::from(*length), request.len());
                    self.expects = (self.expects + 1) & 0xF;
                    self.kwp(request);
                    let mut all = vec![vec![0xB0 | self.expects]];
                    if !self.slow {
                        all.extend(self.send_queue());
                    }
                    all
                }
                _ => panic!("the car was sent {data:02X?}"),
            }
        }

        fn answer(&mut self, line: &str) -> String {
            // Like the real one: after its yes, anything but a new header
            // before the channel's timing and it hangs up.
            if std::mem::take(&mut self.waiting) {
                if line.starts_with("ATSH") {
                    self.waiting = true;
                } else if !line.starts_with("A0") {
                    self.open = false;
                }
            }
            if !self.lacks.is_empty() && line.starts_with(self.lacks) {
                return "?".into();
            }
            if let Some(setting) = line.strip_prefix("AT") {
                match setting {
                    "DPN" => return "A6".into(),
                    "CAF0" => self.raw = true,
                    "CAF1" => self.raw = false,
                    "V1" => self.own_length = true,
                    "V0" => self.own_length = false,
                    _ => {
                        if let Some(header) = setting.strip_prefix("SH") {
                            self.header = header.into();
                        }
                    }
                }
                return "OK".into();
            }
            if !self.raw {
                return match (line, self.header.as_str()) {
                    ("0100", "7DF" | "7E0") => "7E8 06 41 00 BE 3E A8 13".into(),
                    ("010C", "7DF") => "7E8 04 41 0C 0C 30".into(),
                    _ => "NO DATA".into(),
                };
            }
            assert!(self.own_length, "frames were padded");
            let data: Vec<u8> = (0..line.len() / 2).map(|i| u8::from_str_radix(&line[i * 2..i * 2 + 2], 16).unwrap()).collect();
            let opening = self.header == OPEN;
            if !opening && data[0] >> 4 == 1 && std::mem::take(&mut self.glitch) {
                return "CAN ERROR".into();
            }
            let sent: Vec<String> = self
                .frame(&data)
                .into_iter()
                .map(|frame| {
                    let (from, data) = if opening { (0x200 + u16::from(frame[0]), &frame[1..]) } else { (0x300, &frame[..]) };
                    let bytes: Vec<String> = data.iter().map(|byte| format!("{byte:02X}")).collect();
                    format!("{from:03X} {}", bytes.join(" "))
                })
                .collect();
            if sent.is_empty() { "NO DATA".into() } else { sent.join(" \r") }
        }
    }

    impl Read for Golf {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let count = buffer.len().min(self.out.len());
            for (to, byte) in buffer.iter_mut().zip(self.out.drain(..count)) {
                *to = byte;
            }
            Ok(count)
        }
    }

    impl Write for Golf {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            for &byte in bytes {
                if byte != b'\r' {
                    self.line.push(byte);
                    continue;
                }
                let line = String::from_utf8(std::mem::take(&mut self.line)).unwrap();
                self.log.lock().unwrap().push(line.clone());
                let answer = self.answer(&line);
                self.out.extend(format!("{answer} \r\r>").bytes());
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl crate::link::Link for Golf {
        fn name(&self) -> Option<String> {
            None
        }
        fn set_timeout(&mut self, _: Duration) {}
        fn clear(&mut self) {
            self.out.clear();
        }
    }

    pub fn block(computer: &str, number: u8) -> Request {
        Request {
            to: OPEN.into(),
            from: format!("2{computer}"),
            extended: String::new(),
            tester: String::new(),
            code: format!("21{number:02X}"),
        }
    }

    const FIRST: [u8; 12] = [1, 195, 20, 5, 10, 190, 37, 0, 0, 37, 0, 0];

    #[test]
    fn reads_blocks_in_one_conversation_and_puts_the_adapter_back() {
        let golf = Golf::new();
        let log = golf.log.clone();
        let mut obd = OBD::with_link(golf);
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Data(FIRST.to_vec()));
        assert_eq!(obd.ask_computer(&block("01", 2)), Reply::Refused);
        // "Wait" first, then more frames than go without a confirmation
        assert_eq!(obd.ask_computer(&block("01", 3)), Reply::Data((0..48).collect()));
        // More requests than there are frame numbers
        for _ in 0..20 {
            assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Data(FIRST.to_vec()));
        }
        let asked = |what: &str| log.lock().unwrap().iter().filter(|line| *line == what).count();
        assert_eq!((asked("01C00010000301"), asked("A8")), (3, 0));
        assert_eq!(obd.ask_computer(&block("02", 1)), Reply::Data(FIRST.to_vec()));
        assert_eq!((asked("02C00010000301"), asked("A8")), (1, 1));
        // An ordinary request closes it first.
        assert_eq!(obd.rpm().value, 780.0);
        let log = log.lock().unwrap();
        let end: Vec<&str> = log.iter().rev().take(10).rev().map(String::as_str).collect();
        assert_eq!(end, ["A8", "ATCAF1", "ATV0", "ATAT1", "ATST32", "ATAR", "ATCF7E8", "ATCM7F8", "ATSH7DF", "010C"]);
    }

    #[test]
    fn a_late_confirmation_and_a_slow_computer() {
        for (loses_one, slow) in [(true, false), (false, true), (true, true)] {
            let mut obd = OBD::with_link(Golf { loses_one, slow, busy: 0, ..Golf::new() });
            assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Data(FIRST.to_vec()));
            assert_eq!(obd.ask_computer(&block("01", 3)), Reply::Data((0..48).collect()));
        }
    }

    #[test]
    fn one_error_on_the_bus_does_not_write_a_computer_off() {
        let mut obd = OBD::with_link(Golf { glitch: true, busy: 0, ..Golf::new() });
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Silent);
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Data(FIRST.to_vec()));
    }

    #[test]
    fn a_computer_that_never_agrees() {
        let golf = Golf { busy: 100, ..Golf::new() };
        let log = golf.log.clone();
        let mut obd = OBD::with_link(golf);
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Silent);
        let log = log.lock().unwrap();
        // Nothing to hang up on, and the adapter is put back.
        assert!(!log.contains(&"A8".to_string()));
        assert_eq!(log.last().unwrap(), "ATSH7DF");
    }

    #[test]
    fn an_adapter_that_cannot_send_short_frames() {
        let golf = Golf { lacks: "ATV1", ..Golf::new() };
        let log = golf.log.clone();
        let mut obd = OBD::with_link(golf);
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Impossible);
        assert!(log.lock().unwrap().iter().all(|line| !line.starts_with("01C0")));
        assert_eq!(obd.rpm().value, 780.0);
    }

    #[test]
    fn a_channel_that_closed_by_itself_is_opened_again() {
        let mut obd = OBD::with_link(Golf { busy: 0, ..Golf::new() });
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Data(FIRST.to_vec()));
        // As if the computer had moved on: our numbers mean nothing to it.
        obd.channel = Some(Channel { computer: "01".into(), sending: 2, expecting: 9, opened: true });
        assert_eq!(obd.ask_computer(&block("01", 1)), Reply::Data(FIRST.to_vec()));
    }

    /// Everything a check does, for the Golf this was made for.
    #[test]
    fn a_whole_check_finds_the_blocks() {
        use crate::{maker::find, scalar::UnitPreferences, survey::Survey};
        let list = find("Volkswagen", "Golf", Some(2013)).unwrap().unwrap();
        let mut obd = OBD::with_link(Golf::new());
        let mut survey = Survey::default();
        let mut found = Vec::new();
        for index in list.to_try().0 {
            let request = &list.requests[index];
            if survey.skips(request) {
                continue;
            }
            let (reply, raw) = obd.ask_computer_raw(request);
            survey.heard(request, &reply, &raw);
            if let Reply::Data(data) = reply {
                for reading in list.filled_by(index) {
                    if let Some(value) = reading.decode(&data, UnitPreferences::default()) {
                        found.push(format!("{}: {} {}", reading.name, value.value, value.unit));
                    }
                }
            }
        }
        for expected in ["Engine block 1, value 1: 780 RPM", "Engine block 1, value 2: 90 °C", "Transmission block 1, value 1: 780 RPM"] {
            assert!(found.iter().any(|one| one == expected), "{expected}: {found:?}");
        }
        assert!(!found.iter().any(|one| one.starts_with("Engine block 1, value 3")));
        assert_eq!(survey.computers().answered, 2);
        // What the log keeps says nothing about the values.
        assert!(survey.asked().contains(&"200-01 2101 answered".to_string()));
        assert_eq!(obd.rpm().value, 780.0);
        // The window gets the list without them.
        assert!(!serde_json::to_string(&list).unwrap().contains("block 1,"));
    }

    #[test]
    fn says_who_it_is_and_what_faults_it_has() {
        let golf = Golf { busy: 0, ..Golf::new() };
        let log = golf.log.clone();
        let mut obd = OBD::with_link(golf);
        let who = block("01", 1);
        let who = Request { code: "1A9B".into(), ..who };
        let Reply::Data(data) = obd.ask_computer(&who) else { panic!() };
        assert_eq!(crate::idents::decode(crate::idents::Text::Part { first: 0, length: 12 }, &data).as_deref(), Some("07K 906 055 CL"));
        let faults = Request { code: "1802FF00".into(), ..who.clone() };
        assert_eq!(obd.ask_computer(&faults), Reply::Data(vec![1, 0x41, 0x2C, 0x28]));
        // Never anything that isn't on the list, the VIN least of all
        let vin = Request { code: "1A90".into(), ..who };
        assert_eq!(vin.tp20(), None);
        // Refused before anything reaches the adapter, not sent as it is.
        let sent = log.lock().unwrap().len();
        assert_eq!(obd.ask_computer(&vin), Reply::Refused);
        assert_eq!(obd.ask_computer(&block("01", 81)), Reply::Refused);
        assert_eq!(obd.ask_computer(&Request { code: "2211".into(), ..block("01", 1) }), Reply::Refused);
        assert_eq!(log.lock().unwrap().len(), sent);
    }

    #[test]
    fn only_blocks_go_this_way() {
        assert_eq!(block("01", 3).tp20(), Some("01"));
        for (to, from, code) in [("200", "201", "2103FF"), ("200", "201", "1089"), ("200", "201", "2211"), ("7E0", "7E8", "2103"), ("201", "201", "2103")] {
            let request = Request { to: to.into(), from: from.into(), code: code.into(), ..block("01", 1) };
            assert_eq!(request.tp20(), None, "{to} {from} {code}");
        }
    }
}
