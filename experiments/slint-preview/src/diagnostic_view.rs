//! Diagnostic presentation independent of serial access and Slint widgets.
//! The preview only renders explicitly labelled synthetic fixtures.

use crate::ports::protocol_label;
use obdium::adapter_connection::DtcRead;
use obdium::diagnostic_worker::CapabilitySnapshot;
use obdium::dtc_transaction::{decode_elm_dtc_transaction, DtcService};
use obdium::isotp::CanId;
use obdium::live_data::{EcuLiveReading, LivePid, LiveRead};
use obdium::pid_support::{EcuSource, PidSupport};
use obdium::scalar::{Scalar, Unit};

fn source_text(source: EcuSource) -> String {
    match source {
        EcuSource::Can11(id) => format!("CAN {id:03X}"),
        EcuSource::Can29(id) => format!("CAN {id:08X}"),
        EcuSource::Legacy(id) => format!("Legacy {id:02X}"),
    }
}

fn service_text(service: DtcService) -> &'static str {
    match service {
        DtcService::Confirmed => "Confirmed",
        DtcService::Pending => "Pending",
        DtcService::Permanent => "Permanent",
    }
}

fn format_dtc_read(read: &DtcRead) -> String {
    let mut lines = vec![format!(
        "{} DTCs — observed responses",
        service_text(read.service)
    )];
    if read.replies.is_empty() {
        lines.push("No validated ECU replies".into());
    }
    for reply in &read.replies {
        let source = match reply.ecu {
            CanId::Standard(id) => EcuSource::Can11(id),
            CanId::Extended(id) => EcuSource::Can29(id),
        };
        let detail = if reply.codes.is_empty() {
            "Zero codes reported".to_owned()
        } else {
            let codes: Vec<_> = reply
                .codes
                .iter()
                .take(4)
                .map(|code| code.code.as_str())
                .collect();
            let omitted = reply.codes.len() - codes.len();
            if omitted == 0 {
                codes.join(", ")
            } else {
                format!("{} (+{omitted} more)", codes.join(", "))
            }
        };
        lines.push(format!("{}: {detail}", source_text(source)));
    }
    for &source in &read.missing_sources {
        lines.push(format!("{}: no reply", source_text(source)));
    }
    lines.join("\n")
}

fn format_live_read(read: &LiveRead) -> String {
    let (label, unit) = match read.pid {
        LivePid::EngineLoad => ("Engine load", Unit::Percent),
        LivePid::CoolantTemperature => ("Coolant temperature", Unit::Celsius),
        LivePid::EngineSpeed => ("Engine speed", Unit::RPM),
        LivePid::VehicleSpeed => ("Vehicle speed", Unit::KilometersPerHour),
    };
    let mut lines = vec![format!("{label} — observed responses")];
    if read.readings.is_empty() {
        lines.push("No validated ECU readings".into());
    }
    for reading in &read.readings {
        let source = source_text(reading.source);
        let value = &reading.value;
        if value.unit == unit && value.value.is_finite() {
            lines.push(format!("{source}: {} {}", value.value, unit.as_str()));
        } else {
            lines.push(format!("{source}: invalid measurement"));
        }
    }
    for &source in &read.missing_sources {
        lines.push(format!("{}: no reply", source_text(source)));
    }
    lines.join("\n")
}

const SENSOR_OPTIONS: [(&str, LivePid); 4] = [
    ("Load", LivePid::EngineLoad),
    ("Coolant", LivePid::CoolantTemperature),
    ("RPM", LivePid::EngineSpeed),
    ("Speed", LivePid::VehicleSpeed),
];

pub(crate) struct SensorChoice {
    pub label: &'static str,
    detail: String,
}

