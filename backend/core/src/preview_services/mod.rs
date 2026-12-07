//! Synthetic session and worker services shared with the native UI.
//!
//! These services do not open adapters or issue vehicle commands. Physical
//! transport, ECU provenance, and production timing policy remain separate work.

pub mod session;
pub mod worker;
