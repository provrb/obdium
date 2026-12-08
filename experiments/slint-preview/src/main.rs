mod diagnostic_view;
mod ports;

use obdium::adapter_connection::NativeReadError;
use obdium::adapter_discovery::SerialPortInventory;
use obdium::diagnostic_worker::{DiagnosticRequest, DiagnosticResult, DiagnosticWorker};
use obdium::dtc_transaction::DtcService;
use obdium::live_data::LivePid;
use obdium::preview_services::{session, worker};
use obdium::OBD;
use ports::{format_names, format_target, prepare_target, PortScan, ScanPoll};
use session::{Permit, PreviewSession};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{TryRecvError, TrySendError};
use std::time::{Duration, Instant};
use worker::{Completion, DemoWorker};

slint::include_modules!();

fn core_status(core: &OBD) -> &'static str {
    if core.is_connected() {
        "Core: unexpected connected state"
    } else {
        "Core: initialized, disconnected"
    }
}

fn render_session(ui: &PreviewWindow, state: &PreviewSession) {
    ui.set_demo_active(state.is_active());
    if !state.is_active() {
        ui.set_sensor_index(-1);
        ui.set_sensor_detail("".into());
        ui.set_dtc_detail("".into());
    }
    ui.set_sample_available(state.can_request());
    ui.set_rpm_text(state.rpm_text().into());
    let identity = state
        .observed_rpm_sequence()
        .map_or_else(String::new, |sequence| {
            format!("Synthetic sample #{sequence}")
        });
    ui.set_sample_identity(identity.into());
    let preview = if state.is_active() {
        diagnostic_view::synthetic_diagnostic_preview()
    } else {
        String::new()
    };
    ui.set_diagnostic_preview(preview.into());
}

// Refresh even if a rejected reply changed the visible request state.
fn accept_completion(state: &mut PreviewSession, reply: Completion, now: Instant) -> bool {
    let previous = state.rpm_text();
    let expired = state.expire(now);
    let accepted = state.complete(reply.ticket, reply.sample, now);
    expired || accepted || state.rpm_text() != previous
}

#[derive(Debug, PartialEq, Eq)]
enum WorkerEvent {
    Unchanged,
    Changed,
    Disconnected,
}

