//! Wi-Fi adapters. The adapter is a small access point: the computer joins
//! its network, then talks ELM327 over a plain TCP connection.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use super::{gone, Address, Link, WIFI_PORT};

pub struct WifiLink {
    stream: TcpStream,
    address: Address,
}

impl WifiLink {
    pub fn open(host: &str, port: u16) -> std::io::Result<Self> {
        Self::open_within(host, port, Duration::from_secs(4))
    }

    fn open_within(host: &str, port: u16, wait: Duration) -> std::io::Result<Self> {
        let target: SocketAddr = (host, port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| std::io::Error::new(ErrorKind::NotFound, "no such address"))?;
        let stream = TcpStream::connect_timeout(&target, wait)?;
        // Commands are a few bytes; without this each one waits for company.
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(1)))?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        Ok(Self {
            stream,
            address: Address::Wifi { host: host.to_string(), port },
        })
    }
}

impl Read for WifiLink {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match self.stream.read(buffer) {
            // On a socket, nothing at all means the other end hung up.
            Ok(0) => Err(gone()),
            Ok(read) => Ok(read),
            Err(err) => match err.kind() {
                ErrorKind::TimedOut | ErrorKind::WouldBlock => Err(ErrorKind::TimedOut.into()),
                ErrorKind::Interrupted => Err(err),
                _ => Err(gone()),
            },
        }
    }
}

impl Write for WifiLink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.stream.write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

impl Link for WifiLink {
    fn name(&self) -> Option<String> {
        Some(self.address.to_string())
    }
    fn set_timeout(&mut self, timeout: Duration) {
        let _ = self.stream.set_read_timeout(Some(timeout));
    }
    fn clear(&mut self) {
        if self.stream.set_nonblocking(true).is_ok() {
            let mut waste = [0u8; 256];
            while matches!(self.stream.read(&mut waste), Ok(read) if read > 0) {}
            let _ = self.stream.set_nonblocking(false);
        }
    }
}

/// Where Wi-Fi adapters put themselves, most common first.
const USUAL: [(Ipv4Addr, u16); 3] = [
    (Ipv4Addr::new(192, 168, 0, 10), WIFI_PORT),
    (Ipv4Addr::new(192, 168, 1, 10), WIFI_PORT),
    (Ipv4Addr::new(192, 168, 0, 74), 23),
];

/// Whether this computer is on the same small network as `address`. Nothing
/// is sent: "connecting" a UDP socket only picks the outgoing interface.
fn on_our_network(address: Ipv4Addr) -> bool {
    let ours = || -> std::io::Result<SocketAddr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.connect((address, 9))?;
        socket.local_addr()
    };
    match ours() {
        Ok(SocketAddr::V4(ours)) => ours.ip().octets()[..3] == address.octets()[..3],
        _ => false,
    }
}

/// Wi-Fi adapters that answered at one of the usual addresses. Only asks on
/// a network this computer has joined.
pub fn scan() -> Vec<String> {
    let checks: Vec<_> = USUAL
        .into_iter()
        .filter(|(address, _)| on_our_network(*address))
        .map(|(address, port)| std::thread::spawn(move || answers(&address.to_string(), port)))
        .collect();
    checks.into_iter().filter_map(|check| check.join().ok().flatten()).collect()
}

fn answers(host: &str, port: u16) -> Option<String> {
    let mut link = WifiLink::open_within(host, port, Duration::from_millis(1500)).ok()?;
    link.set_timeout(Duration::from_millis(200));
    for _ in 0..2 {
        link.write_all(b"ATI\r").ok()?;
        let reply = crate::obd::read_probe_reply(&mut link, Duration::from_millis(1500));
        if crate::obd::is_elm_reply(&reply) {
            return link.name();
        }
    }
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;

    /// A pretend Wi-Fi adapter on this computer, answering in small pieces.
    /// Hangs up when sent `BYE`.
    pub(crate) fn pretend_adapter(replies: &[(&str, &str)]) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let replies: HashMap<String, String> =
            replies.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let _ = stream.set_nodelay(true);
                let (mut byte, mut command) = ([0u8; 1], String::new());
                while matches!(stream.read(&mut byte), Ok(1)) {
                    if byte[0] != b'\r' {
                        command.push(byte[0] as char);
                        continue;
                    }
                    if command == "BYE" {
                        break;
                    }
                    let reply = replies.get(&command).map_or("?\r\r", String::as_str);
                    for piece in format!("{reply}>").as_bytes().chunks(7) {
                        let _ = stream.write_all(piece);
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    command.clear();
                }
            }
        });
        port
    }

    const CAR: &[(&str, &str)] = &[
        ("ATZ", "\r\rELM327 v1.5\r\r"),
        ("ATE0", "ATE0\rOK\r\r"),
        ("ATL0", "OK\r\r"),
        ("ATH1", "OK\r\r"),
        ("ATSP0", "OK\r\r"),
        ("ATI", "ELM327 v1.5\r\r"),
        ("0100", "SEARCHING...\r7E8 06 41 00 BE 3F A8 13 \r\r"),
        ("010C", "7E8 04 41 0C 0C 80 \r\r"),
    ];

    #[test]
    fn connects_and_reads_over_wifi() {
        let port = pretend_adapter(CAR);
        let mut obd = crate::OBD::new();
        obd.connect(&format!("127.0.0.1:{port}"), 0, 0).unwrap();
        assert!(obd.vehicle_responding());
        assert_eq!(obd.serial_port_name(), Some(format!("wifi:127.0.0.1:{port}")));
        assert_eq!(obd.rpm().value, 800.0);
    }

    #[test]
    fn notices_the_adapter_leaving() {
        let port = pretend_adapter(CAR);
        let mut obd = crate::OBD::new();
        obd.connect(&format!("wifi:127.0.0.1:{port}"), 0, 0).unwrap();
        let _ = obd.send_command(&mut crate::Command::new_arb("BYE"));
        assert!(obd.read_until(b'>').is_err());
        assert!(!obd.is_connected());
    }

    #[test]
    fn recognises_an_adapter_and_nothing_else() {
        let port = pretend_adapter(CAR);
        assert_eq!(answers("127.0.0.1", port), Some(format!("wifi:127.0.0.1:{port}")));
        // Something listening that is not an adapter.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        assert_eq!(answers("127.0.0.1", silent.local_addr().unwrap().port()), None);
    }

    #[test]
    fn old_replies_are_thrown_away() {
        let port = pretend_adapter(CAR);
        let mut link = WifiLink::open("127.0.0.1", port).unwrap();
        link.write_all(b"ATI\r").unwrap();
        std::thread::sleep(Duration::from_millis(150));
        link.clear();
        link.set_timeout(Duration::from_millis(50));
        assert_eq!(link.read(&mut [0u8; 8]).unwrap_err().kind(), ErrorKind::TimedOut);
    }
}
