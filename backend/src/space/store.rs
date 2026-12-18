//! The Spaces library on disk.
//!
//! ```text
//! <app data>/spaces/
//!   library.json            index + local-only state (pins, recents), rebuildable
//!   docs/<uuid>.obdspace    one Space each, the same format you export
//!   trash/<uuid>.obdspace   deleted Spaces, kept 30 days
//!   quarantine/             files that failed to parse, never overwritten
//! ```
//!
//! Every write goes to a temporary file that is flushed and synced, then
//! renamed over the old one, so a crash leaves the old version or the new
//! one, never half of either. One damaged file goes to quarantine and every
//! other Space still loads. The index only caches what the sidebar and the
//! library need, so it can always be rebuilt by reading `docs/`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::migrate::{parse, LoadError, Parsed};
use super::model::{is_valid_id, new_id, now, Accent, SpaceDocument};
use super::validate::{validate, Report};
use super::EXTENSION;

/// What the sidebar, palette and library read: about 200 bytes a Space,
/// never a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    pub id: String,
    pub name: String,
    pub accent: Accent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub revision: u64,
    pub updated_at: String,
    pub widget_count: usize,
    /// Widget rectangles and kinds, to draw a preview with no data in it.
    pub layout: Vec<IndexRect>,
    /// Made by a newer OBDium: opens read-only.
    #[serde(default)]
    pub read_only: bool,
    // Local only: never part of a document or an export.
    #[serde(default)]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct IndexRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntry {
    pub id: String,
    pub name: String,
    pub deleted_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LibraryIndex {
    pub version: u32,
    pub spaces: Vec<IndexEntry>,
    #[serde(default)]
    pub trash: Vec<TrashEntry>,
}

/// A file that couldn't be read, moved aside so it's never overwritten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quarantined {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("not a Space id")]
    InvalidId,
    #[error("no Space with that id")]
    NotFound,
    #[error("the Space changed since you opened it (now revision {current})")]
    Conflict { current: u64 },
    #[error("made by a newer OBDium; it can't be changed by this version")]
    ReadOnly,
    #[error("the Space has problems: {}", .0.errors().map(|i| format!("{} ({})", i.message, i.path)).collect::<Vec<_>>().join("; "))]
    Invalid(Report),
    #[error("{0}")]
    Load(#[from] LoadError),
}

const INDEX_VERSION: u32 = 1;
const TRASH_DAYS: i64 = 30;

pub struct SpaceStore {
    root: PathBuf,
    index: LibraryIndex,
    /// Files moved to quarantine by the last index rebuild.
    pub quarantined: Vec<Quarantined>,
}

/// Writes a file so that a crash leaves the old contents or the new, never
/// a mix. Retries the rename briefly: sync clients (OneDrive) and virus
/// scanners hold files open for a moment after they change.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    let mut attempt = 0;
    loop {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(error) if attempt < 5 => {
                attempt += 1;
                let _ = error;
                std::thread::sleep(std::time::Duration::from_millis(40 * attempt));
            }
            Err(error) => {
                let _ = fs::remove_file(&tmp);
                return Err(error);
            }
        }
    }
}

fn entry_for(doc: &SpaceDocument, read_only: bool) -> IndexEntry {
    let layout = doc
        .layout
        .items
        .iter()
        .filter_map(|item| {
            let widget = doc.widgets.get(&item.i)?;
            Some(IndexRect {
                x: item.x,
                y: item.y,
                w: item.w,
                h: item.h,
                kind: widget.kind.clone(),
            })
        })
        .collect();
    IndexEntry {
        id: doc.id.clone(),
        name: doc.meta.name.clone(),
        accent: doc.meta.accent,
        icon: doc.meta.icon.clone(),
        revision: doc.revision,
        updated_at: doc.meta.updated_at.clone(),
        widget_count: doc.widgets.len(),
        layout,
        read_only,
        pinned: false,
        opened_at: None,
    }
}

impl SpaceStore {
    /// Opens (or creates) the library at `root`, reading the index or
    /// rebuilding it if it's missing or damaged.
    pub fn open(root: impl Into<PathBuf>) -> Result<SpaceStore, StoreError> {
        let root = root.into();
        for dir in ["docs", "trash", "quarantine"] {
            fs::create_dir_all(root.join(dir))?;
        }
        let mut store = SpaceStore {
            root,
            index: LibraryIndex::default(),
            quarantined: Vec::new(),
        };
        match fs::read(store.index_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice::<LibraryIndex>(&bytes).ok())
        {
            Some(index) if index.version == INDEX_VERSION => store.index = index,
            _ => store.rebuild_index()?,
        }
        Ok(store)
    }

