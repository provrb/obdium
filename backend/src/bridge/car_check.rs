//! Car check: reads the short list in `obdium::car_check` for the window. The
//! codes, readiness and test results on that page come the way their own
//! pages get them.

use obdium::car_check::{self, CarCheck};
use obdium::polling::PausePolling;
use obdium::OBD;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Listener, WebviewWindow};

use super::{for_connection, maker};

/// Goes up to end the one running.
static CHECK: AtomicU32 = AtomicU32::new(0);

#[derive(Deserialize)]
struct Start {
    /// The window's number for this check, sent back with everything
    run: u32,
    /// Whether the maker readings in use are this car's: they can still be
    /// the last one's until the VIN is read.
    maker: bool,
}

#[derive(Serialize, Clone)]
struct Progress {
    run: u32,
    done: usize,
    total: usize,
}

#[derive(Serialize, Clone)]
struct Ended {
    run: u32,
    /// None when the car didn't answer
    check: Option<CarCheck>,
}

pub fn listen(window: &Arc<WebviewWindow>, obd: &Arc<Mutex<OBD>>) {
    for_connection(window.listen("stop-car-check", move |_| {
        CHECK.fetch_add(1, Ordering::SeqCst);
    }));

    let client = Arc::clone(window);
    let connection = Arc::clone(obd);
    for_connection(window.listen("car-check", move |event| {
        let Ok(Start { run, maker }) = serde_json::from_str(event.payload()) else { return };
        let this = CHECK.fetch_add(1, Ordering::SeqCst) + 1;
        let window = Arc::clone(&client);
        let obd = Arc::clone(&connection);
        std::thread::spawn(move || {
            let check = check(&obd, maker, this, |done, total| {
                let _ = window.emit("car-check-progress", Progress { run, done, total });
            });
            let _ = window.emit("car-check-result", Ended { run, check });
        });
    }));
}

fn check(obd: &Mutex<OBD>, maker: bool, this: u32, progress: impl FnMut(usize, usize)) -> Option<CarCheck> {
    let _pause = PausePolling::new();
    let lock = || obd.lock().unwrap_or_else(|p| p.into_inner());
    if !lock().vehicle_responding() {
        return None;
    }
    // The demo recording only has standard readings.
    let maker = maker && !lock().is_replaying();
    let car = maker.then(|| maker::current().0).flatten();
    let answered = if maker { maker::answered().0 } else { Arc::new(HashSet::new()) };
    let found = car_check::run(
        car.as_deref(),
        &answered,
        |ask| {
            let mut obd = lock();
            if CHECK.load(Ordering::SeqCst) != this || !obd.is_connected() {
                return false;
            }
            ask(&mut obd);
            true
        },
        progress,
    );
    // The adapter went away: the codes on the page still count.
    Some(found)
}
