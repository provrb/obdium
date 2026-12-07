pub mod adapter_connection;
pub mod adapter_discovery;
mod cmd;
pub mod ddt_catalog;
pub mod ddt_field;
pub mod ddt_import;
pub mod diagnostic_worker;
pub mod dicts;
pub mod dtc_transaction;
pub mod isotp;
pub mod live_data;
pub mod mid;
pub mod mode09;
pub mod obd;
pub mod obdb_import;
pub mod oem_registry;
mod pid;
pub mod pid_collection;
pub mod pid_support;
pub mod preview_services;
pub mod protocol;
mod replay;
mod response;
pub mod scalar;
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