    pub fn index(&self) -> &LibraryIndex {
        &self.index
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("library.json")
    }

    fn doc_path(&self, id: &str) -> PathBuf {
        self.root.join("docs").join(format!("{id}.{EXTENSION}"))
    }

    fn trash_path(&self, id: &str) -> PathBuf {
        self.root.join("trash").join(format!("{id}.{EXTENSION}"))
    }

    fn save_index(&self) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec_pretty(&self.index).map_err(io::Error::other)?;
        write_atomic(&self.index_path(), &bytes)?;
        Ok(())
    }

    /// Reads every file in `docs/` and rebuilds the index from them, keeping
    /// pins and recents for Spaces that are still there. Files that don't
    /// parse are moved to `quarantine/`.
    pub fn rebuild_index(&mut self) -> Result<(), StoreError> {
        let previous = std::mem::take(&mut self.index);
        let mut spaces = Vec::new();
        self.quarantined.clear();

        for entry in fs::read_dir(self.root.join("docs"))? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let result = fs::read(&path)
                .map_err(StoreError::from)
                .and_then(|bytes| Ok(parse(&bytes)?));
            match result {
                Ok(parsed)
                    if parsed.doc.id == stem && is_valid_id(&stem) && parsed.report.is_ok() =>
                {
                    let mut entry = entry_for(&parsed.doc, parsed.read_only);
                    if let Some(old) = previous.spaces.iter().find(|old| old.id == entry.id) {
                        entry.pinned = old.pinned;
                        entry.opened_at = old.opened_at.clone();
                    }
                    spaces.push(entry);
                }
                Ok(parsed) => {
                    let reason = if parsed.doc.id != stem {
                        "its id doesn't match its file name".to_string()
                    } else {
                        "it doesn't pass validation".to_string()
                    };
                    self.quarantine(&path, reason)?;
                }
                Err(error) => self.quarantine(&path, error.to_string())?,
            }
        }

        spaces.sort_by(|a: &IndexEntry, b| b.updated_at.cmp(&a.updated_at));
        self.index = LibraryIndex {
            version: INDEX_VERSION,
            spaces,
            trash: previous.trash,
        };
        // Only trash whose file is still there.
        let root = self.root.clone();
        self.index.trash.retain(|t| {
            is_valid_id(&t.id)
                && root
                    .join("trash")
                    .join(format!("{}.{EXTENSION}", t.id))
                    .exists()
        });
        self.save_index()
    }

    fn quarantine(&mut self, path: &Path, reason: String) -> Result<(), StoreError> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("space")
            .to_string();
        // Never overwrite something already in quarantine.
        let mut target = self.root.join("quarantine").join(&name);
        let mut n = 1;
        while target.exists() {
            target = self.root.join("quarantine").join(format!("{n}-{name}"));
            n += 1;
        }
        fs::rename(path, &target)?;
        self.quarantined.push(Quarantined {
            file: target.file_name().unwrap().to_string_lossy().into_owned(),
            reason,
        });
        Ok(())
    }

    pub fn load(&self, id: &str) -> Result<Parsed, StoreError> {
        if !is_valid_id(id) {
            return Err(StoreError::InvalidId);
        }
        let bytes = fs::read(self.doc_path(id)).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                StoreError::NotFound
            } else {
                e.into()
            }
        })?;
        Ok(parse(&bytes)?)
    }

    /// Adds a new Space. It gets a fresh id and revision 1.
    pub fn create(&mut self, mut doc: SpaceDocument) -> Result<SpaceDocument, StoreError> {
        doc.id = new_id();
        doc.revision = 1;
        let stamp = now();
        doc.meta.created_at = stamp.clone();
        doc.meta.updated_at = stamp;
        self.write(&doc)?;
        self.index.spaces.insert(0, entry_for(&doc, false));
        self.save_index()?;
        Ok(doc)
    }

    /// Saves changes to a Space. `base_revision` is the revision the change
    /// was made from; if the file has moved on since, nothing is written.
    pub fn save(
        &mut self,
        mut doc: SpaceDocument,
        base_revision: u64,
    ) -> Result<SpaceDocument, StoreError> {
        let current = self.load(&doc.id)?;
        if current.read_only {
            return Err(StoreError::ReadOnly);
        }
        if current.doc.revision != base_revision {
            return Err(StoreError::Conflict {
                current: current.doc.revision,
            });
        }
        doc.revision = base_revision + 1;
        doc.meta.created_at = current.doc.meta.created_at;
        doc.meta.updated_at = now();
        self.write(&doc)?;

        let mut entry = entry_for(&doc, false);
        if let Some(old) = self.index.spaces.iter_mut().find(|e| e.id == doc.id) {
            entry.pinned = old.pinned;
            entry.opened_at = old.opened_at.take();
            *old = entry;
        } else {
            self.index.spaces.push(entry);
        }
        self.save_index()?;
        Ok(doc)
    }

    fn write(&self, doc: &SpaceDocument) -> Result<(), StoreError> {
        if !is_valid_id(&doc.id) {
            return Err(StoreError::InvalidId);
        }
        let report = validate(doc);
        if !report.is_ok() {
            return Err(StoreError::Invalid(report));
        }
        let bytes = serde_json::to_vec_pretty(doc).map_err(io::Error::other)?;
        write_atomic(&self.doc_path(&doc.id), &bytes)?;
        Ok(())
    }

    /// Moves a Space to the trash. It can be restored for 30 days.
    pub fn delete(&mut self, id: &str) -> Result<(), StoreError> {
        if !is_valid_id(id) {
            return Err(StoreError::InvalidId);
        }
        let from = self.doc_path(id);
        if !from.exists() {
            return Err(StoreError::NotFound);
        }
        let name = self
            .index
            .spaces
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        fs::rename(&from, self.trash_path(id))?;
        self.index.spaces.retain(|e| e.id != id);
        self.index.trash.retain(|t| t.id != id);
        self.index.trash.push(TrashEntry {
            id: id.to_string(),
            name,
            deleted_at: now(),
        });
        self.save_index()
    }

    pub fn restore(&mut self, id: &str) -> Result<(), StoreError> {
        if !is_valid_id(id) {
            return Err(StoreError::InvalidId);
        }
        let from = self.trash_path(id);
        if !from.exists() {
            return Err(StoreError::NotFound);
        }
        let to = self.doc_path(id);
        if to.exists() {
            return Err(StoreError::Conflict { current: 0 });
        }
        fs::rename(&from, &to)?;
        self.index.trash.retain(|t| t.id != id);
        let parsed = self.load(id)?;
        self.index
            .spaces
            .insert(0, entry_for(&parsed.doc, parsed.read_only));
        self.save_index()
    }

    /// Permanently removes trashed Spaces deleted more than 30 days before
    /// `now`. Returns how many went.
    pub fn purge_trash(&mut self, now: chrono::DateTime<chrono::Utc>) -> Result<usize, StoreError> {
        let cutoff = now - chrono::Duration::days(TRASH_DAYS);
        let (old, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.index.trash)
            .into_iter()
            .partition(|t| {
                chrono::DateTime::parse_from_rfc3339(&t.deleted_at)
                    .map(|at| at < cutoff)
                    .unwrap_or(false)
            });
        self.index.trash = keep;
        for entry in &old {
            self.remove_trashed(&entry.id)?;
        }
        self.save_index()?;
        Ok(old.len())
    }

    fn remove_trashed(&self, id: &str) -> Result<(), StoreError> {
        if !is_valid_id(id) {
            return Ok(());
        }
        match fs::remove_file(self.trash_path(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Permanently removes Spaces that are in the trash. Ids that aren't
    /// there are left alone, so this can never touch a Space in use.
    pub fn erase(&mut self, ids: &[String]) -> Result<(), StoreError> {
        let mut result = Ok(());
        for id in ids {
            if !self.index.trash.iter().any(|t| t.id == *id) {
                continue;
            }
            match self.remove_trashed(id) {
                Ok(()) => self.index.trash.retain(|t| t.id != *id),
                Err(error) => result = Err(error),
            }
        }
        self.save_index()?;
        result
    }

    pub fn set_pinned(&mut self, id: &str, pinned: bool) -> Result<(), StoreError> {
        let entry = self
            .index
            .spaces
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(StoreError::NotFound)?;
        entry.pinned = pinned;
        self.save_index()
    }

    pub fn mark_opened(&mut self, id: &str) -> Result<(), StoreError> {
        let entry = self
            .index
            .spaces
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(StoreError::NotFound)?;
        entry.opened_at = Some(now());
        self.save_index()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::validate::tests::battery;

    /// A fresh folder under the system temp dir, removed when dropped.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path = std::env::temp_dir().join(format!("obdium-spaces-{name}-{}", new_id()));
            fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn creates_saves_and_reloads() {
        let dir = TempDir::new("save");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let doc = store.create(battery()).unwrap();
        assert_eq!(doc.revision, 1);
        assert_eq!(store.index().spaces.len(), 1);
        assert_eq!(store.index().spaces[0].widget_count, 5);

        let mut changed = store.load(&doc.id).unwrap().doc;
        changed.meta.name = "Winter battery".into();
        let saved = store.save(changed, 1).unwrap();
        assert_eq!(saved.revision, 2);

        // A new store reads the same thing back from disk.
        let reopened = SpaceStore::open(&dir.0).unwrap();
        assert_eq!(reopened.index().spaces[0].name, "Winter battery");
        assert_eq!(reopened.load(&doc.id).unwrap().doc, saved);
        // No temporary files left behind.
        assert!(fs::read_dir(dir.0.join("docs")).unwrap().all(|e| e
            .unwrap()
            .path()
            .extension()
            .unwrap()
            == EXTENSION));
    }

    #[test]
    fn refuses_a_save_from_an_old_revision() {
        let dir = TempDir::new("conflict");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let doc = store.create(battery()).unwrap();
        store.save(doc.clone(), 1).unwrap();
        // Someone else's change was made from revision 1 too.
        let error = store.save(doc, 1).unwrap_err();
        assert!(
            matches!(error, StoreError::Conflict { current: 2 }),
            "{error}"
        );
    }

    #[test]
    fn refuses_to_save_an_invalid_document() {
        let dir = TempDir::new("invalid");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let mut doc = battery();
        doc.widgets
            .get_mut("w1")
            .unwrap()
            .bindings
            .insert("value".into(), vec!["obd.04.00".into()]);
        assert!(matches!(store.create(doc), Err(StoreError::Invalid(_))));
        assert!(store.index().spaces.is_empty());
    }

    #[test]
    fn refuses_ids_that_could_escape_the_folder() {
        let dir = TempDir::new("ids");
        let store = SpaceStore::open(&dir.0).unwrap();
        for id in ["../library", "..\\..\\x", "c:/windows/x", ""] {
            assert!(matches!(store.load(id), Err(StoreError::InvalidId)), "{id}");
        }
    }

    #[test]
    fn quarantines_damaged_files_and_keeps_the_rest() {
        let dir = TempDir::new("quarantine");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let good = store.create(battery()).unwrap();
        fs::write(
            dir.0.join("docs").join(format!("{}.{EXTENSION}", new_id())),
            b"{ half a fi",
        )
        .unwrap();
        fs::remove_file(dir.0.join("library.json")).unwrap();

        let store = SpaceStore::open(&dir.0).unwrap();
        assert_eq!(store.index().spaces.len(), 1);
        assert_eq!(store.index().spaces[0].id, good.id);
        assert_eq!(store.quarantined.len(), 1);
        assert_eq!(fs::read_dir(dir.0.join("quarantine")).unwrap().count(), 1);
    }

    #[test]
    fn keeps_pins_when_the_index_is_rebuilt() {
        let dir = TempDir::new("pins");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let doc = store.create(battery()).unwrap();
        store.set_pinned(&doc.id, true).unwrap();
        store.rebuild_index().unwrap();
        assert!(store.index().spaces[0].pinned);
    }

    #[test]
    fn trash_restores_and_purges_after_30_days() {
        let dir = TempDir::new("trash");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let doc = store.create(battery()).unwrap();
        store.delete(&doc.id).unwrap();
        assert!(store.index().spaces.is_empty());
        assert_eq!(store.index().trash.len(), 1);

        store.restore(&doc.id).unwrap();
        assert_eq!(store.index().spaces.len(), 1);
        assert!(store.index().trash.is_empty());

        store.delete(&doc.id).unwrap();
        assert_eq!(store.purge_trash(chrono::Utc::now()).unwrap(), 0);
        assert_eq!(
            store
                .purge_trash(chrono::Utc::now() + chrono::Duration::days(31))
                .unwrap(),
            1
        );
        assert!(!dir
            .0
            .join("trash")
            .join(format!("{}.{EXTENSION}", doc.id))
            .exists());
    }

    #[test]
    fn erases_only_what_is_in_the_trash() {
        let dir = TempDir::new("erase");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let kept = store.create(battery()).unwrap();
        let gone = store.create(battery()).unwrap();
        store.delete(&gone.id).unwrap();

        store
            .erase(&[kept.id.clone(), gone.id.clone(), "../index".into()])
            .unwrap();
        assert!(store.index().trash.is_empty());
        assert!(!store.trash_path(&gone.id).exists());
        assert!(store.load(&kept.id).is_ok());
        assert!(store.restore(&gone.id).is_err());
    }

    #[test]
    fn never_saves_over_a_newer_file() {
        let dir = TempDir::new("newer");
        let mut store = SpaceStore::open(&dir.0).unwrap();
        let doc = store.create(battery()).unwrap();
        let path = dir.0.join("docs").join(format!("{}.{EXTENSION}", doc.id));
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        value["formatVersion"] = 5.into();
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();

        assert!(store.load(&doc.id).unwrap().read_only);
        assert!(matches!(store.save(doc, 1), Err(StoreError::ReadOnly)));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap()
                ["formatVersion"],
            5
        );
    }
}
