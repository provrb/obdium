//! ECU-specific interpretation of the initial Mode 01 supported-PID bitmap.
//! These are reported capabilities, not proof that subsequent readings succeed.

use crate::isotp::{parse_elm_classic_can_reply, CanId};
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

/// A validated CAN response to Mode 01 PID 20, describing PIDs 21–40 hex.
#[derive(Debug, PartialEq, Eq)]
pub struct EcuPid20 {
    source: EcuSource,
    bitmap: [u8; 4],
}

impl EcuPid20 {
    pub fn source(&self) -> EcuSource {
        self.source
    }

    pub fn support(&self, pid: u8) -> PidSupport {
        if !(0x21..=0x40).contains(&pid) {
            return PidSupport::Unknown;
        }
        let bit = 0x40 - u32::from(pid);
        if u32::from_be_bytes(self.bitmap) & (1 << bit) != 0 {
            PidSupport::ReportedSupported
        } else {
            PidSupport::ReportedUnsupported
        }
    }

    pub fn reports_next_bitmap(&self) -> bool {
        self.support(0x40) == PidSupport::ReportedSupported
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Pid20Error {
    UnsupportedProtocol,
    NoContinuation,
    InvalidReply,
    UnexpectedSource,
    MissingSource,
}

impl Pid00Inventory {
    /// Decode a collected PID 20 CAN reply against the initial inventory.
    /// Caller must establish the same session and transaction boundaries.
    /// No I/O or automatic dispatch. Missing expected replies are errors,
    /// not evidence of unsupported PIDs. Legacy frames remain unverified.
    pub fn decode_can_pid20(&self, raw: &str) -> Result<Vec<EcuPid20>, Pid20Error> {
        if self.protocol.can_parameters().is_none() {
            return Err(Pid20Error::UnsupportedProtocol);
        }

        let expected: Vec<_> = self
            .ecus
            .iter()
            .filter(|ecu| ecu.reports_next_bitmap())
            .map(EcuPid00::source)
            .collect();
        if expected.is_empty() {
            return Err(Pid20Error::NoContinuation);
        }

        let replies = parse_elm_classic_can_reply(raw).map_err(|_| Pid20Error::InvalidReply)?;
        let mut result = Vec::new();
        for reply in replies {
            let source = match reply.ecu {
                CanId::Standard(id) => EcuSource::Can11(id),
                CanId::Extended(id) => EcuSource::Can29(id),
            };
            if !expected.contains(&source) {
                return Err(Pid20Error::UnexpectedSource);
            }
            let [0x41, 0x20, a, b, c, d] = reply.payload.as_slice() else {
                return Err(Pid20Error::InvalidReply);
            };
            result.push(EcuPid20 {
                source,
                bitmap: [*a, *b, *c, *d],
            });
        }
        // Shared ISO-TP parser rejects duplicate source replies.
        if result.len() != expected.len() {
            return Err(Pid20Error::MissingSource);
        }
        Ok(result)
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

    fn two_continuations() -> Pid00Inventory {
        let report = parse_reported_protocol("A6").unwrap();
        let raw = "7E8 06 41 00 00 00 00 01\r7E9 06 41 00 00 00 00 01";
        Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap())
    }

    #[test]
    fn pid20_preserves_separate_can_sources_and_range() {
        let inventory = two_continuations();
        let raw = "7E8 06 41 20 80 00 00 01\r7E9 06 41 20 40 00 00 00";
        let replies = inventory.decode_can_pid20(raw).unwrap();
        assert_eq!(replies.len(), 2);
        assert_eq!(replies[0].source(), EcuSource::Can11(0x7E8));
        assert_eq!(replies[1].source(), EcuSource::Can11(0x7E9));
        assert_eq!(replies[0].support(0x21), PidSupport::ReportedSupported);
        assert_eq!(replies[1].support(0x21), PidSupport::ReportedUnsupported);
        assert_eq!(replies[1].support(0x22), PidSupport::ReportedSupported);
        assert_eq!(replies[0].support(0x41), PidSupport::Unknown);
        assert_eq!(replies[0].support(0x20), PidSupport::Unknown);
        assert!(replies[0].reports_next_bitmap());
        assert!(!replies[1].reports_next_bitmap());
    }

    #[test]
    fn pid20_every_bit_maps_to_the_next_range() {
        for pid in 0x21..=0x40 {
            let ecu = EcuPid20 {
                source: EcuSource::Can11(0x7E8),
                bitmap: (1u32 << (0x40 - u32::from(pid))).to_be_bytes(),
            };
            for other in 0x21..=0x40 {
                let expected = if other == pid {
                    PidSupport::ReportedSupported
                } else {
                    PidSupport::ReportedUnsupported
                };
                assert_eq!(ecu.support(other), expected);
            }
        }
    }

    #[test]
    fn pid20_rejects_missing_unexpected_and_duplicate_sources() {
        let inventory = two_continuations();
        assert_eq!(
            inventory.decode_can_pid20("7E8 06 41 20 00 00 00 00"),
            Err(Pid20Error::MissingSource)
        );
        assert_eq!(
            inventory.decode_can_pid20("7EA 06 41 20 00 00 00 00"),
            Err(Pid20Error::UnexpectedSource)
        );
        let duplicate = "7E8 06 41 20 00 00 00 00\r7E8 06 41 20 00 00 00 00";
        assert_eq!(
            inventory.decode_can_pid20(duplicate),
            Err(Pid20Error::InvalidReply)
        );
    }

    #[test]
    fn pid20_rejects_wrong_service_range_and_negative_response() {
        let inventory = two_continuations();
        for raw in [
            "7E8 06 41 00 00 00 00 00",
            "7E8 06 42 20 00 00 00 00",
            "7E8 03 7F 01 12",
            "NO DATA",
        ] {
            assert_eq!(
                inventory.decode_can_pid20(raw),
                Err(Pid20Error::InvalidReply)
            );
        }
    }

    #[test]
    fn pid20_requires_continuation_and_preserves_extended_can_identity() {
        let report = parse_reported_protocol("A9").unwrap();
        let raw = "18DAF110 06 41 00 00 00 00 01";
        let inventory = Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap());
        let replies = inventory
            .decode_can_pid20("18DAF110 06 41 20 00 00 00 00")
            .unwrap();
        assert_eq!(replies[0].source(), EcuSource::Can29(0x18DAF110));

        let raw = "18DAF110 06 41 00 00 00 00 00";
        let inventory = Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap());
        assert_eq!(
            inventory.decode_can_pid20("18DAF110 06 41 20 00 00 00 00"),
            Err(Pid20Error::NoContinuation)
        );
    }
}
