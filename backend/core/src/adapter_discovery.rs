//! Passive serial-port discovery for the native application.
//!
//! Listing a port does not establish that it is an OBD adapter or that a
//! vehicle is connected. This module never opens a port or sends commands.

use crate::protocol::ProtocolSelection;
use std::num::NonZeroU32;

/// Snapshot of OS-reported serial ports, not a list of confirmed OBD adapters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SerialPortInventory {
    names: Vec<String>,
}

/// Explicit connection parameters, selected from a passive snapshot.
/// The transport must still revalidate availability when opening the port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionTarget {
    port: String,
    baud_rate: NonZeroU32,
    protocol: ProtocolSelection,
}

impl SerialPortInventory {
    /// Propagate enumeration failures instead of reporting an empty inventory.
    pub fn discover() -> serialport::Result<Self> {
        discover_with(serialport::available_ports)
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Require an exact OS-reported name and a nonzero host serial baud rate.
    /// This does not open the selected port or authorize vehicle commands.
    pub fn select(
        &self,
        port: &str,
        baud_rate: NonZeroU32,
        protocol: ProtocolSelection,
    ) -> Option<ConnectionTarget> {
        let index = self
            .names
            .binary_search_by(|name| name.as_str().cmp(port))
            .ok()?;
        Some(ConnectionTarget {
            port: self.names[index].clone(),
            baud_rate,
            protocol,
        })
    }
}

impl ConnectionTarget {
    pub fn port(&self) -> &str {
        &self.port
    }

    pub fn baud_rate(&self) -> u32 {
        self.baud_rate.get()
    }

    pub fn protocol(&self) -> ProtocolSelection {
        self.protocol
    }
}

pub(crate) fn discover_with(
    enumerate: impl FnOnce() -> serialport::Result<Vec<serialport::SerialPortInfo>>,
) -> serialport::Result<SerialPortInventory> {
    let mut names: Vec<_> = enumerate()?
        .into_iter()
        .map(|port| port.port_name)
        .filter(|name| !name.is_empty() && !name.chars().any(char::is_control))
        .collect();
    names.sort_unstable();
    names.dedup();
    Ok(SerialPortInventory { names })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ObdProtocol;
    use serialport::{Error, ErrorKind, SerialPortInfo, SerialPortType};

    fn port(name: &str) -> SerialPortInfo {
        SerialPortInfo {
            port_name: name.into(),
            port_type: SerialPortType::Unknown,
        }
    }

    #[test]
    fn enumeration_is_sorted_deduplicated_and_preserves_exact_names() {
        let inventory = discover_with(|| {
            Ok(vec![
                port("COM3"),
                port("/dev/ttyUSB0"),
                port("COM3"),
                port(""),
                port("bad\nport"),
                port("/dev/serial/by-id/Device Name"),
            ])
        })
        .expect("enumeration");
        assert_eq!(
            inventory.names(),
            ["/dev/serial/by-id/Device Name", "/dev/ttyUSB0", "COM3"]
        );
    }

    #[test]
    fn an_empty_inventory_is_not_an_enumeration_error() {
        let inventory = discover_with(|| Ok(Vec::new())).expect("enumeration");
        assert!(inventory.names().is_empty());
        let error = discover_with(|| Err(Error::new(ErrorKind::Unknown, "enumeration failed")))
            .expect_err("error must propagate");
        assert_eq!(error.kind(), ErrorKind::Unknown);
    }

    #[test]
    fn selection_requires_exact_membership_in_current_snapshot() {
        let inventory = discover_with(|| Ok(vec![port("COM3")])).expect("enumeration");
        let baud = NonZeroU32::new(38_400).expect("nonzero");
        let protocol = ProtocolSelection::Manual(ObdProtocol::Can11At500);
        let target = inventory.select("COM3", baud, protocol).expect("selection");
        assert_eq!(target.port(), "COM3");
        assert_eq!(target.baud_rate(), 38_400);
        assert_eq!(target.protocol(), protocol);
        assert!(inventory.select("com3", baud, protocol).is_none());
        assert!(inventory.select("COM4", baud, protocol).is_none());
        assert!(SerialPortInventory::default()
            .select("COM3", baud, protocol)
            .is_none());
    }

    #[test]
    fn host_serial_baud_and_vehicle_protocol_are_independent() {
        let inventory = discover_with(|| Ok(vec![port("/dev/ttyUSB0")])).expect("enumeration");
        let baud = NonZeroU32::new(115_200).expect("nonzero");
        for selection in 0..=9 {
            let protocol = ProtocolSelection::try_from(selection).expect("standard selection");
            let target = inventory
                .select("/dev/ttyUSB0", baud, protocol)
                .expect("selection");
            assert_eq!(target.baud_rate(), 115_200);
            assert_eq!(target.protocol(), protocol);
        }
    }
}
