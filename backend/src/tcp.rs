//! Wi-Fi ELM327 adapters.
//!
//! A Wi-Fi ELM327 is an access point (usually `192.168.0.10`) that serves the
//! same text protocol as a USB adapter over a plain TCP socket (usually port
//! `35000`). [`TcpSerialPort`] wraps that socket in the [`SerialPort`] trait,
//! so the rest of the app talks to it exactly like a serial port, with no
//! virtual serial port (socat, com0com) in between.

use serialport::SerialPort;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Where most Wi-Fi ELM327 adapters listen out of the box.
pub const DEFAULT_WIFI_ADDRESS: &str = "192.168.0.10:35000";
/// Port used when an address is given without one.
pub const DEFAULT_WIFI_PORT: u16 = 35000;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Reads a port name as a TCP address, if it is one.
///
/// Accepted: `tcp://HOST:PORT`, `tcp://HOST`, `socket://HOST:PORT` (the
/// pyserial spelling), `HOST:PORT` and a bare IPv4 address such as
/// `192.168.0.10`. A missing port means [`DEFAULT_WIFI_PORT`]. Serial port
/// names (`COM3`, `/dev/ttyUSB0`, `\\.\COM10`) are never taken for addresses.
pub fn parse_tcp_address(name: &str) -> Option<String> {
    let name = name.trim();
    let lower = name.to_ascii_lowercase();

    let (rest, explicit) = if let Some(rest) = lower
        .strip_prefix("tcp://")
        .or_else(|| lower.strip_prefix("socket://"))
    {
        (&name[name.len() - rest.len()..], true)
    } else {
        (name, false)
    };
    let rest = rest.trim_end_matches('/');

    if rest.is_empty() || rest.contains(['/', '\\']) || rest.contains(char::is_whitespace) {
        return None;
    }

    // `[::1]:35000`, `host:35000` or `1.2.3.4:35000`.
    if let Some((host, port)) = rest.rsplit_once(':') {
        let bracketed_v6 = host.starts_with('[') && host.ends_with(']');
        if !host.is_empty() && (bracketed_v6 || !host.contains(':')) && port.parse::<u16>().is_ok() {
            return Some(format!("{host}:{port}"));
        }
        return None;
    }

    if explicit || rest.parse::<std::net::Ipv4Addr>().is_ok() {
        return Some(format!("{rest}:{DEFAULT_WIFI_PORT}"));
    }

    None
}

/// A Wi-Fi ELM327, reached over TCP, seen as a serial port.
pub struct TcpSerialPort {
    stream: TcpStream,
    /// `HOST:PORT` as the user gave it, for display.
    address: String,
    timeout: Duration,
}

impl TcpSerialPort {
    /// Connects to `address` (`HOST:PORT`), trying every address the host
    /// name resolves to.
    pub fn connect(address: &str, timeout: Duration) -> std::io::Result<Self> {
        let targets: Vec<SocketAddr> = address.to_socket_addrs()?.collect();
        let mut last_error = std::io::Error::new(
            std::io::ErrorKind::AddrNotAvailable,
            format!("{address} did not resolve to any address"),
        );

        for target in targets {
            match TcpStream::connect_timeout(&target, CONNECT_TIMEOUT) {
                Ok(stream) => {
                    // ELM327 commands are a few bytes each: send them at once
                    // instead of letting Nagle's algorithm hold them back.
                    let _ = stream.set_nodelay(true);
                    stream.set_read_timeout(Some(timeout))?;
                    stream.set_write_timeout(Some(timeout))?;
                    return Ok(Self {
                        stream,
                        address: address.to_string(),
                        timeout,
                    });
                }
                Err(err) => last_error = err,
            }
        }

        Err(last_error)
    }

    /// Throws away whatever the adapter sent that nobody read yet, so a stale
    /// reply cannot be mistaken for the answer to the next command.
    fn drain_input(&self) -> std::io::Result<()> {
        self.stream.set_nonblocking(true)?;
        let mut buffer = [0u8; 256];
        let result = loop {
            match (&self.stream).read(&mut buffer) {
                Ok(0) => break Ok(()),
                Ok(_) => continue,
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => break Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(err) => break Err(err),
            }
        };
        self.stream.set_nonblocking(false)?;
        result
    }
}

impl Read for TcpSerialPort {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.stream.read(buf) {
            // On a socket, zero bytes means the adapter closed the connection
            // (it went out of range or lost power). Callers treat `Ok(0)` as
            // "nothing yet" and would wait forever, so report it as a drop.
            Ok(0) if !buf.is_empty() => Err(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "the Wi-Fi adapter closed the connection",
            )),
            other => other,
        }
    }
}

