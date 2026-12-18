//! Service 01 readings that newer petrol cars, diesels and hybrids have.
//!
//! Many of these answers are longer than one CAN frame, and most start with a
//! byte saying which of their values the car really has. A value it doesn't
//! have is no data, whatever the bytes in its place say.

use crate::diagnostics::{fuel_system_status, whole_messages, Framing};
use crate::scalar::{Scalar, Unit};
use crate::OBD;

/// Two bytes, high one first.
fn word(data: &[u8], at: usize) -> Option<f32> {
    Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]) as f32)
}

fn byte(data: &[u8], at: usize) -> Option<f32> {
    data.get(at).map(|b| *b as f32)
}

fn percent(data: &[u8], at: usize) -> Option<f32> {
    Some(byte(data, at)? * 100.0 / 255.0)
}

/// Exhaust temperatures: tenths of a degree from -40.
fn hot(data: &[u8], at: usize) -> Option<f32> {
    Some(word(data, at)? / 10.0 - 40.0)
}

/// `value` if the first byte has `bit` set.
fn if_has(data: &[u8], bit: u8, value: Option<f32>) -> Option<f32> {
    value.filter(|_| data.first().is_some_and(|has| has & (1 << bit) != 0))
}

impl OBD {
    /// The data bytes of the answer to `01 <pid>`, without service and PID,
    /// from the first computer that has any.
    fn standard_bytes(&mut self, pid: u8) -> Vec<u8> {
        let raw = self.request_raw(&format!("01{pid:02X}"));
        whole_messages(&raw)
            .into_iter()
            .find_map(|(_, payload, framing)| {
                let payload = match (framing, payload.first()) {
                    (Framing::Bare, Some(len)) if *len as usize == payload.len() - 1 => &payload[1..],
                    _ => &payload[..],
                };
                match payload {
                    [0x41, p, data @ ..] if *p == pid && !data.is_empty() => Some(data.to_vec()),
                    _ => None,
                }
            })
            .unwrap_or_default()
    }

    fn reading(&self, value: Option<f32>, unit: Unit) -> Scalar {
        value.map_or_else(Scalar::no_data, |value| {
            Scalar::new(value, unit, Some(self.unit_preferences))
        })
    }

    /// How the engine decides its fuel, for its one or two fuel systems: a
    /// number `fuel_system_status` has words for.
    pub fn fuel_system_readings(&mut self) -> (Scalar, Scalar) {
        let d = self.standard_bytes(0x03);
        let known = |at: usize| byte(&d, at).filter(|v| fuel_system_status(*v as u8).is_some());
        (self.reading(known(0), Unit::Unknown), self.reading(known(1), Unit::Unknown))
    }

    /// Wideband oxygen sensor 1 to 8: lambda, and the pump current.
    pub fn wideband_sensor(&mut self, sensor: u8) -> (Scalar, Scalar) {
        let d = self.standard_bytes(0x33 + sensor);
        (
            self.reading(word(&d, 0).map(|v| v / 32768.0), Unit::Ratio),
            self.reading(word(&d, 2).map(|v| v / 256.0 - 128.0), Unit::Milliampere),
        )
    }

    /// The lambda the engine is aiming for.
    pub fn commanded_lambda(&mut self) -> Scalar {
        let d = self.standard_bytes(0x44);
        self.reading(word(&d, 0).map(|v| v / 32768.0), Unit::Ratio)
    }

    /// Air per stroke against what fits at normal pressure. Over 100% with a
    /// turbo.
    pub fn absolute_load(&mut self) -> Scalar {
        let d = self.standard_bytes(0x43);
        self.reading(word(&d, 0).map(|v| v * 100.0 / 255.0), Unit::Percent)
    }

    pub fn fuel_rail_absolute_pressure(&mut self) -> Scalar {
        let d = self.standard_bytes(0x59);
        self.reading(word(&d, 0).map(|v| v * 10.0), Unit::KiloPascal)
    }

    pub fn fuel_use(&mut self) -> Scalar {
        let d = self.standard_bytes(0x5E);
        self.reading(word(&d, 0).map(|v| v / 20.0), Unit::LitresPerHour)
    }

    pub fn hybrid_battery_charge(&mut self) -> Scalar {
        let d = self.standard_bytes(0x5B);
        self.reading(percent(&d, 0), Unit::Percent)
    }

    pub fn hybrid_battery_health(&mut self) -> Scalar {
        let d = self.standard_bytes(0xB2);
        self.reading(percent(&d, 0), Unit::Percent)
    }

    /// Measured and commanded boost of the first turbo. Absolute, so the air
    /// around the car counts too.
    pub fn boost_control(&mut self) -> (Scalar, Scalar) {
        let d = self.standard_bytes(0x70);
        let boost = |bit, at| if_has(&d, bit, word(&d, at).map(|v| v / 32.0));
        (self.reading(boost(1, 3), Unit::KiloPascal), self.reading(boost(0, 1), Unit::KiloPascal))
    }

    /// Exhaust gas temperature sensors 1 to 4 of bank 1 or 2.
    pub fn exhaust_gas_temps(&mut self, bank: u8) -> Vec<Scalar> {
        let d = self.standard_bytes(0x77 + bank);
        (0..4)
            .map(|n| self.reading(if_has(&d, n, hot(&d, 1 + 2 * n as usize)), Unit::Celsius))
            .collect()
    }

    /// Particulate filter: pressure lost across it, before it and after it.
    pub fn particulate_filter_pressure(&mut self) -> Vec<Scalar> {
        let d = self.standard_bytes(0x7A);
        let lost = word(&d, 1).map(|v| v as u16 as i16 as f32);
        [lost, word(&d, 3), word(&d, 5)]
            .into_iter()
            .enumerate()
            .map(|(n, v)| self.reading(if_has(&d, n as u8, v.map(|v| v / 100.0)), Unit::KiloPascal))
            .collect()
    }

