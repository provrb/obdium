//! Explicit, bounded Mode 01 capability collection. No automatic callers.

use crate::pid_support::{Pid00Inventory, PidInventory, PidRangeError};
use crate::{Command, Error, OBD};

#[derive(Debug, thiserror::Error)]
pub enum CollectionError {
    #[error("Initial capability probe failed: {0}")]
    Initial(#[source] Error),
    #[error("Capability request {base:02X} failed: {error}")]
    Transport {
        base: u8,
        #[source]
        error: Error,
    },
    #[error("Capability reply {base:02X} was rejected: {error:?}")]
    InvalidRange { base: u8, error: PidRangeError },
    #[error("Protocol confirmation failed: {0}")]
    Protocol(#[source] Error),
    #[error("Reported protocol changed during discovery")]
    ProtocolChanged,
}

fn command_for(base: u8) -> Option<&'static [u8; 4]> {
    match base {
        0x20 => Some(b"0120"),
        0x40 => Some(b"0140"),
        0x60 => Some(b"0160"),
        0x80 => Some(b"0180"),
        0xA0 => Some(b"01A0"),
        0xC0 => Some(b"01C0"),
        0xE0 => Some(b"01E0"),
        _ => None,
    }
}

fn collect_ranges(
    initial: Pid00Inventory,
    mut request: impl FnMut(&[u8; 4]) -> Result<String, Error>,
) -> Result<PidInventory, CollectionError> {
    let mut inventory = PidInventory::new(initial);
    while let Some(base) = inventory.next_base() {
        let command = command_for(base).ok_or(CollectionError::InvalidRange {
            base,
            error: PidRangeError::InvalidReply,
        })?;
        let raw = request(command).map_err(|error| CollectionError::Transport { base, error })?;
        inventory
            .append_reply(&raw)
            .map_err(|error| CollectionError::InvalidRange { base, error })?;
    }
    Ok(inventory)
}

impl OBD {
    /// Explicit read-only discovery using the validated initial probe and
    /// only the advertised continuation ranges. At most seven continuation
    /// requests, no retries, no partial result, no replay or automatic caller.
    /// This synchronous operation belongs on a diagnostic worker, not a UI thread.
    /// The caller must discard the detached result on session change.
    pub fn collect_pid_inventory(&mut self) -> Result<PidInventory, CollectionError> {
        let initial = self
            .probe_pid00_inventory()
            .map_err(CollectionError::Initial)?;
        let protocol = initial.protocol();
        let automatic = self.get_protocol_number() == 0;
        let mut requested = false;
        let inventory = collect_ranges(initial, |command| {
            requested = true;
            self.send_command(&mut Command::new_pid(command))?;
            self.get_at_response()?
                .raw_response
                .ok_or(Error::InvalidResponse)
        })?;
        if requested {
            let report = self
                .get_reported_protocol()
                .map_err(CollectionError::Protocol)?;
            if report.protocol != Some(protocol) || report.automatic != automatic {
                return Err(CollectionError::ProtocolChanged);
            }
        }
        Ok(inventory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pid_support::{EcuSource, PidSupport};
    use crate::protocol::{confirm_automatic_probe, parse_reported_protocol};

    fn initial(raw: &str) -> Pid00Inventory {
        let report = parse_reported_protocol("A6").unwrap();
        Pid00Inventory::from_probe(confirm_automatic_probe(report, raw).unwrap())
    }

    #[test]
    fn collection_stops_when_no_continuation_is_reported() {
        let inventory = collect_ranges(initial("7E8 06 41 00 80 00 00 00"), |_| {
            panic!("unexpected continuation request")
        })
        .unwrap();
        assert_eq!(
            inventory.support(EcuSource::Can11(0x7E8), 1),
            PidSupport::ReportedSupported
        );
    }

    #[test]
    fn collection_requests_only_advertised_ranges() {
        let mut commands = Vec::new();
        let inventory = collect_ranges(initial("7E8 06 41 00 00 00 00 01"), |command| {
            commands.push(*command);
            match command {
                b"0120" => Ok("7E8 06 41 20 80 00 00 01".into()),
                b"0140" => Ok("7E8 06 41 40 40 00 00 00".into()),
                _ => panic!("unexpected command"),
            }
        })
        .unwrap();
        assert_eq!(commands, [*b"0120", *b"0140"]);
        assert_eq!(
            inventory.support(EcuSource::Can11(0x7E8), 0x42),
            PidSupport::ReportedSupported
        );
    }

    #[test]
    fn collection_rejects_invalid_reply_without_retry_or_next_request() {
        let mut commands = Vec::new();
        let result = collect_ranges(initial("7E8 06 41 00 00 00 00 01"), |command| {
            commands.push(*command);
            Ok("7E9 06 41 20 00 00 00 01".into())
        });
        assert!(matches!(
            result,
            Err(CollectionError::InvalidRange {
                base: 0x20,
                error: PidRangeError::UnexpectedSource,
            })
        ));
        assert_eq!(commands, [*b"0120"]);
    }

    #[test]
    fn collection_is_bounded_and_does_not_wrap() {
        let mut commands = Vec::new();
        let inventory = collect_ranges(initial("7E8 06 41 00 00 00 00 01"), |command| {
            commands.push(*command);
            let pid = std::str::from_utf8(&command[2..]).unwrap();
            Ok(format!("7E8 06 41 {pid} 00 00 00 01"))
        })
        .unwrap();
        assert_eq!(
            commands,
            [
                *b"0120", *b"0140", *b"0160", *b"0180", *b"01A0", *b"01C0", *b"01E0"
            ]
        );
        assert_eq!(inventory.next_base(), None);
    }

    #[test]
    fn collection_propagates_transport_failure_and_rejects_demo() {
        let result = collect_ranges(initial("7E8 06 41 00 00 00 00 01"), |_| {
            Err(Error::ReplyIdleTimeout)
        });
        assert!(matches!(
            result,
            Err(CollectionError::Transport {
                base: 0x20,
                error: Error::ReplyIdleTimeout,
            })
        ));
        let mut obd = OBD::new();
        assert!(matches!(
            obd.collect_pid_inventory(),
            Err(CollectionError::Initial(Error::NoConnection))
        ));
        obd.connect("DEMO MODE", 0, 0).unwrap();
        assert!(matches!(
            obd.collect_pid_inventory(),
            Err(CollectionError::Initial(Error::InvalidResponse))
        ));
    }
}
