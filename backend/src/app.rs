use crate::bridge::events::{
    do_send_connection_status, listen_connect_elm, listen_decode_vin, listen_send_ports,
};
use crate::{
    vin::{vpic_db_path, APP_DATA_DIR},
    OBD,
};
use crate::stats::{
    critical_frequency_calls, custom_pid_calls, frequent_calls, high_frequency_calls,
    less_frequent_calls, once_calls, oxygen_sensors, set_engine_displacement, trip_calls,
};

use std::{
    fs::File,
    io::{copy, BufReader, BufWriter, Error},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::sleep,
    time::Duration,
};
use tauri::{async_runtime::spawn, Emitter, Listener, Manager, WebviewWindow};

use crate::bridge::{events::listen_track_custom_pid, mcp::listen_mcp, FrontendNotification};

use xz2::read::XzDecoder;

/// Loads the `vpic.sqlite` file by decoding the
/// `vpic.sqlite.xz` file.
///
/// This alternative was created to avoid having to break the bank
/// paying for Git LFS to store a single, static 1.3GB file.
///
/// The VPIC sqlite database is critical for receiving information from a VIN
/// in the VIN decoder.
fn try_load_vpic_database(
    window: &Arc<WebviewWindow>,
    db_path: PathBuf,
    xz_path: PathBuf,
) -> Result<(), Error> {
    const EXPECTED_VPIC_SQLITE_FILE_SIZE_BYTES: u64 = 1453146112;

    if let Ok(vpic_sqlite) = File::open(&db_path) {
        // vpic sqlite file exists. verify the size
        if let Ok(metadata) = vpic_sqlite.metadata() {
            if metadata.len() == EXPECTED_VPIC_SQLITE_FILE_SIZE_BYTES {
                println!("[LOAD_VPIC_DATABASE] `vpic.sqlite` already loaded.");
                return Ok(());
            }
        }
    }

    println!(
        "[LOAD_VPIC_DATABASE] Loading `vpic.sqlite` - decompressing data from `vpic.sqlite.xz"
    );
    let _ = window.emit("display-notification", FrontendNotification {
        title: "VIN Decoder Database",
        description: "Loading local VIN (VPIC) database (SQLite) for the first and only time - please wait before using the VIN decoder."
    });

    // io files
    let input = File::open(xz_path)?;
    let output = File::create(db_path)?;

    let reader = BufReader::new(input);
    let mut writer = BufWriter::new(output);

    let mut decompressor = XzDecoder::new(reader);
    if copy(&mut decompressor, &mut writer).is_ok() {
        println!("[LOAD_VPIC_DATABASE] Successfully decompressed and loaded `vpic.sqlite.xz` into `vpic.sqlite`");
        let _ = window.emit("display-notification", FrontendNotification {
            title: "VIN Decoder Database",
            description: "Successfully loaded local VIN (VPIC) database - you may now decode VINs as expected."
        });
    } else {
        let _ = window.emit("display-notification", FrontendNotification {
            title: "VIN Deocder Database",
            description: "Failed loading database for the first time - VIN decoding may not function properly. Try restarting the app or opening a issue on the GitHub (github.com/provrb/obdium/issues/."
        });
    }

    Ok(())
}

pub(crate) fn track_data(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    critical_frequency_calls(window, obd);
    high_frequency_calls(window, obd);
    frequent_calls(window, obd);
    less_frequent_calls(window, obd);
    oxygen_sensors(window, obd);
    once_calls(window, obd);
    custom_pid_calls(window, obd);
    trip_calls(window, obd);
}

pub(crate) fn connect_obd(window: &WebviewWindow, port: String, baud_rate: u32, protocol: u8) -> Option<OBD> {
    crate::record::new_connection(port.trim() == "DEMO MODE");

    // Try to connect obd
    let mut obd = OBD::new();

    match obd.connect(&port, baud_rate, protocol) {
        // The caller registers the connection and its listeners before publishing success.
        Ok(()) => Some(obd),
        Err(error) => {
            do_send_connection_status(
                window,
                &obd,
                format!("Failed to connect. Error: {error}"),
                false,
            );

            None
        }
    }
}

/// The databases are opened by paths like `./data/...`. A phone app has no
/// useful working directory and its resources are inside the APK, so copy
/// them into the app's own folder and work from there.
#[cfg(mobile)]
fn prepare_mobile_data(
    app: &tauri::AppHandle,
    app_data_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    use tauri_plugin_fs::FsExt;

    let data_dir = app_data_dir.join("data");
    std::fs::create_dir_all(&data_dir)?;
    for name in ["code-descriptions.sqlite", "model-pids.sqlite", "requests.json"] {
        let source = app
            .path()
            .resolve(format!("data/{name}"), tauri::path::BaseDirectory::Resource)?;
        // Copied again on every start, so an updated app brings new data.
        std::fs::write(data_dir.join(name), app.fs().read(source)?)?;
    }
    std::env::set_current_dir(app_data_dir)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            crate::record::list_drives,
            crate::record::drive_csv,
            crate::record::delete_drive,
        ])
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            let frontend_ready = Arc::new(AtomicBool::new(false));

            // load app data dir for the first time
            let app_data_dir = app.path().app_data_dir()?;
            APP_DATA_DIR.get_or_init(|| app_data_dir.clone());
            std::fs::create_dir_all(&app_data_dir)?;
            #[cfg(mobile)]
            prepare_mobile_data(app.handle(), &app_data_dir)?;

            crate::record::set_directory(app_data_dir.join("drives"));
            app.listen_any("update-card", |event| crate::record::record(event.payload()));

            let db_path = vpic_db_path().unwrap();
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
                window_arc.listen("set-engine-displacement", |event| {
                    if let Ok(litres) = serde_json::from_str::<f32>(event.payload()) {
                        set_engine_displacement(litres);
                    }
                });
                window_arc.listen("set-auto-record", |event| {
                    if let Ok(enabled) = serde_json::from_str(event.payload()) {
                        crate::record::set_enabled(enabled);
                    }
                });
                listen_decode_vin(&window_arc);
                listen_send_ports(&window_arc);
                listen_track_custom_pid(&window_arc);
                listen_connect_elm(&window_arc);
                listen_mcp(&window_arc);
                crate::bridge::ai::listen_ai(&window_arc);

                while !frontend_ready.load(Ordering::SeqCst) {
                    sleep(Duration::from_millis(100));
                }

                sleep(Duration::from_secs(1));

                // load vpic database. Not on phones: unpacked it takes
                // 1.4 GB, so VIN decoding is left to the desktop app.
                if cfg!(mobile) {
                    let _ = (db_path, xz_path);
                } else {
                    let _ = try_load_vpic_database(&window_arc, db_path, xz_path);
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
