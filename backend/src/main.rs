// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod stats;

use bridge::events::{
    do_send_connection_status, listen_connect_elm, listen_decode_vin, listen_send_ports,
};
use obdium::{
    vin::{set_vpic_state, vpic_db_path, VpicState, APP_DATA_DIR},
    OBD,
};

use std::{
    fs::File,
    io::{copy, BufReader, BufWriter, Error, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::sleep,
    time::Duration,
};
use tauri::{async_runtime::spawn, Emitter, Listener, Manager, WebviewWindow};

use crate::bridge::{
    events::{listen_send_pid_index, listen_track_custom_pid},
    mcp::listen_mcp,
};

use xz2::read::XzDecoder;

/// Loads the `vpic.sqlite` file by decoding the
/// `vpic.sqlite.xz` file.
///
/// This alternative was created to avoid having to break the bank
/// paying for Git LFS to store a single, static 1.3GB file.
///
/// The VPIC sqlite database is critical for receiving information from a VIN
/// in the VIN decoder.
fn unpack_vpic_database(db_path: &Path, xz_path: &Path) -> Result<(), Error> {
    // Unpacked under another name first, so a half-finished file is never
    // mistaken for the database.
    let part_path = db_path.with_extension("sqlite.part");
    let unpack = || {
        let mut decompressor = XzDecoder::new(BufReader::new(File::open(xz_path)?));
        let mut writer = BufWriter::new(File::create(&part_path)?);
        copy(&mut decompressor, &mut writer)?;
        writer.flush()?;
        drop(writer);
        std::fs::rename(&part_path, db_path)
    };
    unpack().inspect_err(|_| {
        let _ = std::fs::remove_file(&part_path);
    })
}

fn vpic_database_is_unpacked(db_path: &Path) -> bool {
    const EXPECTED_VPIC_SQLITE_FILE_SIZE_BYTES: u64 = 1453146112;
    std::fs::metadata(db_path).is_ok_and(|m| m.len() == EXPECTED_VPIC_SQLITE_FILE_SIZE_BYTES)
}

fn load_vpic_database(window: &Arc<WebviewWindow>, db_path: &Path, xz_path: &Path) {
    // The wording is the frontend's (state/notifications.ts).
    let tell = |state: &str| {
        let _ = window.emit("vin-database", state);
    };

    tell("unpacking");
    match unpack_vpic_database(db_path, xz_path) {
        Ok(()) => {
            set_vpic_state(VpicState::Ready);
            tell("ready");
        }
        Err(err) => {
            println!("[LOAD_VPIC_DATABASE] {err}");
            set_vpic_state(VpicState::Failed);
            tell("failed");
        }
    }
}

fn connect_obd(window: &WebviewWindow, port: String, baud_rate: u32, protocol: u8) -> Option<OBD> {
    // Try to connect obd
    use obdium::link::Address;
    let mut obd = OBD::new();

    match obd.connect(&port, baud_rate, protocol) {
        Ok(()) => Some(obd),
        Err(error) => {
            do_send_connection_status(
                window,
                &obd,
                match error {
                    obdium::obd::Error::ConnectionFailed => match Address::parse(&port) {
                        Address::Serial(_) => format!(
                            "Could not open {port}. Check that the adapter is plugged in and that no other program is using it."
                        ),
                        Address::Wifi { host, .. } => format!(
                            "Nothing answered at {host}. Check that this computer has joined the adapter's Wi-Fi network."
                        ),
                        Address::Bluetooth(_) => "Could not reach the Bluetooth adapter. Check that it has power, that Bluetooth is on, and that your phone is not connected to it.".to_string(),
                    },
                    obdium::obd::Error::InvalidProtocol(_) => format!("Could not connect. {error}"),
                    _ => match Address::parse(&port) {
                        Address::Serial(_) => format!(
                            "{port} opened, but no OBD adapter answered. Check the port and the baud rate."
                        ),
                        _ => "Connected, but it did not answer like an OBD adapter. Unplug it, plug it back in and try again.".to_string(),
                    },
                },
                false,
            );

            None
        }
    }
}

/// "Delete logs on exit" in Preferences. A command rather than an event, so
/// it can't arrive before anything is listening.
#[tauri::command]
fn set_delete_logs_on_exit(on: bool) {
    obdium::logs::set_delete_on_exit(on);
}

/// Opens the system's file manager on a file OBDium just saved.
#[tauri::command(async)]
fn show_in_folder(path: std::path::PathBuf) -> Result<(), String> {
    use std::process::Command;
    // Only ever shows a file that is there. Nothing is opened or run.
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.is_file() {
        return Err("not a file".into());
    }
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        // Explorer wants the quotes around the path alone, and doesn't know
        // the \\?\ form canonicalize gives. Names can't contain quotes.
        let shown = path.to_string_lossy().into_owned();
        let shown = match shown.strip_prefix(r"\\?\UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => shown.trim_start_matches(r"\\?\").to_string(),
        };
        let mut command = Command::new("explorer.exe");
        command.raw_arg(format!("/select,\"{shown}\""));
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg("-R").arg(&path);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(path.parent().unwrap_or(&path));
        command
    };
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let _ = child.wait();
    Ok(())
}

/// Codes from the built-in list, for looking one up without a car.
#[tauri::command(async)]
fn look_up_codes(query: String) -> Vec<obdium::explain::CodeMatch> {
    obdium::explain::look_up_codes(&query, 20)
}

// Match the reference client area: 697 for the content, plus the 34 of the
// title bar the app draws itself (frontend/prototype/shell/TitleBar.tsx). WebView
// zoom keeps pointer coordinates, canvas backing stores and CSS in sync.
const REFERENCE_WIDTH: f64 = 1145.0;
const REFERENCE_HEIGHT: f64 = 731.0;

