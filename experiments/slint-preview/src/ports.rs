//! Explicit, passive OS port enumeration outside the Slint event loop.

use obdium::adapter_discovery::{ConnectionTarget, SerialPortInventory};
use obdium::protocol::{ObdProtocol, ProtocolSelection};
use std::io;
use std::num::NonZeroU32;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

type ScanResult = Result<SerialPortInventory, String>;

pub(crate) struct PortScan {
    result: Receiver<ScanResult>,
}

pub(crate) enum ScanPoll {
    Pending,
    Finished(ScanResult),
}

impl PortScan {
    pub(crate) fn start() -> io::Result<Self> {
        let (sender, result) = mpsc::sync_channel(1);
        // Do not join on the UI thread: OS enumeration may block. The worker
        // owns no UI state or open serial ports; dropping the receiver discards
        // its result if the window closes.
        thread::Builder::new()
            .name("obdium-passive-port-scan".into())
            .spawn(move || {
                let inventory = SerialPortInventory::discover()
                    .map_err(|_| "Could not enumerate serial ports".to_owned());
                let _ = sender.send(inventory);
            })?;
        Ok(Self { result })
    }

    pub(crate) fn poll(&self) -> ScanPoll {
        match self.result.try_recv() {
            Ok(result) => ScanPoll::Finished(result),
            Err(TryRecvError::Empty) => ScanPoll::Pending,
            Err(TryRecvError::Disconnected) => {
                ScanPoll::Finished(Err("Port discovery worker unavailable".into()))
            }
        }
    }
}

// A bounded summary only. Selection will use the exact inventory entry,
// never this truncated presentation text.
pub(crate) fn format_names(names: &[String]) -> String {
    if names.is_empty() {
        return "No serial ports reported".into();
    }
    let preview: Vec<String> = names
        .iter()
        .take(3)
        .map(|name| {
            let mut chars = name.chars();
            let mut text: String = chars.by_ref().take(48).collect();
            if chars.next().is_some() {
                text.push('…');
            }
            text
        })
        .collect();
    let suffix = if names.len() > preview.len() {
        format!(" (+{} more)", names.len() - preview.len())
    } else {
        String::new()
    };
    format!(
        "{} serial port(s), unverified: {}{}",
        names.len(),
        preview.join(", "),
        suffix
    )
}

/// Describe vehicle-side protocol separately from the host serial baud rate.
pub(crate) fn protocol_label(protocol: ObdProtocol) -> &'static str {
    match protocol {
        ObdProtocol::J1850Pwm => "SAE J1850 PWM (41.6 kbit/s)",
        ObdProtocol::J1850Vpw => "SAE J1850 VPW (10.4 kbit/s)",
        ObdProtocol::Iso9141 => "ISO 9141-2 (5-baud init, 10.4 kbit/s)",
        ObdProtocol::KwpSlow => "ISO 14230-4 KWP (5-baud init, 10.4 kbit/s)",
        ObdProtocol::KwpFast => "ISO 14230-4 KWP (fast init, 10.4 kbit/s)",
        ObdProtocol::Can11At500 => "ISO 15765-4 CAN (11-bit ID, 500 kbit/s)",
        ObdProtocol::Can29At500 => "ISO 15765-4 CAN (29-bit ID, 500 kbit/s)",
        ObdProtocol::Can11At250 => "ISO 15765-4 CAN (11-bit ID, 250 kbit/s)",
        ObdProtocol::Can29At250 => "ISO 15765-4 CAN (29-bit ID, 250 kbit/s)",
    }
}

fn selection_label(selection: ProtocolSelection) -> &'static str {
    match selection {
        ProtocolSelection::Automatic => "Automatic (not detected yet)",
        ProtocolSelection::Manual(protocol) => protocol_label(protocol),
    }
}

pub(crate) fn format_target(target: &ConnectionTarget) -> String {
    format!(
        "Selected {}; host serial: {} baud; protocol: {}; no connection opened",
        target.port(),
        target.baud_rate(),
        selection_label(target.protocol())
    )
}

// Selection is deliberately based on exact inventory entries, not display text.
const BAUD_RATES: [u32; 6] = [38_400, 9_600, 115_200, 57_600, 230_400, 4_800];

