//! Service 06: the results of the tests the car runs on its own parts, with
//! the limits the maker set. Misfire counts per cylinder live here, and so do
//! parts that still pass but only just.
//!
//! Only cars that use CAN (2008 and newer, some from 2004) answer in the
//! standard form read here. On older ones every maker had its own numbering.

use serde::Serialize;

use crate::diagnostics::{whole_messages, Framing};
use crate::OBD;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Passed,
    Failed,
    /// The car sends all zeros for a test that has not run since the codes
    /// were cleared.
    NotRun,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorTest {
    /// The computer that ran it, e.g. `7E8`.
    pub ecu: String,
    pub monitor_id: u8,
    pub test_id: u8,
    /// What was tested: "Catalyst, bank 1".
    pub monitor: String,
    /// What was measured. Empty when the maker numbered the test itself.
    pub test: &'static str,
    pub value: f64,
    /// `None` where the limit is the end of the scale, which is how a car
    /// says there is none.
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: &'static str,
    /// Digits after the decimal point worth showing.
    pub decimals: u8,
    pub outcome: Outcome,
    /// For misfire counts: the cylinder, or 0 for all of them together.
    pub cylinder: Option<u8>,
}

/// What a monitor number stands for (SAE J1979, appendix D).
fn monitor_name(id: u8) -> String {
    let sensor = |what: &str, n: u8| format!("{what}, bank {} sensor {}", n / 4 + 1, n % 4 + 1);
    let bank = |what: &str, n: u8| format!("{what}, bank {}", n + 1);
    match id {
        0x01..=0x10 => sensor("Oxygen sensor", id - 0x01),
        0x21..=0x24 => bank("Catalyst", id - 0x21),
        0x31..=0x34 => bank("Exhaust gas recirculation", id - 0x31),
        0x35..=0x38 => bank("Variable valve timing", id - 0x35),
        0x39 => "Fuel vapour leak, cap off or 0.150 in".into(),
        0x3A => "Fuel vapour leak, 0.090 in".into(),
        0x3B => "Fuel vapour leak, 0.040 in".into(),
        0x3C => "Fuel vapour leak, 0.020 in".into(),
        0x3D => "Fuel vapour purge flow".into(),
        0x41..=0x50 => sensor("Oxygen sensor heater", id - 0x41),
        0x61..=0x64 => bank("Heated catalyst", id - 0x61),
        0x71..=0x74 => format!("Secondary air {}", id - 0x70),
        0x81..=0x84 => bank("Fuel system", id - 0x81),
        0x85..=0x86 => bank("Boost pressure control", id - 0x85),
        0x90..=0x91 => bank("NOx adsorber", id - 0x90),
        0x98..=0x99 => bank("NOx catalyst", id - 0x98),
        0xA1 => "Misfire, all cylinders".into(),
        0xA2..=0xAD => format!("Misfire, cylinder {}", id - 0xA1),
        0xB0..=0xB1 => bank("Particulate filter", id - 0xB0),
        0xE1..=0xFF => format!("Maker's own monitor {id:02X}"),
        _ => format!("Monitor {id:02X}"),
    }
}

fn test_name(monitor: u8, test: u8) -> &'static str {
    match (monitor, test) {
        (0x01..=0x10, 0x01) => "Rich to lean threshold voltage",
        (0x01..=0x10, 0x02) => "Lean to rich threshold voltage",
        (0x01..=0x10, 0x03) => "Low voltage for switch time",
        (0x01..=0x10, 0x04) => "High voltage for switch time",
        (0x01..=0x10, 0x05) => "Rich to lean switch time",
        (0x01..=0x10, 0x06) => "Lean to rich switch time",
        (0x01..=0x10, 0x07) => "Lowest voltage",
        (0x01..=0x10, 0x08) => "Highest voltage",
        (0x01..=0x10, 0x09) => "Time between switches",
        (0x01..=0x10, 0x0A) => "Sensor period",
        (0xA1..=0xAD, 0x0B) => "Average over the last 10 drives",
        (0xA1..=0xAD, 0x0C) => "This drive, or the last one",
        _ => "",
    }
}

