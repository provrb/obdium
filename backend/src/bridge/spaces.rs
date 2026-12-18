//! Tauri commands for the Spaces library (`obdium::space::store`).
//!
//! These are the app's first `invoke` commands: everything else still talks
//! through events. Commands suit Spaces because every call is a request
//! with one answer (load, save, delete), and a refused save has to come
//! back to the caller that made it.
//!
//! Import and export open their file dialogs here, in Rust, so the page
//! never hands the backend a path to read or write.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use obdium::mcp::spaces::SharedStore;
use obdium::space::{
    migrate::LoadError,
    portable::{self, ExportOptions, ExportReview, ImportError},
    store::{LibraryIndex, SpaceStore, StoreError},
    Report, SpaceDocument, EXTENSION,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

/// The library, opened at startup. `None` if its folder couldn't be made;
/// every command then says why instead of the app failing to start.
pub struct Spaces {
    /// Shared with the agent tools.
    pub store: SharedStore,
    /// The Space being edited on screen, which agents then leave alone.
    pub editing: Arc<Mutex<Option<String>>>,
    problem: Option<String>,
}

impl Spaces {
    pub fn open(root: PathBuf) -> Spaces {
        match SpaceStore::open(root) {
            Ok(mut store) => {
                // Spaces deleted more than 30 days ago go for good.
                let _ = store.purge_trash(chrono::Utc::now());
                Spaces {
                    store: Arc::new(Mutex::new(Some(store))),
                    editing: Arc::default(),
                    problem: None,
                }
            }
            Err(error) => Spaces {
                store: Arc::default(),
                editing: Arc::default(),
                problem: Some(error.to_string()),
            },
        }
    }
}

/// What a refused command sends back. `code` is stable for the frontend to
/// match on; `message` is for people.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    report: Option<Report>,
    /// For a conflict: the revision now on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<u64>,
}

impl CommandError {
    fn new(code: &'static str, message: impl Into<String>) -> CommandError {
        CommandError {
            code,
            message: message.into(),
            report: None,
            current: None,
        }
    }
}

impl From<StoreError> for CommandError {
    fn from(error: StoreError) -> CommandError {
        let message = error.to_string();
        match error {
            StoreError::Io(_) => CommandError::new("io", message),
            StoreError::InvalidId => CommandError::new("invalid_id", message),
            StoreError::NotFound => CommandError::new("not_found", message),
            StoreError::Conflict { current } => CommandError {
                current: Some(current),
                ..CommandError::new("conflict", message)
            },
            StoreError::ReadOnly => CommandError::new("read_only", message),
            StoreError::Invalid(report) => CommandError {
                report: Some(report),
                ..CommandError::new("invalid", message)
            },
            StoreError::Load(_) => CommandError::new("unreadable", message),
        }
    }
}

impl From<ImportError> for CommandError {
    fn from(error: ImportError) -> CommandError {
        let message = error.to_string();
        match error {
            ImportError::Load(_) => CommandError::new("unreadable", message),
            ImportError::Newer => CommandError::new("newer", message),
            ImportError::Invalid(report) => CommandError {
                report: Some(report),
                ..CommandError::new("invalid", message)
            },
        }
    }
}

type Answer<T> = Result<T, CommandError>;

