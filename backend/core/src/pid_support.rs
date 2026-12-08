//! ECU-specific interpretation of Mode 01 supported-PID bitmaps.
//! These are reported capabilities, not proof that subsequent readings succeed.

use crate::isotp::{parse_elm_classic_can_reply, CanId};
use crate::protocol::{parse_legacy_bitmap_replies, ObdProtocol, ProtocolEvidence};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(tag = "kind", content = "identifier", rename_all = "snake_case")]
pub enum EcuSource {
    Can11(u16),
    Can29(u32),
    Legacy(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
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
        bitmap_support(0, self.bitmap, pid)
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
        bitmap_support(0x20, self.bitmap, pid)
    }

    pub fn reports_next_bitmap(&self) -> bool {
        self.support(0x40) == PidSupport::ReportedSupported
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PidRangeError {
    UnsupportedProtocol,
    NoContinuation,
    InvalidReply,
    UnexpectedSource,
    MissingSource,
}

/// Compatibility name for the initial continuation decoder.
pub type Pid20Error = PidRangeError;

fn bitmap_support(base: u8, bitmap: [u8; 4], pid: u8) -> PidSupport {
    let distance = i16::from(pid) - i16::from(base);
    if !(1..=32).contains(&distance) {
        return PidSupport::Unknown;
    }
    if u32::from_be_bytes(bitmap) & (1 << (32 - distance)) != 0 {
        PidSupport::ReportedSupported
    } else {
        PidSupport::ReportedUnsupported
    }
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
        decode_range(0x20, &expected, raw).map(|replies| {
            replies
                .into_iter()
                .map(|reply| EcuPid20 {
                    source: reply.source,
                    bitmap: reply.bitmap,
                })
                .collect()
        })
    }
}

/// One validated continuation bitmap. The range base is assigned by the
/// sequential decoder, never inferred from untrusted payload bytes.
#[derive(Debug, PartialEq, Eq)]
pub struct EcuPidRange {
    source: EcuSource,
    base: u8,
    bitmap: [u8; 4],
}

impl EcuPidRange {
    pub fn source(&self) -> EcuSource {
        self.source
    }

    pub fn base(&self) -> u8 {
        self.base
    }

    pub fn support(&self, pid: u8) -> PidSupport {
        bitmap_support(self.base, self.bitmap, pid)
    }

    pub fn reports_next_bitmap(&self) -> bool {
        self.base
            .checked_add(0x20)
            .is_some_and(|next| self.support(next) == PidSupport::ReportedSupported)
    }
}

fn decode_range(
    base: u8,
    expected: &[EcuSource],
    raw: &str,
) -> Result<Vec<EcuPidRange>, PidRangeError> {
    if expected.is_empty() {
        return Err(PidRangeError::NoContinuation);
    }
    let replies = parse_elm_classic_can_reply(raw).map_err(|_| PidRangeError::InvalidReply)?;
    let mut result = Vec::new();
    for reply in replies {
        let source = match reply.ecu {
            CanId::Standard(id) => EcuSource::Can11(id),
            CanId::Extended(id) => EcuSource::Can29(id),
        };
        if !expected.contains(&source) {
            return Err(PidRangeError::UnexpectedSource);
        }
        let [0x41, pid, a, b, c, d] = reply.payload.as_slice() else {
            return Err(PidRangeError::InvalidReply);
        };
        if *pid != base {
            return Err(PidRangeError::InvalidReply);
        }
        result.push(EcuPidRange {
            source,
            base,
            bitmap: [*a, *b, *c, *d],
        });
    }
    // Shared ISO-TP parser rejects duplicate source replies.
    if result.len() != expected.len() {
        return Err(PidRangeError::MissingSource);
    }
    Ok(result)
}

fn decode_legacy_range(
    protocol: ObdProtocol,
    base: u8,
    expected: &[EcuSource],
    raw: &str,
) -> Result<Vec<EcuPidRange>, PidRangeError> {
    if expected.is_empty() {
        return Err(PidRangeError::NoContinuation);
    }
    let probes = parse_legacy_bitmap_replies(protocol, base, raw)
        .map_err(|_| PidRangeError::InvalidReply)?;
    let mut result = Vec::new();
    for probe in probes {
        let source = EcuSource::Legacy(probe.source);
        if !expected.contains(&source) {
            return Err(PidRangeError::UnexpectedSource);
        }
        result.push(EcuPidRange {
            source,
            base,
            bitmap: probe.bitmap,
        });
    }
    if result.len() != expected.len() {
        return Err(PidRangeError::MissingSource);
    }
    Ok(result)
}

/// Sequential offline capability collection for CAN and the five legacy
/// protocols. Caller must establish same-session transaction provenance.
/// No transport I/O, automatic polling, or reuse across sessions.
#[derive(Debug)]
pub struct PidInventory {
    initial: Pid00Inventory,
    ranges: Vec<Vec<EcuPidRange>>,
    next_base: Option<u8>,
    expected: Vec<EcuSource>,
}

impl PidInventory {
    pub fn new(initial: Pid00Inventory) -> Self {
        let expected: Vec<_> = initial
            .ecus()
            .iter()
            .filter(|ecu| ecu.reports_next_bitmap())
            .map(EcuPid00::source)
            .collect();
        let next_base = (!expected.is_empty()).then_some(0x20);
        Self {
            initial,
            ranges: Vec::new(),
            next_base,
            expected,
        }
    }

