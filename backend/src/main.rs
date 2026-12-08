// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod stats;

use bridge::events::{
    do_send_connection_status, listen_connect_elm, listen_decode_vin, listen_send_ports,
};
use obdium::{
    vin::{prepare_vpic_database, vpic_db_path, VpicPreparation, APP_DATA_DIR},
    OBD,
};
use stats::{
    critical_frequency_calls, custom_pid_calls, frequent_calls, high_frequency_calls,
    less_frequent_calls, once_calls, oxygen_sensors,
};

use std::{
    io::Error,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{
    async_runtime::{spawn, RuntimeHandle},
    Emitter, Listener, Manager, WebviewWindow,
};
use tokio::time::sleep;

use crate::bridge::{events::listen_track_custom_pid, FrontendNotification};

async fn run_on_blocking_executor<T, F>(runtime: RuntimeHandle, work: F) -> tauri::Result<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    runtime.spawn_blocking(work).await
}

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
    let result = prepare_vpic_database(&xz_path, &db_path);
    let description = match &result {
        Ok(VpicPreparation::AlreadyPresent) => return Ok(()),
        Ok(VpicPreparation::Installed) => "Local VIN database prepared successfully.",
        Err(_) => "Local VIN database preparation failed. Any invalid files were kept with an .invalid suffix; restart the app to retry.",
    };
    let _ = window.emit(
        "display-notification",
        FrontendNotification {
            title: "VIN Decoder Database",
            description,
        },
    );
    result.map(|_| ())
}

fn track_data(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    critical_frequency_calls(window, obd);
    high_frequency_calls(window, obd);
    frequent_calls(window, obd);
    less_frequent_calls(window, obd);
    oxygen_sensors(window, obd);
    once_calls(window, obd);
    custom_pid_calls(window, obd);
}

fn connect_obd(window: &WebviewWindow, port: String, baud_rate: u32, protocol: u8) -> Option<OBD> {
    // Try to connect obd
    let mut obd = OBD::new();

    match obd.connect(&port, baud_rate, protocol) {
        Ok(()) => {
            let band = obd.serial_port_baud_rate().unwrap_or_default();
            let port = obd.serial_port_name().unwrap_or_default();

            do_send_connection_status(
                window,
                &obd,
                format!("Connected to port {port} on {band} baud"),
                true,
            );

            Some(obd)
        }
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            let frontend_ready = Arc::new(AtomicBool::new(false));

            // load app data dir for the first time
            let app_data_dir = app.path().app_data_dir()?;
            APP_DATA_DIR.get_or_init(|| app_data_dir.clone());
            std::fs::create_dir_all(&app_data_dir)?;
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

                while !frontend_ready.load(Ordering::SeqCst) {
                    sleep(Duration::from_millis(100)).await;
                }

                listen_decode_vin(&window_arc);
                listen_send_ports(&window_arc);
                listen_track_custom_pid(&window_arc);
                listen_connect_elm(&window_arc);

                sleep(Duration::from_secs(1)).await;

                // load vpic database
                match run_on_blocking_executor(tauri::async_runtime::handle(), move || {
                    try_load_vpic_database(&window_arc, db_path, xz_path)
                })
                .await
                {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => eprintln!("[LOAD_VPIC_DATABASE] {error}"),
                    Err(error) => {
                        eprintln!("[LOAD_VPIC_DATABASE] blocking worker failed: {error}")
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::{run_on_blocking_executor, RuntimeHandle};
    use std::{sync::mpsc, thread, time::Duration};
    use tokio::{runtime::Builder, sync::oneshot};

    #[test]
    fn blocking_vpic_work_does_not_block_single_thread_async_executor() {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime should build");
        let runtime_handle = RuntimeHandle::Tokio(runtime.handle().clone());
        let (started_tx, started_rx) = oneshot::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (observer_tx, observer_rx) = mpsc::channel();

        let watchdog_release = release_tx.clone();
        let watchdog = thread::spawn(move || {
            let observer_ran_while_work_was_blocked =
                observer_rx.recv_timeout(Duration::from_secs(5)).is_ok();
            let _ = watchdog_release.send(());
            !observer_ran_while_work_was_blocked
        });

        let result = runtime.block_on(async move {
            let worker = tokio::spawn(async move {
                run_on_blocking_executor(runtime_handle, move || {
                    let _ = started_tx.send(());
                    let _ = release_rx.recv();
                })
                .await
            });

            started_rx
                .await
                .expect("blocking work should start on its executor");

            let observer = tokio::spawn(async move {
                observer_tx
                    .send(())
                    .expect("watchdog should still be waiting");
            });
            observer
                .await
                .expect("async executor should run the observer");

            worker
                .await
                .expect("blocking work should finish without panicking")
        });

        assert!(
            !watchdog.join().expect("watchdog should finish"),
            "blocking work prevented the async executor from progressing"
        );
        assert!(result.is_ok(), "blocking task should join successfully");
    }
}