fn dashboard_zoom(width: f64, height: f64, full_screen: bool) -> f64 {
    let fit = (width / REFERENCE_WIDTH).min(height / REFERENCE_HEIGHT);
    if full_screen && fit > 1.2 {
        // Some of the extra space makes everything a little bigger. The rest
        // shows more.
        return (1.2 + (fit - 1.2) * 0.25).min(1.4);
    }
    fit.clamp(1.0, 1.2)
}

fn fit_zoom(window: &tauri::WebviewWindow, width: f64, height: f64) {
    let full_screen =
        window.is_maximized().unwrap_or(false) || window.is_fullscreen().unwrap_or(false);
    let _ = window.set_zoom(dashboard_zoom(width, height, full_screen));
}

#[test]
fn dashboard_zoom_grows_a_little_when_maximized() {
    assert_eq!(dashboard_zoom(800.0, 600.0, false), 1.0);
    assert_eq!(dashboard_zoom(1025.0, 600.0, false), 1.0);
    assert!((dashboard_zoom(1394.0, 870.0, false) - 1.19).abs() < 0.01);
    assert_eq!(dashboard_zoom(1962.0, 1253.0, false), 1.2);
    // Maximized at 1080p, 1440p and 4K
    assert!((dashboard_zoom(1920.0, 1032.0, true) - 1.25).abs() < 0.01);
    assert!((dashboard_zoom(2560.0, 1392.0, true) - 1.38).abs() < 0.01);
    assert_eq!(dashboard_zoom(3840.0, 2112.0, true), 1.4);
    // A small screen has no room to grow.
    assert_eq!(dashboard_zoom(1280.0, 720.0, true), 1.0);
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            if let Ok(Some(monitor)) = window.current_monitor() {
                let area = monitor.work_area().size.to_logical::<f64>(monitor.scale_factor());
                let ratio = REFERENCE_WIDTH / REFERENCE_HEIGHT;
                let width = (area.width * 0.90)
                    .min(area.height * 0.90 * ratio)
                    .max(1025.0)
                    .min(area.width);
                let height = (width / ratio).min(area.height);
                let _ = window.set_size(tauri::LogicalSize::new(width, height));
                let _ = window.center();
                fit_zoom(&window, width, height);
            }
            let view = window.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::Resized(size) = event {
                    if size.width == 0 || size.height == 0 {
                        return;
                    }
                    if let Ok(scale) = view.scale_factor() {
                        let logical = size.to_logical::<f64>(scale);
                        fit_zoom(&view, logical.width, logical.height);
                    }
                }
            });
            let frontend_ready = Arc::new(AtomicBool::new(false));

            // load app data dir for the first time
            let app_data_dir = app.path().app_data_dir()?;
            APP_DATA_DIR.get_or_init(|| app_data_dir.clone());
            std::fs::create_dir_all(&app_data_dir)?;
            app.manage(bridge::spaces::Spaces::open(app_data_dir.join("spaces")));
            let db_path = vpic_db_path().unwrap();
            let vpic_unpacked = vpic_database_is_unpacked(&db_path);
            if vpic_unpacked {
                set_vpic_state(VpicState::Ready);
            }
            let xz_path = app
                .path()
                .resolve("data/vpic.sqlite.xz", tauri::path::BaseDirectory::Resource)
                .unwrap();

            spawn(async move {
                // Detect when the frontend is loaded
                let frontend_ready_listener = Arc::clone(&frontend_ready);
                window.listen("frontend-loaded", move |_| {
                    frontend_ready_listener.store(true, Ordering::SeqCst);
                });

                let window_arc = Arc::new(window);

                // These only react to requests from the frontend, so they
                // must be in place before the page loads: it asks for the
                // serial port list (and may auto-connect) the moment it is
                // ready, and a request sent before its listener exists is
                // lost.
                listen_decode_vin(&window_arc);
                listen_send_ports(&window_arc);
                listen_track_custom_pid(&window_arc);
                listen_send_pid_index(&window_arc);
                stats::listen_demand(&window_arc);
                bridge::maker::listen(&window_arc);
                listen_connect_elm(&window_arc);
                listen_mcp(&window_arc);
                bridge::ai::listen_ai(&window_arc);

                while !frontend_ready.load(Ordering::SeqCst) {
                    sleep(Duration::from_millis(100));
                }

                sleep(Duration::from_secs(1));

                if !vpic_unpacked {
                    load_vpic_database(&window_arc, &db_path, &xz_path);
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_delete_logs_on_exit,
            look_up_codes,
            show_in_folder,
            bridge::spaces::spaces_library,
            bridge::spaces::spaces_load,
            bridge::spaces::spaces_create,
            bridge::spaces::spaces_save,
            bridge::spaces::spaces_delete,
            bridge::spaces::spaces_restore,
            bridge::spaces::spaces_set_pinned,
            bridge::spaces::spaces_mark_opened,
            bridge::spaces::spaces_export_review,
            bridge::spaces::spaces_export,
            bridge::spaces::spaces_import,
            bridge::spaces::spaces_editing,
            bridge::spaces::spaces_erase,
            bridge::recordings::recording_start,
            bridge::recordings::recording_stop,
            bridge::recordings::recordings_list,
            bridge::recordings::recording_load,
            bridge::recordings::recording_rename,
            bridge::recordings::recording_set_markers,
            bridge::recordings::recording_delete,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event {
                bridge::recordings::on_exit();
                obdium::logs::on_exit();
            }
        });
}