impl Write for TcpSerialPort {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.stream.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

fn unsupported() -> serialport::Error {
    serialport::Error::new(
        serialport::ErrorKind::Unknown,
        "not available on a Wi-Fi (TCP) adapter",
    )
}

impl SerialPort for TcpSerialPort {
    fn name(&self) -> Option<String> {
        Some(format!("tcp://{}", self.address))
    }
    /// A socket has no baud rate.
    fn baud_rate(&self) -> serialport::Result<u32> {
        Err(unsupported())
    }
    fn data_bits(&self) -> serialport::Result<serialport::DataBits> {
        Ok(serialport::DataBits::Eight)
    }
    fn flow_control(&self) -> serialport::Result<serialport::FlowControl> {
        Ok(serialport::FlowControl::None)
    }
    fn parity(&self) -> serialport::Result<serialport::Parity> {
        Ok(serialport::Parity::None)
    }
    fn stop_bits(&self) -> serialport::Result<serialport::StopBits> {
        Ok(serialport::StopBits::One)
    }
    fn timeout(&self) -> Duration {
        self.timeout
    }
    fn set_timeout(&mut self, timeout: Duration) -> serialport::Result<()> {
        // A zero timeout means "block forever" to the serial API but is an
        // error for sockets; keep a short one instead.
        let timeout = timeout.max(Duration::from_millis(1));
        self.stream.set_read_timeout(Some(timeout))?;
        self.stream.set_write_timeout(Some(timeout))?;
        self.timeout = timeout;
        Ok(())
    }
    fn write_request_to_send(&mut self, _level: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn write_data_terminal_ready(&mut self, _level: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn read_clear_to_send(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn read_data_set_ready(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn read_ring_indicator(&mut self) -> serialport::Result<bool> {
        Ok(false)
    }
    fn read_carrier_detect(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn bytes_to_read(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn bytes_to_write(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn clear(&self, buffer: serialport::ClearBuffer) -> serialport::Result<()> {
        match buffer {
            serialport::ClearBuffer::Output => Ok(()),
            serialport::ClearBuffer::Input | serialport::ClearBuffer::All => {
                Ok(self.drain_input()?)
            }
        }
    }
    fn try_clone(&self) -> serialport::Result<Box<dyn SerialPort>> {
        Ok(Box::new(Self {
            stream: self.stream.try_clone()?,
            address: self.address.clone(),
            timeout: self.timeout,
        }))
    }
    fn set_baud_rate(&mut self, _baud_rate: u32) -> serialport::Result<()> {
        Ok(())
    }
    fn set_data_bits(&mut self, _data_bits: serialport::DataBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_flow_control(&mut self, _flow_control: serialport::FlowControl) -> serialport::Result<()> {
        Ok(())
    }
    fn set_parity(&mut self, _parity: serialport::Parity) -> serialport::Result<()> {
        Ok(())
    }
    fn set_stop_bits(&mut self, _stop_bits: serialport::StopBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_break(&self) -> serialport::Result<()> {
        Ok(())
    }
    fn clear_break(&self) -> serialport::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn reads_addresses() {
        assert_eq!(parse_tcp_address("192.168.0.10:35000").as_deref(), Some("192.168.0.10:35000"));
        assert_eq!(parse_tcp_address("tcp://192.168.0.10:35000").as_deref(), Some("192.168.0.10:35000"));
        assert_eq!(parse_tcp_address("TCP://192.168.0.10/").as_deref(), Some("192.168.0.10:35000"));
        assert_eq!(parse_tcp_address("socket://obd.local:23").as_deref(), Some("obd.local:23"));
        assert_eq!(parse_tcp_address("192.168.0.10").as_deref(), Some("192.168.0.10:35000"));
        assert_eq!(parse_tcp_address("tcp://[::1]:35000").as_deref(), Some("[::1]:35000"));
        assert_eq!(parse_tcp_address("obd.local:35000").as_deref(), Some("obd.local:35000"));
    }

    #[test]
    fn leaves_serial_port_names_alone() {
        for name in ["COM3", "/dev/ttyUSB0", "/dev/cu.OBDII", r"\\.\COM10", "DEMO MODE", "", "host:notaport", "::1"] {
            assert_eq!(parse_tcp_address(name), None, "{name}");
        }
    }

    /// A tiny fake Wi-Fi ELM327: answers every command with `OK` and a prompt.
    #[test]
    fn talks_to_an_adapter_over_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 64];
            let read = socket.read(&mut buffer).unwrap();
            assert_eq!(&buffer[..read], b"ATE0\r");
            socket.write_all(b"OK\r\r>").unwrap();
        });

        let mut port = TcpSerialPort::connect(&address, Duration::from_secs(1)).unwrap();
        assert_eq!(port.name(), Some(format!("tcp://{address}")));
        port.clear(serialport::ClearBuffer::All).unwrap();
        port.write_all(b"ATE0\r").unwrap();

        let mut reply = Vec::new();
        let mut buffer = [0u8; 16];
        while !reply.contains(&b'>') {
            let read = port.read(&mut buffer).unwrap();
            reply.extend_from_slice(&buffer[..read]);
        }
        assert_eq!(reply, b"OK\r\r>");

        server.join().unwrap();
        // The adapter hung up: that must read as a dropped connection.
        let err = port.read(&mut buffer).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotConnected);
    }

    /// The whole connect sequence (reset, setup, protocol, first PID) works
    /// against a fake Wi-Fi ELM327, with the address typed as a port name.
    #[test]
    fn obd_connects_to_a_wifi_adapter() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut pending = Vec::new();
            let mut buffer = [0u8; 64];
            let mut seen = Vec::new();
            loop {
                let read = match socket.read(&mut buffer) {
                    Ok(0) | Err(_) => return seen,
                    Ok(read) => read,
                };
                pending.extend_from_slice(&buffer[..read]);
                while let Some(end) = pending.iter().position(|&b| b == b'\r') {
                    let command: Vec<u8> = pending.drain(..=end).collect();
                    let command = String::from_utf8_lossy(&command[..end]).to_string();
                    let reply = match command.as_str() {
                        "ATZ" => "\r\rELM327 v1.5\r\r>",
                        "0100" => "SEARCHING...\r7E8 06 41 00 BE 3F A8 13\r\r>",
                        _ => "OK\r\r>",
                    };
                    socket.write_all(reply.as_bytes()).unwrap();
                    seen.push(command);
                }
            }
        });

        let mut obd = crate::OBD::new();
        obd.connect(&format!("tcp://{address}"), 38400, 6).unwrap();
        assert_eq!(obd.serial_port_name(), Some(format!("tcp://{address}")));
        assert_eq!(obd.serial_port_baud_rate(), None);
        obd.disconnect();

        let seen = server.join().unwrap();
        assert_eq!(seen, ["ATZ", "ATE0", "ATL0", "ATH1", "ATSP6", "0100"]);
    }

    /// A fake adapter whose automatic search always fails, on a car that only
    /// answers on `car_protocol`. Returns the address and the commands seen.
    fn adapter_with_broken_search(
        car_protocol: Option<char>,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let (mut pending, mut seen) = (Vec::new(), Vec::new());
            let mut buffer = [0u8; 64];
            let mut selected = '0';
            loop {
                let read = match socket.read(&mut buffer) {
                    Ok(0) | Err(_) => return seen,
                    Ok(read) => read,
                };
                pending.extend_from_slice(&buffer[..read]);
                while let Some(end) = pending.iter().position(|&b| b == b'\r') {
                    let command: Vec<u8> = pending.drain(..=end).collect();
                    let command = String::from_utf8_lossy(&command[..end]).to_string();
                    if let Some(protocol) = command.strip_prefix("ATSP") {
                        selected = protocol.chars().next().unwrap();
                    }
                    let reply = match command.as_str() {
                        "ATZ" => "\r\rELM327 v1.5\r\r>",
                        "ATRV" => "14.2V\r\r>",
                        "0100" if Some(selected) == car_protocol => {
                            "BUS INIT: OK\r48 6B 0A 41 00 98 3E A0 00 74 \r\r>"
                        }
                        "0100" if selected == '0' => "SEARCHING...\rUNABLE TO CONNECT\r\r>",
                        "0100" => "BUS INIT: ERROR\r\r>",
                        _ => "OK\r\r>",
                    };
                    socket.write_all(reply.as_bytes()).unwrap();
                    seen.push(command);
                }
            }
        });
        (address, server)
    }

