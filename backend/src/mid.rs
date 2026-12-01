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

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Mode06ParseError {
    #[error("ISO-TP monitor response: {0}")]
    Transport(#[from] IsoTpError),
    #[error("MID {0:#04x} is a support-bitmap request, not a monitor test")]
    SupportBitmap(u8),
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
    if records.is_empty() || !records.len().is_multiple_of(9) {
        return Err(Mode06ParseError::InvalidLength(ecu));
    }

    for record in records.chunks_exact(9) {
        let [mid, tid, scaling_id, a, b, c, d, e, f] = record else {
            return Err(Mode06ParseError::InvalidLength(ecu));
        };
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
    fn repeated_tid_and_unknown_scale_are_preserved() {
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
}
