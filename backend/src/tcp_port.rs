//! A "serial port" that is really a TCP connection, so OBDium can talk to an
//! ELM327-style program on this PC (e.g. tools/openport-bridge) without a
//! virtual COM port driver.

use serialport::{ClearBuffer, DataBits, FlowControl, Parity, SerialPort, StopBits};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub const TCP_PREFIX: &str = "tcp://";
/// Where the Openport bridge listens. Always offered in the port list.
pub const BRIDGE_PORT_NAME: &str = "tcp://127.0.0.1:35000";

/// Opens `name` as a TCP link if it starts with `tcp://`, else as a serial port.
pub(crate) fn open_port(
    name: &str,
    baud_rate: u32,
    timeout: Duration,
) -> serialport::Result<Box<dyn SerialPort>> {
    match name.strip_prefix(TCP_PREFIX) {
        Some(address) => Ok(Box::new(TcpPort::open(name, address, baud_rate, timeout)?)),
        None => serialport::new(name, baud_rate)
            .timeout(timeout)
            .open(),
    }
}

struct TcpPort {
    name: String,
    stream: TcpStream,
    baud_rate: u32,
    timeout: Duration,
}

impl TcpPort {
    fn open(name: &str, address: &str, baud_rate: u32, timeout: Duration) -> io::Result<Self> {
        let address: SocketAddr = address
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "expected tcp://IP:PORT"))?;
        let stream = TcpStream::connect_timeout(&address, Duration::from_millis(500))?;
        stream.set_nodelay(true)?;
        let mut port = Self {
            name: name.to_string(),
            stream,
            baud_rate,
            timeout,
        };
        port.set_timeout(timeout)?;
        Ok(port)
    }

    /// Number of bytes waiting, without blocking or consuming them.
    fn waiting(&self) -> io::Result<usize> {
        self.stream.set_nonblocking(true)?;
        let mut buffer = [0u8; 512];
        let result = self.stream.peek(&mut buffer);
        self.stream.set_nonblocking(false)?;
        match result {
            Ok(count) => Ok(count),
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => Ok(0),
            Err(err) => Err(err),
        }
    }
}

impl Read for TcpPort {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self.stream.read(buffer) {
            // 0 bytes on TCP means the other side closed: report a dropped link.
            Ok(0) if !buffer.is_empty() => Err(io::ErrorKind::BrokenPipe.into()),
            other => other,
        }
    }
}

impl Write for TcpPort {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

impl SerialPort for TcpPort {
    fn name(&self) -> Option<String> {
        Some(self.name.clone())
    }
    fn timeout(&self) -> Duration {
        self.timeout
    }
    fn set_timeout(&mut self, timeout: Duration) -> serialport::Result<()> {
        // A zero timeout is an error for sockets.
        self.timeout = timeout.max(Duration::from_millis(1));
        self.stream.set_read_timeout(Some(self.timeout))?;
        self.stream.set_write_timeout(Some(self.timeout))?;
        Ok(())
    }
    fn bytes_to_read(&self) -> serialport::Result<u32> {
        Ok(self.waiting()? as u32)
    }
    fn bytes_to_write(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn clear(&self, which: ClearBuffer) -> serialport::Result<()> {
        if matches!(which, ClearBuffer::Output) {
            return Ok(());
        }
        let mut buffer = [0u8; 512];
        while self.waiting()? > 0 {
            (&self.stream).read(&mut buffer)?;
        }
        Ok(())
    }

    // Line settings mean nothing on TCP; remember the baud rate for display.
    fn baud_rate(&self) -> serialport::Result<u32> {
        Ok(self.baud_rate)
    }
    fn set_baud_rate(&mut self, baud_rate: u32) -> serialport::Result<()> {
        self.baud_rate = baud_rate;
        Ok(())
    }
    fn data_bits(&self) -> serialport::Result<DataBits> {
        Ok(DataBits::Eight)
    }
    fn flow_control(&self) -> serialport::Result<FlowControl> {
        Ok(FlowControl::None)
    }
    fn parity(&self) -> serialport::Result<Parity> {
        Ok(Parity::None)
    }
    fn stop_bits(&self) -> serialport::Result<StopBits> {
        Ok(StopBits::One)
    }
    fn set_data_bits(&mut self, _: DataBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_flow_control(&mut self, _: FlowControl) -> serialport::Result<()> {
        Ok(())
    }
    fn set_parity(&mut self, _: Parity) -> serialport::Result<()> {
        Ok(())
    }
    fn set_stop_bits(&mut self, _: StopBits) -> serialport::Result<()> {
        Ok(())
    }
    fn write_request_to_send(&mut self, _: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn write_data_terminal_ready(&mut self, _: bool) -> serialport::Result<()> {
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
        Ok(false)
    }
    fn set_break(&self) -> serialport::Result<()> {
        Ok(())
    }
    fn clear_break(&self) -> serialport::Result<()> {
        Ok(())
    }
    fn try_clone(&self) -> serialport::Result<Box<dyn SerialPort>> {
        Ok(Box::new(Self {
            name: self.name.clone(),
            stream: self.stream.try_clone()?,
            baud_rate: self.baud_rate,
            timeout: self.timeout,
        }))
    }
}