    #[test]
    fn automatic_falls_back_to_each_protocol() {
        let (address, server) = adapter_with_broken_search(Some('4'));
        let mut obd = crate::OBD::new();
        obd.connect(&address, 38400, 0).unwrap();
        // The protocol that worked is kept, so the app can save it.
        assert_eq!(obd.get_protocol_number(), 4);
        // Once the car has listed its PIDs, others are not asked for (10 is
        // not on this car's list, 0C is).
        obd.get_service_supported_pids("01");
        obd.query(crate::Command::new_pid(b"0110"));
        obd.query(crate::Command::new_pid(b"010C"));
        obd.disconnect();
        let seen = server.join().unwrap();
        assert_eq!(seen[4..10], ["ATSP0", "0100", "ATSP3", "0100", "ATSP4", "0100"]);
        assert_eq!(seen[10..], ["0100", "0120", "0140", "0160", "0180", "01A0", "01C0", "010C"]);
    }

    #[test]
    fn a_chosen_protocol_does_not_fall_back() {
        let (address, server) = adapter_with_broken_search(Some('3'));
        let err = crate::OBD::new().connect(&address, 38400, 5).unwrap_err();
        assert!(err.to_string().contains("Automatic"), "{err}");
        assert_eq!(server.join().unwrap()[4..], ["ATSP5", "0100", "ATRV"]);
    }

    #[test]
    fn automatic_gives_up_when_no_protocol_answers() {
        let (address, server) = adapter_with_broken_search(None);
        let mut obd = crate::OBD::new();
        let err = obd.connect(&address, 38400, 0).unwrap_err();
        assert!(err.to_string().contains("UNABLE TO CONNECT', voltage 14.2V"), "{err}");
        assert!(!obd.is_connected());
        let seen = server.join().unwrap();
        assert_eq!(seen.iter().filter(|c| *c == "0100").count(), 8);
    }

    #[test]
    fn says_why_an_unreachable_adapter_failed() {
        // Bind then drop, so nothing listens on this port.
        let address = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let err = crate::OBD::new().connect(&address.to_string(), 38400, 0).unwrap_err();
        assert!(matches!(err, crate::Error::WifiConnectionFailed(_)), "{err}");
    }
}
