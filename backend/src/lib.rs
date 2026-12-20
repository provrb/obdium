pub mod blocks;
mod cmd;
pub mod common;
pub mod computers;
pub mod ai_providers;
pub mod dicts;
pub mod equation;
pub mod explain;
pub mod idents;
pub mod link;
pub mod logs;
pub mod speed;
pub mod survey;
pub mod tp20;
pub mod maker;
pub mod mcp;
pub mod mid;
pub mod obd;
mod pid;
pub mod polling;
pub mod recordings;
mod replay;
mod response;
pub mod scalar;
pub mod sources;
pub mod space;
pub mod vin;

use std::sync::atomic::AtomicUsize;

pub use cmd::*;
pub use obd::*;
pub use pid::*;
pub use response::*;

const CODE_DESC_DB_PATH: &str = "./data/code-descriptions.sqlite";
const MODE22_PIDS_DB_PATH: &str = "./data/model-pids.sqlite";

/// Whether or not to pause OBD threads
/// Keeps track of how many threads want to pause obd
/// If > 0, do not do low priority actions
pub static PAUSE_OBD_COUNT: AtomicUsize = AtomicUsize::new(0);
