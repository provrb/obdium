//! Quick terminal check of the adapter + car link, without the GUI.
//!
//!   cargo run --example connect_check -- /dev/cu.usbserial-120 38400 6
//!
//! Args: serial port, baud rate (default 38400), protocol 0-9 (default 6,
//! ISO 15765-4 CAN 11 bit @500k, which is what a 2008+ VW uses; 0 = automatic).
//! Prints live values, then stored / pending / permanent trouble codes (read only).
use obdium::{Command, OBD};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("/dev/cu.usbserial-120");
    let baud: u32 = args.get(2).and_then(|b| b.parse().ok()).unwrap_or(38400);
    let protocol: u8 = args.get(3).and_then(|p| p.parse().ok()).unwrap_or(6);

    let mut obd = OBD::new();
    println!("Connecting to {port} @ {baud} baud, protocol {protocol}...");
    if let Err(err) = obd.connect(port, baud, protocol) {
        println!("FAILED: {err}");
        std::process::exit(1);
    }
    println!("Protocol: {:?}", obd.get_protocol_name());

    let r = obd.query(Command::new_arb("010C"));
    println!("raw 010C: {:?}", r.full_response());

    println!("RPM:      {}", obd.rpm());
    println!("Coolant:  {}", obd.coolant_temp());
    println!("Speed:    {}", obd.vehicle_speed());
    println!("Load:     {}", obd.engine_load());
    println!("Throttle: {}", obd.throttle_position());
    println!(
        "VIN:      {:?}",
        obd.get_vin().map(|v| v.get_vin().to_string())
    );

    let show = |label: &str, codes: Vec<obdium::diagnostics::TroubleCode>| {
        let list: Vec<String> = codes
            .iter()
            .map(|c| format!("{} ({})", c.dtc, c.description))
            .collect();
        println!(
            "{label:<16} {}",
            if list.is_empty() {
                "none".to_string()
            } else {
                list.join(", ")
            }
        );
    };
    show("Stored codes:", obd.get_trouble_codes());
    show("Pending codes:", obd.get_pending_trouble_codes());
    show("Permanent codes:", obd.get_permanant_trouble_codes());
}
