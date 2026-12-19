//! Connects the MCP server in the `obdium` library to the app window: the
//! Agent screen starts and stops it, switches agent apps on and off, and
//! every tool call an agent makes is forwarded to the frontend as an
//! `mcp-activity` event.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use obdium::mcp::{
    server::{self, RunningServer},
    spaces::SpaceAccess,
    McpContext,
};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use tauri::{async_runtime::spawn, Emitter, Listener, Manager, WebviewWindow};

use super::{
    maker,
    mcp_clients::{self, ClientDirs, ClientState},
    spaces::Spaces,
    ACTIVE_OBD,
};

static MCP_SERVER: Lazy<Mutex<Option<RunningServer>>> = Lazy::new(|| Mutex::new(None));

/// Whether agents may clear trouble codes and send raw commands.
/// Shared with the running server so the toggle takes effect immediately.
static MCP_ALLOW_WRITES: Lazy<Arc<AtomicBool>> = Lazy::new(|| Arc::new(AtomicBool::new(false)));

/// Whether agents may create, change and delete Spaces. Separate from the
/// car, so allowing one never allows the other.
static MCP_ALLOW_SPACES: Lazy<Arc<AtomicBool>> = Lazy::new(|| Arc::new(AtomicBool::new(false)));

/// Agent config files are edited one switch at a time.
static CLIENT_CONFIG_LOCK: Mutex<()> = Mutex::new(());

/// The port the server uses whenever it is free, so the address agents have
/// saved stays the same from one launch to the next.
const PREFERRED_PORT: u16 = 8765;

