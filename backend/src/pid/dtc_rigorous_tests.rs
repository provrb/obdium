//! Randomised and exhaustive tests for the trouble-code decoder.
//!
//! The reply generators below build ELM327 text the way real adapters print
//! it (headers, ISO-TP framing, padding, interleaved ECUs, blank lines,
//! "SEARCHING..."), from a known set of codes. The decoder must give back
//! exactly that set.

// The copy of the old decoder below is kept verbatim on purpose.
#![allow(
    clippy::manual_is_multiple_of,
    clippy::trim_split_whitespace,
    clippy::collapsible_str_replace
)]

use super::*;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io::{Read, Write};
use std::time::Duration;

// ---------------------------------------------------------------- helpers

/// Small deterministic PRNG (xorshift64*), so failures are reproducible.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

/// Independent reference formatter (nibble by nibble, per SAE J2012),
/// deliberately written differently from `TroubleCode::from_bytes`.
fn reference_code(a: u8, b: u8) -> String {
    let letter = ['P', 'C', 'B', 'U'][(a >> 6) as usize];
    let hex = |n: u8| char::from_digit(n as u32, 16).unwrap().to_ascii_uppercase();
    format!(
        "{letter}{}{}{}{}",
        (a >> 4) & 3,
        hex(a & 0xF),
        hex(b >> 4),
        hex(b & 0xF)
    )
}

fn random_dtc(rng: &mut Rng) -> (u8, u8) {
    loop {
        let (a, b) = (rng.byte(), rng.byte());
        if (a, b) != (0, 0) {
            return (a, b);
        }
    }
}

fn hex_line(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn pad_byte(rng: &mut Rng) -> u8 {
    [0x00, 0xAA, 0x55, 0xCC, rng.byte()][rng.below(5) as usize]
}

/// ISO-TP frames (without CAN header) for one payload.
fn iso_tp_frames(rng: &mut Rng, payload: &[u8], pad: bool) -> Vec<Vec<u8>> {
    let p = pad_byte(rng);
    let finish = |mut f: Vec<u8>| {
        if pad {
            f.resize(8, p);
        }
        f
    };
    if payload.len() <= 7 {
        let mut f = vec![payload.len() as u8];
        f.extend_from_slice(payload);
        return vec![finish(f)];
    }
    let len = payload.len();
    let mut frames = vec![{
        let mut f = vec![0x10 | ((len >> 8) as u8 & 0x0F), len as u8];
        f.extend_from_slice(&payload[..6]);
        f
    }];
    let mut seq = 1u8;
    for chunk in payload[6..].chunks(7) {
        let mut f = vec![0x20 | (seq & 0x0F)];
        f.extend_from_slice(chunk);
        frames.push(finish(f));
        seq = seq.wrapping_add(1);
    }
    frames
}

#[derive(Clone, Copy, Debug)]
enum Format {
    Can11,
    Can29,
    CanNoHeaders,
    LegacyHeaders,
    LegacyNoHeaders,
}

struct Case {
    raw: String,
    expected: BTreeSet<String>,
}

/// Builds one random ELM327 reply to `reply_svc` (0x43/0x47/0x4A).
fn random_reply(rng: &mut Rng, format: Format, reply_svc: u8) -> Case {
    // Header-less formats cannot tell ECUs apart, so real adapters only
    // produce them sensibly for one ECU.
    let n_ecus = match format {
        Format::CanNoHeaders | Format::LegacyNoHeaders => 1,
        _ => 1 + rng.below(3) as usize,
    };
    let mut expected = BTreeSet::new();
    let mut per_ecu_lines: Vec<VecDeque<String>> = Vec::new();

    for e in 0..n_ecus {
        // mostly few codes, sometimes a lot (forces >15 consecutive frames)
        let n_codes = if rng.chance(5) {
            40 + rng.below(30)
        } else {
            rng.below(8)
        } as usize;
        let codes: Vec<(u8, u8)> = (0..n_codes).map(|_| random_dtc(rng)).collect();
        for &(a, b) in &codes {
            expected.insert(reference_code(a, b));
        }
        let pad = rng.chance(50);
        let mut lines = VecDeque::new();

        match format {
            Format::Can11 | Format::Can29 | Format::CanNoHeaders => {
                let mut payload = vec![reply_svc, codes.len() as u8];
                for &(a, b) in &codes {
                    payload.extend([a, b]);
                }
                match format {
                    Format::CanNoHeaders if payload.len() <= 7 => {
                        lines.push_back(hex_line(&payload));
                    }
                    Format::CanNoHeaders => {
                        // ELM format: "00A" then "0: ..." (6 bytes), "1: ..." (7 bytes)...
                        lines.push_back(format!("{:03X}", payload.len()));
                        lines.push_back(format!("0: {}", hex_line(&payload[..6])));
                        for (i, chunk) in payload[6..].chunks(7).enumerate() {
                            let mut c = chunk.to_vec();
                            if pad {
                                c.resize(7, 0x00);
                            }
                            lines.push_back(format!("{:X}: {}", (i + 1) % 16, hex_line(&c)));
                        }
                    }
                    _ => {
                        let header = match format {
                            Format::Can11 => format!("7E{:X}", 8 + e),
                            _ => format!("18 DA F1 {:02X}", [0x10, 0x18, 0x1A][e]),
                        };
                        for f in iso_tp_frames(rng, &payload, pad) {
                            lines.push_back(format!("{header} {}", hex_line(&f)));
                        }
                    }
                }
            }
            Format::LegacyHeaders | Format::LegacyNoHeaders => {
                // 3 codes per frame, zero padded, no count byte.
                let mut slots: Vec<(u8, u8)> = codes.clone();
                if slots.is_empty() {
                    slots.push((0, 0));
                }
                while slots.len() % 3 != 0 {
                    slots.push((0, 0));
                }
                let header = [
                    "48 6B".to_string(),
                    "41 6B".to_string(),
                    format!("{:02X} F1", 0x80 | 7),
                ][rng.below(3) as usize]
                    .clone();
                for chunk in slots.chunks(3) {
                    let mut data = vec![reply_svc];
                    for &(a, b) in chunk {
                        data.extend([a, b]);
                    }
                    lines.push_back(match format {
                        Format::LegacyHeaders => format!(
                            "{header} {:02X} {} {:02X}",
                            0x10 + e as u8,
                            hex_line(&data),
                            rng.byte()
                        ),
                        _ => hex_line(&data),
                    });
                }
            }
        }
        per_ecu_lines.push(lines);
    }

    // Interleave ECUs randomly, keeping each ECU's own order.
    let mut out = String::new();
    if rng.chance(30) {
        out.push_str("SEARCHING...\r");
    }
    loop {
        let live: Vec<usize> = (0..per_ecu_lines.len())
            .filter(|&i| !per_ecu_lines[i].is_empty())
            .collect();
        if live.is_empty() {
            break;
        }
        let i = live[rng.below(live.len() as u64) as usize];
        out.push_str(&per_ecu_lines[i].pop_front().unwrap());
        if rng.chance(50) {
            out.push(' ');
        }
        out.push('\r');
        if rng.chance(10) {
            out.push('\r');
        }
    }
    out.push('\r');
    Case { raw: out, expected }
}

fn decoded_set(raw: &str, svc: u8) -> BTreeSet<String> {
    OBD::decode_trouble_codes(raw, svc, svc == 0x4A)
        .into_iter()
        .map(|c| c.dtc)
        .collect()
}

// ------------------------------------------------------------------ tests

#[test]
fn every_two_byte_value_formats_correctly() {
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            match TroubleCode::from_bytes(a, b, false) {
                None => assert_eq!((a, b), (0, 0)),
                Some(code) => assert_eq!(code.dtc, reference_code(a, b), "bytes {a:02X} {b:02X}"),
            }
        }
    }
}