    /// Next permitted discovery PID, not an instruction to dispatch it.
    pub fn next_base(&self) -> Option<u8> {
        self.next_base
    }

    pub fn expected_sources(&self) -> &[EcuSource] {
        &self.expected
    }

    /// On any failure, leave the existing evidence and next range unchanged.
    pub fn append_reply(&mut self, raw: &str) -> Result<(), PidRangeError> {
        let base = self.next_base.ok_or(PidRangeError::NoContinuation)?;
        let protocol = self.initial.protocol();
        let replies = if protocol.can_parameters().is_some() {
            decode_range(base, &self.expected, raw)?
        } else {
            decode_legacy_range(protocol, base, &self.expected, raw)?
        };
        let expected: Vec<_> = replies
            .iter()
            .filter(|ecu| ecu.reports_next_bitmap())
            .map(EcuPidRange::source)
            .collect();
        self.next_base = if expected.is_empty() {
            None
        } else {
            base.checked_add(0x20)
        };
        self.expected = expected;
        self.ranges.push(replies);
        Ok(())
    }

    /// Sources observed in the initial validated response.
    pub fn sources(&self) -> impl Iterator<Item = EcuSource> + '_ {
        self.initial.ecus().iter().map(EcuPid00::source)
    }

    /// Absent or unqueried ranges remain unknown, even after discovery stops.
    pub fn support(&self, source: EcuSource, pid: u8) -> PidSupport {
        if let Some(ecu) = self
            .initial
            .ecus()
            .iter()
            .find(|ecu| ecu.source() == source)
        {
            let support = ecu.support(pid);
            if support != PidSupport::Unknown {
                return support;
            }
        }
        self.ranges
            .iter()
            .flatten()
            .filter(|ecu| ecu.source() == source)
            .map(|ecu| ecu.support(pid))
            .find(|support| *support != PidSupport::Unknown)
            .unwrap_or(PidSupport::Unknown)
    }
}

/// Transport-independent report for a consumer selecting candidate Mode 01 PIDs.
/// A position is not proof that a PID is standardized or that a sensor works.
/// Reports are detached evidence; consumers must track their session provenance.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityReport {
    reported_protocol: u8,
    continuation_pending: bool,
    ecus: Vec<EcuCapabilityReport>,
}

#[derive(Debug, serde::Serialize)]
struct EcuCapabilityReport {
    source: EcuSource,
    pids: Vec<PidCapability>,
}

#[derive(Debug, serde::Serialize)]
struct PidCapability {
    pid: u8,
    support: PidSupport,
}

