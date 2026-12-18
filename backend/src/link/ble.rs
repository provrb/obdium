//! Bluetooth LE adapters. They have no serial port: the app writes commands
//! to one characteristic and is notified of replies on another. Which two
//! depends on the chip, so the known pairs are tried first, then any service
//! that has both.

use std::collections::HashMap;
use std::future::Future;
use std::io::{ErrorKind, Read, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::path::Path;
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use btleplug::api::{
    Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures_util::StreamExt;
use tokio::runtime::Runtime;
use uuid::Uuid;

use super::{gone, Address, Link};

/// Bluetooth callbacks need somewhere to run for the life of the app.
fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("bluetooth")
            .enable_all()
            .build()
            .expect("starting the Bluetooth runtime")
    })
}

/// Runs something on the Bluetooth runtime and waits for it. Not `block_on`:
/// event handlers may already be on another runtime's thread, where that
/// panics.
fn run<T: Send + 'static>(work: impl Future<Output = T> + Send + 'static) -> std::io::Result<T> {
    let (send, done) = channel();
    runtime().spawn(async move {
        let _ = send.send(work.await);
    });
    done.recv().map_err(|_| gone())
}

const fn short(id: u16) -> Uuid {
    Uuid::from_u128(0x00000000_0000_1000_8000_00805f9b34fb | ((id as u128) << 96))
}

/// Service, replies, commands.
const KNOWN: [(Uuid, Uuid, Uuid); 5] = [
    // Most clones, Veepeak, Vgate iCar Pro
    (short(0xFFF0), short(0xFFF1), short(0xFFF2)),
    // HM-10 style modules
    (short(0xFFE0), short(0xFFE1), short(0xFFE1)),
    (short(0x18F0), short(0x2AF0), short(0x2AF1)),
    // Vgate / vLinker
    (
        Uuid::from_u128(0xe7810a71_73ae_499d_8c15_faa9aef0c3f2),
        Uuid::from_u128(0xbef8d6c9_9c21_4c9e_b632_bd58c1009f9f),
        Uuid::from_u128(0xbef8d6c9_9c21_4c9e_b632_bd58c1009f9f),
    ),
    // Microchip "transparent UART"
    (
        Uuid::from_u128(0x49535343_fe7d_4ae5_8fa9_9fafd205e455),
        Uuid::from_u128(0x49535343_1e4d_4bd9_ba61_23c647249616),
        Uuid::from_u128(0x49535343_8841_43f4_a8d4_ecbe34729bb3),
    ),
];

/// Parts of the names OBD adapters give themselves.
const NAMES: [&str; 14] = [
    "OBD", "ELM327", "VLINK", "V-LINK", "VEEPEAK", "VGATE", "ICAR", "VIECAR", "KONNWEI", "LELINK",
    "CARISTA", "THINKCAR", "UNICARSCAN", "PANLONG",
];

fn sounds_like_an_adapter(name: &str) -> bool {
    let name = name.to_uppercase();
    NAMES.iter().any(|part| name.contains(part))
}

fn failed(err: btleplug::Error) -> std::io::Error {
    std::io::Error::other(err.to_string())
}

/// Whether this program is inside a macOS app bundle.
fn in_app_bundle(exe: &Path) -> bool {
    exe.parent().is_some_and(|folder| folder.ends_with("Contents/MacOS"))
}

/// macOS ends any program that uses Bluetooth without a reason in its
/// Info.plist. Outside an app bundle (`cargo tauri dev`) it looks at the
/// terminal's Info.plist, not ours, and many terminals give no reason.
fn allowed() -> bool {
    if !cfg!(target_os = "macos") || std::env::var_os("OBDIUM_BLUETOOTH").is_some() {
        return true;
    }
    let bundled = std::env::current_exe().is_ok_and(|exe| in_app_bundle(&exe));
    if !bundled {
        static SAID: Once = Once::new();
        SAID.call_once(|| {
            println!(
                "Bluetooth is off: macOS can end an app that uses it outside an app bundle. \
                 If your terminal may use Bluetooth, set OBDIUM_BLUETOOTH=1 to turn it on."
            );
        });
    }
    bundled
}

async fn radio() -> Option<Adapter> {
    if !allowed() {
        return None;
    }
    let manager = Manager::new().await.ok()?;
    manager.adapters().await.ok()?.into_iter().next()
}