/// How to read the two value bytes: multiplier, offset, unit (SAE J1979,
/// appendix E). From 0x80 up the number is signed. `None` for a number the
/// standard does not define; its value is shown as sent, which still says
/// whether it is inside the limits.
fn scaling(id: u8) -> Option<(f64, f64, &'static str)> {
    let plain = |factor, unit| Some((factor, 0.0, unit));
    match id {
        0x01 | 0x24 | 0x2B | 0x81 => plain(1.0, ""),
        0x02 | 0x82 => plain(0.1, ""),
        0x03 | 0x83 => plain(0.01, ""),
        0x04 | 0x84 => plain(0.001, ""),
        0x05 | 0x85 => plain(0.0000305, ""),
        0x06 | 0x86 => plain(0.000305, ""),
        0x07 => plain(0.25, "rpm"),
        0x08 => plain(0.01, "km/h"),
        0x09 => plain(1.0, "km/h"),
        0x0A | 0x8A => plain(0.122, "mV"),
        0x0B | 0x8B => plain(0.001, "V"),
        0x0C | 0x8C => plain(0.01, "V"),
        0x0D | 0x8D => plain(0.00390625, "mA"),
        0x0E | 0x8E => plain(0.001, "A"),
        0x0F => plain(0.01, "A"),
        0x10 | 0x90 => plain(1.0, "ms"),
        0x11 => plain(100.0, "ms"),
        0x12 => plain(1.0, "s"),
        0x13 => plain(1.0, "mΩ"),
        0x14 => plain(1.0, "Ω"),
        0x15 => plain(1.0, "kΩ"),
        0x16 => Some((0.1, -40.0, "°C")),
        0x17 => plain(0.01, "kPa"),
        0x18 => plain(0.0117, "kPa"),
        0x19 => plain(0.079, "kPa"),
        0x1A => plain(1.0, "kPa"),
        0x1B => plain(10.0, "kPa"),
        0x1C | 0x9C => plain(0.01, "°"),
        0x1D | 0x9D => plain(0.5, "°"),
        0x1E => plain(0.0000305, "λ"),
        0x1F => plain(0.05, ":1"),
        0x20 => plain(0.00390625, ""),
        0x21 => plain(1.0, "mHz"),
        0x22 => plain(1.0, "Hz"),
        0x23 => plain(1.0, "kHz"),
        0x25 => plain(1.0, "km"),
        0x26 => plain(0.1, "mV/ms"),
        0x27 => plain(0.01, "g/s"),
        0x28 | 0xA8 => plain(1.0, "g/s"),
        0x29 | 0xA9 => plain(0.25, "Pa/s"),
        0x2A => plain(0.001, "kg/h"),
        0x2C => plain(0.01, "g/cyl"),
        0x2D | 0xAD => plain(0.01, "mg/stroke"),
        0xAE => plain(0.1, "mg/stroke"),
        0x2F | 0xAF => plain(0.01, "%"),
        0x30 => plain(0.001526, "%"),
        0xB0 => plain(0.003052, "%"),
        0x31 => plain(0.001, "L"),
        0x32 => plain(0.0000305, "in"),
        0x33 => plain(0.00024414, "λ"),
        0x34 => plain(1.0, "min"),
        0x35 => plain(10.0, "ms"),
        0x36 => plain(0.01, "g"),
        0x37 => plain(0.1, "g"),
        0x38 => plain(1.0, "g"),
        0x39 => Some((0.01, -327.68, "%")),
        0x96 => plain(0.1, "°C"),
        0x99 => plain(0.1, "kPa"),
        0xB1 => plain(2.0, "mV/s"),
        0xFC => plain(0.01, "kPa"),
        0xFD => plain(0.001, "kPa"),
        0xFE => plain(0.25, "Pa"),
        _ => None,
    }
}

