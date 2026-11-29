//! ECU-specific interpretation of the initial Mode 01 supported-PID bitmap.
//! These are reported capabilities, not proof that subsequent readings succeed.

use crate::protocol::{ObdProtocol, ProtocolEvidence};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EcuSource {
    Can11(u16),
    Can29(u32),
    Legacy(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PidSupport {
    ReportedSupported,
    ReportedUnsupported,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EcuPid00 {
    source: EcuSource,
    bitmap: [u8; 4],
}

impl EcuPid00 {
    pub fn source(&self) -> EcuSource {
        self.source
    }

    pub fn bitmap(&self) -> [u8; 4] {
        self.bitmap
    }

    /// Only PIDs 01..=20 hex are described by PID 00. In particular, a
    /// set continuation bit never establishes support for any higher PID.
    pub fn support(&self, pid: u8) -> PidSupport {
        if !(1..=0x20).contains(&pid) {
            return PidSupport::Unknown;
        }
        let bit = 32 - u32::from(pid);
        if u32::from_be_bytes(self.bitmap) & (1 << bit) != 0 {
            PidSupport::ReportedSupported
        } else {
            PidSupport::ReportedUnsupported
        }
    }

    /// Data PIDs only; 20 hex is the next discovery bitmap, not a measurement.
    pub fn reported_data_pids(&self) -> impl Iterator<Item = u8> + '_ {
        (1..0x20).filter(|&pid| self.support(pid) == PidSupport::ReportedSupported)
    }

    pub fn reports_next_bitmap(&self) -> bool {
        self.support(0x20) == PidSupport::ReportedSupported
    }
}

/// Snapshot derived only from a successful probe in the current call.
/// The caller must discard it on session change; it is not a session cache.
#[derive(Debug, PartialEq, Eq)]
pub struct Pid00Inventory {
    protocol: ObdProtocol,
    ecus: Vec<EcuPid00>,
}

impl Pid00Inventory {
    pub fn protocol(&self) -> ObdProtocol {
        self.protocol
    }

    pub fn ecus(&self) -> &[EcuPid00] {
        &self.ecus
    }

    // Called only with the evidence returned by the existing validated probes.
    pub(crate) fn from_probe(evidence: ProtocolEvidence) -> Self {
        match evidence {
            ProtocolEvidence::Can(protocol, probes) => Self {
                protocol,
                ecus: probes
                    .into_iter()
                    .map(|probe| EcuPid00 {
                        source: if probe.identifier_width == 11 {
                            EcuSource::Can11(probe.identifier as u16)
                        } else {
                            EcuSource::Can29(probe.identifier)
                        },
                        bitmap: probe.bitmap,
                    })
                    .collect(),
            },
            ProtocolEvidence::Legacy(protocol, probes) => Self {
                protocol,
                ecus: probes
                    .into_iter()
                    .map(|probe| EcuPid00 {
                        source: EcuSource::Legacy(probe.source),
                        bitmap: probe.bitmap,
                    })
                    .collect(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{confirm_automatic_probe, parse_reported_protocol};

    #[test]
    fn every_bit_maps_to_exactly_one_pid() {
        for pid in 1..=0x20 {
            let bitmap = (1u32 << (32 - u32::from(pid))).to_be_bytes();
            let ecu = EcuPid00 {
                source: EcuSource::Can11(0x7E8),
                bitmap,
            };
            for other in 1..=0x20 {
                let expected = if other == pid {
                    PidSupport::ReportedSupported
                } else {
                    PidSupport::ReportedUnsupported
                };
                assert_eq!(ecu.support(other), expected);
            }
            assert_eq!(ecu.reports_next_bitmap(), pid == 0x20);
            assert_eq!(
                ecu.reported_data_pids().collect::<Vec<_>>(),
                if pid == 0x20 { vec![] } else { vec![pid] }
            );
        }
    }

    #[test]
    fn out_of_range_is_unknown_even_when_all_bits_are_set() {
        let ecu = EcuPid00 {
            source: EcuSource::Can11(0x7E8),
            bitmap: [0xFF; 4],
        };
        for pid in [0, 0x21, 0x40, 0xFF] {
            assert_eq!(ecu.support(pid), PidSupport::Unknown);
        }
        assert_eq!(ecu.reported_data_pids().count(), 31);
    }

    #[test]
    fn independent_can_ecu_bitmaps_are_not_combined() {
        let evidence = confirm_automatic_probe(
            parse_reported_protocol("A6").unwrap(),
            "7E8 06 41 00 80 00 00 01\r7E9 06 41 00 40 00 00 00",
        )
        .unwrap();
        let inventory = Pid00Inventory::from_probe(evidence);
        assert_eq!(inventory.protocol(), ObdProtocol::Can11At500);
        let [first, second] = inventory.ecus() else {
            panic!("expected two separate ECUs");
        };
        assert_eq!(first.source(), EcuSource::Can11(0x7E8));
        assert_eq!(second.source(), EcuSource::Can11(0x7E9));
        assert_eq!(first.reported_data_pids().collect::<Vec<_>>(), vec![1]);
        assert_eq!(second.reported_data_pids().collect::<Vec<_>>(), vec![2]);
        assert!(first.reports_next_bitmap());
        assert!(!second.reports_next_bitmap());
    }

    #[test]
    fn extended_can_and_legacy_sources_retain_identity() {
        let extended = confirm_automatic_probe(
            parse_reported_protocol("A9").unwrap(),
            "18DAF110 06 41 00 00 00 00 00",
        )
        .unwrap();
        let legacy = confirm_automatic_probe(
            parse_reported_protocol("A3").unwrap(),
            "48 6B 10 41 00 00 00 00 00 04",
        )
        .unwrap();
        for (evidence, source) in [
            (extended, EcuSource::Can29(0x18DAF110)),
            (legacy, EcuSource::Legacy(0x10)),
        ] {
            let inventory = Pid00Inventory::from_probe(evidence);
            assert_eq!(inventory.ecus().len(), 1);
            let ecu = &inventory.ecus()[0];
            assert_eq!(ecu.source(), source);
            assert_eq!(ecu.bitmap(), [0; 4]);
            assert_eq!(ecu.support(1), PidSupport::ReportedUnsupported);
            assert_eq!(ecu.support(0x21), PidSupport::Unknown);
        }
    }
}
