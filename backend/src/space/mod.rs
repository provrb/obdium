//! Spaces: user-built diagnostic workspaces.
//!
//! A Space is a document (`SpaceDocument`) saved as one `.obdspace` file, which is also
//! what gets shared, so a document is treated as untrusted input throughout. Validation
//! reports every problem at once, as JSON pointer paths with stable codes, for the
//! editor, import and the agent tools.
//!
//! A document can only *name* readings. It holds no commands, code or permissions:
//! nothing in a Space can send a serial command, clear trouble codes, run an expression,
//! reach the network or grant an agent anything.

pub mod edit;
pub mod migrate;
pub mod model;
pub mod portable;
pub mod readings;
pub mod source_id;
pub mod store;
pub mod validate;
pub mod widgets;

pub use model::*;
pub use validate::{validate, Issue, IssueCode, Report, Severity};

pub const FORMAT: &str = "obdium.space";
/// The format this build writes. Older files are migrated on load; newer ones
/// open read-only and are never rewritten down.
pub const FORMAT_VERSION: u32 = 1;
pub const EXTENSION: &str = "obdspace";

/// Generous for anything a person builds; tight enough that a hostile file can't exhaust
/// memory or the UI.
pub mod limits {
    pub const MAX_FILE_BYTES: usize = 1024 * 1024;
    pub const MAX_JSON_DEPTH: usize = 8;
    pub const MAX_WIDGETS: usize = 200;
    pub const MAX_STRING: usize = 2_000;
    pub const MAX_NAME: usize = 80;
    pub const MAX_NOTES: usize = 20_000;
    pub const MAX_CANDIDATES: usize = 4;
    pub const MAX_SERIES: usize = 4;
    pub const MAX_ID: usize = 40;
    pub const COLUMNS: u32 = 12;
    pub const MAX_HEIGHT: u32 = 20;
    pub const MAX_ROW: u32 = 2_000;
}

/// The schemas the frontend's TypeScript types follow, written to
/// `frontend/src/spaces/schema.json`. A test fails when the file is out of date;
/// `OBDIUM_WRITE_SCHEMA=1 cargo test` rewrites it.
pub fn frontend_schema() -> serde_json::Value {
    serde_json::json!({
        "SpaceDocument": schemars::schema_for!(SpaceDocument),
        "LibraryIndex": schemars::schema_for!(store::LibraryIndex),
        "Report": schemars::schema_for!(Report),
    })
}

#[cfg(test)]
mod schema_file {
    #[test]
    fn frontend_schema_is_up_to_date() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../frontend/src/spaces/schema.json");
        let expected = serde_json::to_string_pretty(&super::frontend_schema()).unwrap() + "\n";
        if std::env::var_os("OBDIUM_WRITE_SCHEMA").is_some() {
            std::fs::write(&path, &expected).unwrap();
            return;
        }
        let actual = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            actual == expected,
            "frontend/src/spaces/schema.json is out of date. Run `OBDIUM_WRITE_SCHEMA=1 cargo test frontend_schema` \
             in backend/, then update frontend/src/spaces/types.ts to match."
        );
    }
}