#[test]
fn known_real_world_codes() {
    // (bytes, code) pairs that appear in OBD documentation / scan tools.
    let known = [
        ((0x01, 0x33), "P0133"),
        ((0x04, 0x20), "P0420"),
        ((0x03, 0x00), "P0300"),
        ((0x01, 0x71), "P0171"),
        ((0x20, 0x96), "P2096"),
        ((0x34, 0x00), "P3400"),
        ((0x40, 0x35), "C0035"),
        ((0x80, 0x01), "B0001"),
        ((0x90, 0x00), "B1000"),
        ((0xC1, 0x00), "U0100"),
        ((0xC4, 0x01), "U0401"),
        ((0xFF, 0xFF), "U3FFF"),
    ];
    for ((a, b), want) in known {
        assert_eq!(TroubleCode::from_bytes(a, b, false).unwrap().dtc, want);
    }
}

#[test]
fn random_round_trips_all_formats() {
    let formats = [
        Format::Can11,
        Format::Can29,
        Format::CanNoHeaders,
        Format::LegacyHeaders,
        Format::LegacyNoHeaders,
    ];
    let mut rng = Rng(0x0BD1_u64.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut per_format = HashMap::new();
    for i in 0..6000 {
        let format = formats[i % formats.len()];
        let svc = [0x43, 0x47, 0x4A][rng.below(3) as usize];
        let case = random_reply(&mut rng, format, svc);
        let got = decoded_set(&case.raw, svc);
        assert_eq!(
            got, case.expected,
            "case {i} format {format:?} svc {svc:02X}\nraw: {:?}",
            case.raw
        );
        // a good reply is never called incomplete
        assert!(
            !OBD::check_trouble_codes(&case.raw, svc, false).1,
            "case {i}: called incomplete\nraw: {:?}",
            case.raw
        );
        // and a reply to a different service is never picked up
        let other = if svc == 0x43 { 0x47 } else { 0x43 };
        assert!(
            decoded_set(&case.raw, other).is_empty(),
            "case {i}: leaked into {other:02X}"
        );
        *per_format.entry(format!("{format:?}")).or_insert(0) += 1;
    }
    println!("round trips per format: {per_format:?}");
}

#[test]
fn truncated_and_garbage_replies_never_panic() {
    let mut rng = Rng(42);
    let formats = [
        Format::Can11,
        Format::Can29,
        Format::CanNoHeaders,
        Format::LegacyHeaders,
        Format::LegacyNoHeaders,
    ];
    let mut ambiguous_misreads = 0;
    for i in 0..10000 {
        let case = random_reply(&mut rng, formats[i % formats.len()], 0x43);
        // cut the reply at a random point, or sprinkle in adapter errors
        let cut = rng.below(case.raw.len() as u64 + 1) as usize;
        let mut raw = case.raw[..cut].to_string();
        if rng.chance(30) {
            raw.push_str(
                [
                    "<DATA ERROR\r",
                    "BUFFER FULL\r",
                    "STOPPED\r",
                    "?\r",
                    "7E8 2\r",
                    "7E8 ZZ 43\r",
                ][rng.below(6) as usize],
            );
        }
        let got = decoded_set(&raw, 0x43);
        // Known, documented limit: a header-less legacy reply (the app always
        // turns headers on) cut mid-line, with no complete line left, can be
        // indistinguishable from a CAN reply. Count those separately.
        let format = formats[i % formats.len()];
        let complete_legacy_line_left = raw.split('\r').any(|l| l.split_whitespace().count() == 7);
        if matches!(format, Format::LegacyNoHeaders) && !complete_legacy_line_left {
            if !got.is_subset(&case.expected) {
                ambiguous_misreads += 1;
            }
            continue;
        }
        // every code it reports must be one that was really sent
        assert!(
            got.is_subset(&case.expected),
            "case {i}: invented codes from {raw:?}"
        );
    }
    println!("header-less legacy replies cut to nothing but a partial line, misread: {ambiguous_misreads} of 2000");
    for junk in [
        "",
        ">",
        "\r\r\r",
        "NO DATA",
        "UNABLE TO CONNECT",
        "7E8",
        "7E8 10",
        "7E8 10 FF 43",
        "00A\r",
        "0:",
    ] {
        let _ = decoded_set(junk, 0x43);
    }
}

// ------------------------------------------------- comparison with old code

/// The decoder as it was before this fix (copied from git history), fed the
/// same text `read_until` would have returned. Returns code strings.
fn old_decoder(raw: &str) -> Vec<String> {
    // --- old OBD::read_iso_tp_response, minus the serial read
    let mut payload = Vec::new();
    let mut response = raw.replace("SEARCHING...", "");
    let ecu_names: Vec<String> = response
        .lines()
        .filter_map(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            (tokens.len() >= 3 && tokens[0].len() == 3).then(|| tokens[0].to_string())
        })
        .collect();
    for name in &ecu_names {
        response = response.replace(name, "");
    }
    let stack_frames: Vec<&str> = response
        .split('\r')
        .filter(|l| !l.trim().is_empty())
        .collect();
    for frame in stack_frames {
        let bytes: Vec<&str> = frame.trim().split_whitespace().collect();
        if bytes.len() < 2 {
            continue;
        }
        let pci = match u8::from_str_radix(bytes[0], 16) {
            Ok(b) => b,
            Err(_) => continue,
        };
        match pci >> 4 {
            0x0 => {
                let length = (pci & 0x0F) as usize;
                if bytes.len() >= 2 + length {
                    payload.extend(bytes[2..2 + length].iter().map(|&s| s.to_string()));
                }
            }
            0x1 if bytes.len() >= 4 => payload.extend(bytes[4..].iter().map(|&s| s.to_string())),
            0x2 if !bytes.is_empty() => payload.extend(bytes[1..].iter().map(|&s| s.to_string())),
            _ => {}
        }
    }
    let response = payload.join("");

    // --- old OBD::decode_trouble_codes
    let binding = response.replace('\r', "").replace(' ', "");
    if !binding.contains("43") {
        return Vec::new();
    }
    let sanitized = binding
        .split("43")
        .filter_map(|chunk| {
            if chunk.len() >= 4 {
                Some(chunk.trim_end_matches("00"))
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join("");
    let mut codes = Vec::new();
    for chunk in sanitized.as_bytes().chunks(4) {
        if chunk.len() != 4 {
            break;
        }
        let s = String::from_utf8_lossy(chunk);
        let left = u8::from_str_radix(&s[0..2], 16).unwrap_or_default();
        let right = u8::from_str_radix(&s[2..4], 16).unwrap_or_default();
        if left == 0 && right == 0 {
            break;
        }
        codes.push(reference_code(left, right));
    }
    codes
}

#[test]
fn new_decoder_vs_old_on_app_format() {
    // The app always uses headers on; the Golf (and most 2008+ cars) is CAN 11 bit.
    let mut rng = Rng(7);
    let (mut old_ok, mut new_ok, mut total) = (0, 0, 0);
    let (mut with_1_or_2, mut old_ok_1_or_2) = (0, 0);
    for _ in 0..3000 {
        let case = random_reply(&mut rng, Format::Can11, 0x43);
        if case.expected.is_empty() {
            continue;
        }
        total += 1;
        let old: BTreeSet<String> = old_decoder(&case.raw).into_iter().collect();
        if old == case.expected {
            old_ok += 1;
        }
        if decoded_set(&case.raw, 0x43) == case.expected {
            new_ok += 1;
        }
        if case.expected.len() <= 2 {
            with_1_or_2 += 1;
            if old == case.expected {
                old_ok_1_or_2 += 1;
            }
        }
    }
    println!(
        "replies with codes: {total}; old decoder correct: {old_ok} ({:.1}%), new decoder correct: {new_ok} ({:.1}%)",
        100.0 * old_ok as f64 / total as f64,
        100.0 * new_ok as f64 / total as f64
    );
    println!("  of those with only 1-2 codes: {with_1_or_2}, old correct: {old_ok_1_or_2}");
    assert_eq!(new_ok, total);
}

// ------------------------------------------- end to end with a fake adapter

/// Fake ELM327: answers scripted requests, delivering replies a few bytes
/// at a time with read timeouts in between, like a slow real adapter.
///
/// It keeps the protocol `ATSPn` set (`0` at first), and a reply scripted
/// as `"n:REQUEST"` is given only on protocol n, before one scripted for
/// any protocol. A [`PAUSE`] byte in a reply holds it up for a moment.
struct FakeElm {
    replies: Script,
    protocol: String,
    written: Vec<u8>,
    pending: VecDeque<u8>,
    tick: u32,
    /// How long the adapter and car take to answer.
    latency: Duration,
    log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Read for FakeElm {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.tick += 1;
        if self.pending.front() == Some(&PAUSE) {
            self.pending.pop_front();
            std::thread::sleep(PAUSE_FOR);
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout"));
        }
        if self.pending.is_empty() || self.tick % 3 == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout"));
        }
        let n = buf.len().min(5).min(self.pending.iter().take_while(|&&b| b != PAUSE).count());
        for b in buf.iter_mut().take(n) {
            *b = self.pending.pop_front().unwrap();
        }
        Ok(n)
    }
}

impl Write for FakeElm {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for &b in buf {
            if b == b'\r' {
                let cmd = String::from_utf8_lossy(&self.written).to_string();
                self.log.lock().unwrap().push(cmd.clone());
                std::thread::sleep(self.latency);
                let set_protocol = cmd.strip_prefix("ATSP").filter(|p| p.len() == 1);
                if let Some(protocol) = set_protocol {
                    self.protocol = protocol.to_string();
                }
                let replies = self.replies.lock().unwrap();
                let reply = replies
                    .get(&format!("{}:{cmd}", self.protocol))
                    .or_else(|| replies.get(&cmd))
                    .cloned()
                    .unwrap_or_else(|| if set_protocol.is_some() { "OK\r" } else { "?\r\r" }.into());
                self.pending.extend(reply.bytes());
                self.pending.push_back(b'>');
                self.written.clear();
            } else {
                self.written.push(b);
            }
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl serialport::SerialPort for FakeElm {
    fn name(&self) -> Option<String> {
        Some("FAKE".into())
    }
    fn baud_rate(&self) -> serialport::Result<u32> {
        Ok(38400)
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
        Duration::from_millis(1)
    }
    fn set_timeout(&mut self, _: Duration) -> serialport::Result<()> {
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
        Ok(true)
    }
    fn bytes_to_read(&self) -> serialport::Result<u32> {
        Ok(self.pending.len() as u32)
    }
    fn bytes_to_write(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn clear(&self, _: serialport::ClearBuffer) -> serialport::Result<()> {
        Ok(())
    }
    fn try_clone(&self) -> serialport::Result<Box<dyn serialport::SerialPort>> {
        Err(serialport::Error::new(
            serialport::ErrorKind::Unknown,
            "no clone",
        ))
    }
    fn set_baud_rate(&mut self, _: u32) -> serialport::Result<()> {
        Ok(())
    }
    fn set_data_bits(&mut self, _: serialport::DataBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_flow_control(&mut self, _: serialport::FlowControl) -> serialport::Result<()> {
        Ok(())
    }
    fn set_parity(&mut self, _: serialport::Parity) -> serialport::Result<()> {
        Ok(())
    }
    fn set_stop_bits(&mut self, _: serialport::StopBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_break(&self) -> serialport::Result<()> {
        Ok(())
    }
    fn clear_break(&self) -> serialport::Result<()> {
        Ok(())
    }
}

/// What a [`FakeElm`] answers. A test can change it as it goes.
type Script = std::sync::Arc<std::sync::Mutex<HashMap<String, String>>>;

pub(crate) fn fake_obd(replies: &[(&str, &str)]) -> (OBD, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    slow_fake_obd(replies, Duration::ZERO)
}

fn slow_fake_obd(
    replies: &[(&str, &str)],
    latency: Duration,
) -> (OBD, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let (obd, log, _) = scripted_obd(replies, latency);
    (obd, log)
}

fn scripted_obd(
    replies: &[(&str, &str)],
    latency: Duration,
) -> (OBD, std::sync::Arc<std::sync::Mutex<Vec<String>>>, Script) {
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let script: Script = std::sync::Arc::new(std::sync::Mutex::new(
        replies.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
    ));
    let port = FakeElm {
        replies: script.clone(),
        protocol: "0".into(),
        written: Vec::new(),
        pending: VecDeque::new(),
        tick: 0,
        latency,
        log: log.clone(),
    };
    (OBD::with_port(Box::new(port)), log, script)
}

fn names(codes: &[TroubleCode]) -> Vec<String> {
    codes.iter().map(|c| c.dtc.clone()).collect()
}

#[test]
fn end_to_end_real_golf_replies() {
    // Exactly what the 2013 Golf 2.5 sent on 2026-11-29.
    let (mut obd, log) = fake_obd(&[
        (
            "0101",
            "7E9 06 41 01 00 04 00 00 \r7E8 06 41 01 00 07 E5 00 \r\r",
        ),
        ("03", "7E9 02 43 00 \r7E8 02 43 00 \r\r"),
        ("07", "7E9 02 47 00 \r7E8 02 47 00 \r\r"),
        ("0A", "7E9 02 4A 00 \r7E8 02 4A 00 \r\r"),
    ]);
    assert!(obd.get_trouble_codes().is_empty());
    assert!(obd.get_pending_trouble_codes().is_empty());
    assert!(obd.get_permanant_trouble_codes().is_empty());
    assert_eq!(*log.lock().unwrap(), ["03", "07", "0A"]);
}

#[test]
fn end_to_end_codes_in_transmission_only_and_multi_frame() {
    // Engine reports 0 codes in 0101; transmission has one. Old code skipped 03.
    let (mut obd, _) = fake_obd(&[
        (
            "0101",
            "7E8 06 41 01 00 07 E5 00 \r7E9 06 41 01 81 04 00 00 \r\r",
        ),
        (
            "03",
            "SEARCHING...\r7E8 02 43 00 00 00 00 00 00 \r7E9 04 43 01 07 30 AA AA AA \r\r",
        ),
        (
            "07",
            "7E8 10 0A 47 04 01 71 01 72 \r7E8 21 03 00 C1 23 00 00 00 \r\r",
        ),
        ("0A", "7E9 04 4A 01 07 30 \r\r"),
    ]);
    assert_eq!(names(&obd.get_trouble_codes()), ["P0730"]);
    assert_eq!(
        names(&obd.get_pending_trouble_codes()),
        ["P0171", "P0172", "P0300", "U0123"]
    );
    let permanent = obd.get_permanant_trouble_codes();
    assert_eq!(names(&permanent), ["P0730"]);
    assert!(permanent[0].permanant);
}

#[test]
fn end_to_end_random_replies() {
    let mut rng = Rng(99);
    for i in 0..200 {
        let case = random_reply(&mut rng, Format::Can11, 0x43);
        let (mut obd, _) = fake_obd(&[("03", case.raw.as_str())]);
        let got: BTreeSet<String> = names(&obd.get_trouble_codes()).into_iter().collect();
        assert_eq!(got, case.expected, "case {i}: {:?}", case.raw);
    }
}

#[test]
fn adapter_survives_a_silent_ecu_and_recovers() {
    let (mut obd, log) = fake_obd(&[
        ("0100", "UNABLE TO CONNECT\r"),
        ("ATI", "ELM327 v1.5\r"),
        ("ATRV", "12.4V\r"),
        ("010C", "7E8 04 41 0C 0C 80\r"),
    ]);
    obd.verify_vehicle_responds().unwrap();
    assert!(obd.is_connected());
    assert!(!obd.vehicle_responding());
    assert_eq!(obd.adapter_voltage(), Some(12.4));
    assert!(!obd.check_vehicle_responding(std::time::Duration::from_secs(4)));
    assert_eq!(obd.rpm().value, 800.0);
    assert!(obd.check_vehicle_responding(std::time::Duration::from_secs(4)));
    obd.disconnect();
    assert_eq!(obd.adapter_voltage(), None);
    assert_eq!(*log.lock().unwrap(), ["0100", "ATI", "ATRV", "010C"]);
}

/// Holds up a [`FakeElm`] reply for [`PAUSE_FOR`].
const PAUSE: u8 = 0x01;
const PAUSE_FOR: Duration = Duration::from_millis(100);

/// What a car that is off, or on another protocol, makes the adapter say.
const SILENT: [(&str, &str); 5] = [
    ("0:0100", "SEARCHING...\rUNABLE TO CONNECT\r"),
    ("5:0100", "BUS INIT: ...ERROR\r"),
    ("4:0100", "BUS INIT: ...ERROR\r"),
    ("3:0100", "BUS INIT: ...ERROR\r"),
    ("ATI", "ELM327 v1.5\r"),
];

/// A fake adapter on Automatic, with a car that answers `answer` to 0100
/// on `protocol` and nothing on the others.
fn car_on(protocol: &str, answer: &str) -> (OBD, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let key = format!("{protocol}:0100");
    let mut script: Vec<(&str, &str)> = SILENT.into_iter().filter(|(k, _)| *k != key).collect();
    script.push((&key, answer));
    fake_obd(&script)
}

/// Checks until the car answers, at most `tries` times, and says how many it took.
fn checks_until_found(obd: &mut OBD, tries: usize) -> Option<usize> {
    (1..=tries).find(|_| obd.check_vehicle_responding(Duration::ZERO))
}

fn protocols_set(log: &[String]) -> Vec<&str> {
    log.iter().filter_map(|c| c.strip_prefix("ATSP")).collect()
}

#[test]
fn a_can_car_stays_on_automatic() {
    let (mut obd, log) = car_on("0", "SEARCHING...\r7E8 06 41 00 BE 3F A8 13 \r");
    obd.verify_vehicle_responds().unwrap();
    assert!(obd.vehicle_responding());
    for _ in 0..3 {
        assert!(obd.check_vehicle_responding(Duration::ZERO));
    }
    assert_eq!(*log.lock().unwrap(), ["0100"; 4]);
    assert_eq!(obd.adapter_protocol(), 0);
    assert_eq!(obd.silence_reason(), None);
}

#[test]
fn a_k_line_car_is_found_on_its_own_protocol() {
    // KWP replies come from 10 to F1; ISO 9141 ones in 48 6B frames.
    for (protocol, answer, wanted) in [
        ("5", "BUS INIT: ...OK\r86 F1 10 41 00 BE 1F B8 10 AA \r", vec!["5"]),
        ("4", "BUS INIT: ...OK\r86 F1 10 41 00 BE 1F B8 10 AA \r", vec!["5", "4"]),
        ("3", "BUS INIT: ...OK\r48 6B 10 41 00 BE 1F B8 10 AA \r", vec!["5", "4", "3"]),
    ] {
        let (mut obd, log) = car_on(protocol, answer);
        obd.verify_vehicle_responds().unwrap();
        assert!(!obd.vehicle_responding(), "{protocol}");
        assert_eq!(checks_until_found(&mut obd, 4), Some(wanted.len()), "{protocol}");
        assert_eq!(obd.adapter_protocol().to_string(), protocol);

        // It stays there: no more searching while the car answers.
        assert!(obd.check_vehicle_responding(Duration::ZERO));
        let log = log.lock().unwrap();
        assert_eq!(protocols_set(&log), wanted, "{protocol}");
        assert_eq!(obd.silence_reason(), None);
        // And the next request goes out on it.
        assert_eq!(log.last().map(String::as_str), Some("0100"));
    }
}

#[test]
fn a_silent_car_is_asked_on_every_protocol_in_turn() {
    let (mut obd, log) = fake_obd(&SILENT);
    obd.verify_vehicle_responds().unwrap();
    assert_eq!(
        obd.silence_reason().as_deref(),
        Some("Your adapter tried every connection type it has and the car didn't answer.")
    );
    for _ in 0..5 {
        assert!(!obd.check_vehicle_responding(Duration::ZERO));
    }
    assert_eq!(protocols_set(&log.lock().unwrap()), ["5", "4", "3", "0", "5"]);
    // Said once for the whole search, not changing with each protocol.
    assert_eq!(
        obd.silence_reason().as_deref(),
        Some("Your adapter tried every connection type, the older one-wire one (K-line) included, and the car didn't answer.")
    );
}

/// Turns the ignition off, checks a few times, and turns it back on.
/// Returns whether the first check after found the car again.
fn ignition_off_and_on(obd: &mut OBD, script: &Script, protocol: &str, answer: &str) -> bool {
    let key = format!("{protocol}:0100");
    let off = SILENT.iter().find(|(k, _)| *k == key).map_or("NO DATA\r", |(_, v)| *v);
    script.lock().unwrap().insert(key.clone(), off.into());
    for _ in 0..4 {
        assert!(!obd.check_vehicle_responding(Duration::ZERO), "{protocol}");
    }
    assert!(obd.silence_reason().is_some(), "{protocol}");
    script.lock().unwrap().insert(key, answer.into());
    obd.check_vehicle_responding(Duration::ZERO)
}

#[test]
fn a_found_car_is_picked_up_again_on_its_protocol() {
    // The Golf: found by Automatic at once. Turned off and on, the adapter
    // is never moved to K-line, so it's back on the first check.
    let can = "7E8 06 41 00 BE 3F A8 13 \r";
    let (mut obd, log, script) = scripted_obd(&[("0:0100", can), ("ATI", "ELM327 v1.5\r")], Duration::ZERO);
    obd.verify_vehicle_responds().unwrap();
    assert!(obd.vehicle_responding());
    assert!(ignition_off_and_on(&mut obd, &script, "0", can));
    assert!(protocols_set(&log.lock().unwrap()).is_empty());
    assert_eq!(obd.silence_reason(), None);

    // A K-line car found on 4 is only asked on 4 from then on.
    let kwp = "86 F1 10 41 00 BE 1F B8 10 AA \r";
    let mut silent = SILENT.to_vec();
    silent.retain(|(k, _)| *k != "4:0100");
    silent.push(("4:0100", kwp));
    let (mut obd, log, script) = scripted_obd(&silent, Duration::ZERO);
    obd.verify_vehicle_responds().unwrap();
    assert_eq!(checks_until_found(&mut obd, 4), Some(2));
    assert!(ignition_off_and_on(&mut obd, &script, "4", kwp));
    assert_eq!(protocols_set(&log.lock().unwrap()), ["5", "4"]);
    assert_eq!(obd.silence_reason(), None);
}

#[test]
fn a_chosen_protocol_is_kept_and_automatic_suggested() {
    let (mut obd, log) = fake_obd(&[("0100", "CAN ERROR\r"), ("ATI", "ELM327 v1.5\r")]);
    obd.protocol = 6;
    obd.verify_vehicle_responds().unwrap();
    for _ in 0..3 {
        assert!(!obd.check_vehicle_responding(Duration::ZERO));
    }
    assert!(protocols_set(&log.lock().unwrap()).is_empty());
    assert_eq!(
        obd.silence_reason().as_deref(),
        Some("Your adapter couldn't talk on the newer two-wire connection (CAN). If the ignition is on, try setting the protocol to Automatic.")
    );
}

#[test]
fn a_slow_search_is_not_cut_off() {
    let slow = |before: &str, after: &str| {
        let pauses = String::from_utf8(vec![PAUSE; 4]).unwrap();
        format!("{before}{pauses}{after}7E8 06 41 00 BE 3F A8 13 \r")
    };
    // Four pauses outlast a reply's wait, but not a search's.
    for (reply, found) in [
        (slow("SEARCHING...\r", ""), true),
        (slow("BUS INIT: ...", "OK\r"), true),
        (slow("", ""), false),
    ] {
        let (mut obd, _) = fake_obd(&[("0100", &reply), ("ATI", "ELM327 v1.5\r")]);
        obd.reply_deadline = PAUSE_FOR * 2;
        obd.search_deadline = PAUSE_FOR * 20;
        // Cut off, the rest of the reply is still coming when ATI goes out,
        // and the adapter can seem gone. Only whether the car answered matters.
        let _ = obd.verify_vehicle_responds();
        assert_eq!(obd.vehicle_responding(), found, "{reply:?}");
    }
}

#[test]
fn demo_mode_never_simulates_adapter_voltage() {
    let mut obd = OBD::new();
    obd.connect("DEMO MODE", 38400, 0).unwrap();
    assert!(obd.vehicle_responding());
    assert_eq!(obd.adapter_voltage(), None);
}

/// How many readings a second one adapter can give, for the performance
/// baseline. Timing, so it isn't part of the
/// normal run: cargo test --release adapter_rate -- --ignored --nocapture
#[test]
#[ignore]
fn adapter_rate_baseline() {
    let replies = [
        ("010C", "7E8 04 41 0C 0C 80\r"),
        ("0105", "7E8 03 41 05 7B\r"),
        ("0142", "7E8 04 41 42 37 5A\r"),
        ("010D", "7E8 03 41 0D 00\r"),
    ];
    for (name, ms) in [("fast CAN", 50), ("slow clone", 120), ("K-line", 250)] {
        let (mut obd, log) = slow_fake_obd(&replies, Duration::from_millis(ms));
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            obd.rpm();
            obd.coolant_temp();
            obd.control_module_voltage();
            obd.vehicle_speed();
        }
        let sent = log.lock().unwrap().len() as f64;
        let each = start.elapsed().as_secs_f64() * 1000.0 / sent;
        println!("{name}: {ms} ms adapter, {:.1} requests/s, {each:.1} ms each", 1000.0 / each);
    }
}

#[test]
fn clear_reply_reads_every_computer() {
    use crate::diagnostics::{clear_reply, ClearFailure::*};
    for (raw, expected) in [
        ("7E8 01 44 \r\r", Ok(())),
        ("7E8 01 44 \r7E9 01 44 \r\r", Ok(())),
        ("18 DA F1 10 01 44 \r\r", Ok(())),
        ("48 6B 10 44 07 \r\r", Ok(())),
        ("44 \r\r", Ok(())),
        ("SEARCHING...\r7E8 01 44 \r\r", Ok(())),
        ("7E8 03 7F 04 78 \r7E8 01 44 \r\r", Ok(())),
        ("7E8 03 7F 04 22 \r\r", Err(WrongConditions)),
        ("7E8 03 7F 04 11 \r\r", Err(Refused)),
        ("7E8 01 44 \r7E9 03 7F 04 22 \r\r", Err(Partly)),
        ("7E8 03 7F 04 78 \r\r", Err(NoAnswer)),
        ("NO DATA\r\r", Err(NoAnswer)),
        ("", Err(NoAnswer)),
        // Another service's reply says nothing about clearing.
        ("7E8 04 41 0C 44 80 \r\r", Err(NoAnswer)),
    ] {
        assert_eq!(clear_reply(raw), expected, "{raw:?}");
    }
}

#[test]
fn demo_mode_does_not_pretend_to_clear_codes() {
    let mut obd = OBD::new();
    obd.connect("DEMO MODE", 38400, 0).unwrap();
    assert!(obd.clear_trouble_codes().is_err());
}

#[test]
fn supported_pids_combine_every_computer() {
    let (mut obd, log) = fake_obd(&[
        // Engine: 0C and "there is more". Transmission: only 0D.
        (
            "0100",
            "7E8 06 41 00 00 10 00 01 \r7E9 06 41 00 00 08 00 00 \r\r",
        ),
        // 33, and nothing after 40.
        ("0120", "7E8 06 41 20 00 00 20 00 \r\r"),
    ]);
    let pids = obd.supported_pids();
    for pid in [0x0C, 0x0D, 0x33] {
        assert!(pids.worth_asking(pid), "{pid:02X}");
    }
    for pid in [0x05, 0x2F, 0x42, 0xA6] {
        assert!(!pids.worth_asking(pid), "{pid:02X}");
    }
    assert_eq!(*log.lock().unwrap(), ["0100", "0120"]);
}

#[test]
fn a_car_that_does_not_say_has_everything_tried() {
    let (mut obd, _) = fake_obd(&[("0100", "NO DATA\r\r")]);
    assert!(obd.supported_pids().worth_asking(0x0C));
}

/// Expected values worked out from the OBDb SAEJ1979 tables.
#[test]
fn readings_follow_the_standard() {
    use crate::scalar::Unit;
    let read = |request: &str, reply: &str, get: fn(&mut OBD) -> crate::scalar::Scalar| {
        let value = get(&mut fake_obd(&[(request, reply)]).0);
        (value.unit != Unit::NoData).then_some(value.value)
    };
    let turbo = |reply| read("0174", reply, |o| o.turbocharger_rpm());
    assert_eq!(turbo("7E8 07 41 74 01 27 10 00 00 \r\r"), Some(100_000.0));
    assert_eq!(turbo("7E8 07 41 74 02 00 00 27 10 \r\r"), Some(100_000.0));
    assert_eq!(turbo("7E8 07 41 74 00 27 10 00 00 \r\r"), None);

    let evap = |reply| read("0132", reply, |o| o.evap_system_vapor_pressure());
    assert_eq!(evap("7E8 04 41 32 FF 9C \r\r"), Some(-25.0));
    assert_eq!(evap("7E8 04 41 32 00 64 \r\r"), Some(25.0));

    let fuel = read("019D", "7E8 06 41 9D 01 F4 01 F4 \r\r", |o| o.engine_fuel_rate());
    assert_eq!(fuel, Some(10.0));

    let trim = |reply| {
        read("0115", reply, |o| {
            o.read_oxygen_sensor(&crate::SensorNumber::Sensor2).1
        })
    };
    assert_eq!(trim("7E8 04 41 15 94 80 \r\r"), Some(0.0));
    assert_eq!(trim("7E8 04 41 15 94 FF \r\r"), None);
}

#[test]
fn readiness_comes_from_the_monitor_bytes() {
    let status = |replies: &[(&str, &str)]| {
        let mut obd = fake_obd(replies).0;
        let tests = [obd.get_common_tests_status().to_vec(), obd.get_advanced_tests_status().to_vec()].concat();
        move |name: &str| {
            let test = tests.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("{name}"));
            (test.available, test.complete, test.this_drive)
        }
    };
    // Petrol: misfire, fuel system and components there, fuel system not
    // finished. Catalyst (bit 0) and evaporative (bit 2), the latter not
    // finished. On this drive only misfire and catalyst are done. The gearbox
    // answers first, with nothing.
    let petrol = status(&[
        ("0101", "7E9 06 41 01 00 00 00 00 \r7E8 06 41 01 81 27 05 04 \r\r"),
        ("0141", "7E8 06 41 41 00 67 05 04 \r\r"),
    ]);
    assert_eq!(petrol("Misfire"), (true, true, Some(true)));
    assert_eq!(petrol("Fuel System"), (true, false, Some(false)));
    assert_eq!(petrol("Components"), (true, true, Some(false)));
    assert_eq!(petrol("Catalyst"), (true, true, Some(true)));
    assert_eq!(petrol("Evaporative System"), (true, false, Some(false)));
    assert!(!petrol("Secondary Air System").0);

    // A diesel, which doesn't have PID 41.
    let diesel = status(&[("0101", "7E8 06 41 01 00 0F 40 40 \r\r")]);
    assert_eq!(diesel("Misfire"), (true, true, None));
    assert_eq!(diesel("Particulate Filter"), (true, false, None));
    assert_eq!(
        fake_obd(&[("0101", "7E8 06 41 01 00 0F 40 40 \r\r")]).0.get_engine_type(),
        crate::engine::EngineType::CompressionIgnition
    );
}

#[test]
fn freeze_frame_is_from_one_computer() {
    // The gearbox answers first, with no code or with another moment.
    let (mut obd, _) = fake_obd(&[
        ("020200", "7E9 05 42 02 00 00 00 \r7E8 05 42 02 00 01 71 \r\r"),
        ("020000", "7E9 07 42 00 00 00 00 00 00 \r7E8 07 42 00 00 08 18 00 00 \r\r"),
        ("020500", "7E9 04 42 05 00 28 \r7E8 04 42 05 00 7B \r\r"),
        // Cut short: one byte of two.
        ("020C00", "7E9 05 42 0C 00 1A F8 \r7E8 04 42 0C 00 1A \r\r"),
        ("020D00", "7E8 04 42 0D 00 32 \r\r"),
    ]);
    let frame = obd.get_freeze_frame().unwrap();
    assert_eq!(frame.code, "P0171");
    let readings: Vec<_> = frame.readings.iter().map(|r| (r.name, r.value.as_str())).collect();
    assert_eq!(readings, [("Vehicle speed", "50 km/h"), ("Coolant temperature", "83°C")]);
}

#[test]
fn a_silent_car_is_not_a_car_without_codes() {
    let (mut obd, _) = fake_obd(&[]);
    assert!(obd.scan_codes().is_none());

    let (mut obd, _) = fake_obd(&[("0101", "7E8 06 41 01 00 07 E5 00 \r\r"), ("03", "7E8 02 43 00 \r\r")]);
    let clean = obd.scan_codes().unwrap();
    assert_eq!((clean.check_engine_light, clean.codes.len()), (Some(false), 0));

    // Light on, from the gearbox; a stored and a pending code.
    let (mut obd, _) = fake_obd(&[
        ("0101", "7E8 06 41 01 00 07 E5 00 \r7E9 06 41 01 81 00 00 00 \r\r"),
        ("03", "7E9 04 43 01 07 00 \r\r"),
        ("07", "7E8 04 47 01 01 71 \r\r"),
    ]);
    let scan = obd.scan_codes().unwrap();
    assert_eq!(scan.check_engine_light, Some(true));
    let found: Vec<_> = scan.codes.iter().map(|(status, code)| (*status, code.dtc.as_str())).collect();
    assert_eq!(found, [("STORED", "P0700"), ("PENDING", "P0171")]);
}

// ------------------------------------------------- broken multi-frame replies

fn checked(raw: &str, svc: u8) -> (BTreeSet<String>, bool) {
    let (codes, incomplete) = OBD::check_trouble_codes(raw, svc, svc == 0x4A);
    (codes.into_iter().map(|c| c.dtc).collect(), incomplete)
}

fn set(codes: &[&str]) -> BTreeSet<String> {
    codes.iter().map(|c| c.to_string()).collect()
}

#[test]
fn a_lost_piece_drops_that_computers_reply() {
    // Engine: 7 codes in a first frame and two more pieces. The middle piece
    // (7 bytes, an odd count) is lost, which used to shift every later pair
    // into codes the car doesn't have. The gearbox's code is still shown.
    let raw = "7E8 10 10 43 07 01 71 01 72 \r\
               7E9 04 43 01 07 30 \r\
               7E8 22 C1 23 04 20 00 00 00 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&["P0730"]), true));

    // The last piece lost: cut short.
    let raw = "7E8 10 10 43 07 01 71 01 72 \r7E8 21 03 00 01 33 04 20 01 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&[]), true));

    // The first frame lost: the rest can't be placed.
    let raw = "7E8 21 03 00 01 33 04 20 01 \r7E8 22 C1 23 04 20 00 00 00 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&[]), true));
}

#[test]
fn a_repeated_piece_drops_that_computers_reply() {
    let raw = "7E8 10 10 43 07 01 71 01 72 \r\
               7E8 21 03 00 01 33 04 20 01 \r\
               7E8 21 03 00 01 33 04 20 01 \r\
               7E8 22 C1 23 04 21 00 00 00 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&[]), true));

    // 29 bit headers too, with another computer's good reply.
    let raw = "18 DA F1 10 10 10 43 07 01 71 01 72 \r\
               18 DA F1 10 21 03 00 01 33 04 20 01 \r\
               18 DA F1 18 04 43 01 07 30 \r\
               18 DA F1 10 21 03 00 01 33 04 20 01 \r\
               18 DA F1 10 22 C1 23 04 21 00 00 00 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&["P0730"]), true));

    // Header-less: the line numbers are checked the same way.
    let raw = "010 \r0: 43 07 01 71 01 72 \r1: 03 00 01 33 04 20 01 \r1: 03 00 01 33 04 20 01 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&[]), true));
    let raw = "010 \r0: 43 07 01 71 01 72 \r2: C1 23 04 21 00 00 00 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&[]), true));
}

#[test]
fn the_code_count_must_match_the_codes() {
    // Says 3, carries 2.
    assert_eq!(checked("7E8 06 43 03 01 71 01 72 \r\r", 0x43), (set(&[]), true));
    // Says 1, carries 2.
    assert_eq!(checked("7E8 06 47 01 01 71 01 72 \r7E9 04 47 01 07 30 \r\r", 0x47), (set(&["P0730"]), true));
    // Odd bytes: half a code.
    assert_eq!(checked("7E8 05 4A 02 01 71 01 \r\r", 0x4A), (set(&[]), true));
    // Padding after the codes is fine.
    assert_eq!(checked("7E8 06 43 01 01 71 00 00 \r\r", 0x43), (set(&["P0171"]), false));
    // Multi-frame: the count is checked against the whole message.
    let raw = "7E8 10 0A 43 05 01 71 01 72 \r7E8 21 03 00 C1 23 00 00 00 \r\r";
    assert_eq!(checked(raw, 0x43), (set(&[]), true));
}

#[test]
fn good_replies_are_not_incomplete() {
    for (raw, svc, codes) in [
        ("7E9 02 43 00 \r7E8 02 43 00 \r\r", 0x43, &[][..]),
        ("SEARCHING...\r7E8 04 43 01 01 33 \r7E9 02 43 00 \r", 0x43, &["P0133"][..]),
        ("7E8 10 0A 43 04 01 71 01 72 \r7E9 04 43 01 07 30 \r7E8 21 03 00 C1 23 00 00 00 \r", 0x43, &["P0730", "P0171", "P0172", "P0300", "U0123"][..]),
        ("7E8 02 43 00 00 00 00 00 00 \r7E9 04 43 01 07 30 AA AA AA \r\r", 0x43, &["P0730"][..]),
        ("43 01 01 33 \r", 0x43, &["P0133"][..]),
        ("00A \r0: 43 04 01 71 01 72 \r1: 03 00 C1 23 00 00 00 \r", 0x43, &["P0171", "P0172", "P0300", "U0123"][..]),
        ("48 6B 10 43 01 33 03 00 00 00 9A \r", 0x43, &["P0133", "P0300"][..]),
        ("43 01 33 03 00 00 00 \r", 0x43, &["P0133", "P0300"][..]),
        ("NO DATA\r", 0x43, &[][..]),
    ] {
        assert_eq!(checked(raw, svc), (set(codes), false), "{raw:?}");
    }
}

#[test]
fn random_lost_and_repeated_pieces_never_invent_codes() {
    let mut rng = Rng(0xD7C);
    let mut cases = 0;
    while cases < 3000 {
        // At least two pieces after the first frame.
        let n_codes = 7 + rng.below(40) as usize;
        let codes: Vec<(u8, u8)> = (0..n_codes).map(|_| random_dtc(&mut rng)).collect();
        let mut payload = vec![0x43, n_codes as u8];
        for &(a, b) in &codes {
            payload.extend([a, b]);
        }
        let pad = rng.chance(50);
        let mut frames = iso_tp_frames(&mut rng, &payload, pad);
        let i = 1 + rng.below(frames.len() as u64 - 1) as usize;
        if rng.chance(50) {
            frames.remove(i);
        } else {
            let again = frames[i].clone();
            frames.insert(i, again);
        }
        // A good gearbox reply somewhere in between.
        let mut lines: Vec<String> = frames.iter().map(|f| format!("7E8 {}", hex_line(f))).collect();
        let at = rng.below(lines.len() as u64 + 1) as usize;
        lines.insert(at, "7E9 04 43 01 07 30".into());
        let raw = lines.join(" \r") + " \r\r";

        let (got, incomplete) = checked(&raw, 0x43);
        assert!(incomplete, "{raw:?}");
        assert_eq!(got, set(&["P0730"]), "{raw:?}");
        cases += 1;
    }
}

#[test]
fn a_scan_says_when_a_reply_stays_broken() {
    // The engine's stored codes lose a piece, also when asked again.
    let (mut obd, log) = fake_obd(&[
        ("0101", "7E8 06 41 01 83 07 E5 00 \r\r"),
        ("03", "7E8 10 10 43 07 01 71 01 72 \r7E9 04 43 01 07 30 \r7E8 22 C1 23 04 20 00 00 00 \r\r"),
        ("07", "7E8 04 47 01 01 71 \r\r"),
        ("0A", "7E8 02 4A 00 \r\r"),
    ]);
    let scan = obd.scan_codes().unwrap();
    assert!(scan.incomplete);
    let found: Vec<_> = scan.codes.iter().map(|(status, code)| (*status, code.dtc.as_str())).collect();
    assert_eq!(found, [("STORED", "P0730"), ("PENDING", "P0171")]);
    assert_eq!(*log.lock().unwrap(), ["0101", "03", "03", "07", "0A"]);

    // Good replies: not incomplete, nothing asked twice.
    let (mut obd, log) = fake_obd(&[
        ("0101", "7E8 06 41 01 81 07 E5 00 \r\r"),
        ("03", "7E8 04 43 01 01 71 \r\r"),
        ("07", "7E8 02 47 00 \r\r"),
        ("0A", "7E8 02 4A 00 \r\r"),
    ]);
    assert!(!obd.scan_codes().unwrap().incomplete);
    assert_eq!(*log.lock().unwrap(), ["0101", "03", "07", "0A"]);
}