fn with_store<T>(spaces: &Spaces, f: impl FnOnce(&mut SpaceStore) -> Answer<T>) -> Answer<T> {
    let mut guard = spaces.store.lock().unwrap_or_else(|p| p.into_inner());
    match guard.as_mut() {
        Some(store) => f(store),
        None => Err(CommandError::new(
            "unavailable",
            format!(
                "The Spaces folder couldn't be opened: {}",
                spaces.problem.as_deref().unwrap_or("unknown error")
            ),
        )),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    index: LibraryIndex,
    /// Files moved aside when the library was opened, to tell the user once.
    quarantined: Vec<QuarantinedView>,
}

#[derive(Serialize)]
pub struct QuarantinedView {
    file: String,
    reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedView {
    doc: SpaceDocument,
    read_only: bool,
    migrated_from: Option<u32>,
    report: Report,
}

#[tauri::command]
pub fn spaces_library(spaces: State<'_, Spaces>) -> Answer<LibraryView> {
    with_store(&spaces, |store| {
        let quarantined = std::mem::take(&mut store.quarantined)
            .into_iter()
            .map(|q| QuarantinedView {
                file: q.file,
                reason: q.reason,
            })
            .collect();
        Ok(LibraryView {
            index: store.index().clone(),
            quarantined,
        })
    })
}

#[tauri::command]
pub fn spaces_load(spaces: State<'_, Spaces>, id: String) -> Answer<LoadedView> {
    with_store(&spaces, |store| {
        let parsed = store.load(&id)?;
        Ok(LoadedView {
            doc: parsed.doc,
            read_only: parsed.read_only,
            migrated_from: parsed.migrated_from,
            report: parsed.report,
        })
    })
}

/// Adds a Space (blank, or from a template the frontend built). It gets a
/// new id; whatever id it came with is ignored.
#[tauri::command]
pub fn spaces_create(spaces: State<'_, Spaces>, doc: SpaceDocument) -> Answer<SpaceDocument> {
    with_store(&spaces, |store| Ok(store.create(doc)?))
}

/// Saves a change made from `base_revision`. Refused with `conflict` if the
/// Space has changed since (another window, or an agent).
#[tauri::command]
pub fn spaces_save(
    spaces: State<'_, Spaces>,
    doc: SpaceDocument,
    base_revision: u64,
) -> Answer<SpaceDocument> {
    with_store(&spaces, |store| Ok(store.save(doc, base_revision)?))
}

/// Moves a Space to the trash. Nothing is deleted for good here.
#[tauri::command]
pub fn spaces_delete(spaces: State<'_, Spaces>, id: String) -> Answer<()> {
    with_store(&spaces, |store| Ok(store.delete(&id)?))
}

#[tauri::command]
pub fn spaces_restore(spaces: State<'_, Spaces>, id: String) -> Answer<()> {
    with_store(&spaces, |store| Ok(store.restore(&id)?))
}

#[tauri::command]
pub fn spaces_set_pinned(spaces: State<'_, Spaces>, id: String, pinned: bool) -> Answer<()> {
    with_store(&spaces, |store| Ok(store.set_pinned(&id, pinned)?))
}

#[tauri::command]
pub fn spaces_mark_opened(spaces: State<'_, Spaces>, id: String) -> Answer<()> {
    with_store(&spaces, |store| Ok(store.mark_opened(&id)?))
}

/// What exporting would include, for the person to check first.
#[tauri::command]
pub fn spaces_export_review(spaces: State<'_, Spaces>, id: String) -> Answer<ExportReview> {
    with_store(&spaces, |store| Ok(portable::review(&store.load(&id)?.doc)))
}

/// File names stay simple: letters, digits, spaces and a few marks.
fn file_name_for(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '&') {
                c
            } else {
                ' '
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "{}.{EXTENSION}",
        if clean.is_empty() { "Space" } else { &clean }
    )
}

/// Asks where to save, then writes the Space there. Answers with the path,
/// or None if cancelled.
#[tauri::command]
pub async fn spaces_export<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    include_private_notes: bool,
) -> Answer<Option<String>> {
    let spaces = app.state::<Spaces>();
    let (bytes, name) = with_store(&spaces, |store| {
        let doc = store.load(&id)?.doc;
        let bytes = portable::export(
            &doc,
            ExportOptions {
                include_private_notes,
            },
        )
        .map_err(|e| CommandError::new("io", e.to_string()))?;
        Ok((bytes, file_name_for(&doc.meta.name)))
    })?;

    let dialog = app
        .dialog()
        .file()
        .set_title("Export Space")
        .set_file_name(name)
        .add_filter("OBDium Space", &[EXTENSION]);
    let chosen = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| CommandError::new("io", e.to_string()))?;
    let Some(path) = chosen.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    obdium::space::store::write_atomic(&path, &bytes)
        .map_err(|e| CommandError::new("io", e.to_string()))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Asks for a file, checks it as untrusted input and adds it as a new
/// Space. None if cancelled.
#[tauri::command]
pub async fn spaces_import<R: Runtime>(app: AppHandle<R>) -> Answer<Option<LoadedView>> {
    let dialog = app
        .dialog()
        .file()
        .set_title("Import Space")
        .add_filter("OBDium Space", &[EXTENSION]);
    let chosen = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| CommandError::new("io", e.to_string()))?;
    let Some(path) = chosen.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };

    // Check the size before reading it all in.
    let size = fs::metadata(&path)
        .map_err(|e| CommandError::new("io", e.to_string()))?
        .len();
    if size > obdium::space::limits::MAX_FILE_BYTES as u64 {
        return Err(CommandError::new(
            "unreadable",
            LoadError::TooLarge.to_string(),
        ));
    }
    let bytes = fs::read(&path).map_err(|e| CommandError::new("io", e.to_string()))?;
    let imported = portable::import(&bytes)?;

    let spaces = app.state::<Spaces>();
    with_store(&spaces, |store| {
        let doc = store.create(imported.doc)?;
        Ok(Some(LoadedView {
            doc,
            read_only: false,
            migrated_from: None,
            report: imported.report,
        }))
    })
}

/// Deletes Spaces in the trash for good. Agents have no tool for this.
#[tauri::command]
pub fn spaces_erase(spaces: State<'_, Spaces>, ids: Vec<String>) -> Answer<()> {
    with_store(&spaces, |store| Ok(store.erase(&ids)?))
}

/// Which Space is being edited on screen, if any.
#[tauri::command]
pub fn spaces_editing(spaces: State<'_, Spaces>, id: Option<String>) {
    *spaces.editing.lock().unwrap_or_else(|p| p.into_inner()) = id;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_file_names_are_plain() {
        assert_eq!(
            file_name_for("Battery & Charging"),
            "Battery & Charging.obdspace"
        );
        assert_eq!(file_name_for("../../etc/passwd"), "etc passwd.obdspace");
        assert_eq!(file_name_for("con:/?*"), "con.obdspace");
        assert_eq!(file_name_for("///"), "Space.obdspace");
    }
}