fn sensor_choices(snapshot: &CapabilitySnapshot) -> Vec<SensorChoice> {
    if snapshot.protocol.can_parameters().is_none() {
        return Vec::new();
    }
    SENSOR_OPTIONS
        .into_iter()
        .filter(|&(_, pid)| {
            snapshot.sources().any(|source| {
                snapshot.reported_support(source, pid) == PidSupport::ReportedSupported
            })
        })
        .map(|(label, pid)| {
            let sources: Vec<_> = snapshot
                .sources()
                .map(|source| {
                    let status = match snapshot.reported_support(source, pid) {
                        PidSupport::ReportedSupported => "yes",
                        PidSupport::ReportedUnsupported => "no",
                        PidSupport::Unknown => "unknown",
                    };
                    format!("{}={status}", source_text(source))
                })
                .collect();
            SensorChoice {
                label,
                detail: format!("SYNTHETIC recorded {label} support: {}", sources.join(", ")),
            }
        })
        .collect()
}

pub(crate) fn synthetic_sensor_choices() -> Vec<SensorChoice> {
    synthetic_capability_snapshot()
        .map(|snapshot| sensor_choices(&snapshot))
        .unwrap_or_default()
}

pub(crate) fn sensor_detail(choices: &[SensorChoice], active: bool, index: i32) -> &str {
    if !active {
        return "";
    }
    usize::try_from(index)
        .ok()
        .and_then(|index| choices.get(index))
        .map_or("", |choice| choice.detail.as_str())
}

fn format_capabilities(snapshot: &CapabilitySnapshot) -> String {
    let mut lines = vec![format!(
        "Recorded PID 00 capabilities — protocol {}: {}",
        snapshot.protocol as u8,
        protocol_label(snapshot.protocol)
    )];
    if snapshot.protocol.can_parameters().is_none() {
        lines.push("Native live reads not implemented for this protocol".into());
    }
    for source in snapshot.sources() {
        let mut fields = Vec::new();
        for (label, pid) in SENSOR_OPTIONS {
            let status = match snapshot.reported_support(source, pid) {
                PidSupport::ReportedSupported => "yes",
                PidSupport::ReportedUnsupported => "no",
                PidSupport::Unknown => "unknown",
            };
            fields.push(format!("{label}={status}"));
        }
        lines.push(format!("{}: {}", source_text(source), fields.join(", ")));
    }
    lines.join("\n")
}

fn synthetic_capability_snapshot() -> Result<CapabilitySnapshot, obdium::protocol::ProtocolError> {
    let raw = "7E8 06 41 00 00 18 00 00\r7E9 06 41 00 00 08 00 00";
    CapabilitySnapshot::from_offline_automatic_probe("A6", raw)
}

fn synthetic_capability_preview() -> String {
    match synthetic_capability_snapshot() {
        Ok(snapshot) => format_capabilities(&snapshot),
        Err(_) => "Synthetic capability fixture rejected".into(),
    }
}

pub(crate) fn synthetic_diagnostic_preview() -> String {
    // Static fixture, not a sample from the demo worker or a physical ECU.
    let read = LiveRead {
        pid: LivePid::VehicleSpeed,
        readings: vec![EcuLiveReading {
            source: EcuSource::Can11(0x7E8),
            value: Scalar::new(0.0, Unit::KilometersPerHour, None),
            payload: vec![0x41, 0x0D, 0],
        }],
        missing_sources: vec![EcuSource::Can11(0x7E9)],
    };
    format!(
        "SYNTHETIC EXAMPLES — not vehicle data\n{}\n{}",
        format_live_read(&read),
        synthetic_capability_preview()
    )
}