impl PidInventory {
    /// Project only requested data positions, excluding discovery bitmap PIDs.
    /// De-duplicate and sort positions; never combine ECUs or infer unsupported
    /// from an unqueried range. No I/O or UI side effects.
    pub fn capability_report(&self, candidates: &[u8]) -> CapabilityReport {
        let mut selected = [false; 256];
        for &pid in candidates {
            if !pid.is_multiple_of(0x20) {
                selected[usize::from(pid)] = true;
            }
        }
        let mut sources: Vec<_> = self.initial.ecus().iter().map(EcuPid00::source).collect();
        sources.sort_unstable();
        let ecus = sources
            .into_iter()
            .map(|source| EcuCapabilityReport {
                source,
                pids: (1..=u8::MAX)
                    .filter(|&pid| selected[usize::from(pid)])
                    .map(|pid| PidCapability {
                        pid,
                        support: self.support(source, pid),
                    })
                    .collect(),
            })
            .collect();
        CapabilityReport {
            reported_protocol: self.initial.protocol() as u8,
            continuation_pending: self.next_base().is_some(),
            ecus,
        }
    }
}

/// Preserve the existing CAN-only API and its rejection of legacy protocols.
#[derive(Debug)]
pub struct CanPidInventory(PidInventory);

impl CanPidInventory {
    pub fn new(initial: Pid00Inventory) -> Result<Self, PidRangeError> {
        if initial.protocol().can_parameters().is_none() {
            return Err(PidRangeError::UnsupportedProtocol);
        }
        Ok(Self(PidInventory::new(initial)))
    }

    pub fn next_base(&self) -> Option<u8> {
        self.0.next_base()
    }

    pub fn expected_sources(&self) -> &[EcuSource] {
        self.0.expected_sources()
    }

    pub fn append_reply(&mut self, raw: &str) -> Result<(), PidRangeError> {
        self.0.append_reply(raw)
    }

    pub fn support(&self, source: EcuSource, pid: u8) -> PidSupport {
        self.0.support(source, pid)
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

    #[test]
    fn continuation_chain_covers_all_representable_ranges_without_wrapping() {
        let report = parse_reported_protocol("A6").unwrap();
        let raw = "7E8 06 41 00 00 00 00 01";
        let initial = Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap());
        let mut inventory = CanPidInventory::new(initial).unwrap();
        let source = EcuSource::Can11(0x7E8);
        for base in (0x20u8..=0xE0).step_by(0x20) {
            assert_eq!(inventory.next_base(), Some(base));
            assert_eq!(inventory.expected_sources(), &[source]);
            let first = base + 1;
            assert_eq!(inventory.support(source, first), PidSupport::Unknown);
            let raw = format!("7E8 06 41 {base:02X} 80 00 00 01");
            inventory.append_reply(&raw).unwrap();
            assert_eq!(
                inventory.support(source, first),
                PidSupport::ReportedSupported
            );
        }
        assert_eq!(inventory.next_base(), None);
        assert!(inventory.expected_sources().is_empty());
        assert_eq!(
            inventory.support(source, 0xFF),
            PidSupport::ReportedUnsupported
        );
        assert_eq!(
            inventory.append_reply("7E8 06 41 00 FF FF FF FF"),
            Err(PidRangeError::NoContinuation)
        );
    }

    #[test]
    fn continuation_chain_narrows_sources_and_keeps_unknown_ranges() {
        let mut inventory = CanPidInventory::new(two_continuations()).unwrap();
        let a = EcuSource::Can11(0x7E8);
        let b = EcuSource::Can11(0x7E9);
        let raw = "7E8 06 41 20 00 00 00 01\r7E9 06 41 20 00 00 00 00";
        inventory.append_reply(raw).unwrap();
        assert_eq!(inventory.next_base(), Some(0x40));
        assert_eq!(inventory.expected_sources(), &[a]);
        let wrong = "7E8 06 41 40 80 00 00 00\r7E9 06 41 40 FF FF FF FF";
        assert_eq!(
            inventory.append_reply(wrong),
            Err(PidRangeError::UnexpectedSource)
        );
        assert_eq!(inventory.next_base(), Some(0x40));
        assert_eq!(inventory.support(a, 0x41), PidSupport::Unknown);
        inventory.append_reply("7E8 06 41 40 80 00 00 00").unwrap();
        assert_eq!(inventory.support(a, 0x41), PidSupport::ReportedSupported);
        assert_eq!(inventory.support(b, 0x41), PidSupport::Unknown);
        assert_eq!(inventory.next_base(), None);
    }

