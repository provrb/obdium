mod attributes;
mod element_ids;
mod parser;
mod pattern;
mod schema;
mod wmi;

#[deprecated]
pub const VPIC_DB_PATH: &str = "./data/vpic.sqlite";

pub static APP_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn vpic_db_path() -> Option<PathBuf> {
    if let Some(app_data_dir) = APP_DATA_DIR.get() {
        return Some(app_data_dir.join("vpic.sqlite"));
    }
    None
}

/// The VIN database is unpacked on the first launch, which takes a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpicState {
    Unpacking,
    Ready,
    Failed,
}

static VPIC_STATE: RwLock<VpicState> = RwLock::new(VpicState::Unpacking);

pub fn vpic_state() -> VpicState {
    *VPIC_STATE.read().unwrap_or_else(|p| p.into_inner())
}

pub fn set_vpic_state(state: VpicState) {
    *VPIC_STATE.write().unwrap_or_else(|p| p.into_inner()) = state;
}

use std::{
    path::PathBuf,
    sync::{OnceLock, RwLock},
};

pub use element_ids::*;
pub use parser::*;