/// Nearby devices that look like OBD adapters, as address and name. They are
/// not connected to, so this does not prove that they answer.
pub fn scan() -> Vec<(String, String)> {
    run(async {
        let Some(radio) = radio().await else { return Vec::new() };
        if radio.start_scan(ScanFilter::default()).await.is_err() {
            return Vec::new();
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
        let _ = radio.stop_scan().await;

        let mut found = HashMap::new();
        for device in radio.peripherals().await.unwrap_or_default() {
            let Ok(Some(about)) = device.properties().await else { continue };
            let name = about.local_name.unwrap_or_default();
            if sounds_like_an_adapter(&name) {
                let address = Address::Bluetooth(device.id().to_string());
                found.insert(address.to_string(), name.trim().to_string());
            }
        }
        let mut found: Vec<_> = found.into_iter().collect();
        found.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        found
    })
    .unwrap_or_default()
}

/// The characteristics for replies and commands, out of those a device has.
fn choose(all: &[Characteristic]) -> Option<(Characteristic, Characteristic)> {
    let hears = CharPropFlags::NOTIFY | CharPropFlags::INDICATE;
    let speaks = CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE;
    let find = |service: Uuid, id: Uuid, can: CharPropFlags| {
        all.iter()
            .find(|c| c.service_uuid == service && c.uuid == id && c.properties.intersects(can))
            .cloned()
    };
    for (service, replies, commands) in KNOWN {
        if let (Some(replies), Some(commands)) =
            (find(service, replies, hears), find(service, commands, speaks))
        {
            return Some((replies, commands));
        }
    }
    // The standard services (battery, device information) are not a line to
    // the adapter's chip, whatever they allow.
    let standard = |id: Uuid| (0x1800..0x1900).any(|n| short(n) == id);
    all.iter()
        .filter(|c| c.properties.intersects(hears) && !standard(c.service_uuid))
        .find_map(|replies| {
            let commands = all
                .iter()
                .find(|c| c.service_uuid == replies.service_uuid && c.properties.intersects(speaks))?;
            Some((replies.clone(), commands.clone()))
        })
}

pub struct BleLink {
    device: Peripheral,
    commands: Characteristic,
    write_type: WriteType,
    received: Mutex<Receiver<Vec<u8>>>,
    /// Received, but more than the last `read` had room for.
    left: Vec<u8>,
    timeout: Duration,
    last_check: Instant,
    address: Address,
}

impl BleLink {
    pub fn open(id: &str) -> std::io::Result<Self> {
        let id = id.to_string();
        run(async move {
            match tokio::time::timeout(Duration::from_secs(25), Self::connect(&id)).await {
                Ok(result) => result,
                Err(_) => Err(ErrorKind::TimedOut.into()),
            }
        })?
    }

    async fn connect(id: &str) -> std::io::Result<Self> {
        let radio = radio().await.ok_or(ErrorKind::NotFound)?;

        // A device can only be opened once the radio has heard it, which
        // after starting the app it has not.
        let device = match find(&radio, id).await {
            Some(device) => device,
            None => {
                radio.start_scan(ScanFilter::default()).await.map_err(failed)?;
                let mut device = None;
                for _ in 0..24 {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    device = find(&radio, id).await;
                    if device.is_some() {
                        break;
                    }
                }
                let _ = radio.stop_scan().await;
                device.ok_or(ErrorKind::NotFound)?
            }
        };

        device.connect().await.map_err(failed)?;
        let opened = Self::subscribe(&device, id).await;
        if opened.is_err() {
            let _ = device.disconnect().await;
        }
        opened
    }

    async fn subscribe(device: &Peripheral, id: &str) -> std::io::Result<Self> {
        device.discover_services().await.map_err(failed)?;
        let all: Vec<Characteristic> = device.characteristics().into_iter().collect();
        let (replies, commands) = choose(&all).ok_or(ErrorKind::Unsupported)?;

        let mut heard = device.notifications().await.map_err(failed)?;
        device.subscribe(&replies).await.map_err(failed)?;
        let (send, received) = channel();
        tokio::spawn(async move {
            while let Some(message) = heard.next().await {
                if message.uuid == replies.uuid && send.send(message.value).is_err() {
                    break;
                }
            }
        });

        let write_type = if commands.properties.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) {
            WriteType::WithoutResponse
        } else {
            WriteType::WithResponse
        };
        Ok(Self {
            device: device.clone(),
            commands,
            write_type,
            received: Mutex::new(received),
            left: Vec::new(),
            timeout: Duration::from_secs(1),
            last_check: Instant::now(),
            address: Address::Bluetooth(id.to_string()),
        })
    }
}

async fn find(radio: &Adapter, id: &str) -> Option<Peripheral> {
    let devices = radio.peripherals().await.ok()?;
    devices.into_iter().find(|device| device.id().to_string() == id)
}