fn handle_worker_event(
    state: &mut PreviewSession,
    result: Result<Completion, TryRecvError>,
    now: Instant,
) -> WorkerEvent {
    match result {
        Ok(reply) => {
            if accept_completion(state, reply, now) {
                WorkerEvent::Changed
            } else {
                WorkerEvent::Unchanged
            }
        }
        Err(TryRecvError::Empty) => WorkerEvent::Unchanged,
        Err(TryRecvError::Disconnected) => {
            state.stop();
            WorkerEvent::Disconnected
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Dispatch {
    Submitted,
    NotReady,
    Busy,
    Disconnected,
    RequestFailed,
}

fn dispatch_sample(
    state: &mut PreviewSession,
    now: Instant,
    submit: impl FnOnce(Permit) -> Result<(), TrySendError<Permit>>,
) -> Dispatch {
    if !state.can_request() {
        return Dispatch::NotReady;
    }
    let Some(permit) = state.request(now).and_then(|ticket| state.permit(ticket)) else {
        state.stop();
        return Dispatch::RequestFailed;
    };
    let ticket = permit.ticket();
    match submit(permit) {
        Ok(()) => Dispatch::Submitted,
        Err(TrySendError::Full(_)) => {
            state.cancel(ticket);
            Dispatch::Busy
        }
        Err(TrySendError::Disconnected(_)) => {
            state.stop();
            Dispatch::Disconnected
        }
    }
}

fn dispatch_feedback(dispatch: &Dispatch) -> Option<&'static str> {
    match dispatch {
        Dispatch::Submitted => Some("Sample requested"),
        Dispatch::NotReady => None,
        Dispatch::Busy => Some("Demo worker busy; request again"),
        Dispatch::Disconnected => Some("Demo worker unavailable"),
        Dispatch::RequestFailed => Some("Could not start sample request"),
    }
}

fn stopped_demo_feedback(worker_available: bool) -> &'static str {
    if worker_available {
        "Demo stopped"
    } else {
        "Demo worker unavailable"
    }
}

fn request_demo_sample(
    ui: &PreviewWindow,
    state: &mut PreviewSession,
    worker_slot: &mut Option<DemoWorker>,
) {
    let Some(worker) = worker_slot.as_ref() else {
        state.stop();
        ui.set_demo_available(false);
        ui.set_demo_status("Demo worker unavailable".into());
        return;
    };
    let dispatch = dispatch_sample(state, Instant::now(), |permit| worker.submit(permit));
    if dispatch == Dispatch::Disconnected {
        worker_slot.take();
        ui.set_demo_available(false);
    }
    if let Some(feedback) = dispatch_feedback(&dispatch) {
        ui.set_demo_status(feedback.into());
    }
}

#[derive(Clone, Copy, Debug)]
enum SmokePhase {
    WorkerProbe(u64),
    WorkerLive(u64),
    WorkerDtcs(u64),
    WorkerShutdown,
    Startup,
    FirstSample,
    RepeatSample,
    Stopped(Instant),
    RestartSample,
    AwaitStale,
}

#[derive(Clone, Copy)]
struct SmokeFailureContext {
    phase: SmokePhase,
    started: Instant,
    phase_started: Instant,
}
const SMOKE_DEADLINE: Duration = Duration::from_secs(25);

fn smoke_idle(ui: &PreviewWindow) -> bool {
    !ui.get_demo_active()
        && !ui.get_sample_available()
        && ui.get_rpm_text().as_str() == "Unavailable"
        && ui.get_sample_identity().is_empty()
        && ui.get_diagnostic_preview().is_empty()
        && ui.get_sensor_index() == -1
        && ui.get_sensor_detail().is_empty()
        && ui.get_dtc_detail().is_empty()
}

fn smoke_pending(ui: &PreviewWindow) -> bool {
    ui.get_demo_active()
        && !ui.get_sample_available()
        && ui.get_rpm_text().as_str() == "Waiting for sample"
        && ui.get_sample_identity().is_empty()
}

fn smoke_sample(ui: &PreviewWindow, sequence: u64) -> bool {
    ui.get_demo_active()
        && ui.get_sample_available()
        && ui.get_rpm_text().as_str() == "1726 rpm (synthetic)"
        && ui.get_sample_identity().as_str() == format!("Synthetic sample #{sequence}").as_str()
        && ui.get_diagnostic_preview().contains("CAN 7E8: 0 km/h")
        && ui
            .get_diagnostic_preview()
            .contains("CAN 7E8: Load=no, Coolant=no, RPM=yes, Speed=yes")
        && ui
            .get_diagnostic_preview()
            .contains("CAN 7E9: Load=no, Coolant=no, RPM=no, Speed=yes")
}

fn smoke_stale(ui: &PreviewWindow) -> bool {
    ui.get_demo_active()
        && ui.get_sample_available()
        && ui.get_rpm_text().as_str() == "Stale sample — request again"
        && ui.get_sample_identity().is_empty()
}

fn report_smoke_failure(
    reason: &str,
    phase: SmokePhase,
    started: Instant,
    phase_started: Instant,
    now: Instant,
    ui: Option<&PreviewWindow>,
) {
    let elapsed_ms = now.saturating_duration_since(started).as_millis();
    let phase_elapsed_ms = now.saturating_duration_since(phase_started).as_millis();
    let Some(ui) = ui else {
        eprintln!(
            "Native window smoke failed: reason={reason}; phase={phase:?}; elapsed_ms={elapsed_ms}; phase_elapsed_ms={phase_elapsed_ms}; window=unavailable"
        );
        return;
    };

    eprintln!(
        "Native window smoke failed: reason={reason}; phase={phase:?}; elapsed_ms={elapsed_ms}; phase_elapsed_ms={phase_elapsed_ms}; visible={}; demo_available={}; core_status={:?}; demo_active={}; sample_available={}; rpm={:?}; demo_status={:?}",
        ui.window().is_visible(),
        ui.get_demo_available(),
        ui.get_core_status().as_str(),
        ui.get_demo_active(),
        ui.get_sample_available(),
        ui.get_rpm_text().as_str(),
        ui.get_demo_status().as_str(),
    );
}

fn quit_smoke_event_loop(passed: &Cell<bool>) {
    if let Err(error) = slint::quit_event_loop() {
        passed.set(false);
        eprintln!("Window smoke shutdown failed: {error}");
    }
}

// Exercise the actual generated callbacks and worker using the real event loop.
// No physical connection, port enumeration or keyboard/mouse input.
fn smoke_diagnostic_details(ui: &PreviewWindow) -> bool {
    ui.invoke_inspect_sensor(0);
    let rpm_ok = ui.get_sensor_index() == 0
        && ui.get_sensor_detail().as_str()
            == "SYNTHETIC recorded RPM support: CAN 7E8=yes, CAN 7E9=no";
    ui.invoke_inspect_sensor(-1);
    let invalid_sensor_clears = ui.get_sensor_index() == -1 && ui.get_sensor_detail().is_empty();
    ui.invoke_inspect_sensor(1);
    let speed_ok = ui.get_sensor_index() == 1
        && ui.get_sensor_detail().as_str()
            == "SYNTHETIC recorded Speed support: CAN 7E8=yes, CAN 7E9=yes";

    ui.invoke_inspect_dtc(0);
    let confirmed = ui.get_dtc_detail();
    let confirmed_ok = confirmed.contains("Confirmed DTCs")
        && confirmed.contains("CAN 7E8: P143C")
        && confirmed.contains("CAN 7E9: no reply");
    ui.invoke_inspect_dtc(1);
    let pending = ui.get_dtc_detail();
    let pending_ok = pending.contains("Pending DTCs")
        && pending.contains("CAN 7E8: Zero codes reported")
        && pending.contains("CAN 7E9: P143C");
    ui.invoke_inspect_dtc(-1);
    let invalid_dtc_clears = ui.get_dtc_detail().is_empty();
    ui.invoke_inspect_dtc(2);
    let permanent = ui.get_dtc_detail();
    let permanent_ok = permanent.contains("Permanent DTCs")
        && permanent.contains("CAN 7E9: Zero codes reported")
        && permanent.contains("CAN 7E8: no reply");

    rpm_ok
        && invalid_sensor_clears
        && speed_ok
        && confirmed_ok
        && pending_ok
        && invalid_dtc_clears
        && permanent_ok
}

fn native_worker_smoke_step(
    phase: SmokePhase,
    native: &RefCell<DiagnosticWorker>,
    ui: &PreviewWindow,
) -> Result<Option<SmokePhase>, String> {
    if !smoke_idle(ui) {
        return Err("diagnostic worker changed the disconnected demo UI".to_owned());
    }

    match phase {
        SmokePhase::WorkerProbe(sequence) => {
            let result = { native.borrow_mut().poll() };
            let completion = match result {
                Ok(None) => return Ok(Some(phase)),
                Ok(Some(completion)) => completion,
                Err(error) => return Err(format!("offline capability probe failed: {error:?}")),
            };
            if completion.sequence != sequence
                || !matches!(
                    completion.result,
                    DiagnosticResult::Probe(Err(NativeReadError::Disconnected))
                )
            {
                return Err("offline capability probe did not report Disconnected".to_owned());
            }
            let submitted = {
                native
                    .borrow_mut()
                    .submit(DiagnosticRequest::ReadLive(LivePid::EngineSpeed))
            };
            let sequence =
                submitted.map_err(|error| format!("offline RPM request failed: {error:?}"))?;
            Ok(Some(SmokePhase::WorkerLive(sequence)))
        }
        SmokePhase::WorkerLive(sequence) => {
            let result = { native.borrow_mut().poll() };
            let completion = match result {
                Ok(None) => return Ok(Some(phase)),
                Ok(Some(completion)) => completion,
                Err(error) => return Err(format!("offline RPM request failed: {error:?}")),
            };
            if completion.sequence != sequence
                || !matches!(
                    completion.result,
                    DiagnosticResult::Live(Err(NativeReadError::Disconnected))
                )
            {
                return Err("offline RPM request did not report Disconnected".to_owned());
            }
            let submitted = {
                native
                    .borrow_mut()
                    .submit(DiagnosticRequest::ReadDtcs(DtcService::Confirmed))
            };
            let sequence = submitted
                .map_err(|error| format!("offline confirmed DTC request failed: {error:?}"))?;
            Ok(Some(SmokePhase::WorkerDtcs(sequence)))
        }
        SmokePhase::WorkerDtcs(sequence) => {
            let result = { native.borrow_mut().poll() };
            let completion = match result {
                Ok(None) => return Ok(Some(phase)),
                Ok(Some(completion)) => completion,
                Err(error) => {
                    return Err(format!("offline confirmed DTC request failed: {error:?}"))
                }
            };
            if completion.sequence != sequence
                || !matches!(
                    completion.result,
                    DiagnosticResult::Dtcs(Err(NativeReadError::Disconnected))
                )
            {
                return Err("offline confirmed DTC request did not report Disconnected".to_owned());
            }
            native.borrow_mut().begin_shutdown();
            Ok(Some(SmokePhase::WorkerShutdown))
        }
        SmokePhase::WorkerShutdown => {
            let result = { native.borrow_mut().poll_shutdown() };
            match result {
                Ok(false) => Ok(Some(phase)),
                Ok(true) => Ok(Some(SmokePhase::Startup)),
                Err(error) => Err(format!("diagnostic worker shutdown failed: {error}")),
            }
        }
        _ => Ok(None),
    }
}

fn fail_window_smoke(
    reason: &str,
    context: SmokeFailureContext,
    now: Instant,
    ui: Option<&PreviewWindow>,
    native: &RefCell<DiagnosticWorker>,
    passed: &Cell<bool>,
) {
    passed.set(false);
    native.borrow_mut().begin_shutdown();
    report_smoke_failure(
        reason,
        context.phase,
        context.started,
        context.phase_started,
        now,
        ui,
    );
    quit_smoke_event_loop(passed);
}

// Exercise disconnected native requests and synthetic UI callbacks using the event loop.
// No connection request, host port discovery or vehicle command is made.
fn start_window_smoke(
    ui: &PreviewWindow,
    timer: &Timer,
    passed: Rc<Cell<bool>>,
) -> std::io::Result<()> {
    let started = Instant::now();
    let mut native_worker = DiagnosticWorker::spawn()?;
    let sequence = native_worker
        .submit(DiagnosticRequest::Probe)
        .map_err(|error| {
            std::io::Error::other(format!(
                "offline capability probe submission failed: {error:?}"
            ))
        })?;
    let native = RefCell::new(native_worker);
    let weak = ui.as_weak();
    let deadline = started + SMOKE_DEADLINE;
    let phase = Cell::new(SmokePhase::WorkerProbe(sequence));
    let phase_started = Cell::new(started);

    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let now = Instant::now();
        let current = phase.get();
        let Some(ui) = weak.upgrade() else {
            fail_window_smoke(
                "window handle was dropped",
                SmokeFailureContext {
                    phase: current,
                    started,
                    phase_started: phase_started.get(),
                },
                now,
                None,
                &native,
                &passed,
            );
            return;
        };
        if now >= deadline {
            fail_window_smoke(
                "overall deadline expired",
                SmokeFailureContext {
                    phase: current,
                    started,
                    phase_started: phase_started.get(),
                },
                now,
                Some(&ui),
                &native,
                &passed,
            );
            return;
        }
        if !ui.get_demo_available()
            || ui.get_core_status().as_str() != "Core: initialized, disconnected"
        {
            fail_window_smoke(
                "core or synthetic demo worker unavailable",
                SmokeFailureContext {
                    phase: current,
                    started,
                    phase_started: phase_started.get(),
                },
                now,
                Some(&ui),
                &native,
                &passed,
            );
            return;
        }

        let mut next = current;
        match current {
            SmokePhase::WorkerProbe(_)
            | SmokePhase::WorkerLive(_)
            | SmokePhase::WorkerDtcs(_)
            | SmokePhase::WorkerShutdown => match native_worker_smoke_step(current, &native, &ui) {
                Ok(Some(next_phase)) => next = next_phase,
                Ok(None) => {
                    fail_window_smoke(
                        "invalid diagnostic worker smoke phase",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
                Err(reason) => {
                    fail_window_smoke(
                        &reason,
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
            },
            SmokePhase::Startup if !ui.window().is_visible() => {}
            SmokePhase::Startup if smoke_idle(&ui) => {
                ui.invoke_toggle_demo();
                if smoke_pending(&ui) {
                    next = SmokePhase::FirstSample;
                } else {
                    fail_window_smoke(
                        "synthetic demo did not start with a pending sample",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
            }
            SmokePhase::FirstSample if !ui.window().is_visible() || smoke_pending(&ui) => {}
            SmokePhase::FirstSample if smoke_sample(&ui, 1) => {
                if !smoke_diagnostic_details(&ui) {
                    fail_window_smoke(
                        "synthetic sensor or DTC details did not match the fixture",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
                ui.invoke_request_sample();
                if smoke_pending(&ui) {
                    next = SmokePhase::RepeatSample;
                } else {
                    fail_window_smoke(
                        "repeat synthetic sample did not become pending",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
            }
            SmokePhase::RepeatSample if !ui.window().is_visible() || smoke_pending(&ui) => {}
            SmokePhase::RepeatSample if smoke_sample(&ui, 2) => {
                ui.invoke_request_sample();
                if !smoke_pending(&ui) {
                    fail_window_smoke(
                        "third synthetic request did not become pending before cancellation",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
                ui.invoke_toggle_demo();
                if !smoke_idle(&ui) {
                    fail_window_smoke(
                        "cancelling the third synthetic request did not clear the session",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
                ui.invoke_inspect_sensor(0);
                ui.invoke_inspect_dtc(0);
                if ui.get_sensor_detail().is_empty()
                    && ui.get_dtc_detail().is_empty()
                    && ui.get_sensor_index() == -1
                {
                    next = SmokePhase::Stopped(now);
                } else {
                    fail_window_smoke(
                        "stopping the synthetic session retained diagnostic details",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                    return;
                }
            }
            SmokePhase::Stopped(stopped)
                if ui.window().is_visible()
                    && smoke_idle(&ui)
                    && ui.get_demo_status().as_str() == "Demo stopped" =>
            {
                if now
                    .checked_duration_since(stopped)
                    .is_some_and(|age| age >= Duration::from_millis(250))
                {
                    ui.invoke_toggle_demo();
                    if smoke_pending(&ui) {
                        next = SmokePhase::RestartSample;
                    } else {
                        fail_window_smoke(
                            "synthetic demo restart did not become pending",
                            SmokeFailureContext {
                                phase: current,
                                started,
                                phase_started: phase_started.get(),
                            },
                            now,
                            Some(&ui),
                            &native,
                            &passed,
                        );
                        return;
                    }
                }
            }
            SmokePhase::RestartSample if !ui.window().is_visible() || smoke_pending(&ui) => {}
            SmokePhase::RestartSample if smoke_sample(&ui, 1) => {
                next = SmokePhase::AwaitStale;
            }
            SmokePhase::AwaitStale if !ui.window().is_visible() || smoke_sample(&ui, 1) => {}
            SmokePhase::AwaitStale if smoke_stale(&ui) => {
                ui.invoke_toggle_demo();
                if smoke_idle(&ui) && ui.get_demo_status().as_str() == "Demo stopped" {
                    passed.set(true);
                    quit_smoke_event_loop(&passed);
                } else {
                    fail_window_smoke(
                        "stale sample shutdown postcondition failed",
                        SmokeFailureContext {
                            phase: current,
                            started,
                            phase_started: phase_started.get(),
                        },
                        now,
                        Some(&ui),
                        &native,
                        &passed,
                    );
                }
                return;
            }
            _ => {}
        }

        if std::mem::discriminant(&current) != std::mem::discriminant(&next) {
            phase_started.set(now);
        }
        phase.set(next);
    });
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--smoke-test");
    let ui = PreviewWindow::new()?;
    let core = OBD::new();
    ui.set_core_status(core_status(&core).into());
    let state = Rc::new(RefCell::new(PreviewSession::default()));
    let (worker, thread) = DemoWorker::spawn()?;
    // Explicitly close both channels after the event loop, even if the UI
    // retains callback closures until component destruction.
    let worker = Rc::new(RefCell::new(Some(worker)));
    ui.set_demo_available(true);
    let choices = diagnostic_view::synthetic_sensor_choices();
    let mut names = vec![SharedString::from("Select a recorded sensor")];
    names.extend(
        choices
            .iter()
            .map(|choice| SharedString::from(choice.label)),
    );
    ui.set_sensor_names(ModelRc::new(VecModel::from(names)));
    let weak = ui.as_weak();
    ui.on_inspect_sensor(move |index| {
        if let Some(ui) = weak.upgrade() {
            let detail = diagnostic_view::sensor_detail(&choices, ui.get_demo_active(), index);
            ui.set_sensor_index(if detail.is_empty() { -1 } else { index });
            ui.set_sensor_detail(detail.into());
        }
    });
    let weak = ui.as_weak();
    ui.on_inspect_dtc(move |index| {
        if let Some(ui) = weak.upgrade() {
            let detail = diagnostic_view::synthetic_dtc_detail(ui.get_demo_active(), index);
            ui.set_dtc_detail(detail.into());
        }
    });
    render_session(&ui, &state.borrow());

    let port_scan = Rc::new(RefCell::new(None::<PortScan>));
    let port_inventory = Rc::new(RefCell::new(None::<SerialPortInventory>));
    // Automated window smoke must not access host hardware discovery.
    ui.set_port_scan_available(!smoke);
    let weak = ui.as_weak();
    let callback_scan = Rc::clone(&port_scan);
    let callback_inventory = Rc::clone(&port_inventory);
    ui.on_scan_ports(move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut pending = callback_scan.borrow_mut();
        if smoke || pending.is_some() {
            return;
        }
        // Revoke the old snapshot before a refresh, even if spawning fails.
        callback_inventory.borrow_mut().take();
        ui.set_port_index(-1);
        ui.set_port_names(ModelRc::new(VecModel::<SharedString>::default()));
        ui.set_selection_available(false);
        ui.set_selection_status("No connection target selected".into());
        match PortScan::start() {
            Ok(scan) => {
                *pending = Some(scan);
                ui.set_port_scan_available(false);
                ui.set_port_status("Enumerating serial ports…".into());
            }
            Err(_) => {
                ui.set_port_status("Could not start port discovery".into());
            }
        }
    });

    let weak = ui.as_weak();
    let callback_inventory = Rc::clone(&port_inventory);
    ui.on_prepare_connection(move |port, baud, protocol| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        if smoke {
            return;
        }
        let inventory = callback_inventory.borrow();
        let target = inventory
            .as_ref()
            .and_then(|inventory| prepare_target(inventory, port, baud, protocol));
        match target {
            Some(target) => ui.set_selection_status(format_target(&target).into()),
            None => ui.set_selection_status("Invalid or unavailable selection".into()),
        }
    });

    let weak = ui.as_weak();
    let callback_state = Rc::clone(&state);
    let callback_worker = Rc::clone(&worker);
    ui.on_toggle_demo(move || {
        if let Some(ui) = weak.upgrade() {
            let mut state = callback_state.borrow_mut();
            let mut worker_slot = callback_worker.borrow_mut();
            if state.is_active() {
                state.stop();
                ui.set_demo_status(stopped_demo_feedback(worker_slot.is_some()).into());
            } else if worker_slot.is_some() {
                if state.start() {
                    request_demo_sample(&ui, &mut state, &mut worker_slot);
                } else {
                    ui.set_demo_status("Could not start demo session".into());
                }
            }
            render_session(&ui, &state);
        }
    });

    let weak = ui.as_weak();
    let callback_state = Rc::clone(&state);
    let callback_worker = Rc::clone(&worker);
    ui.on_request_sample(move || {
        if let Some(ui) = weak.upgrade() {
            let mut state = callback_state.borrow_mut();
            request_demo_sample(&ui, &mut state, &mut callback_worker.borrow_mut());
            render_session(&ui, &state);
        }
    });

    let timer = Timer::default();
    let weak = ui.as_weak();
    let timer_state = Rc::clone(&state);
    let timer_worker = Rc::clone(&worker);
    let timer_scan = Rc::clone(&port_scan);
    let timer_inventory = Rc::clone(&port_inventory);
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        {
            let mut pending = timer_scan.borrow_mut();
            if let Some(scan) = pending.as_ref() {
                if let ScanPoll::Finished(result) = scan.poll() {
                    pending.take();
                    match result {
                        Ok(inventory) => {
                            let names: Vec<SharedString> = inventory
                                .names()
                                .iter()
                                .map(|name| SharedString::from(name.as_str()))
                                .collect();
                            ui.set_selection_available(!names.is_empty() && !smoke);
                            ui.set_port_names(ModelRc::new(VecModel::from(names)));
                            ui.set_port_index(-1);
                            ui.set_port_status(format_names(inventory.names()).into());
                            *timer_inventory.borrow_mut() = Some(inventory);
                        }
                        Err(message) => ui.set_port_status(message.into()),
                    }
                    ui.set_port_scan_available(!smoke);
                }
            }
        }
        let mut state = timer_state.borrow_mut();
        let mut changed = state.expire(Instant::now());
        let mut worker_slot = timer_worker.borrow_mut();
        if let Some(worker) = worker_slot.as_ref() {
            let result = worker.receive();
            match handle_worker_event(&mut state, result, Instant::now()) {
                WorkerEvent::Unchanged => {}
                WorkerEvent::Changed => changed = true,
                WorkerEvent::Disconnected => {
                    worker_slot.take();
                    ui.set_demo_available(false);
                    ui.set_demo_status("Demo worker unavailable".into());
                    changed = true;
                }
            }
        }
        if changed {
            if worker_slot.is_some() {
                ui.set_demo_status("".into());
            }
            render_session(&ui, &state);
        }
    });

    let smoke_timer = Timer::default();
    let smoke_passed = Rc::new(Cell::new(false));
    if smoke {
        start_window_smoke(&ui, &smoke_timer, Rc::clone(&smoke_passed))?;
    }
    let result = ui.run();
    smoke_timer.stop();
    timer.stop();
    port_scan.borrow_mut().take();
    state.borrow_mut().stop();
    drop(worker.borrow_mut().take());
    thread
        .join()
        .map_err(|_| std::io::Error::other("synthetic demo worker panicked"))?;
    result?;
    if smoke {
        if !smoke_passed.get() {
            return Err(std::io::Error::other("Native window smoke check failed").into());
        }
        println!(
            "Native window smoke passed: offline diagnostic worker, startup, repeat, cancellation, restart, staleness and shutdown"
        );
    }
    Ok(())
}

#[cfg(test)]
mod core_boundary_tests {
    use super::*;
    use crate::session::Observation;
    use obdium::scalar::{Scalar, Unit};

    #[test]
    fn demo_feedback_does_not_claim_connection_or_sample_success() {
        assert_eq!(
            dispatch_feedback(&Dispatch::Submitted),
            Some("Sample requested")
        );
        assert_eq!(dispatch_feedback(&Dispatch::NotReady), None);
        assert_eq!(
            dispatch_feedback(&Dispatch::Busy),
            Some("Demo worker busy; request again")
        );
        assert_eq!(
            dispatch_feedback(&Dispatch::Disconnected),
            Some("Demo worker unavailable")
        );
        assert_eq!(
            dispatch_feedback(&Dispatch::RequestFailed),
            Some("Could not start sample request")
        );
        assert_eq!(stopped_demo_feedback(true), "Demo stopped");
        let unavailable = stopped_demo_feedback(false);
        assert_eq!(unavailable, "Demo worker unavailable");
    }

    #[test]
    fn linked_core_constructor_stays_disconnected() {
        let core = OBD::new();
        assert_eq!(core_status(&core), "Core: initialized, disconnected");
        assert_eq!(core.serial_port_name(), None);
    }

    #[test]
    fn sample_boundary_distinguishes_zero_and_invalid_values() {
        let zero = Scalar::new(0.0, Unit::RPM, None);
        assert_eq!(Observation::from_scalar(&zero).text(), "0 rpm (synthetic)");
        assert_eq!(
            Observation::from_scalar(&Scalar::no_data()),
            Observation::NoData
        );
        for sample in [
            Scalar::new(10.0, Unit::Volts, None),
            Scalar::new(f32::NAN, Unit::RPM, None),
            Scalar::new(f32::INFINITY, Unit::RPM, None),
            Scalar::new(-1.0, Unit::RPM, None),
        ] {
            assert_eq!(Observation::from_scalar(&sample), Observation::Invalid);
        }
    }

    #[test]
    fn rejected_clock_order_refreshes_pending_state_but_stale_reply_does_not() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert!(state.start());
        let old = state.request(now).expect("old ticket");
        assert!(state.cancel(old));
        let started = now + Duration::from_secs(1);
        let ticket = state.request(started).expect("current ticket");
        assert_eq!(state.rpm_text(), "Waiting for sample");
        assert!(!accept_completion(
            &mut state,
            Completion {
                ticket: old,
                sample: Observation::Rpm(100.0),
            },
            started
        ));
        assert_eq!(state.rpm_text(), "Waiting for sample");
        assert!(accept_completion(
            &mut state,
            Completion {
                ticket,
                sample: Observation::Rpm(100.0),
            },
            now
        ));
        assert_eq!(state.rpm_text(), "Invalid request clock");
    }

    #[test]
    fn worker_disconnection_is_visible_even_when_demo_is_inactive() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert_eq!(
            handle_worker_event(&mut state, Err(TryRecvError::Empty), now),
            WorkerEvent::Unchanged
        );
        assert_eq!(
            handle_worker_event(&mut state, Err(TryRecvError::Disconnected), now),
            WorkerEvent::Disconnected
        );
        assert!(!state.is_active());
        assert_eq!(state.rpm_text(), "Unavailable");
    }

    #[test]
    fn worker_disconnection_revokes_pending_request_and_rejects_late_sample() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert!(state.start());
        let ticket = state.request(now).expect("ticket");
        let permit = state.permit(ticket).expect("permit");
        assert_eq!(
            handle_worker_event(&mut state, Err(TryRecvError::Empty), now),
            WorkerEvent::Unchanged
        );
        assert!(permit.is_live(now));
        assert_eq!(
            handle_worker_event(&mut state, Err(TryRecvError::Disconnected), now),
            WorkerEvent::Disconnected
        );
        assert!(!permit.is_live(now));
        assert!(!state.is_active());
        assert_eq!(state.rpm_text(), "Unavailable");
        assert_eq!(
            handle_worker_event(
                &mut state,
                Ok(Completion {
                    ticket,
                    sample: Observation::Rpm(1726.0),
                }),
                now
            ),
            WorkerEvent::Unchanged
        );
    }

    #[test]
    fn manual_dispatch_is_single_flight_and_clears_previous_sample() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert_eq!(
            dispatch_sample(&mut state, now, |_| panic!("inactive session")),
            Dispatch::NotReady
        );
        assert!(state.start());
        let mut first = None;
        assert_eq!(
            dispatch_sample(&mut state, now, |permit| {
                first = Some(permit);
                Ok(())
            }),
            Dispatch::Submitted
        );
        let first = first.expect("first permit");
        assert!(!state.can_request());
        assert_eq!(
            dispatch_sample(&mut state, now, |_| panic!("duplicate request")),
            Dispatch::NotReady
        );
        assert!(state.complete(first.ticket(), Observation::Rpm(1726.0), now));
        assert!(state.can_request());
        assert_eq!(state.rpm_text(), "1726 rpm (synthetic)");
        assert_eq!(
            dispatch_sample(&mut state, now, |permit| {
                assert_ne!(permit.ticket(), first.ticket());
                Ok(())
            }),
            Dispatch::Submitted
        );
        assert_eq!(state.rpm_text(), "Waiting for sample");
        assert!(!state.complete(first.ticket(), Observation::Rpm(0.0), now));
    }

    #[test]
    fn full_queue_cancels_only_current_request_and_allows_manual_retry() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert!(state.start());
        let mut rejected = None;
        assert_eq!(
            dispatch_sample(&mut state, now, |permit| {
                rejected = Some(permit.clone());
                Err(TrySendError::Full(permit))
            }),
            Dispatch::Busy
        );
        assert!(state.is_active());
        assert!(state.can_request());
        assert_eq!(state.rpm_text(), "Unavailable");
        assert!(!rejected.expect("rejected permit").is_live(now));
        assert_eq!(
            dispatch_sample(&mut state, now, |_| Ok(())),
            Dispatch::Submitted
        );
    }

    #[test]
    fn disconnected_dispatch_revokes_permit_and_stops_session() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert!(state.start());
        let mut rejected = None;
        assert_eq!(
            dispatch_sample(&mut state, now, |permit| {
                rejected = Some(permit.clone());
                Err(TrySendError::Disconnected(permit))
            }),
            Dispatch::Disconnected
        );
        assert!(!state.is_active());
        assert!(!state.can_request());
        assert!(!rejected.expect("rejected permit").is_live(now));
        assert_eq!(state.rpm_text(), "Unavailable");
    }

    #[test]
    fn late_completion_updates_timeout_without_publishing_sample() {
        let now = Instant::now();
        let mut state = PreviewSession::default();
        assert!(state.start());
        let ticket = state.request(now).expect("ticket");
        let reply = Completion {
            ticket,
            sample: Observation::Rpm(1726.0),
        };
        assert!(accept_completion(
            &mut state,
            reply,
            now + Duration::from_secs(2)
        ));
        assert_eq!(state.rpm_text(), "Timed out");
        let duplicate = Completion {
            ticket,
            sample: Observation::Rpm(0.0),
        };
        assert!(!accept_completion(
            &mut state,
            duplicate,
            now + Duration::from_secs(2)
        ));
        assert_eq!(state.rpm_text(), "Timed out");
    }
}
