//! Offline CAN Mode 09 calibration evidence. No live acquisition or trust verdict.

use crate::isotp::{parse_elm_classic_can_reply, CanId, IsoTpError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationRecords<const N: usize> {
    pub ecu: CanId,
    pub records: Vec<[u8; N]>,
}

pub type CalibrationIds = CalibrationRecords<16>;
pub type CalibrationVerificationNumbers = CalibrationRecords<4>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CalibrationError {
    #[error("ISO-TP calibration reply: {0}")]
    Transport(#[from] IsoTpError),
    #[error("Unexpected calibration response from {0:?}")]
    UnexpectedResponse(CanId),
    #[error("Negative Mode 09 response from {ecu:?}: {code:#04x}")]
    NegativeResponse { ecu: CanId, code: u8 },
    #[error("Calibration record count or length mismatch from {0:?}")]
    InvalidLength(CanId),
}

/// Decode fixed-width CALIDs. Retain all bytes, including NUL and spaces,
/// without inferring manufacturer-specific text or padding conventions.
pub fn parse_can_calibration_ids(raw: &str) -> Result<Vec<CalibrationIds>, CalibrationError> {
    parse_records::<16>(raw, 0x04)
}

/// Decode CVNs as four-byte words, not variable-width integers or text.
pub fn parse_can_cvns(raw: &str) -> Result<Vec<CalibrationVerificationNumbers>, CalibrationError> {
    parse_records::<4>(raw, 0x06)
}

fn parse_records<const N: usize>(
    raw: &str,
    info_type: u8,
) -> Result<Vec<CalibrationRecords<N>>, CalibrationError> {
    parse_elm_classic_can_reply(raw)?
        .iter()
        .map(|reply| {
            let ecu = reply.ecu;
            let (count, data) = match reply.payload.as_slice() {
                [0x7F, 0x09, code] => {
                    return Err(CalibrationError::NegativeResponse { ecu, code: *code });
                }
                [0x49, actual, count, data @ ..] if *actual == info_type => {
                    (usize::from(*count), data)
                }
                [0x49, actual] if *actual == info_type => {
                    return Err(CalibrationError::InvalidLength(ecu));
                }
                _ => return Err(CalibrationError::UnexpectedResponse(ecu)),
            };
            let (records, remainder) = data.as_chunks::<N>();
            if count == 0 || !remainder.is_empty() || records.len() != count {
                return Err(CalibrationError::InvalidLength(ecu));
            }
            Ok(CalibrationRecords {
                ecu,
                records: records.to_vec(),
            })
        })
        .collect()
}

/// CALIDs and CVNs reported by one ECU, with matching record counts.
/// No positional pairing or authenticity verdict is inferred.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationEvidence {
    pub ecu: CanId,
    pub ids: Vec<[u8; 16]>,
    pub cvns: Vec<[u8; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CalibrationAssociationError {
    #[error("CALID response: {0}")]
    Calid(CalibrationError),
    #[error("CVN response: {0}")]
    Cvn(CalibrationError),
    #[error("Missing CVN response from {0:?}")]
    MissingCvn(CanId),
    #[error("Missing CALID response from {0:?}")]
    MissingCalid(CanId),
    #[error("CALID/CVN counts differ for {0:?}")]
    CountMismatch(CanId),
}

/// Compare two collected Mode 09 replies. The caller must establish that both
/// transactions belong to the same vehicle, session and addressing profile.
/// Equal CAN IDs and counts alone cannot establish that provenance. Preserve
/// independent record order; do not infer a per-record pairing or trust verdict.
/// No live acquisition, caching or partial success.
pub fn compare_can_calibration_evidence(
    calid_raw: &str,
    cvn_raw: &str,
) -> Result<Vec<CalibrationEvidence>, CalibrationAssociationError> {
    let ids = parse_can_calibration_ids(calid_raw).map_err(CalibrationAssociationError::Calid)?;
    let mut cvns = parse_can_cvns(cvn_raw).map_err(CalibrationAssociationError::Cvn)?;
    let mut evidence = Vec::with_capacity(ids.len());

    for id in ids {
        let index = cvns
            .iter()
            .position(|cvn| cvn.ecu == id.ecu)
            .ok_or(CalibrationAssociationError::MissingCvn(id.ecu))?;
        let cvn = cvns.remove(index);
        if id.records.len() != cvn.records.len() {
            return Err(CalibrationAssociationError::CountMismatch(id.ecu));
        }
        evidence.push(CalibrationEvidence {
            ecu: id.ecu,
            ids: id.records,
            cvns: cvn.records,
        });
    }
    if let Some(extra) = cvns.first() {
        return Err(CalibrationAssociationError::MissingCalid(extra.ecu));
    }
    Ok(evidence)
}

/// Preserve leading zeroes; this is a reported verification number, not
/// proof of authenticity, a signature, or a successful integrity check.
pub fn format_cvn(bytes: [u8; 4]) -> String {
    format!("{:08X}", u32::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: CanId = CanId::Standard(0x7E8);
    const B: CanId = CanId::Standard(0x7E9);

    #[test]
    fn calibration_id_keeps_all_sixteen_bytes() {
        let raw = concat!(
            "7E8 10 13 49 04 01 41 42 43\r",
            "7E8 21 44 45 46 47 48 49 4A\r",
            "7E8 22 4B 4C 4D 4E 20 00"
        );
        let records = parse_can_calibration_ids(raw).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].ecu, A);
        assert_eq!(records[0].records, [*b"ABCDEFGHIJKLMN \0"]);
    }

    #[test]
    fn multiple_cvns_preserve_order_and_leading_zeroes() {
        let raw = "7E8 10 0B 49 06 02 00 01 02\r7E8 21 03 00 00 00 00";
        let records = parse_can_cvns(raw).unwrap();
        assert_eq!(records[0].records, [[0, 1, 2, 3], [0, 0, 0, 0]]);
        assert_eq!(format_cvn(records[0].records[0]), "00010203");
        assert_eq!(format_cvn(records[0].records[1]), "00000000");
        assert_eq!(format_cvn([0xFF; 4]), "FFFFFFFF");
    }

    #[test]
    fn separate_ecus_keep_independent_verification_numbers() {
        let raw = concat!(
            "7E8 07 49 06 01 00 00 00 01\r",
            "7E9 07 49 06 01 00 00 00 02"
        );
        let records = parse_can_cvns(raw).unwrap();
        assert_eq!(records[0].ecu, A);
        assert_eq!(records[1].ecu, B);
        assert_eq!(records[0].records, [[0, 0, 0, 1]]);
        assert_eq!(records[1].records, [[0, 0, 0, 2]]);
    }

    #[test]
    fn declared_count_must_match_complete_words() {
        for raw in [
            "7E8 07 49 06 02 00 00 00 01",
            "7E8 06 49 06 01 00 00 00",
            "7E8 03 49 06 00",
            "7E8 02 49 06",
        ] {
            assert_eq!(parse_can_cvns(raw), Err(CalibrationError::InvalidLength(A)));
        }
        let raw = concat!(
            "7E8 10 13 49 04 02 41 42 43\r",
            "7E8 21 44 45 46 47 48 49 4A\r",
            "7E8 22 4B 4C 4D 4E 20 00"
        );
        assert_eq!(
            parse_can_calibration_ids(raw),
            Err(CalibrationError::InvalidLength(A))
        );
    }

    #[test]
    fn malformed_or_negative_responder_rejects_batch() {
        let good = "7E8 07 49 06 01 00 00 00 01";
        let raw = format!("{good}\r7E9 03 7F 09 11");
        assert_eq!(
            parse_can_cvns(&raw),
            Err(CalibrationError::NegativeResponse { ecu: B, code: 0x11 })
        );
        let raw = format!("{good}\r7E9 07 49 04 01 00 00 00 01");
        assert_eq!(
            parse_can_cvns(&raw),
            Err(CalibrationError::UnexpectedResponse(B))
        );
        assert_eq!(
            parse_can_cvns("7E8 10 0B 49 06 02 00 01 02"),
            Err(CalibrationError::Transport(IsoTpError::Incomplete(A)))
        );
    }

    const CALID_A: &str = concat!(
        "7E8 10 13 49 04 01 41 42 43\r",
        "7E8 21 44 45 46 47 48 49 4A\r",
        "7E8 22 4B 4C 4D 4E 20 00"
    );
    const CVN_A: &str = "7E8 07 49 06 01 00 01 02 03";
    const CVN_B: &str = "7E9 07 49 06 01 00 00 00 02";

    #[test]
    fn calibration_evidence_matches_ecu_not_response_order() {
        let calid_b = CALID_A
            .replace("7E8", "7E9")
            .replace("41 42 43", "58 59 5A");
        let ids = format!("{calid_b}\r{CALID_A}");
        let cvns = format!("{CVN_A}\r{CVN_B}");
        let result = compare_can_calibration_evidence(&ids, &cvns).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].ecu, A);
        assert_eq!(result[0].ids, [*b"ABCDEFGHIJKLMN \0"]);
        assert_eq!(result[0].cvns, [[0, 1, 2, 3]]);
        assert_eq!(result[1].ecu, B);
        assert_eq!(result[1].ids, [*b"XYZDEFGHIJKLMN \0"]);
        assert_eq!(result[1].cvns, [[0, 0, 0, 2]]);
    }

    #[test]
    fn calibration_evidence_rejects_missing_and_additional_ecus() {
        assert_eq!(
            compare_can_calibration_evidence(CALID_A, CVN_B),
            Err(CalibrationAssociationError::MissingCvn(A))
        );
        let cvns = format!("{CVN_A}\r{CVN_B}");
        assert_eq!(
            compare_can_calibration_evidence(CALID_A, &cvns),
            Err(CalibrationAssociationError::MissingCalid(B))
        );
    }

    #[test]
    fn calibration_evidence_rejects_count_mismatch_per_ecu() {
        let cvns = "7E8 10 0B 49 06 02 00 01 02\r7E8 21 03 00 00 00 00";
        assert_eq!(
            compare_can_calibration_evidence(CALID_A, cvns),
            Err(CalibrationAssociationError::CountMismatch(A))
        );
    }

    #[test]
    fn calibration_evidence_distinguishes_can_address_width() {
        let extended = CVN_A.replace("7E8", "000007E8");
        assert_eq!(
            compare_can_calibration_evidence(CALID_A, &extended),
            Err(CalibrationAssociationError::MissingCvn(A))
        );
    }

    #[test]
    fn calibration_evidence_keeps_failure_origin() {
        assert_eq!(
            compare_can_calibration_evidence("7E8 03 7F 09 11", CVN_A),
            Err(CalibrationAssociationError::Calid(
                CalibrationError::NegativeResponse { ecu: A, code: 0x11 }
            ))
        );
        assert_eq!(
            compare_can_calibration_evidence(CALID_A, "7E8 06 49 06 01 00 00 00"),
            Err(CalibrationAssociationError::Cvn(
                CalibrationError::InvalidLength(A)
            ))
        );
    }
}