impl Read for BleLink {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.left.is_empty() {
            let next = self.received.get_mut().unwrap_or_else(|p| p.into_inner()).recv_timeout(self.timeout);
            match next {
                Ok(bytes) => self.left = bytes,
                Err(RecvTimeoutError::Disconnected) => return Err(gone()),
                Err(RecvTimeoutError::Timeout) => {
                    // Not every system ends the stream when the adapter goes
                    // out of range, so silence is looked into.
                    if self.last_check.elapsed() > Duration::from_secs(1) {
                        self.last_check = Instant::now();
                        let device = self.device.clone();
                        if !matches!(run(async move { device.is_connected().await })?, Ok(true)) {
                            return Err(gone());
                        }
                    }
                    return Err(ErrorKind::TimedOut.into());
                }
            }
        }
        let count = buffer.len().min(self.left.len());
        buffer[..count].copy_from_slice(&self.left[..count]);
        self.left.drain(..count);
        Ok(count)
    }
}

impl Write for BleLink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        // 20 bytes is what every Bluetooth LE connection can carry at once.
        let piece = bytes[..bytes.len().min(20)].to_vec();
        let count = piece.len();
        let (device, commands, how) = (self.device.clone(), self.commands.clone(), self.write_type);
        run(async move {
            let write = device.write(&commands, &piece, how);
            tokio::time::timeout(Duration::from_secs(3), write).await
        })?
        .map_err(|_| gone())?
        .map_err(|_| gone())?;
        Ok(count)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Link for BleLink {
    fn name(&self) -> Option<String> {
        Some(self.address.to_string())
    }
    fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }
    fn clear(&mut self) {
        self.left.clear();
        while self.received.get_mut().unwrap_or_else(|p| p.into_inner()).try_recv().is_ok() {}
    }
}

impl Drop for BleLink {
    fn drop(&mut self) {
        let device = self.device.clone();
        let _ = run(async move {
            let _ = tokio::time::timeout(Duration::from_secs(3), device.disconnect()).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn has(service: Uuid, uuid: Uuid, properties: CharPropFlags) -> Characteristic {
        Characteristic { uuid, service_uuid: service, properties, descriptors: BTreeSet::new() }
    }

    #[test]
    fn short_ids_expand_the_standard_way() {
        assert_eq!(short(0xFFF0).to_string(), "0000fff0-0000-1000-8000-00805f9b34fb");
    }

    #[test]
    fn picks_the_known_pair_over_anything_else() {
        let both = CharPropFlags::NOTIFY | CharPropFlags::WRITE;
        let all = [
            has(short(0xAAAA), short(0xAAAB), both),
            has(short(0xFFF0), short(0xFFF1), CharPropFlags::NOTIFY),
            has(short(0xFFF0), short(0xFFF2), CharPropFlags::WRITE_WITHOUT_RESPONSE),
        ];
        let (replies, commands) = choose(&all).unwrap();
        assert_eq!((replies.uuid, commands.uuid), (short(0xFFF1), short(0xFFF2)));
    }

    #[test]
    fn an_unknown_chip_is_used_if_one_service_does_both() {
        let notify = has(short(0xABC0), short(0xABC1), CharPropFlags::NOTIFY);
        let write = has(short(0xABC0), short(0xABC2), CharPropFlags::WRITE);
        assert!(choose(&[notify.clone(), write]).is_some());
        assert!(choose(&[notify]).is_none());
        // Battery level is not an adapter.
        let battery = CharPropFlags::NOTIFY | CharPropFlags::WRITE;
        assert!(choose(&[has(short(0x180F), short(0x2A19), battery)]).is_none());
    }

    #[test]
    fn knows_an_adapter_by_its_name() {
        for name in ["OBDII", "IOS-Vlink", "VEEPEAK", "vLinker MC-IOS", "OBDLink CX"] {
            assert!(sounds_like_an_adapter(name), "{name}");
        }
        for name in ["", "JBL Flip 5", "Ethan's iPhone"] {
            assert!(!sounds_like_an_adapter(name), "{name}");
        }
    }

    #[test]
    fn knows_an_app_bundle() {
        assert!(in_app_bundle(Path::new("/Applications/obdium.app/Contents/MacOS/obdium")));
        assert!(!in_app_bundle(Path::new("/Users/me/obdium/backend/target/debug/obdium")));
    }

    /// Needs a Bluetooth radio: cargo test nearby_adapters -- --ignored --nocapture
    #[test]
    #[ignore]
    fn nearby_adapters() {
        println!("{:?}", scan());
    }
}