/// One result: monitor, test, scaling, value, lowest and highest allowed.
fn decode_record(ecu: &str, record: &[u8]) -> MonitorTest {
    let (monitor, test, scale) = (record[0], record[1], record[2]);
    let signed = scale >= 0x80;
    let number = |at: usize| {
        let bytes = [record[at], record[at + 1]];
        if signed {
            i16::from_be_bytes(bytes) as i32
        } else {
            u16::from_be_bytes(bytes) as i32
        }
    };
    let (value, min, max) = (number(3), number(5), number(7));
    let (factor, offset, unit) = scaling(scale).unwrap_or((1.0, 0.0, ""));
    let convert = |number: i32| number as f64 * factor + offset;

    MonitorTest {
        ecu: ecu.to_string(),
        monitor_id: monitor,
        test_id: test,
        monitor: monitor_name(monitor),
        test: test_name(monitor, test),
        value: convert(value),
        min: (min != if signed { i16::MIN as i32 } else { 0 }).then(|| convert(min)),
        max: (max != if signed { i16::MAX as i32 } else { u16::MAX as i32 }).then(|| convert(max)),
        unit,
        decimals: (-factor.log10().floor()).clamp(0.0, 4.0) as u8,
        // Compared as sent, so rounding can't turn a pass into a fail.
        outcome: if (value, min, max) == (0, 0, 0) {
            Outcome::NotRun
        } else if (min..=max).contains(&value) {
            Outcome::Passed
        } else {
            Outcome::Failed
        },
        cylinder: matches!((monitor, test), (0xA1..=0xAD, 0x0B | 0x0C)).then(|| monitor - 0xA1),
    }
}

/// The results in a reply to `06 <monitor>`, from every computer.
fn decode_results(raw: &str, monitor: u8) -> Vec<MonitorTest> {
    whole_messages(raw)
        .iter()
        .filter(|(_, bytes, framing)| *framing != Framing::Legacy && bytes.first() == Some(&0x46))
        .flat_map(|(ecu, bytes, _)| {
            let records = bytes[1..].chunks_exact(9);
            // A frame lost on the way shifts everything after it, so a reply
            // that does not add up is not used at all.
            let whole = records.remainder().is_empty() && records.clone().all(|r| r[0] == monitor);
            records.filter(move |_| whole).map(move |record| decode_record(ecu, record))
        })
        .collect()
}

/// Bit for each of the 32 monitors after `base` that any computer has.
fn decode_supported(raw: &str, base: u8) -> u32 {
    whole_messages(raw)
        .iter()
        .filter_map(|(_, bytes, framing)| match bytes[..] {
            [0x46, at, a, b, c, d] if at == base && *framing != Framing::Legacy => {
                Some(u32::from_be_bytes([a, b, c, d]))
            }
            _ => None,
        })
        .fold(0, |all, one| all | one)
}

impl OBD {
    /// The monitors the car keeps results for.
    pub fn supported_monitors(&mut self) -> Vec<u8> {
        let mut monitors = Vec::new();
        for base in (0..=0xE0u8).step_by(0x20) {
            let raw = self.request_raw(&format!("06{base:02X}"));
            let bits = decode_supported(&raw, base);
            // The last bit stands for the next list, not for a monitor.
            monitors.extend((1..32).filter(|n| bits & (1 << (32 - n)) != 0).map(|n| base + n as u8));
            if bits & 1 == 0 {
                break;
            }
        }
        monitors
    }

    /// Every result the car keeps. Takes a request per monitor, so a few
    /// seconds in all.
    pub fn monitor_tests(&mut self) -> Vec<MonitorTest> {
        let mut results = Vec::new();
        for monitor in self.supported_monitors() {
            if !self.is_connected() {
                break;
            }
            let raw = self.request_raw(&format!("06{monitor:02X}"));
            results.extend(decode_results(&raw, monitor));
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;

    #[test]
    fn reads_misfire_counts_per_cylinder() {
        // Cylinder 3: 2 on average, 37 this drive, 0 to 65535 allowed.
        let raw = "7E8 10 13 46 A4 0B 24 00 02 \r7E8 21 00 00 FF FF A4 0C 24 \r7E8 22 00 25 00 00 FF FF 00 \r\r";
        let results = decode_results(raw, 0xA4);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].test, "Average over the last 10 drives");
        assert_eq!((results[1].cylinder, results[1].value), (Some(3), 37.0));
        assert_eq!(results[1].monitor, "Misfire, cylinder 3");
        assert_eq!((results[1].min, results[1].max), (None, None));
        assert_eq!(results[1].outcome, Outcome::Passed);
    }

