//! How bytes reach the adapter: a serial port (USB, or Bluetooth paired as a
//! COM port), a Wi-Fi adapter, or a Bluetooth LE adapter. Everything above
//! this speaks the same ELM327 commands and does not care which it is.

mod ble;
mod wifi;

use std::io::{Read, Write};
use std::time::Duration;

use serialport::SerialPort;

pub use ble::scan as scan_bluetooth;
pub use wifi::scan as scan_wifi;

/// An open line to an adapter.
///
/// `read` returns `TimedOut` when nothing arrived in time and `BrokenPipe`
/// once the adapter is gone.
pub trait Link: Read + Write + Send {
    /// The address it was opened with, as [`Address`] prints it.
    fn name(&self) -> Option<String>;
    /// 0 where there is no such thing.
    fn baud_rate(&self) -> u32 {
        0
    }
    fn set_timeout(&mut self, timeout: Duration);
    /// Throws away anything received but not read yet.
    fn clear(&mut self);
}

/// A serial port as a link.
pub struct SerialLink(pub Box<dyn SerialPort>);

impl Read for SerialLink {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for SerialLink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Link for SerialLink {
    fn name(&self) -> Option<String> {
        self.0.name()
    }
    fn baud_rate(&self) -> u32 {
        self.0.baud_rate().unwrap_or(0)
    }
    fn set_timeout(&mut self, timeout: Duration) {
        let _ = self.0.set_timeout(timeout);
    }
    fn clear(&mut self) {
        let _ = self.0.clear(serialport::ClearBuffer::All);
    }
}

/// Demo mode: nothing is sent or received, replies come from a recording.
pub struct DemoLink;

impl Read for DemoLink {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
}

impl Write for DemoLink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Link for DemoLink {
    fn name(&self) -> Option<String> {
        Some("DEMO MODE".to_string())
    }
    fn set_timeout(&mut self, _: Duration) {}
    fn clear(&mut self) {}
}

/// Where an adapter is. Written as `COM3`, `wifi:192.168.0.10:35000` or
/// `ble:<device id>`, which is what the app passes around and remembers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    Serial(String),
    Wifi { host: String, port: u16 },
    Bluetooth(String),
}

/// The port nearly every Wi-Fi ELM327 listens on.
pub const WIFI_PORT: u16 = 35000;

impl Address {
    /// Also accepts what a person would type for a Wi-Fi adapter: an IP
    /// address, with or without a port. Anything else is a serial port name.
    pub fn parse(text: &str) -> Self {
        let text = text.trim();
        if let Some(id) = text.strip_prefix("ble:") {
            return Self::Bluetooth(id.to_string());
        }
        let (bare, marked) = match text.strip_prefix("wifi:") {
            Some(rest) => (rest, true),
            None => (text, false),
        };
        let (host, port) = match bare.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok()),
            None => (bare, Some(WIFI_PORT)),
        };
        match port {
            Some(port) if marked || host.parse::<std::net::Ipv4Addr>().is_ok() => {
                Self::Wifi { host: host.to_string(), port }
            }
            _ => Self::Serial(text.to_string()),
        }
    }

    pub fn open(&self, baud_rate: u32) -> std::io::Result<Box<dyn Link>> {
        match self {
            Self::Serial(name) => serialport::new(name, baud_rate)
                .timeout(Duration::from_secs(1))
                .open()
                .map(|port| Box::new(SerialLink(port)) as Box<dyn Link>)
                .map_err(std::io::Error::from),
            Self::Wifi { host, port } => Ok(Box::new(wifi::WifiLink::open(host, *port)?)),
            Self::Bluetooth(id) => Ok(Box::new(ble::BleLink::open(id)?)),
        }
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Serial(name) => f.write_str(name),
            Self::Wifi { host, port } => write!(f, "wifi:{host}:{port}"),
            Self::Bluetooth(id) => write!(f, "ble:{id}"),
        }
    }
}

/// What every link reports once the adapter is gone.
fn gone() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::BrokenPipe, "the adapter is gone")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_survive_being_written_and_read() {
        for text in ["COM3", "/dev/ttyUSB0", "/dev/cu.OBDII", "wifi:192.168.0.10:35000", "ble:AA:BB:CC:DD:EE:FF"] {
            assert_eq!(Address::parse(text).to_string(), text);
        }
    }

    #[test]
    fn a_typed_ip_address_is_a_wifi_adapter() {
        let wifi = |host: &str, port| Address::Wifi { host: host.into(), port };
        assert_eq!(Address::parse("192.168.0.10"), wifi("192.168.0.10", 35000));
        assert_eq!(Address::parse(" 192.168.0.74:23 "), wifi("192.168.0.74", 23));
        assert_eq!(Address::parse("COM10"), Address::Serial("COM10".into()));
        assert_eq!(Address::parse("192.168.0.10:abc"), Address::Serial("192.168.0.10:abc".into()));
    }
}