/// Only one start attempt runs at a time.
static START_LOCK: Lazy<tokio::sync::Mutex<()>> = Lazy::new(|| tokio::sync::Mutex::new(()));

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartPayload {
    allow_writes: bool,
    #[serde(default)]
    allow_spaces: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetClientPayload {
    client: String,
    enabled: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct McpStatus {
    running: bool,
    url: Option<String>,
    port: Option<u16>,
    allow_writes: bool,
    allow_spaces: bool,
    clients: Vec<ClientState>,
    error: Option<String>,
}

fn client_dirs(window: &WebviewWindow) -> Option<ClientDirs> {
    let paths = window.app_handle().path();
    Some(ClientDirs::new(
        paths.home_dir().ok()?,
        paths.config_dir().ok()?,
        paths.local_data_dir().ok()?,
    ))
}

fn running_url() -> Option<String> {
    MCP_SERVER.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(RunningServer::url)
}

fn send_status(window: &WebviewWindow, error: Option<String>) {
    let clients = client_dirs(window)
        .map(|dirs| mcp_clients::list(&dirs))
        .unwrap_or_default();

    let status = {
        let server = MCP_SERVER.lock().unwrap_or_else(|p| p.into_inner());
        McpStatus {
            running: server.is_some(),
            url: server.as_ref().map(RunningServer::url),
            port: server.as_ref().map(RunningServer::port),
            allow_writes: MCP_ALLOW_WRITES.load(Ordering::Relaxed),
            allow_spaces: MCP_ALLOW_SPACES.load(Ordering::Relaxed),
            clients,
            error,
        }
    };

    let _ = window.emit("mcp-status", status);
}

fn context_for(window: &Arc<WebviewWindow>) -> McpContext {
    let window = Arc::clone(window);

    let spaces = window.app_handle().state::<Spaces>();
    let space_window = Arc::clone(&window);
    let spaces = SpaceAccess {
        store: Arc::clone(&spaces.store),
        allow_changes: Arc::clone(&MCP_ALLOW_SPACES),
        editing: Arc::clone(&spaces.editing),
        maker: Arc::new(|| (maker::current().0, (*maker::answered().0).clone())),
        changed: Arc::new(move |change| {
            let _ = space_window.emit("space-changed", change);
        }),
    };

    let explanation_window = Arc::clone(&window);
    McpContext::new(
        Arc::new(|| ACTIVE_OBD.lock().unwrap_or_else(|p| p.into_inner()).clone()),
        Arc::new(move |activity| {
            let _ = window.emit("mcp-activity", activity);
        }),
        Arc::clone(&MCP_ALLOW_WRITES),
    )
    .with_explanations(Arc::new(move |shown| {
        let _ = explanation_window.emit("dtc-explanation", shown);
    }))
    .with_spaces(spaces)
}

/// Starts the server unless it is already running and returns its URL.
///
/// The port is chosen automatically: [`PREFERRED_PORT`] when it is free,
/// otherwise any free port. Agents that are switched on are then pointed at
/// the address actually in use, in case it differs from the one they saved.
async fn ensure_started(window: &Arc<WebviewWindow>) -> Result<String, String> {
    let _starting = START_LOCK.lock().await;

    if let Some(url) = running_url() {
        return Ok(url);
    }

    let running = match server::start(PREFERRED_PORT, context_for(window)).await {
        Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
            server::start(0, context_for(window)).await
        }
        other => other,
    }
    .map_err(|err| format!("Could not start the MCP server: {err}"))?;

    let url = running.url();
    *MCP_SERVER.lock().unwrap_or_else(|p| p.into_inner()) = Some(running);
    send_status(window, None);

    let resync_window = Arc::clone(window);
    let resync_url = url.clone();
    let failures = tauri::async_runtime::spawn_blocking(move || {
        let Some(dirs) = client_dirs(&resync_window) else {
            return Vec::new();
        };
        let _guard = CLIENT_CONFIG_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        mcp_clients::resync(&dirs, &resync_url)
    })
    .await
    .unwrap_or_default();

    if !failures.is_empty() {
        send_status(window, Some(failures.join(" | ")));
    }

    Ok(url)
}

/// Registers the Agent screen's events. Unlike most listeners these do not
/// depend on a vehicle being connected, so they are registered once at startup.
pub fn listen_mcp(window: &Arc<WebviewWindow>) {
    let window_arc = Arc::clone(window);
    window.listen("mcp-start", move |event| {
        if let Ok(payload) = serde_json::from_str::<StartPayload>(event.payload()) {
            MCP_ALLOW_WRITES.store(payload.allow_writes, Ordering::Relaxed);
            MCP_ALLOW_SPACES.store(payload.allow_spaces, Ordering::Relaxed);
        }

        let window = Arc::clone(&window_arc);
        spawn(async move {
            match ensure_started(&window).await {
                // Covers the case where it was already running.
                Ok(_) => send_status(&window, None),
                Err(err) => send_status(&window, Some(err)),
            }
        });
    });

    let window_arc = Arc::clone(window);
    window.listen("mcp-stop", move |_| {
        let server = MCP_SERVER.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(server) = server {
            server.stop();
        }
        send_status(&window_arc, None);
    });

    let window_arc = Arc::clone(window);
    window.listen("mcp-set-allow-writes", move |event| {
        if let Ok(allow) = serde_json::from_str::<bool>(event.payload()) {
            MCP_ALLOW_WRITES.store(allow, Ordering::Relaxed);
        }
        send_status(&window_arc, None);
    });

    let window_arc = Arc::clone(window);
    window.listen("mcp-set-allow-spaces", move |event| {
        if let Ok(allow) = serde_json::from_str::<bool>(event.payload()) {
            MCP_ALLOW_SPACES.store(allow, Ordering::Relaxed);
        }
        send_status(&window_arc, None);
    });

    let window_arc = Arc::clone(window);
    window.listen("mcp-set-client", move |event| {
        let payload: SetClientPayload = match serde_json::from_str(event.payload()) {
            Ok(payload) => payload,
            Err(err) => {
                send_status(&window_arc, Some(format!("Invalid agent request: {err}")));
                return;
            }
        };

        let window = Arc::clone(&window_arc);
        spawn(async move {
            // Switching an agent on starts the server too, so the address
            // written into the agent's settings is the one really in use.
            let url = if payload.enabled {
                match ensure_started(&window).await {
                    Ok(url) => url,
                    Err(err) => {
                        send_status(&window, Some(err));
                        return;
                    }
                }
            } else {
                running_url().unwrap_or_default()
            };

            // Editing an agent's config can mean running its command line
            // tool, so keep it off the async runtime.
            let blocking_window = Arc::clone(&window);
            let result = tauri::async_runtime::spawn_blocking(move || {
                let dirs = client_dirs(&blocking_window)
                    .ok_or_else(|| "Could not find your home folder".to_string())?;
                let _guard = CLIENT_CONFIG_LOCK.lock().unwrap_or_else(|p| p.into_inner());
                mcp_clients::set(&dirs, &payload.client, payload.enabled, &url)
            })
            .await
            .unwrap_or_else(|err| Err(err.to_string()));

            send_status(&window, result.err());
        });
    });

    let window_arc = Arc::clone(window);
    window.listen("get-mcp-status", move |_| {
        send_status(&window_arc, None);
    });
}