pub(crate) fn selection_parameters(
    baud_index: i32,
    protocol_index: i32,
) -> Option<(NonZeroU32, ProtocolSelection)> {
    let baud = *BAUD_RATES.get(usize::try_from(baud_index).ok()?)?;
    let protocol = ProtocolSelection::try_from(u8::try_from(protocol_index).ok()?).ok()?;
    Some((NonZeroU32::new(baud)?, protocol))
}

pub(crate) fn prepare_target(
    inventory: &SerialPortInventory,
    port_index: i32,
    baud_index: i32,
    protocol_index: i32,
) -> Option<ConnectionTarget> {
    let port = inventory.names().get(usize::try_from(port_index).ok()?)?;
    if port == "DEMO MODE" {
        return None;
    }
    let (baud, protocol) = selection_parameters(baud_index, protocol_index)?;
    inventory.select(port, baud, protocol)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_rejects_invalid_indices_and_empty_inventory() {
        assert!(selection_parameters(-1, 0).is_none());
        assert!(selection_parameters(6, 0).is_none());
        assert!(selection_parameters(0, -1).is_none());
        assert!(selection_parameters(0, 10).is_none());
        assert!(selection_parameters(0, 256).is_none());
        assert!(prepare_target(&SerialPortInventory::default(), 0, 0, 0).is_none());
        assert!(prepare_target(&SerialPortInventory::default(), -1, 0, 0).is_none());
    }

    #[test]
    fn protocol_and_host_baud_are_independent() {
        for number in 0..=9 {
            let (baud, protocol) = selection_parameters(2, number).unwrap();
            assert_eq!(baud.get(), 115_200);
            assert_eq!(protocol, ProtocolSelection::try_from(number as u8).unwrap());
        }
    }

    #[test]
    fn all_protocol_labels_distinguish_vehicle_network_settings() {
        let expected = [
            "Automatic (not detected yet)",
            "SAE J1850 PWM (41.6 kbit/s)",
            "SAE J1850 VPW (10.4 kbit/s)",
            "ISO 9141-2 (5-baud init, 10.4 kbit/s)",
            "ISO 14230-4 KWP (5-baud init, 10.4 kbit/s)",
            "ISO 14230-4 KWP (fast init, 10.4 kbit/s)",
            "ISO 15765-4 CAN (11-bit ID, 500 kbit/s)",
            "ISO 15765-4 CAN (29-bit ID, 500 kbit/s)",
            "ISO 15765-4 CAN (11-bit ID, 250 kbit/s)",
            "ISO 15765-4 CAN (29-bit ID, 250 kbit/s)",
        ];
        for (number, label) in expected.into_iter().enumerate() {
            let (baud, protocol) = selection_parameters(2, number as i32).unwrap();
            assert_eq!(baud.get(), 115_200);
            assert_eq!(selection_label(protocol), label);
        }
    }

    #[test]
    fn passive_results_never_claim_adapter_or_vehicle_connection() {
        assert_eq!(format_names(&[]), "No serial ports reported");
        assert_eq!(
            format_names(&["COM3".into()]),
            "1 serial port(s), unverified: COM3"
        );
    }

    #[test]
    fn displayed_summary_is_bounded() {
        let names = vec!["x".repeat(500), "COM2".into(), "COM3".into(), "COM4".into()];
        let text = format_names(&names);
        assert!(text.contains('…'));
        assert!(text.ends_with("(+1 more)"));
        assert!(!text.contains("COM4"));
        assert!(text.chars().count() < 150);
    }

    #[test]
    fn pending_failure_and_worker_loss_are_distinct() {
        let (sender, result) = mpsc::sync_channel(1);
        let scan = PortScan { result };
        assert!(matches!(scan.poll(), ScanPoll::Pending));
        sender
            .send(Err("Could not enumerate serial ports".into()))
            .unwrap();
        assert!(matches!(
            scan.poll(),
            ScanPoll::Finished(Err(message)) if message == "Could not enumerate serial ports"
        ));
        drop(sender);
        assert!(matches!(
            scan.poll(),
            ScanPoll::Finished(Err(message)) if message == "Port discovery worker unavailable"
        ));
    }
}
