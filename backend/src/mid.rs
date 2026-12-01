use std::collections::HashMap;

use crate::{engine::CylinderNumber, BankNumber, SensorNumber, OBD};

use crate::isotp::{parse_elm_classic_can_reply, CanId, CanReply, IsoTpError};

/// A CAN Mode 06 monitor record before interpretation of its unit/scaling ID.
/// The raw 16-bit words are bit patterns, not unsigned physical measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMonitorResult {
    pub ecu: CanId,
    pub mid: u8,
    pub tid: u8,
    pub scaling_id: u8,
    pub value_raw: u16,
    pub min_raw: u16,
    pub max_raw: u16,
}

/// Units for the initial, explicitly verified subset of UASIDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorUnit {
    Count,
    Millivolt,
    Volt,
    Millisecond,
    Celsius,
}

/// Numerical relation only: not a monitor pass/fail or completion status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorLimitRelation {
    Below,
    Within,
    Above,
    InvertedLimits,
}

/// Scaled fields together with their complete original evidence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledMonitorResult {
    pub raw: RawMonitorResult,
    pub unit: MonitorUnit,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub numerical_relation: MonitorLimitRelation,
}

impl RawMonitorResult {
    /// Interpret only the documented initial subset of J1979 CAN scaling IDs.
    /// None means not implemented, not an invalid or failed monitor.
    /// Limits are compared numerically, without assuming that a test ran or
    /// that its limit words are applicable to this specific MID/TID.
    pub fn scale(self) -> Option<ScaledMonitorResult> {
        let (unit, factor, offset, signed) = match self.scaling_id {
            0x0A => (MonitorUnit::Millivolt, 0.122, 0.0, false),
            0x0C => (MonitorUnit::Volt, 0.01, 0.0, false),
            0x10 => (MonitorUnit::Millisecond, 1.0, 0.0, false),
            0x16 => (MonitorUnit::Celsius, 0.1, -40.0, false),
            0x24 => (MonitorUnit::Count, 1.0, 0.0, false),
            0x90 => (MonitorUnit::Millisecond, 1.0, 0.0, true),
            _ => return None,
        };
        let integer = |raw: u16| {
            if signed {
                i32::from(i16::from_be_bytes(raw.to_be_bytes()))
            } else {
                i32::from(raw)
            }
        };
        let value = integer(self.value_raw);
        let min = integer(self.min_raw);
        let max = integer(self.max_raw);
        let numerical_relation = if min > max {
            MonitorLimitRelation::InvertedLimits
        } else if value < min {
            MonitorLimitRelation::Below
        } else if value > max {
            MonitorLimitRelation::Above
        } else {
            MonitorLimitRelation::Within
        };
        let convert = |raw| f64::from(raw) * factor + offset;
        Some(ScaledMonitorResult {
            raw: self,
            unit,
            value: convert(value),
            min: convert(min),
            max: convert(max),
            numerical_relation,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Mode06ParseError {
    #[error("ISO-TP monitor response: {0}")]
    Transport(#[from] IsoTpError),
    #[error("MID {0:#04x} is a support-bitmap request, not a monitor test")]
    SupportBitmap(u8),
    #[error("MID {0:#04x} is not a support-bitmap request")]
    NotSupportBitmap(u8),
    #[error("Unexpected monitor response service from {0:?}")]
    UnexpectedService(CanId),
    #[error("Negative monitor response from {ecu:?}: {code:#04x}")]
    NegativeResponse { ecu: CanId, code: u8 },
    #[error("Invalid monitor record length from {0:?}")]
    InvalidLength(CanId),
    #[error("Unexpected monitor ID from {ecu:?}: {actual:#04x}")]
    UnexpectedMid { ecu: CanId, actual: u8 },
}

/// Decode already collected, header-on CAN ELM text for one requested MID.
/// ISO-TP reassembly bounds the input and preserves each responding ECU.
/// Unknown TIDs/scaling IDs and repeated records are retained verbatim.
/// A record is not evidence that a monitor completed or passed. Interpretation
/// requires verified scaling and completion semantics; no vehicle I/O occurs.
pub fn parse_can_monitor_results(
    raw: &str,
    requested_mid: u8,
) -> Result<Vec<RawMonitorResult>, Mode06ParseError> {
    if requested_mid & 0x1F == 0 {
        return Err(Mode06ParseError::SupportBitmap(requested_mid));
    }

    let replies = parse_elm_classic_can_reply(raw)?;
    let mut results = Vec::new();
    for reply in &replies {
        decode_monitor_records(reply, requested_mid, &mut results)?;
    }
    Ok(results)
}

fn decode_monitor_records(
    reply: &CanReply,
    requested_mid: u8,
    results: &mut Vec<RawMonitorResult>,
) -> Result<(), Mode06ParseError> {
    let ecu = reply.ecu;
    let records = match reply.payload.as_slice() {
        [0x7F, 0x06, code] => {
            return Err(Mode06ParseError::NegativeResponse { ecu, code: *code });
        }
        [0x46, records @ ..] => records,
        _ => return Err(Mode06ParseError::UnexpectedService(ecu)),
    };
    let (records, remainder) = records.as_chunks::<9>();
    if records.is_empty() || !remainder.is_empty() {
        return Err(Mode06ParseError::InvalidLength(ecu));
    }

    for [mid, tid, scaling_id, a, b, c, d, e, f] in records {
        if *mid != requested_mid {
            return Err(Mode06ParseError::UnexpectedMid { ecu, actual: *mid });
        }
        results.push(RawMonitorResult {
            ecu,
            mid: *mid,
            tid: *tid,
            scaling_id: *scaling_id,
            value_raw: u16::from_be_bytes([*a, *b]),
            min_raw: u16::from_be_bytes([*c, *d]),
            max_raw: u16::from_be_bytes([*e, *f]),
        });
    }
    Ok(())
}

/// Detached per-ECU capability evidence, not proof of monitor execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorSupportPage {
    ecu: CanId,
    base: u8,
    bitmap: u32,
}

impl MonitorSupportPage {
    pub fn ecu(&self) -> CanId {
        self.ecu
    }

    pub fn base(&self) -> u8 {
        self.base
    }

    pub fn bitmap(&self) -> u32 {
        self.bitmap
    }

    /// None means unqueried or a discovery marker, not unsupported.
    pub fn reports_monitor(&self, mid: u8) -> Option<bool> {
        let distance = mid.checked_sub(self.base)?;
        if !(1..32).contains(&distance) {
            return None;
        }
        Some(self.bitmap & (1u32 << (32 - distance)) != 0)
    }

    /// A reported continuation does not establish support for later monitors.
    pub fn next_base(&self) -> Option<u8> {
        self.base.checked_add(0x20).filter(|_| self.bitmap & 1 != 0)
    }
}

/// Decode one capability page. The caller must establish the same session
/// and expected responding ECUs before combining pages or issuing requests.
pub fn parse_can_monitor_support(
    raw: &str,
    base: u8,
) -> Result<Vec<MonitorSupportPage>, Mode06ParseError> {
    if base & 0x1F != 0 {
        return Err(Mode06ParseError::NotSupportBitmap(base));
    }
    parse_elm_classic_can_reply(raw)?
        .iter()
        .map(|reply| {
            let ecu = reply.ecu;
            let (actual, bitmap) = match reply.payload.as_slice() {
                [0x7F, 0x06, code] => {
                    return Err(Mode06ParseError::NegativeResponse { ecu, code: *code });
                }
                [0x46, actual, a, b, c, d] => (*actual, u32::from_be_bytes([*a, *b, *c, *d])),
                [0x46, ..] => return Err(Mode06ParseError::InvalidLength(ecu)),
                _ => return Err(Mode06ParseError::UnexpectedService(ecu)),
            };
            if actual != base {
                return Err(Mode06ParseError::UnexpectedMid { ecu, actual });
            }
            Ok(MonitorSupportPage { ecu, base, bitmap })
        })
        .collect()
}

/// A failed discovery step must not modify previously collected evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MonitorDiscoveryError {
    #[error("Monitor support reply: {0}")]
    Parse(#[from] Mode06ParseError),
    #[error("No further monitor support page was reported")]
    NoContinuation,
    #[error("Unexpected monitor support responder: {0:?}")]
    UnexpectedEcu(CanId),
    #[error("Missing monitor support responder: {0:?}")]
    MissingEcu(CanId),
}

/// Bounded, sequential Mode 06 CAN capability collection. The caller must
/// ensure same-session provenance and discard this evidence on session change.
/// This does not send requests or establish that a monitor has completed.
#[derive(Debug)]
pub struct MonitorInventory {
    pages: Vec<MonitorSupportPage>,
    next_base: Option<u8>,
    expected: Vec<CanId>,
}

impl MonitorInventory {
    pub fn from_initial_reply(raw: &str) -> Result<Self, MonitorDiscoveryError> {
        let pages = parse_can_monitor_support(raw, 0)?;
        let expected = pages
            .iter()
            .filter(|page| page.next_base().is_some())
            .map(MonitorSupportPage::ecu)
            .collect::<Vec<_>>();
        let next_base = (!expected.is_empty()).then_some(0x20);
        Ok(Self {
            pages,
            next_base,
            expected,
        })
    }

    pub fn next_base(&self) -> Option<u8> {
        self.next_base
    }

    pub fn expected_ecus(&self) -> &[CanId] {
        &self.expected
    }

    /// Missing or unqueried positions return None, never false.
    pub fn reports_monitor(&self, ecu: CanId, mid: u8) -> Option<bool> {
        self.pages
            .iter()
            .filter(|page| page.ecu() == ecu)
            .find_map(|page| page.reports_monitor(mid))
    }

    /// Accept only the next advertised page and exactly its expected ECUs.
    /// Validation is atomic: a failed reply can be retried by the caller
    /// without losing previously collected evidence.
    pub fn append_reply(&mut self, raw: &str) -> Result<(), MonitorDiscoveryError> {
        let base = self
            .next_base
            .ok_or(MonitorDiscoveryError::NoContinuation)?;
        let pages = parse_can_monitor_support(raw, base)?;
        for page in &pages {
            if !self.expected.contains(&page.ecu()) {
                return Err(MonitorDiscoveryError::UnexpectedEcu(page.ecu()));
            }
        }
        for &ecu in &self.expected {
            if !pages.iter().any(|page| page.ecu() == ecu) {
                return Err(MonitorDiscoveryError::MissingEcu(ecu));
            }
        }

        let expected = pages
            .iter()
            .filter(|page| page.next_base().is_some())
            .map(MonitorSupportPage::ecu)
            .collect::<Vec<_>>();
        self.next_base = if expected.is_empty() {
            None
        } else {
            base.checked_add(0x20)
        };
        self.expected = expected;
        self.pages.extend(pages);
        Ok(())
    }
}

pub enum EvapLeakSize {
    Large,  // 0.150"
    Medium, // 0.090"
    Small,  // 0.040"
    Tiny,   // 0.020"
}

#[derive(Debug)]
pub struct MonitorTest {
    /// Min and maximum allowed values for the specific test
    /// If a value is less than `min` or greater than `max`, the test is considered a FAIL.
    min: u64,
    max: u64,

    value: u64,
    mid: [u8; 2],
}

impl MonitorTest {
    /// Identifier of the decoded monitor test.
    pub fn mid(&self) -> [u8; 2] {
        self.mid
    }

    pub fn has_passed(&self) -> bool {
        self.value >= self.min && self.value <= self.max
    }
}

/// Mode 06 is not implemented yet; no diagnostic result is available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Mode 06 monitor tests are not implemented")]
pub struct Mode06Unavailable;

impl OBD {
    pub fn get_supported_mids(
        &mut self,
    ) -> Result<HashMap<String, Vec<String>>, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_oxygen_sensor_monitor(
        &mut self,
        _bank: BankNumber,
        _sensor: SensorNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_catalyst_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    // Exhaust gas recirculation
    pub fn test_egr_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    // Variable valve timing
    pub fn test_vvt_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_evap_monitor(
        &mut self,
        _leak_size: EvapLeakSize,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_purge_flow_monitor(&mut self) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_oxygen_sensor_heater(
        &mut self,
        _bank: BankNumber,
        _sensor: SensorNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_heated_catalyst_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_secondary_air_monitor(
        &mut self,
        _id: u8,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_fuel_system_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_boost_pressure_control_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_nox_absorber_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_nox_catalyst_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_misfire_monitor_general(&mut self) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_misfire_cylinder_monitor(
        &mut self,
        _cylinder: CylinderNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }

    pub fn test_pm_filter_monitor(
        &mut self,
        _bank: BankNumber,
    ) -> Result<MonitorTest, Mode06Unavailable> {
        Err(Mode06Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_mode06_never_reports_success_or_panics() {
        let mut obd = OBD::new();
        assert!(matches!(obd.get_supported_mids(), Err(Mode06Unavailable)));
        assert!(matches!(
            obd.test_oxygen_sensor_monitor(BankNumber::Bank1, SensorNumber::Sensor1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_catalyst_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_egr_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_vvt_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_evap_monitor(EvapLeakSize::Small),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_purge_flow_monitor(),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_oxygen_sensor_heater(BankNumber::Bank1, SensorNumber::Sensor1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_heated_catalyst_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_secondary_air_monitor(1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_fuel_system_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_boost_pressure_control_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_nox_absorber_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_nox_catalyst_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_misfire_monitor_general(),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_misfire_cylinder_monitor(CylinderNumber::Cylinder1),
            Err(Mode06Unavailable)
        ));
        assert!(matches!(
            obd.test_pm_filter_monitor(BankNumber::Bank1),
            Err(Mode06Unavailable)
        ));
    }

    #[test]
    fn monitor_limits_are_inclusive() {
        for (value, expected) in [(9, false), (10, true), (15, true), (20, true), (21, false)] {
            let result = MonitorTest {
                min: 10,
                max: 20,
                value,
                mid: [1, 2],
            };
            assert_eq!(result.has_passed(), expected);
            assert_eq!(result.mid(), [1, 2]);
        }
    }

    const ECU_A: CanId = CanId::Standard(0x7E8);
    const ECU_B: CanId = CanId::Standard(0x7E9);
    const MONITOR: &str = "7E8 10 0A 46 21 80 24 00 64\r7E8 21 00 00 00 C8";

    #[test]
    fn can_monitor_decodes_reassembled_raw_fields() {
        let records = parse_can_monitor_results(MONITOR, 0x21).unwrap();
        assert_eq!(
            records,
            [RawMonitorResult {
                ecu: ECU_A,
                mid: 0x21,
                tid: 0x80,
                scaling_id: 0x24,
                value_raw: 100,
                min_raw: 0,
                max_raw: 200,
            }]
        );
    }

    #[test]
    fn repeated_tid_and_uninterpreted_scale_are_preserved() {
        let raw = concat!(
            "7E8 10 13 46 21 80 FE FF FF\r",
            "7E8 21 80 00 7F FF 21 80 FD\r",
            "7E8 22 00 00 00 00 00 00"
        );
        let records = parse_can_monitor_results(raw, 0x21).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].tid, records[1].tid);
        assert_eq!(records[0].scaling_id, 0xFE);
        assert_eq!(records[1].scaling_id, 0xFD);
        assert_eq!(records[0].value_raw, 0xFFFF);
        assert_eq!(records[0].min_raw, 0x8000);
        assert_eq!(records[0].max_raw, 0x7FFF);
        assert_eq!(records[1].value_raw, 0);
        assert_eq!(records[1].min_raw, 0);
        assert_eq!(records[1].max_raw, 0);
    }

    #[test]
    fn interleaved_monitors_retain_each_ecu() {
        let raw = concat!(
            "7E8 10 0A 46 21 80 24 00 64\r",
            "7E9 10 0A 46 21 80 24 00 01\r",
            "7E9 21 00 00 00 02\r",
            "7E8 21 00 00 00 C8"
        );
        let records = parse_can_monitor_results(raw, 0x21).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].ecu, ECU_A);
        assert_eq!(records[0].value_raw, 100);
        assert_eq!(records[1].ecu, ECU_B);
        assert_eq!(records[1].value_raw, 1);
    }

    #[test]
    fn monitor_rejects_empty_partial_and_wrong_service() {
        for raw in ["7E8 01 46", "7E8 03 46 21 80"] {
            assert_eq!(
                parse_can_monitor_results(raw, 0x21),
                Err(Mode06ParseError::InvalidLength(ECU_A))
            );
        }
        assert_eq!(
            parse_can_monitor_results("7E8 02 41 21", 0x21),
            Err(Mode06ParseError::UnexpectedService(ECU_A))
        );
        assert_eq!(
            parse_can_monitor_results("7E8 10 0A 46 21 80 24 00 64", 0x21),
            Err(Mode06ParseError::Transport(IsoTpError::Incomplete(ECU_A)))
        );
    }

    #[test]
    fn wrong_mid_or_negative_responder_rejects_entire_batch() {
        let raw = format!("{MONITOR}\r7E9 10 0A 46 22 80 24 00 01\r7E9 21 00 00 00 02");
        assert_eq!(
            parse_can_monitor_results(&raw, 0x21),
            Err(Mode06ParseError::UnexpectedMid {
                ecu: ECU_B,
                actual: 0x22,
            })
        );
        let raw = format!("{MONITOR}\r7E9 03 7F 06 78");
        assert_eq!(
            parse_can_monitor_results(&raw, 0x21),
            Err(Mode06ParseError::NegativeResponse {
                ecu: ECU_B,
                code: 0x78,
            })
        );
    }

    #[test]
    fn support_bitmap_requests_are_not_test_results() {
        for mid in (0..=0xE0).step_by(0x20) {
            assert_eq!(
                parse_can_monitor_results(MONITOR, mid),
                Err(Mode06ParseError::SupportBitmap(mid))
            );
        }
    }

    #[test]
    fn monitor_support_keeps_ecu_specific_bits_and_continuation() {
        let raw = "7E8 06 46 00 80 00 00 03\r7E9 06 46 00 00 00 00 00";
        let pages = parse_can_monitor_support(raw, 0).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].ecu(), ECU_A);
        assert_eq!(pages[0].base(), 0);
        assert_eq!(pages[0].bitmap(), 0x80000003);
        assert_eq!(pages[0].reports_monitor(1), Some(true));
        assert_eq!(pages[0].reports_monitor(2), Some(false));
        assert_eq!(pages[0].reports_monitor(0x1F), Some(true));
        assert_eq!(pages[0].reports_monitor(0x20), None);
        assert_eq!(pages[0].reports_monitor(0x21), None);
        assert_eq!(pages[0].next_base(), Some(0x20));
        assert_eq!(pages[1].ecu(), ECU_B);
        assert_eq!(pages[1].reports_monitor(1), Some(false));
        assert_eq!(pages[1].next_base(), None);
    }

    #[test]
    fn monitor_support_does_not_wrap_the_last_page() {
        let pages = parse_can_monitor_support("7E8 06 46 E0 80 00 00 03", 0xE0).unwrap();
        let page = pages[0];
        assert_eq!(page.reports_monitor(0xE1), Some(true));
        assert_eq!(page.reports_monitor(0xFF), Some(true));
        assert_eq!(page.reports_monitor(0), None);
        assert_eq!(page.reports_monitor(0xE0), None);
        assert_eq!(page.next_base(), None);
    }

    #[test]
    fn monitor_support_rejects_wrong_page_and_service() {
        assert_eq!(
            parse_can_monitor_support("7E8 06 46 20 80 00 00 00", 0),
            Err(Mode06ParseError::UnexpectedMid {
                ecu: ECU_A,
                actual: 0x20,
            })
        );
        assert_eq!(
            parse_can_monitor_support("7E8 06 41 00 80 00 00 00", 0),
            Err(Mode06ParseError::UnexpectedService(ECU_A))
        );
        assert_eq!(
            parse_can_monitor_support("7E8 06 46 21 80 00 00 00", 0x21),
            Err(Mode06ParseError::NotSupportBitmap(0x21))
        );
    }

    #[test]
    fn monitor_support_rejects_short_or_negative_batch() {
        let good = "7E8 06 46 00 80 00 00 00";
        let raw = format!("{good}\r7E9 05 46 00 80 00 00");
        assert_eq!(
            parse_can_monitor_support(&raw, 0),
            Err(Mode06ParseError::InvalidLength(ECU_B))
        );
        let raw = format!("{good}\r7E9 03 7F 06 11");
        assert_eq!(
            parse_can_monitor_support(&raw, 0),
            Err(Mode06ParseError::NegativeResponse {
                ecu: ECU_B,
                code: 0x11,
            })
        );
    }

    fn raw_monitor(id: u8, value: u16, min: u16, max: u16) -> RawMonitorResult {
        RawMonitorResult {
            ecu: ECU_A,
            mid: 0x21,
            tid: 0x80,
            scaling_id: id,
            value_raw: value,
            min_raw: min,
            max_raw: max,
        }
    }

    #[test]
    fn scaling_preserves_units_offsets_and_raw_evidence() {
        for (id, unit, expected) in [
            (0x0A, MonitorUnit::Millivolt, 12.2),
            (0x0C, MonitorUnit::Volt, 1.0),
            (0x10, MonitorUnit::Millisecond, 100.0),
            (0x16, MonitorUnit::Celsius, -30.0),
            (0x24, MonitorUnit::Count, 100.0),
            (0x90, MonitorUnit::Millisecond, 100.0),
        ] {
            let raw = raw_monitor(id, 100, 0, 200);
            let scaled = raw.scale().unwrap();
            assert_eq!(scaled.raw, raw);
            assert_eq!(scaled.unit, unit);
            assert!((scaled.value - expected).abs() < 0.000001);
            assert_eq!(scaled.numerical_relation, MonitorLimitRelation::Within);
        }
    }

    #[test]
    fn signed_milliseconds_decode_all_three_words_before_comparison() {
        let scaled = raw_monitor(0x90, 0xFFFF, 0x8000, 0x7FFF).scale().unwrap();
        assert_eq!(scaled.value, -1.0);
        assert_eq!(scaled.min, -32768.0);
        assert_eq!(scaled.max, 32767.0);
        assert_eq!(scaled.numerical_relation, MonitorLimitRelation::Within);
        let unsigned = raw_monitor(0x10, 0xFFFF, 0, 0xFFFF).scale().unwrap();
        assert_eq!(unsigned.value, 65535.0);
        assert_eq!(unsigned.numerical_relation, MonitorLimitRelation::Within);
    }

    #[test]
    fn numerical_relation_includes_boundaries_and_rejects_inverted_limits() {
        use MonitorLimitRelation::*;
        for (value, min, max, expected) in [
            (9, 10, 20, Below),
            (10, 10, 20, Within),
            (20, 10, 20, Within),
            (21, 10, 20, Above),
            (0, 0, 0, Within),
            (15, 20, 10, InvertedLimits),
        ] {
            let scaled = raw_monitor(0x24, value, min, max).scale().unwrap();
            assert_eq!(scaled.numerical_relation, expected);
        }
        let scaled = raw_monitor(0x90, 0, 1, 0xFFFF).scale().unwrap();
        assert_eq!(scaled.numerical_relation, InvertedLimits);
    }

    #[test]
    fn unimplemented_scaling_never_invents_physical_values() {
        for id in [0x00, 0xFE, 0xFD, 0xFF] {
            let raw = raw_monitor(id, 0xFFFF, 0, 0xFFFF);
            assert!(raw.scale().is_none());
            assert_eq!(raw.value_raw, 0xFFFF);
        }
    }

    #[test]
    fn reassembled_monitor_can_be_scaled_without_losing_source() {
        let raw = parse_can_monitor_results(MONITOR, 0x21).unwrap()[0];
        let scaled = raw.scale().unwrap();
        assert_eq!(scaled.raw.ecu, ECU_A);
        assert_eq!(scaled.raw.mid, 0x21);
        assert_eq!(scaled.raw.tid, 0x80);
        assert_eq!(scaled.unit, MonitorUnit::Count);
        assert_eq!(scaled.value, 100.0);
        assert_eq!(scaled.min, 0.0);
        assert_eq!(scaled.max, 200.0);
    }

    #[test]
    fn monitor_discovery_follows_only_advertised_ecus() {
        let initial = "7E8 06 46 00 80 00 00 01\r7E9 06 46 00 00 00 00 00";
        let mut inventory = MonitorInventory::from_initial_reply(initial).unwrap();
        assert_eq!(inventory.next_base(), Some(0x20));
        assert_eq!(inventory.expected_ecus(), &[ECU_A]);
        assert_eq!(inventory.reports_monitor(ECU_A, 1), Some(true));
        assert_eq!(inventory.reports_monitor(ECU_B, 1), Some(false));
        assert_eq!(inventory.reports_monitor(ECU_A, 0x21), None);
        inventory.append_reply("7E8 06 46 20 80 00 00 00").unwrap();
        assert_eq!(inventory.reports_monitor(ECU_A, 0x21), Some(true));
        assert_eq!(inventory.reports_monitor(ECU_B, 0x21), None);
        assert_eq!(inventory.next_base(), None);
        assert!(inventory.expected_ecus().is_empty());
        assert_eq!(
            inventory.append_reply("7E8 06 46 40 80 00 00 00"),
            Err(MonitorDiscoveryError::NoContinuation)
        );
    }

    #[test]
    fn monitor_discovery_rejects_missing_extra_and_wrong_pages_atomically() {
        let initial = "7E8 06 46 00 80 00 00 01\r7E9 06 46 00 80 00 00 01";
        let mut inventory = MonitorInventory::from_initial_reply(initial).unwrap();
        assert_eq!(
            inventory.append_reply("7E8 06 46 20 80 00 00 00"),
            Err(MonitorDiscoveryError::MissingEcu(ECU_B))
        );
        let extra = "7E8 06 46 20 80 00 00 00\r7EA 06 46 20 80 00 00 00";
        assert_eq!(
            inventory.append_reply(extra),
            Err(MonitorDiscoveryError::UnexpectedEcu(CanId::Standard(0x7EA)))
        );
        assert!(matches!(
            inventory.append_reply("7E8 06 46 40 80 00 00 00"),
            Err(MonitorDiscoveryError::Parse(
                Mode06ParseError::UnexpectedMid { .. }
            ))
        ));
        assert_eq!(inventory.next_base(), Some(0x20));
        assert_eq!(inventory.expected_ecus(), &[ECU_A, ECU_B]);
        assert_eq!(inventory.reports_monitor(ECU_A, 0x21), None);
        assert_eq!(inventory.reports_monitor(ECU_A, 1), Some(true));
        inventory
            .append_reply("7E9 06 46 20 00 00 00 00\r7E8 06 46 20 80 00 00 00")
            .unwrap();
        assert_eq!(inventory.reports_monitor(ECU_A, 0x21), Some(true));
        assert_eq!(inventory.reports_monitor(ECU_B, 0x21), Some(false));
    }

    #[test]
    fn monitor_discovery_stops_at_last_page_even_with_continuation_bit() {
        let mut inventory =
            MonitorInventory::from_initial_reply("7E8 06 46 00 00 00 00 01").unwrap();
        for base in (0x20..=0xE0).step_by(0x20) {
            assert_eq!(inventory.next_base(), Some(base));
            let raw = format!("7E8 06 46 {base:02X} 80 00 00 01");
            inventory.append_reply(&raw).unwrap();
        }
        assert_eq!(inventory.next_base(), None);
        assert_eq!(inventory.reports_monitor(ECU_A, 0xE1), Some(true));
        assert_eq!(inventory.reports_monitor(ECU_A, 0), None);
        assert_eq!(inventory.reports_monitor(ECU_A, 0x20), None);
        assert_eq!(inventory.reports_monitor(ECU_B, 0xE1), None);
    }
}
