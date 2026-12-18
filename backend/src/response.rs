use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crate::diagnostics::{whole_messages, Framing};
use crate::scalar::Scalar;

/// The adapter's answer to one request.
#[derive(Debug, Default, Clone)]
pub struct Response {
    /// The adapter's text, as it came.
    pub(crate) raw_response: Option<String>,

    /// The same without line breaks, for adapter commands.
    pub(crate) formatted_response: Option<String>,

    /// The data bytes of the car's answer, without service and PID. Empty if
    /// it had none.
    data: Vec<u8>,

    /// Set when a byte is read that the car didn't send.
    missed: Arc<AtomicBool>,
}

/// The data bytes of every computer's answer to `request`, the engine's
/// first. Answers to something else, refusals (`7F`) and answers with a piece
/// missing are left out.
pub(crate) fn answers(request: &str, raw: &str) -> Vec<(String, Vec<u8>)> {
    let digits: String = request.chars().filter(char::is_ascii_hexdigit).collect();
    let mut asked: Vec<u8> = (0..digits.len() / 2)
        .filter_map(|i| u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16).ok())
        .collect();
    let Some(service) = asked.first_mut() else {
        return Vec::new();
    };
    *service = service.wrapping_add(0x40);

    let mut found: Vec<(String, Vec<u8>)> = whole_messages(raw)
        .into_iter()
        .filter_map(|(ecu, payload, framing)| {
            // Without headers, a single frame keeps its length byte in front.
            let payload = match (framing, payload.first()) {
                (Framing::Bare, Some(len)) if *len as usize == payload.len() - 1 => &payload[1..],
                _ => &payload[..],
            };
            let data = payload.strip_prefix(&asked[..])?;
            (!data.is_empty()).then(|| (ecu, data.to_vec()))
        })
        .collect();
    // The gearbox often answers the same requests, and sometimes first. The
    // engine is 7E8, or address 10 where addresses are two digits.
    found.sort_by_key(|(ecu, _)| !matches!(ecu.as_str(), "7E8" | "10"));
    found
}

impl Response {
    /// What the adapter said to something that isn't a request to the car.
    pub fn text(raw: String) -> Self {
        Self {
            formatted_response: Some(raw.replace(['\r', '\n'], "")),
            raw_response: Some(raw),
            ..Default::default()
        }
    }

    /// The answer to `request`, e.g. `010C` or `221154`.
    pub fn answer(request: &str, raw: String) -> Self {
        let data = answers(request, &raw).into_iter().next();
        Self {
            data: data.map(|(_, data)| data).unwrap_or_default(),
            ..Self::text(raw)
        }
    }

    pub fn no_data() -> Self {
        Self::text("NO DATA".to_string())
    }

    /// The reading `op` works out, or no data if the car sent none or fewer
    /// bytes than it takes.
    pub fn map_no_data<F>(self, op: F) -> Scalar
    where
        F: FnOnce(Self) -> Scalar,
    {
        if self.data.is_empty() {
            return Scalar::no_data();
        }

        let missed = Arc::clone(&self.missed);
        missed.store(false, Ordering::Relaxed);
        let value = op(self);
        if missed.load(Ordering::Relaxed) {
            return Scalar::no_data();
        }
        value
    }

    pub fn full_response(&self) -> Option<String> {
        self.formatted_response.clone()
    }

    pub fn raw_response(&self) -> Option<String> {
        self.raw_response.clone()
    }