    /// Particulate filter: temperature before it and after it.
    pub fn particulate_filter_temps(&mut self) -> (Scalar, Scalar) {
        let d = self.standard_bytes(0x7C);
        (
            self.reading(if_has(&d, 0, hot(&d, 1)), Unit::Celsius),
            self.reading(if_has(&d, 1, hot(&d, 3)), Unit::Celsius),
        )
    }

    /// Particulate filter cleaning: how close the next one is (it starts at
    /// 100%), then the average distance and time between them.
    pub fn particulate_filter_cleaning(&mut self) -> Vec<Scalar> {
        let d = self.standard_bytes(0x8B);
        vec![
            self.reading(if_has(&d, 4, percent(&d, 2)), Unit::Percent),
            self.reading(if_has(&d, 6, word(&d, 5)), Unit::Kilometers),
            self.reading(if_has(&d, 5, word(&d, 3)), Unit::Minutes),
        ]
    }

    /// Diesel exhaust fluid (AdBlue): tank level, temperature, strength.
    pub fn exhaust_fluid(&mut self) -> Vec<Scalar> {
        let d = self.standard_bytes(0x9B);
        vec![
            self.reading(if_has(&d, 3, percent(&d, 3)), Unit::Percent),
            self.reading(if_has(&d, 2, byte(&d, 2).map(|v| v - 40.0)), Unit::Celsius),
            self.reading(if_has(&d, 1, byte(&d, 1).map(|v| v / 4.0)), Unit::Percent),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::dtc_rigorous_tests::fake_obd;

    fn read(request: &str, reply: &str, get: impl Fn(&mut OBD) -> Vec<Scalar>) -> Vec<Option<f32>> {
        get(&mut fake_obd(&[(request, reply)]).0)
            .into_iter()
            .map(|v| (v.unit != Unit::NoData).then_some((v.value * 1000.0).round() / 1000.0))
            .collect()
    }

    #[test]
    fn petrol_readings() {
        let wide = read("0134", "7E8 06 41 34 80 00 81 00 \r\r", |o| {
            let (a, b) = o.wideband_sensor(1);
            vec![a, b]
        });
        assert_eq!(wide, [Some(1.0), Some(1.0)]);
        assert_eq!(read("0144", "7E8 04 41 44 70 00 \r\r", |o| vec![o.commanded_lambda()]), [Some(0.875)]);
        assert_eq!(read("0143", "7E8 04 41 43 01 FE \r\r", |o| vec![o.absolute_load()]), [Some(200.0)]);
        assert_eq!(read("015E", "7E8 04 41 5E 00 19 \r\r", |o| vec![o.fuel_use()]), [Some(1.25)]);
        assert_eq!(
            read("0159", "7E8 04 41 59 07 D0 \r\r", |o| vec![o.fuel_rail_absolute_pressure()]),
            [Some(20_000.0)]
        );
    }

    #[test]
    fn diesel_readings_over_several_frames() {
        // Pressure lost 1.50 kPa, before 5.00, and no sensor after it.
        let filter = "7E8 10 09 41 7A 03 00 96 01 \r7E8 21 F4 FF FF AA AA AA AA \r\r";
        assert_eq!(read("017A", filter, |o| o.particulate_filter_pressure()), [Some(1.5), Some(5.0), None]);

        let boost = "7E8 10 0C 41 70 03 14 00 12 \r7E8 21 C0 00 00 00 00 02 AA \r\r";
        let boost = read("0170", boost, |o| {
            let (a, b) = o.boost_control();
            vec![a, b]
        });
        assert_eq!(boost, [Some(150.0), Some(160.0)]);

        let temps = "7E8 10 0B 41 78 05 0D AC 00 \r7E8 21 00 09 C4 00 00 AA AA \r\r";
        assert_eq!(read("0178", temps, |o| o.exhaust_gas_temps(1)), [Some(310.0), None, Some(210.0), None]);

        let cleaning = "7E8 10 09 41 8B 70 00 33 01 \r7E8 21 2C 01 C2 AA AA AA AA \r\r";
        assert_eq!(
            read("018B", cleaning, |o| o.particulate_filter_cleaning()),
            [Some(20.0), Some(450.0), Some(300.0)]
        );
        let fluid = read("019B", "7E8 06 41 9B 0E 82 3C 99 \r\r", |o| o.exhaust_fluid());
        assert_eq!(fluid, [Some(60.0), Some(20.0), Some(32.5)]);
    }

    #[test]
    fn fuel_system() {
        let status = |reply| read("0103", reply, |o| {
            let (a, b) = o.fuel_system_readings();
            vec![a, b]
        });
        assert_eq!(status("7E8 04 41 03 02 00 \r\r"), [Some(2.0), None]);
        assert_eq!(status("7E8 04 41 03 01 04 \r\r"), [Some(1.0), Some(4.0)]);
    }

    #[test]
    fn hybrid_readings() {
        assert_eq!(read("015B", "7E8 03 41 5B CC \r\r", |o| vec![o.hybrid_battery_charge()]), [Some(80.0)]);
        assert_eq!(read("01B2", "7E8 03 41 B2 FF \r\r", |o| vec![o.hybrid_battery_health()]), [Some(100.0)]);
    }

    #[test]
    fn a_short_or_missing_answer_is_no_data() {
        for reply in ["NO DATA\r\r", "7E8 03 41 7A 07 \r\r", "7E8 03 7F 01 12 \r\r"] {
            assert_eq!(read("017A", reply, |o| o.particulate_filter_pressure()), [None, None, None], "{reply}");
        }
    }
}
