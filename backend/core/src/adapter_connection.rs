//! Explicit adapter connection, separate from passive discovery.
//!
//! This synchronous service is intended for an owned background worker, not
//! a GUI callback. A configured adapter is not evidence of ECU communication.

use crate::adapter_discovery::{ConnectionTarget, SerialPortInventory};
use crate::dtc_transaction::{
    decode_elm_dtc_transaction, DtcService, DtcTransactionError, EcuDtcReply,
};
use crate::isotp::CanId;
use crate::live_data::{decode_can_read, expected_sources, LivePid, LiveRead, LiveReadError};
use crate::pid_support::{EcuSource, Pid00Inventory};
use crate::protocol::ProtocolSelection;
use crate::{Command, Error, OBD};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum AdapterConnectionError {
    #[error("An adapter is already configured; disconnect before reconnecting")]
    AlreadyConfigured,
    #[error("Synthetic replay is not a physical serial port")]
    SyntheticTarget,
    #[error("Could not refresh serial port inventory: {0}")]
    Discovery(#[source] serialport::Error),
    #[error("Selected serial port is no longer available")]
    PortUnavailable,
    #[error("Adapter initialization failed: {0}")]
    Initialization(#[source] Error),
}

/// Failures are distinct from successful empty diagnostic replies.
#[derive(Debug, thiserror::Error)]
pub enum NativeReadError {
    #[error("No configured adapter")]
    Disconnected,
    #[error("Refresh the vehicle capability probe before this read")]
    ProbeRequired,
    #[error("This native read currently supports verified classic CAN only")]
    UnsupportedProtocol,
    #[error("Diagnostic transport failed: {0}")]
    Transport(#[source] Error),
    #[error("Adapter explicitly reported no DTC data")]
    NoDtcData,
    #[error("DTC response failed validation: {0}")]
    Dtc(#[from] DtcTransactionError),
    #[error("Live measurement failed validation: {0}")]
    Live(#[from] LiveReadError),
    #[error("Unexpected responding ECU: {0:?}")]
    UnexpectedSource(EcuSource),
}

/// A snapshot of observed DTC responses, not a complete vehicle health report.
#[derive(Debug)]
pub struct DtcRead {
    pub service: DtcService,
    pub replies: Vec<EcuDtcReply>,
    /// Previously probed ECUs that did not respond to this DTC request.
    pub missing_sources: Vec<EcuSource>,
}

/// Exclusive owner of the existing diagnostic engine. The raw engine is
/// deliberately not exposed to callers of this read-only service API.
pub struct NativeAdapter {
    obd: OBD,
}

impl Default for NativeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeAdapter {
    pub fn new() -> Self {
        Self { obd: OBD::new() }
    }

    pub(crate) fn with_shutdown(shutdown: Arc<AtomicBool>) -> Self {
        Self {
            obd: OBD::with_shutdown(shutdown),
        }
    }

    /// Explicitly initialize the selected adapter using the existing core.
    ///
    /// This may block during OS enumeration, serial opening and initialization.
    /// No ECU communication is asserted; a subsequent probe must establish it.
    /// Port names are not stable hardware identities, and a hotplug race remains
    /// possible between enumeration and opening. Do not auto-reconnect.
    pub fn connect(&mut self, target: &ConnectionTarget) -> Result<(), AdapterConnectionError> {
        connect_selected(
            self.obd.is_connected(),
            target,
            SerialPortInventory::discover,
            |port, baud, protocol| self.obd.connect(port, baud, protocol),
        )
    }

    /// Local adapter handle state only; not a liveness or vehicle check.
    pub fn is_adapter_configured(&self) -> bool {
        self.obd.is_connected()
    }

    /// Explicit initial read-only probe. The checkpoint belongs to this adapter,
    /// is cleared on disconnect or another command, and is not a liveness promise.
    pub fn probe_capabilities(&mut self) -> Result<&Pid00Inventory, NativeReadError> {
        if !self.is_adapter_configured() {
            return Err(NativeReadError::Disconnected);
        }
        self.obd
            .refresh_current_pid00()
            .map_err(NativeReadError::Transport)
    }

    /// Read one DTC status using a fresh checkpoint and existing CAN decoder.
    /// The checkpoint is consumed by dispatch; no retries or automatic probe.
    /// Result covers observed responding ECUs only, not every ECU in the vehicle.
    /// The caller must enforce session identity, timing and publication rules.
    pub fn read_can_dtcs(&mut self, service: DtcService) -> Result<DtcRead, NativeReadError> {
        if !self.is_adapter_configured() {
            return Err(NativeReadError::Disconnected);
        }
        let expected = expected_can_sources(self.obd.current_pid00())?;
        read_dtcs(&expected, service, |command| {
            self.obd.send_command(&mut Command::new_svc(command))?;
            self.obd
                .get_at_response()?
                .raw_response
                .ok_or(Error::InvalidResponse)
        })
    }

    /// Read one supported standard measurement, preserving ECU provenance.
    /// Like DTC reads, this consumes the checkpoint and requires a fresh probe
    /// before a subsequent command. No automatic polling or retries.
    pub fn read_can_live(&mut self, pid: LivePid) -> Result<LiveRead, NativeReadError> {
        if !self.is_adapter_configured() {
            return Err(NativeReadError::Disconnected);
        }
        let inventory = self
            .obd
            .current_pid00()
            .ok_or(NativeReadError::ProbeRequired)?;
        if inventory.protocol().can_parameters().is_none() {
            return Err(NativeReadError::UnsupportedProtocol);
        }
        let expected = expected_sources(inventory, pid);
        read_live(&expected, pid, |command| {
            self.obd.send_command(&mut Command::new_pid(command))?;
            self.obd
                .get_at_response()?
                .raw_response
                .ok_or(Error::InvalidResponse)
        })
    }

    pub fn disconnect(&mut self) {
        self.obd.disconnect();
    }
}

fn read_live(
    expected: &[EcuSource],
    pid: LivePid,
    request: impl FnOnce(&[u8; 4]) -> Result<String, Error>,
) -> Result<LiveRead, NativeReadError> {
    if expected.is_empty() {
        return Err(LiveReadError::NotReportedSupported.into());
    }
    let raw = request(pid.command()).map_err(NativeReadError::Transport)?;
    Ok(decode_can_read(&raw, pid, expected)?)
}

fn expected_can_sources(
    inventory: Option<&Pid00Inventory>,
) -> Result<Vec<EcuSource>, NativeReadError> {
    let inventory = inventory.ok_or(NativeReadError::ProbeRequired)?;
    if inventory.protocol().can_parameters().is_none() {
        return Err(NativeReadError::UnsupportedProtocol);
    }
    if inventory.ecus().is_empty() {
        return Err(NativeReadError::ProbeRequired);
    }
    Ok(inventory.ecus().iter().map(|ecu| ecu.source()).collect())
}

fn read_dtcs(
    expected: &[EcuSource],
    service: DtcService,
    request: impl FnOnce(&[u8; 2]) -> Result<String, Error>,
) -> Result<DtcRead, NativeReadError> {
    if expected.is_empty() {
        return Err(NativeReadError::ProbeRequired);
    }
    let command = match service {
        DtcService::Confirmed => b"03",
        DtcService::Pending => b"07",
        DtcService::Permanent => b"0A",
    };
    let raw = request(command).map_err(NativeReadError::Transport)?;
    if matches!(raw.trim_ascii(), "NO DATA" | "NODATA") {
        return Err(NativeReadError::NoDtcData);
    }
    let replies = decode_elm_dtc_transaction(&raw, service)?;
    let mut observed = Vec::with_capacity(replies.len());
    for reply in &replies {
        let source = match reply.ecu {
            CanId::Standard(id) => EcuSource::Can11(id),
            CanId::Extended(id) => EcuSource::Can29(id),
        };
        if !expected.contains(&source) {
            return Err(NativeReadError::UnexpectedSource(source));
        }
        observed.push(source);
    }
    let missing_sources = expected
        .iter()
        .copied()
        .filter(|source| !observed.contains(source))
        .collect();
    Ok(DtcRead {
        service,
        replies,
        missing_sources,
    })
}

fn protocol_number(selection: ProtocolSelection) -> u8 {
    match selection {
        ProtocolSelection::Automatic => 0,
        ProtocolSelection::Manual(protocol) => protocol as u8,
    }
}

fn connect_selected(
    already_configured: bool,
    target: &ConnectionTarget,
    discover: impl FnOnce() -> serialport::Result<SerialPortInventory>,
    initialize: impl FnOnce(&str, u32, u8) -> Result<(), Error>,
) -> Result<(), AdapterConnectionError> {
    if already_configured {
        return Err(AdapterConnectionError::AlreadyConfigured);
    }
    // The legacy engine interprets this exact name as synthetic replay.
    if target.port() == "DEMO MODE" {
        return Err(AdapterConnectionError::SyntheticTarget);
    }
    let inventory = discover().map_err(AdapterConnectionError::Discovery)?;
    if !inventory.names().iter().any(|name| name == target.port()) {
        return Err(AdapterConnectionError::PortUnavailable);
    }
    initialize(
        target.port(),
        target.baud_rate(),
        protocol_number(target.protocol()),
    )
    .map_err(AdapterConnectionError::Initialization)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter_discovery::discover_with;
    use std::num::NonZeroU32;

    fn inventory(names: &[&str]) -> SerialPortInventory {
        discover_with(|| {
            Ok(names
                .iter()
                .map(|name| serialport::SerialPortInfo {
                    port_name: (*name).into(),
                    port_type: serialport::SerialPortType::Unknown,
                })
                .collect())
        })
        .expect("inventory")
    }

    fn target(name: &str, protocol: u8) -> ConnectionTarget {
        inventory(&[name])
            .select(
                name,
                NonZeroU32::new(38_400).expect("nonzero"),
                ProtocolSelection::try_from(protocol).expect("protocol"),
            )
            .expect("target")
    }

    #[test]
    fn disconnected_adapter_cannot_probe_or_read_dtcs() {
        let mut adapter = NativeAdapter::new();
        assert!(matches!(
            adapter.probe_capabilities(),
            Err(NativeReadError::Disconnected)
        ));
        assert!(matches!(
            adapter.read_can_dtcs(DtcService::Confirmed),
            Err(NativeReadError::Disconnected)
        ));
        assert!(matches!(
            adapter.read_can_live(LivePid::EngineSpeed),
            Err(NativeReadError::Disconnected)
        ));
    }

    #[test]
    fn missing_checkpoint_never_dispatches() {
        assert!(matches!(
            expected_can_sources(None),
            Err(NativeReadError::ProbeRequired)
        ));
        assert!(matches!(
            read_dtcs(&[], DtcService::Confirmed, |_| panic!("must not dispatch")),
            Err(NativeReadError::ProbeRequired)
        ));
    }

    #[test]
    fn unsupported_live_pid_never_dispatches() {
        assert!(matches!(
            read_live(&[], LivePid::EngineSpeed, |_| panic!("must not dispatch")),
            Err(NativeReadError::Live(LiveReadError::NotReportedSupported))
        ));
    }

    #[test]
    fn live_reads_dispatch_only_the_requested_standard_pid() {
        let expected = [EcuSource::Can11(0x7E8)];
        for (pid, command, raw) in [
            (LivePid::EngineLoad, b"0104", "7E8 03 41 04 FF"),
            (LivePid::CoolantTemperature, b"0105", "7E8 03 41 05 40"),
            (LivePid::EngineSpeed, b"010C", "7E8 04 41 0C 00 00"),
            (LivePid::VehicleSpeed, b"010D", "7E8 03 41 0D 00"),
        ] {
            let result = read_live(&expected, pid, |actual| {
                assert_eq!(actual, command);
                Ok(raw.into())
            })
            .expect("live read");
            assert_eq!(result.pid, pid);
            assert_eq!(result.readings[0].source, expected[0]);
            assert!(result.missing_sources.is_empty());
        }
    }

    #[test]
    fn live_transport_failure_is_distinct_from_no_data() {
        let expected = [EcuSource::Can11(0x7E8)];
        assert!(matches!(
            read_live(&expected, LivePid::EngineSpeed, |_| {
                Err(Error::ReplyIdleTimeout)
            }),
            Err(NativeReadError::Transport(Error::ReplyIdleTimeout))
        ));
        assert!(matches!(
            read_live(&expected, LivePid::EngineSpeed, |_| Ok("NO DATA".into())),
            Err(NativeReadError::Live(LiveReadError::NoData))
        ));
    }

    #[test]
    fn extended_can_live_read_keeps_source_and_missing_peer() {
        let source = EcuSource::Can29(0x18DAF110);
        let peer = EcuSource::Can29(0x18DAF111);
        let result = read_live(&[source, peer], LivePid::VehicleSpeed, |_| {
            Ok("18DAF110 03 41 0D 00".into())
        })
        .expect("observed reading");
        assert_eq!(result.readings[0].source, source);
        assert_eq!(result.readings[0].value.value, 0.0);
        assert_eq!(result.missing_sources, [peer]);
    }

    #[test]
    fn capability_checkpoint_preserves_ecu_sources() {
        use crate::protocol::{confirm_automatic_probe, parse_reported_protocol};
        let report = parse_reported_protocol("A6").expect("protocol");
        let raw = "7E8 06 41 00 80 00 00 00\r7E9 06 41 00 00 00 00 00";
        let inventory =
            Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).expect("probe"));
        assert_eq!(
            expected_can_sources(Some(&inventory)).expect("sources"),
            [EcuSource::Can11(0x7E8), EcuSource::Can11(0x7E9)]
        );
    }

    #[test]
    fn legacy_checkpoint_is_not_accepted_by_can_reader() {
        use crate::protocol::{LegacyProbe, ObdProtocol, ProtocolEvidence};
        let inventory = Pid00Inventory::from_probe(ProtocolEvidence::Legacy(
            ObdProtocol::Iso9141,
            vec![LegacyProbe {
                source: 0x10,
                bitmap: [0; 4],
            }],
        ));
        assert!(matches!(
            expected_can_sources(Some(&inventory)),
            Err(NativeReadError::UnsupportedProtocol)
        ));
    }

    #[test]
    fn each_dtc_status_uses_only_its_read_command() {
        let expected = [EcuSource::Can11(0x7E8)];
        for (service, command, raw) in [
            (DtcService::Confirmed, b"03", "7E8 02 43 00"),
            (DtcService::Pending, b"07", "7E8 02 47 00"),
            (DtcService::Permanent, b"0A", "7E8 02 4A 00"),
        ] {
            let replies = read_dtcs(&expected, service, |actual| {
                assert_eq!(actual, command);
                Ok(raw.into())
            })
            .expect("read");
            assert_eq!(replies.service, service);
            assert_eq!(replies.replies.len(), 1);
            assert!(replies.replies[0].codes.is_empty());
            assert!(replies.missing_sources.is_empty());
        }
    }

    #[test]
    fn missing_or_unexpected_response_is_not_an_empty_success() {
        let expected = [EcuSource::Can11(0x7E8)];
        assert!(matches!(
            read_dtcs(&expected, DtcService::Confirmed, |_| Ok(String::new())),
            Err(NativeReadError::Dtc(_))
        ));
        assert!(matches!(
            read_dtcs(&expected, DtcService::Confirmed, |_| {
                Ok("7E9 02 43 00".into())
            }),
            Err(NativeReadError::UnexpectedSource(EcuSource::Can11(0x7E9)))
        ));
        assert!(matches!(
            read_dtcs(&expected, DtcService::Confirmed, |_| {
                Err(Error::ReplyIdleTimeout)
            }),
            Err(NativeReadError::Transport(Error::ReplyIdleTimeout))
        ));
    }

    #[test]
    fn explicit_no_data_and_partial_zero_count_remain_distinct() {
        let expected = [EcuSource::Can11(0x7E8), EcuSource::Can11(0x7E9)];
        assert!(matches!(
            read_dtcs(&expected, DtcService::Confirmed, |_| Ok("NO DATA".into())),
            Err(NativeReadError::NoDtcData)
        ));
        let result = read_dtcs(&expected, DtcService::Confirmed, |_| {
            Ok("7E8 02 43 00".into())
        })
        .expect("observed zero count");
        assert!(result.replies[0].codes.is_empty());
        assert_eq!(result.missing_sources, [EcuSource::Can11(0x7E9)]);
    }

    #[test]
    fn observed_subset_does_not_manufacture_missing_ecu_results() {
        let expected = [EcuSource::Can11(0x7E8), EcuSource::Can11(0x7E9)];
        let replies = read_dtcs(&expected, DtcService::Confirmed, |_| {
            Ok("7E8 04 43 01 14 3C".into())
        })
        .expect("observed subset");
        assert_eq!(replies.replies.len(), 1);
        assert_eq!(replies.replies[0].ecu, CanId::Standard(0x7E8));
        assert_eq!(replies.replies[0].codes[0].code, "P143C");
        assert_eq!(replies.missing_sources, [EcuSource::Can11(0x7E9)]);
    }

    #[test]
    fn new_adapter_is_disconnected_and_disconnect_is_idempotent() {
        let mut adapter = NativeAdapter::new();
        assert!(!adapter.is_adapter_configured());
        adapter.disconnect();
        adapter.disconnect();
        assert!(!adapter.is_adapter_configured());
    }

    #[test]
    fn busy_adapter_is_not_reconfigured() {
        let result = connect_selected(
            true,
            &target("COM3", 0),
            || panic!("must not enumerate"),
            |_, _, _| panic!("must not initialize"),
        );
        assert!(matches!(
            result,
            Err(AdapterConnectionError::AlreadyConfigured)
        ));
    }

    #[test]
    fn synthetic_target_cannot_enter_physical_connection_path() {
        let result = connect_selected(
            false,
            &target("DEMO MODE", 0),
            || panic!("must not enumerate"),
            |_, _, _| panic!("must not initialize"),
        );
        assert!(matches!(
            result,
            Err(AdapterConnectionError::SyntheticTarget)
        ));
    }

    #[test]
    fn missing_port_and_enumeration_failure_never_initialize() {
        let target = target("COM3", 0);
        let missing = connect_selected(
            false,
            &target,
            || Ok(inventory(&["COM4"])),
            |_, _, _| panic!("must not initialize"),
        );
        assert!(matches!(
            missing,
            Err(AdapterConnectionError::PortUnavailable)
        ));
        let failed = connect_selected(
            false,
            &target,
            || {
                Err(serialport::Error::new(
                    serialport::ErrorKind::Unknown,
                    "failed",
                ))
            },
            |_, _, _| panic!("must not initialize"),
        );
        assert!(matches!(failed, Err(AdapterConnectionError::Discovery(_))));
    }

    #[test]
    fn exact_selection_is_forwarded_once_for_all_standard_protocols() {
        for number in 0..=9 {
            let target = target("COM3", number);
            let result = connect_selected(
                false,
                &target,
                || Ok(inventory(&["COM3", "COM4"])),
                |port, baud, protocol| {
                    assert_eq!((port, baud, protocol), ("COM3", 38_400, number));
                    Ok(())
                },
            );
            assert!(result.is_ok());
        }
    }

    #[test]
    fn initialization_error_is_not_reported_as_success() {
        let result = connect_selected(
            false,
            &target("COM3", 6),
            || Ok(inventory(&["COM3"])),
            |_, _, _| Err(Error::ConnectionFailed),
        );
        assert!(matches!(
            result,
            Err(AdapterConnectionError::Initialization(
                Error::ConnectionFailed
            ))
        ));
    }
}