    /// How many data bytes the car sent.
    pub fn payload_size(&self) -> usize {
        self.data.len()
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    fn byte(&self, at: usize) -> f32 {
        match self.data.get(at) {
            Some(byte) => f32::from(*byte),
            None => {
                self.missed.store(true, Ordering::Relaxed);
                0.0
            }
        }
    }

    pub fn a_value(&self) -> f32 {
        self.byte(0)
    }

    pub fn b_value(&self) -> f32 {
        self.byte(1)
    }

    pub fn c_value(&self) -> f32 {
        self.byte(2)
    }

    pub fn d_value(&self) -> f32 {
        self.byte(3)
    }

    pub fn e_value(&self) -> f32 {
        self.byte(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;
    use crate::scalar::Unit;
    use crate::OBD;

    fn read(request: &str, reply: &str, get: fn(&mut OBD) -> Scalar) -> Option<f32> {
        let value = get(&mut fake_obd(&[(request, reply)]).0);
        (value.unit != Unit::NoData).then_some(value.value)
    }

    /// The old parser took the computer's name out of the text, data and all:
    /// 1530 rpm is 17 E8, and lost its 7E8.
    #[test]
    fn every_engine_speed_on_every_protocol() {
        for (protocol, before, after) in [
            ("CAN", "7E8 04 ", " \r\r"),
            ("CAN, filled up", "7E8 04 ", " AA AA AA \r\r"),
            ("CAN, long ids", "18 DA F1 10 04 ", " \r\r"),
            ("ISO 9141 and J1850", "48 6B 10 ", " C4 \r\r"),
            ("J1850 PWM", "41 6B 10 ", " C4 \r\r"),
            ("KWP", "84 F1 10 ", " C4 \r\r"),
            ("KWP, length apart", "80 F1 10 04 ", " C4 \r\r"),
            ("first connection", "BUS INIT: OK\r48 6B 10 ", " C4 \r\r"),
            ("no headers", "", " \r\r"),
        ] {
            for raw in (0..=0xFFFFu32).step_by(8) {
                let reply = format!("{before}41 0C {:02X} {:02X}{after}", raw >> 8, raw & 0xFF);
                let answer = Response::answer("010C", reply.clone());
                assert_eq!(answer.data(), [(raw >> 8) as u8, raw as u8], "{protocol}: {reply}");
            }
        }
        assert_eq!(read("010C", "7E8 04 41 0C 17 E8 \r\r", |o| o.rpm()), Some(1530.0));
        assert_eq!(read("0105", "48 6B 10 41 05 7B C4 \r\r", |o| o.coolant_temp()), Some(83.0));
    }

    #[test]
    fn anything_but_a_whole_answer_is_no_data() {
        for reply in [
            "7E8 03 7F 01 12 \r\r",
            "7F 01 12 \r\r",
            "7E8 04 41 0C 1A \r\r",
            "7E8 03 41 0C 1A \r\r",
            "7E8 04 41 \r\r",
            "7E8 03 41 05 7B \r\r",
            "7E8 04 41 0D 1A F8 \r\r",
            "7E8 04 41 0C 1A F8 <DATA ERROR\r\r",
            "NO DATA\r\r",
            "STOPPED\r\r",
            "CAN ERROR\r\r",
            "BUS INIT: ...ERROR\r\r",
            "?\r\r",
            "",
        ] {
            assert_eq!(read("010C", reply, |o| o.rpm()), None, "{reply:?}");
        }
    }

    #[test]
    fn the_engine_answers_for_the_car() {
        let reply = "7E9 04 41 0C 00 00 \r7E8 04 41 0C 1A F8 \r\r";
        assert_eq!(read("010C", reply, |o| o.rpm()), Some(1726.0));
        // Only the gearbox has it: then it is the gearbox's.
        assert_eq!(read("0105", "7E9 03 41 05 7B \r\r", |o| o.coolant_temp()), Some(83.0));
        // A refusal doesn't hide an answer.
        let reply = "7E9 03 7F 01 12 \r7E8 04 41 0C 1A F8 \r\r";
        assert_eq!(read("010C", reply, |o| o.rpm()), Some(1726.0));
    }

    #[test]
    fn other_services() {
        assert_eq!(Response::answer("221154", "7E8 04 62 11 54 7B \r".into()).data(), [0x7B]);
        assert_eq!(Response::answer("22 11 54", "7E8 04 62 11 54 7B \r".into()).data(), [0x7B]);
        assert_eq!(Response::answer("2101", "7E8 04 61 01 0A 0B \r".into()).data(), [0x0A, 0x0B]);
        assert!(Response::answer("ATRV", "12.6V\r".into()).data().is_empty());
    }
}