    #[test]
    fn applies_scaling_sign_and_limits() {
        // 0.365 V allowed 0 to 0.400 V.
        let record = [0x01, 0x01, 0x0B, 0x01, 0x6D, 0x00, 0x00, 0x01, 0x90];
        let volts = decode_record("7E8", &record);
        assert!((volts.value - 0.365).abs() < 1e-9);
        assert_eq!((volts.unit, volts.decimals, volts.outcome), ("V", 3, Outcome::Passed));

        // -1.00 kPa where -0.50 to 0.50 is allowed: signed, and outside.
        let leak = decode_record("7E8", &[0x3C, 0x80, 0xFC, 0xFF, 0x9C, 0xFF, 0xCE, 0x00, 0x32]);
        assert!((leak.value + 1.0).abs() < 1e-9);
        assert_eq!(leak.outcome, Outcome::Failed);
        assert_eq!(leak.test, "");

        // A catalyst ratio at exactly its limit still passes.
        let edge = decode_record("7E8", &[0x21, 0x80, 0x20, 0x00, 0x80, 0x00, 0x00, 0x00, 0x80]);
        assert_eq!((edge.value, edge.outcome), (0.5, Outcome::Passed));
    }

    #[test]
    fn all_zeros_is_not_a_pass() {
        let test = decode_record("7E8", &[0x21, 0x80, 0x20, 0, 0, 0, 0, 0, 0]);
        assert_eq!(test.outcome, Outcome::NotRun);
    }

    #[test]
    fn a_damaged_reply_gives_nothing() {
        // The middle frame is missing.
        let raw = "7E8 10 13 46 A4 0B 24 00 02 \r7E8 22 00 25 00 00 FF FF 00 \r\r";
        assert!(decode_results(raw, 0xA4).is_empty());
        for raw in ["NO DATA\r\r", "", "7E8 03 7F 06 12 \r\r", "48 6B 10 46 01 01 00 10 00 20 C5 \r\r"] {
            assert!(decode_results(raw, 0x01).is_empty(), "{raw:?}");
        }
    }

    #[test]
    fn asks_only_for_what_the_car_lists() {
        let (mut obd, log) = fake_obd(&[
            // Engine: 01 and more. Transmission answers with nothing.
            ("0600", "7E8 06 46 00 80 00 00 01 \r7E9 06 46 00 00 00 00 00 \r\r"),
            ("0620", "7E8 06 46 20 80 00 00 00 \r\r"),
            ("0601", "7E8 10 0A 46 01 01 0B 01 6D \r7E8 21 00 00 01 90 00 00 00 \r\r"),
            ("0621", "7E8 10 0A 46 21 80 20 00 90 \r7E8 21 00 00 00 80 00 00 00 \r\r"),
        ]);
        let tests = obd.monitor_tests();
        assert_eq!(*log.lock().unwrap(), ["0600", "0620", "0601", "0621"]);
        let summary: Vec<_> = tests.iter().map(|t| (t.monitor.as_str(), t.outcome)).collect();
        assert_eq!(
            summary,
            [("Oxygen sensor, bank 1 sensor 1", Outcome::Passed), ("Catalyst, bank 1", Outcome::Failed)]
        );
    }

    #[test]
    fn works_on_29_bit_cars() {
        let raw = "18 DA F1 10 10 0A 46 21 80 20 00 40 \r18 DA F1 10 21 00 00 00 80 00 00 00 \r\r";
        assert_eq!(decode_results(raw, 0x21)[0].value, 0.25);
    }
}