    #[test]
    fn continuation_chain_rejects_skipped_range_and_preserves_state() {
        let mut inventory = CanPidInventory::new(two_continuations()).unwrap();
        assert_eq!(
            inventory.append_reply("7E8 06 41 40 00 00 00 00"),
            Err(PidRangeError::InvalidReply)
        );
        assert_eq!(inventory.next_base(), Some(0x20));
        assert_eq!(
            inventory.append_reply("7E8 06 41 20 00 00 00 00"),
            Err(PidRangeError::MissingSource)
        );
        assert_eq!(inventory.expected_sources().len(), 2);
    }

    #[test]
    fn legacy_continuation_chain_covers_all_five_protocols() {
        for (id, initial, first, second) in [
            (
                1,
                "41 6B 10 41 00 00 00 00 01 81",
                "41 6B 10 41 20 80 00 00 01 75",
                "41 6B 10 41 40 40 00 00 00 97",
            ),
            (
                2,
                "48 6B 10 41 00 00 00 00 01 EB",
                "48 6B 10 41 20 80 00 00 01 1F",
                "48 6B 10 41 40 40 00 00 00 FD",
            ),
            (
                3,
                "48 6B 10 41 00 00 00 00 01 05",
                "48 6B 10 41 20 80 00 00 01 A5",
                "48 6B 10 41 40 40 00 00 00 84",
            ),
            (
                4,
                "86 F1 10 41 00 00 00 00 01 C9",
                "86 F1 10 41 20 80 00 00 01 69",
                "86 F1 10 41 40 40 00 00 00 48",
            ),
            (
                5,
                "86 F1 10 41 00 00 00 00 01 C9",
                "86 F1 10 41 20 80 00 00 01 69",
                "86 F1 10 41 40 40 00 00 00 48",
            ),
        ] {
            let report = parse_reported_protocol(&format!("A{id}")).unwrap();
            let evidence = confirm_automatic_probe(report, initial).unwrap();
            let mut inventory = PidInventory::new(Pid00Inventory::from_probe(evidence));
            let source = EcuSource::Legacy(0x10);
            assert_eq!(inventory.next_base(), Some(0x20));
            inventory.append_reply(first).unwrap();
            assert_eq!(
                inventory.support(source, 0x21),
                PidSupport::ReportedSupported
            );
            assert_eq!(inventory.next_base(), Some(0x40));
            inventory.append_reply(second).unwrap();
            assert_eq!(
                inventory.support(source, 0x42),
                PidSupport::ReportedSupported
            );
            assert_eq!(
                inventory.support(source, 0x41),
                PidSupport::ReportedUnsupported
            );
            assert_eq!(inventory.support(source, 0x61), PidSupport::Unknown);
            assert_eq!(inventory.next_base(), None);
        }
    }

