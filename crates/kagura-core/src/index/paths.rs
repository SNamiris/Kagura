use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::{Component, Path, PathBuf},
};

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::{Index, IndexError};
use crate::{consts::MANIFEST, layout::expected_type, naming::check_rel, scan::is_reparse};

pub(super) fn active_root(conn: &Connection, root: &Path) -> Result<PathBuf, IndexError> {
    let root = root.canonicalize()?;
    let indexed: Option<String> = conn
        .query_row("SELECT root FROM meta WHERE id=1", [], |row| row.get(0))
        .optional()?;
    if indexed.as_deref().map(Path::new) != Some(root.as_path()) {
        return Err(IndexError::Invalid("索引与当前库不一致，请重新扫描".into()));
    }
    Ok(root)
}

pub(super) fn validate_asset_dir(dir: &str, asset_type: &str) -> Result<(), IndexError> {
    if check_rel(dir).is_err() || expected_type(dir) != Some(asset_type) {
        return Err(IndexError::Invalid(format!("无效的资产目录：{dir}")));
    }
    Ok(())
}

pub(super) fn open_input(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT lets the caller check the actual opened handle.
        options.custom_flags(0x0020_0000);
    }
    options.open(path)
}

/// Resolve an indexed directory or one of its files, rejecting reparse points at every level.
pub(super) fn checked_entry(
    root: &Path,
    dir: &str,
    file: Option<&str>,
) -> Result<(PathBuf, Metadata), IndexError> {
    if (dir != "Library" && !dir.starts_with("Library/")) || file == Some("") {
        return Err(IndexError::Invalid(format!("无效的索引路径：{dir} {file:?}")));
    }
    let mut path = root.to_owned();
    let mut metadata = fs::symlink_metadata(&path)?;
    for component in Path::new(dir)
        .components()
        .chain(file.into_iter().flat_map(|rel| Path::new(rel).components()))
    {
        if is_reparse(&metadata) || !metadata.is_dir() {
            return Err(IndexError::Invalid(format!("索引目录已改变：{}", path.display())));
        }
        let Component::Normal(name) = component else {
            return Err(IndexError::Invalid(format!("无效的索引路径：{dir} {file:?}")));
        };
        path.push(name);
        metadata = fs::symlink_metadata(&path)?;
    }
    if is_reparse(&metadata)
        || (file.is_some() && !metadata.is_file())
        || (file.is_none() && !metadata.is_dir())
    {
        return Err(IndexError::Invalid(format!(
            "索引路径类型已改变：{}",
            path.display()
        )));
    }
    Ok((path, metadata))
}

/// Explorer and WebView2 accept standard drive-letter and UNC paths.
pub(super) fn display_path(path: &Path) -> String {
    dunce::simplified(path).to_string_lossy().into_owned()
}

enum IndexedEntry<'a> {
    Directory,
    Manifest,
    Payload(&'a str),
}

impl Index {
    /// Resolve a directory from its cached asset ID, using the caller's active root as the boundary.
    pub fn asset_directory(&self, root: &Path, id: &str) -> Result<Option<PathBuf>, IndexError> {
        self.indexed_path(root, id, IndexedEntry::Directory)
    }

    pub fn manifest_path(&self, root: &Path, id: &str) -> Result<Option<PathBuf>, IndexError> {
        self.indexed_path(root, id, IndexedEntry::Manifest)
    }

    /// Parent directory of a payload owned by this asset in the active index.
    pub fn payload_directory(&self, root: &Path, id: &str, rel: &str) -> Result<Option<PathBuf>, IndexError> {
        Ok(self
            .indexed_path(root, id, IndexedEntry::Payload(rel))?
            .map(|mut file| {
                file.pop();
                file
            }))
    }

    fn indexed_path(
        &self,
        root: &Path,
        id: &str,
        entry: IndexedEntry<'_>,
    ) -> Result<Option<PathBuf>, IndexError> {
        let tx = self.conn.unchecked_transaction()?;
        let path = indexed_path_in(&tx, root, id, entry)?;
        tx.commit()?;
        Ok(path)
    }
}

pub(crate) fn manifest_path_in(
    tx: &Transaction<'_>,
    root: &Path,
    id: &str,
) -> Result<Option<PathBuf>, IndexError> {
    indexed_path_in(tx, root, id, IndexedEntry::Manifest)
}

fn indexed_path_in(
    tx: &Transaction<'_>,
    root: &Path,
    id: &str,
    entry: IndexedEntry<'_>,
) -> Result<Option<PathBuf>, IndexError> {
    let root = active_root(tx, root)?;
    let (file, payload) = match entry {
        IndexedEntry::Directory => (None, None),
        IndexedEntry::Manifest => (Some(MANIFEST), None),
        IndexedEntry::Payload(rel) => {
            check_rel(rel).map_err(|e| IndexError::Invalid(e.to_string()))?;
            (Some(rel), Some(rel))
        }
    };
    let row: Option<(String, String)> = tx
        .query_row(
            "SELECT rel_dir,type FROM assets WHERE id=?1
                AND (?2 IS NULL OR EXISTS(SELECT 1 FROM files WHERE asset_id=?1 AND rel=?2))",
            params![id, payload],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((dir, ty)) = row else {
        return Ok(None);
    };
    validate_asset_dir(&dir, &ty)?;
    let (path, _) = checked_entry(&root, &dir, file)?;
    Ok(Some(PathBuf::from(display_path(&path))))
}