/// Explicit, static fixtures only. Selecting a category never dispatches a request.
pub(crate) fn synthetic_dtc_detail(active: bool, index: i32) -> String {
    if !active {
        return String::new();
    }
    let (service, raw, missing_sources) = match index {
        0 => (
            DtcService::Confirmed,
            "7E8 04 43 01 14 3C",
            vec![EcuSource::Can11(0x7E9)],
        ),
        1 => (
            DtcService::Pending,
            "7E8 02 47 00\r7E9 04 47 01 14 3C",
            Vec::new(),
        ),
        2 => (
            DtcService::Permanent,
            "7E9 02 4A 00",
            vec![EcuSource::Can11(0x7E8)],
        ),
        _ => return String::new(),
    };
    let Ok(replies) = decode_elm_dtc_transaction(raw, service) else {
        return "Synthetic DTC fixture rejected".into();
    };
    let read = DtcRead {
        service,
        replies,
        missing_sources,
    };
    format!(
        "SYNTHETIC EXAMPLE — not vehicle data\n{}",
        format_dtc_read(&read)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_preview_preserves_zero_and_missing_sources() {
        let text = synthetic_diagnostic_preview();
        assert!(text.starts_with("SYNTHETIC EXAMPLE"));
        assert!(text.contains("Vehicle speed"));
        assert!(text.contains("CAN 7E8: 0 km/h"));
        assert!(text.contains("CAN 7E9: no reply"));
    }

    #[test]
    fn synthetic_capabilities_distinguish_ecus_without_claiming_liveness() {
        let text = synthetic_capability_preview();
        assert!(text.contains("protocol 6: ISO 15765-4 CAN (11-bit ID, 500 kbit/s)"));
        assert!(text.contains("CAN 7E8: Load=no, Coolant=no, RPM=yes, Speed=yes"));
        assert!(text.contains("CAN 7E9: Load=no, Coolant=no, RPM=no, Speed=yes"));
        assert!(!text.contains("CAN 7EA"));
        assert!(synthetic_diagnostic_preview().contains(&text));
    }

    #[test]
    fn selector_lists_only_reported_supported_native_measurements() {
        let choices = synthetic_sensor_choices();
        let labels: Vec<_> = choices.iter().map(|choice| choice.label).collect();
        assert_eq!(labels, ["RPM", "Speed"]);
        assert_eq!(
            sensor_detail(&choices, true, 0),
            "SYNTHETIC recorded RPM support: CAN 7E8=yes, CAN 7E9=no"
        );
        assert_eq!(
            sensor_detail(&choices, true, 1),
            "SYNTHETIC recorded Speed support: CAN 7E8=yes, CAN 7E9=yes"
        );
        for index in [-1, 2, i32::MAX] {
            assert!(sensor_detail(&choices, true, index).is_empty());
        }
        assert!(sensor_detail(&choices, false, 0).is_empty());
    }

    #[test]
    fn zero_bitmap_offers_no_sensor_choices() {
        let snapshot =
            CapabilitySnapshot::from_offline_automatic_probe("A6", "7E8 06 41 00 00 00 00 00")
                .unwrap();
        assert!(sensor_choices(&snapshot).is_empty());
    }

    #[test]
    fn malformed_offline_probe_cannot_create_capability_evidence() {
        let raw = "7E8 06 41 00 00 18 00 00";
        assert!(CapabilitySnapshot::from_offline_automatic_probe("A0", raw).is_err());
        assert!(CapabilitySnapshot::from_offline_automatic_probe("A7", raw).is_err());
        assert!(CapabilitySnapshot::from_offline_automatic_probe("A6", "").is_err());
    }

    #[test]
    fn live_read_preserves_units_and_ecu_identity() {
        for (pid, unit, value, expected) in [
            (LivePid::EngineLoad, Unit::Percent, 50.0, "50 %"),
            (LivePid::CoolantTemperature, Unit::Celsius, -40.0, "-40 °C"),
            (LivePid::EngineSpeed, Unit::RPM, 1726.0, "1726 RPM"),
            (
                LivePid::VehicleSpeed,
                Unit::KilometersPerHour,
                0.0,
                "0 km/h",
            ),
        ] {
            let read = LiveRead {
                pid,
                readings: vec![EcuLiveReading {
                    source: EcuSource::Can29(0x18DAF110),
                    value: Scalar::new(value, unit, None),
                    payload: Vec::new(),
                }],
                missing_sources: Vec::new(),
            };
            assert!(format_live_read(&read).contains(&format!("CAN 18DAF110: {expected}")));
        }
    }

    #[test]
    fn empty_or_invalid_live_read_is_not_displayed_as_zero() {
        let mut read = LiveRead {
            pid: LivePid::EngineSpeed,
            readings: Vec::new(),
            missing_sources: vec![EcuSource::Can11(0x7E9)],
        };
        let text = format_live_read(&read);
        assert!(text.contains("No validated ECU readings"));
        assert!(text.contains("CAN 7E9: no reply"));
        assert!(!text.contains("0 RPM"));
        for value in [
            Scalar::new(0.0, Unit::NoData, None),
            Scalar::new(f32::NAN, Unit::RPM, None),
        ] {
            read.readings = vec![EcuLiveReading {
                source: EcuSource::Can11(0x7E8),
                value,
                payload: Vec::new(),
            }];
            let text = format_live_read(&read);
            assert!(text.contains("CAN 7E8: invalid measurement"));
            assert!(!text.contains("0 RPM"));
        }
    }

    #[test]
    fn synthetic_preview_keeps_code_and_missing_ecu_separate() {
        let text = synthetic_dtc_detail(true, 0);
        assert!(text.starts_with("SYNTHETIC EXAMPLE"));
        assert!(text.contains("CAN 7E8: P143C"));
        assert!(text.contains("CAN 7E9: no reply"));
    }

    #[test]
    fn dtc_category_selection_preserves_service_and_source_evidence() {
        let pending = synthetic_dtc_detail(true, 1);
        assert!(pending.starts_with("SYNTHETIC EXAMPLE"));
        assert!(pending.contains("Pending DTCs"));
        assert!(pending.contains("CAN 7E8: Zero codes reported"));
        assert!(pending.contains("CAN 7E9: P143C"));
        assert!(!pending.contains("no reply"));

        let permanent = synthetic_dtc_detail(true, 2);
        assert!(permanent.starts_with("SYNTHETIC EXAMPLE"));
        assert!(permanent.contains("Permanent DTCs"));
        assert!(permanent.contains("CAN 7E9: Zero codes reported"));
        assert!(permanent.contains("CAN 7E8: no reply"));
        assert!(!permanent.contains("P143C"));
    }

    #[test]
    fn dtc_detail_is_empty_outside_demo_or_for_invalid_selection() {
        for index in [-1, 0, 1, 2, 3, i32::MAX] {
            assert!(synthetic_dtc_detail(false, index).is_empty());
        }
        for index in [-1, 3, i32::MAX] {
            assert!(synthetic_dtc_detail(true, index).is_empty());
        }
    }

    #[test]
    fn zero_codes_does_not_imply_silent_ecu_is_clear() {
        let service = DtcService::Pending;
        let read = DtcRead {
            service,
            replies: decode_elm_dtc_transaction("7E8 02 47 00", service).unwrap(),
            missing_sources: vec![EcuSource::Can11(0x7E9)],
        };
        let text = format_dtc_read(&read);
        assert!(text.contains("Pending DTCs"));
        assert!(text.contains("CAN 7E8: Zero codes reported"));
        assert!(text.contains("CAN 7E9: no reply"));
    }

    #[test]
    fn missing_all_replies_never_displays_zero_codes() {
        let read = DtcRead {
            service: DtcService::Permanent,
            replies: Vec::new(),
            missing_sources: vec![EcuSource::Can29(0x18DAF110)],
        };
        let text = format_dtc_read(&read);
        assert!(text.contains("Permanent DTCs"));
        assert!(text.contains("No validated ECU replies"));
        assert!(text.contains("CAN 18DAF110: no reply"));
        assert!(!text.contains("Zero codes"));
    }
}