    #[test]
    fn legacy_continuations_reject_invalid_batches_without_losing_evidence() {
        let report = parse_reported_protocol("A3").unwrap();
        let raw = "48 6B 10 41 00 00 00 00 01 05\r48 6B 11 41 00 00 00 00 01 06";
        let initial = Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap());
        let mut inventory = PidInventory::new(initial);
        let source = EcuSource::Legacy(0x10);
        for (raw, error) in [
            (
                "48 6B 10 41 20 80 00 00 01 A5",
                PidRangeError::MissingSource,
            ),
            ("48 6B 10 41 40 40 00 00 00 84", PidRangeError::InvalidReply),
            (
                "48 6B 12 41 20 00 00 00 00 26",
                PidRangeError::UnexpectedSource,
            ),
            (
                "48 6B 10 41 20 80 00 00 01 A5\r48 6B 10 41 20 80 00 00 01 A5",
                PidRangeError::InvalidReply,
            ),
            ("48 6B 10 41 20 80 00 00 01 00", PidRangeError::InvalidReply),
        ] {
            assert_eq!(inventory.append_reply(raw), Err(error));
            assert_eq!(inventory.next_base(), Some(0x20));
            assert_eq!(inventory.support(source, 0x21), PidSupport::Unknown);
        }
        let raw = "48 6B 10 41 20 80 00 00 01 A5\r48 6B 11 41 20 40 00 00 00 65";
        inventory.append_reply(raw).unwrap();
        assert_eq!(inventory.expected_sources(), &[source]);
        inventory
            .append_reply("48 6B 10 41 40 40 00 00 00 84")
            .unwrap();
        assert_eq!(
            inventory.support(EcuSource::Legacy(0x11), 0x42),
            PidSupport::Unknown
        );
    }

    #[test]
    fn legacy_inventory_keeps_can_only_compatibility_guard() {
        let report = parse_reported_protocol("A3").unwrap();
        let initial = "48 6B 10 41 00 00 00 00 01 05";
        let evidence = confirm_automatic_probe(report, initial).unwrap();
        assert!(matches!(
            CanPidInventory::new(Pid00Inventory::from_probe(evidence)),
            Err(PidRangeError::UnsupportedProtocol)
        ));
    }

    #[test]
    fn capability_report_preserves_ecu_identity_and_unknown_support() {
        let report = parse_reported_protocol("A6").unwrap();
        let evidence =
            confirm_automatic_probe(report, "7E9 06 41 00 40 00 00 00\r7E8 06 41 00 80 00 00 01")
                .unwrap();
        let mut inventory = PidInventory::new(Pid00Inventory::from_probe(evidence));
        let candidates = [0x21, 2, 1, 0, 0x20, 1, 0x40];
        let pending = inventory.capability_report(&candidates);
        assert!(pending.continuation_pending);
        assert_eq!(pending.ecus[0].pids[2].support, PidSupport::Unknown);
        inventory.append_reply("7E8 06 41 20 80 00 00 00").unwrap();
        let report = serde_json::to_value(inventory.capability_report(&candidates)).unwrap();
        assert_eq!(
            report,
            serde_json::json!({
                "reportedProtocol": 6,
                "continuationPending": false,
                "ecus": [
                    {
                        "source": {"kind": "can11", "identifier": 0x7E8},
                        "pids": [
                            {"pid": 1, "support": "reported_supported"},
                            {"pid": 2, "support": "reported_unsupported"},
                            {"pid": 0x21, "support": "reported_supported"}
                        ]
                    },
                    {
                        "source": {"kind": "can11", "identifier": 0x7E9},
                        "pids": [
                            {"pid": 1, "support": "reported_unsupported"},
                            {"pid": 2, "support": "reported_supported"},
                            {"pid": 0x21, "support": "unknown"}
                        ]
                    }
                ]
            })
        );
    }

    #[test]
    fn capability_report_distinguishes_extended_and_legacy_identifiers() {
        for (reported, raw, kind, identifier) in [
            ("A9", "18DAF110 06 41 00 80 00 00 00", "can29", 0x18DAF110),
            ("A3", "48 6B 10 41 00 80 00 00 00 84", "legacy", 0x10),
        ] {
            let evidence =
                confirm_automatic_probe(parse_reported_protocol(reported).unwrap(), raw).unwrap();
            let inventory = PidInventory::new(Pid00Inventory::from_probe(evidence));
            let report = serde_json::to_value(inventory.capability_report(&[1])).unwrap();
            assert_eq!(report["ecus"][0]["source"]["kind"], kind);
            assert_eq!(report["ecus"][0]["source"]["identifier"], identifier);
        }
    }

    #[test]
    fn capability_report_excludes_discovery_positions_and_deduplicates() {
        let evidence = confirm_automatic_probe(
            parse_reported_protocol("A6").unwrap(),
            "7E8 06 41 00 FF FF FF FF",
        )
        .unwrap();
        let inventory = PidInventory::new(Pid00Inventory::from_probe(evidence));
        let all: Vec<_> = (0..=u8::MAX).chain(0..=u8::MAX).collect();
        let report = inventory.capability_report(&all);
        assert_eq!(report.ecus[0].pids.len(), 248);
        assert_eq!(report.ecus[0].pids[0].pid, 1);
        assert_eq!(report.ecus[0].pids[247].pid, 0xFF);
        assert!(report.ecus[0]
            .pids
            .iter()
            .all(|entry| !entry.pid.is_multiple_of(0x20)));
    }
}
