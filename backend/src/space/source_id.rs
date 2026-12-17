//! Source ids: what a widget binding names.
//!
//! ```text
//! id   = namespace "." path [ "@" ecu ]
//! obd.01.0C        engine speed, service 01 PID 0C, primary ECU
//! obd.01.0C@7E9    the same, as reported by ECU 7E9
//! obd.02.05        coolant temperature in the freeze frame
//! adapter.voltage  the adapter's supply voltage (ATRV)
//! vehicle.engine_running   derived from engine speed
//! dtc.stored       trouble codes, refreshed on demand (read only)
//! ```
//!
//! Parsing is strict: a document may only name readings from this grammar,
//! and nothing in an id can become a command. In particular there is no way
//! to name an AT command other than through `adapter.*`, whose paths are a
//! fixed list, or a service that writes (04 clears codes and is not allowed).

use std::fmt;

/// What a source produces, so a binding can be checked against a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Number,
    Status,
    Codes,
    Readiness,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Namespace {
    /// Standard OBD-II: service and PID, both one byte.
    Obd {
        service: u8,
        pid: u8,
    },
    Adapter(AdapterSource),
    Vehicle(VehicleSource),
    Dtc(DtcList),
    Readiness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterSource {
    Voltage,
    Connection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleSource {
    EngineRunning,
    Mil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtcList {
    Stored,
    Pending,
    Permanent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceId {
    pub namespace: Namespace,
    /// An ECU address: 11-bit (`7E8`) or 29-bit (`18DAF110`) CAN, in hex.
    pub ecu: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceIdError {
    /// Not of the form `namespace.path[@ecu]`, or an unknown namespace/path.
    Malformed,
    /// A real namespace that a Space can't use yet: `mfr.*` (manufacturer
    /// definitions) and `calc.*` (user expressions) arrive in later phases.
    NotYetSupported,
    /// A service that isn't a read of live or stored data.
    ServiceNotAllowed,
    /// `@ecu` on a source that doesn't come from an ECU.
    EcuNotAllowed,
}

/// Services a Space may read: current data, freeze frame, vehicle info.
/// Never 03/07/0A through this path (codes come through `dtc.*`), and never
/// 04 (clears codes) or 08 (component control).
const ALLOWED_SERVICES: [u8; 3] = [0x01, 0x02, 0x09];

fn hex_byte(text: &str) -> Option<u8> {
    if text.len() != 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u8::from_str_radix(text, 16).ok()
}

fn ecu(text: &str) -> Option<u32> {
    if !(text.len() == 3 || text.len() == 8) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

impl SourceId {
    pub fn parse(text: &str) -> Result<SourceId, SourceIdError> {
        if text.is_empty() || text.len() > 64 || !text.is_ascii() {
            return Err(SourceIdError::Malformed);
        }
        let (body, ecu_part) = match text.split_once('@') {
            Some((body, e)) => (body, Some(e)),
            None => (text, None),
        };
        let ecu = match ecu_part {
            Some(e) => Some(ecu(e).ok_or(SourceIdError::Malformed)?),
            None => None,
        };
        let mut parts = body.split('.');
        let namespace = parts.next().ok_or(SourceIdError::Malformed)?;
        let path: Vec<&str> = parts.collect();

        let namespace = match (namespace, path.as_slice()) {
            ("obd", [service, pid]) => {
                let service = hex_byte(service).ok_or(SourceIdError::Malformed)?;
                let pid = hex_byte(pid).ok_or(SourceIdError::Malformed)?;
                if !ALLOWED_SERVICES.contains(&service) {
                    return Err(SourceIdError::ServiceNotAllowed);
                }
                Namespace::Obd { service, pid }
            }
            ("adapter", ["voltage"]) => Namespace::Adapter(AdapterSource::Voltage),
            ("adapter", ["connection"]) => Namespace::Adapter(AdapterSource::Connection),
            ("vehicle", ["engine_running"]) => Namespace::Vehicle(VehicleSource::EngineRunning),
            ("vehicle", ["mil"]) => Namespace::Vehicle(VehicleSource::Mil),
            ("dtc", ["stored"]) => Namespace::Dtc(DtcList::Stored),
            ("dtc", ["pending"]) => Namespace::Dtc(DtcList::Pending),
            ("dtc", ["permanent"]) => Namespace::Dtc(DtcList::Permanent),
            ("readiness", ["monitors"]) => Namespace::Readiness,
            ("mfr" | "calc", rest) if !rest.is_empty() => {
                return Err(SourceIdError::NotYetSupported)
            }
            _ => return Err(SourceIdError::Malformed),
        };

        if ecu.is_some() && !matches!(namespace, Namespace::Obd { .. }) {
            return Err(SourceIdError::EcuNotAllowed);
        }
        Ok(SourceId { namespace, ecu })
    }

    pub fn kind(&self) -> SourceKind {
        match self.namespace {
            Namespace::Obd { .. } | Namespace::Adapter(AdapterSource::Voltage) => {
                SourceKind::Number
            }
            Namespace::Adapter(AdapterSource::Connection) | Namespace::Vehicle(_) => {
                SourceKind::Status
            }
            Namespace::Dtc(_) => SourceKind::Codes,
            Namespace::Readiness => SourceKind::Readiness,
        }
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.namespace {
            Namespace::Obd { service, pid } => write!(f, "obd.{service:02X}.{pid:02X}")?,
            Namespace::Adapter(AdapterSource::Voltage) => f.write_str("adapter.voltage")?,
            Namespace::Adapter(AdapterSource::Connection) => f.write_str("adapter.connection")?,
            Namespace::Vehicle(VehicleSource::EngineRunning) => {
                f.write_str("vehicle.engine_running")?
            }
            Namespace::Vehicle(VehicleSource::Mil) => f.write_str("vehicle.mil")?,
            Namespace::Dtc(DtcList::Stored) => f.write_str("dtc.stored")?,
            Namespace::Dtc(DtcList::Pending) => f.write_str("dtc.pending")?,
            Namespace::Dtc(DtcList::Permanent) => f.write_str("dtc.permanent")?,
            Namespace::Readiness => f.write_str("readiness.monitors")?,
        }
        if let Some(ecu) = self.ecu {
            if ecu > 0xFFF {
                write!(f, "@{ecu:08X}")?;
            } else {
                write!(f, "@{ecu:03X}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_the_grammar() {
        for id in [
            "obd.01.0C",
            "obd.01.0C@7E9",
            "obd.02.05",
            "obd.09.02",
            "obd.01.0C@18DAF110",
            "adapter.voltage",
            "adapter.connection",
            "vehicle.engine_running",
            "vehicle.mil",
            "dtc.stored",
            "dtc.pending",
            "dtc.permanent",
            "readiness.monitors",
        ] {
            assert_eq!(SourceId::parse(id).unwrap().to_string(), id, "{id}");
        }
        // Lower-case hex is accepted and printed canonically.
        assert_eq!(
            SourceId::parse("obd.01.0c@7e8").unwrap().to_string(),
            "obd.01.0C@7E8"
        );
    }

    #[test]
    fn refuses_anything_that_is_not_a_read() {
        // Clearing codes and component control are not readings.
        assert_eq!(
            SourceId::parse("obd.04.00"),
            Err(SourceIdError::ServiceNotAllowed)
        );
        assert_eq!(
            SourceId::parse("obd.08.01"),
            Err(SourceIdError::ServiceNotAllowed)
        );
        // No way to smuggle an AT command or a raw request.
        for bad in [
            "adapter.ATZ",
            "adapter.voltage.ATPP",
            "obd.01.0C;ATZ",
            "obd.01.0C 04",
            "obd.010C",
            "obd.1.C",
            "obd.01.0G",
            "",
            "obd",
            "obd.01.0C@",
            "obd.01.0C@7E",
            "obd.01.0C@7E8@7E9",
            "terminal.send",
            "dtc.clear",
            "obd.01.0Ç",
        ] {
            assert!(SourceId::parse(bad).is_err(), "{bad:?} should be refused");
        }
        assert_eq!(
            SourceId::parse("adapter.voltage@7E8"),
            Err(SourceIdError::EcuNotAllowed)
        );
        assert_eq!(
            SourceId::parse("mfr.vw.oil_temp"),
            Err(SourceIdError::NotYetSupported)
        );
        assert_eq!(
            SourceId::parse("calc.difference"),
            Err(SourceIdError::NotYetSupported)
        );
    }

    #[test]
    fn knows_what_each_source_produces() {
        assert_eq!(
            SourceId::parse("obd.01.42").unwrap().kind(),
            SourceKind::Number
        );
        assert_eq!(
            SourceId::parse("adapter.voltage").unwrap().kind(),
            SourceKind::Number
        );
        assert_eq!(
            SourceId::parse("vehicle.engine_running").unwrap().kind(),
            SourceKind::Status
        );
        assert_eq!(
            SourceId::parse("dtc.stored").unwrap().kind(),
            SourceKind::Codes
        );
        assert_eq!(
            SourceId::parse("readiness.monitors").unwrap().kind(),
            SourceKind::Readiness
        );
    }
}
