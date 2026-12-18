//! MCP (Model Context Protocol) server for OBDium.
//!
//! Lets an AI agent use the vehicle connection that is already open in the
//! app. The server is deliberately decoupled from Tauri: the app hands it an
//! [`McpContext`] saying where to find the active [`OBD`](crate::OBD)
//! connection and where to report what the agent is doing.

pub mod server;
pub mod spaces;
pub mod tools;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use serde::Serialize;

use crate::OBD;

/// Returns the connection the app currently has open, if any.
pub type ObdSource = Arc<dyn Fn() -> Option<Arc<Mutex<OBD>>> + Send + Sync>;

/// Receives one [`Activity`] when a tool call starts and one when it ends.
pub type ActivitySink = Arc<dyn Fn(Activity) + Send + Sync>;

/// Receives explanations an agent sends with `show_code_explanation`.
pub type ExplanationSink = Arc<dyn Fn(crate::explain::ShownExplanation) + Send + Sync>;

/// Everything the MCP server needs from the host application.
#[derive(Clone)]
pub struct McpContext {
    pub obd: ObdSource,
    pub activity: ActivitySink,
    /// When false, tools that change vehicle state (clearing trouble codes,
    /// raw commands) refuse to run.
    pub allow_writes: Arc<AtomicBool>,
    /// Where `show_code_explanation` sends its explanation. When `None`, the
    /// tool says there is nowhere to show it.
    pub explanations: Option<ExplanationSink>,
    /// The app's Spaces. When `None`, the Space tools say there are none.
    pub spaces: Option<spaces::SpaceAccess>,
}

impl McpContext {
    pub fn new(obd: ObdSource, activity: ActivitySink, allow_writes: Arc<AtomicBool>) -> Self {
        Self {
            obd,
            activity,
            allow_writes,
            explanations: None,
            spaces: None,
        }
    }

    pub fn with_explanations(mut self, sink: ExplanationSink) -> Self {
        self.explanations = Some(sink);
        self
    }

    pub fn with_spaces(mut self, spaces: spaces::SpaceAccess) -> Self {
        self.spaces = Some(spaces);
        self
    }

    pub(crate) fn writes_allowed(&self) -> bool {
        self.allow_writes.load(Ordering::Relaxed)
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ActivityPhase {
    Started,
    Finished,
}

/// One entry in the agent activity feed.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// Shared by the `Started` and `Finished` entries of one tool call.
    pub id: u64,
    pub phase: ActivityPhase,
    pub tool: String,
    /// Name the agent reported for itself, when known.
    pub client: Option<String>,
    pub arguments: serde_json::Value,
    /// Only set once the call has finished.
    pub ok: Option<bool>,
    pub duration_ms: Option<u64>,
    /// Shortened copy of what was returned to the agent.
    pub result: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub timestamp_ms: u64,
}
