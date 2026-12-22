use super::{reject_reparse, sync_dir, Header, Journal, TxnError};
use crate::index::{resolve_output, Index, IndexError};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[cfg(test)]
mod tests;

const MAP: &str = ".relocations.json";

/// Original root -> entry ID -> current root. Never alias an entire path:
/// a different library can start a fresh journal at the vacated location.
#[derive(Default, Deserialize, Serialize)]
pub(super) struct Relocations(BTreeMap<String, BTreeMap<String, String>>);

impl Relocations {
    pub(super) fn load(dir: &Path) -> Result<Self, TxnError> {
        let path = dir.join(MAP);
        reject_reparse(&path)?;
        match File::open(path) {
            Ok(file) => Ok(serde_json::from_reader(BufReader::new(file))?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub(super) fn root<'a>(&'a self, row: &'a Header) -> &'a str {
        self.0
            .get(&row.root)
            .and_then(|entries| entries.get(&row.entry.entry_id))
            .unwrap_or(&row.root)
    }
}

struct Change {
    backup: PathBuf,
    /// None when retrying after publication but before a successful SQLite commit.
    update: Option<Vec<u8>>,
}

impl Journal {
    fn plan_move(&self, old: &Path, new: &Path) -> Result<Option<Change>, TxnError> {
        for root in [old, new] {
            let pending = Self::pending_path(&self.dir, root);
            reject_reparse(&pending)?;
            if pending.try_exists()? {
                return Err(TxnError::Invalid(format!(
                    "{} 有待恢复的编辑，请先打开对应库完成恢复",
                    root.display()
                )));
            }
        }
        let old = old.to_string_lossy();
        let new = new.to_string_lossy();
        let mut moves = Relocations::load(&self.dir)?;
        let mut changed = false;
        let mut occupied = false;
        let mut digest = blake3::Hasher::new();
        serde_json::to_writer(&mut digest, &(&old, &new))?;
        for path in self.months()? {
            for line in BufReader::new(File::open(path)?).lines() {
                let row: Header = serde_json::from_str(&line?)?;
                let current = moves.root(&row);
                if current != old && current != new {
                    continue;
                }
                serde_json::to_writer(&mut digest, &(&row.root, &row.entry.entry_id))?;
                if current == new {
                    occupied = true;
                } else {
                    changed = true;
                    moves
                        .0
                        .entry(row.root)
                        .or_default()
                        .insert(row.entry.entry_id, new.to_string());
                }
            }
        }
        if !changed && !occupied {
            return Ok(None);
        }
        // Only the exact interrupted move can resume. New destination edits,
        // a different source, or a changed mapping invalidate this checkpoint.
        let bytes = serde_json::to_vec(&moves)?;
        let key = digest.update(&bytes).finalize();
        let backup = self.dir.join(format!(".relocations-{key}.bak"));
        reject_reparse(&backup)?;
        if occupied && (changed || !backup.try_exists()?) {
            return Err(TxnError::Invalid(
                "目标库根已有编辑记录，不能混合两个库的历史".into(),
            ));
        }
        Ok(Some(Change {
            backup,
            update: changed.then_some(bytes),
        }))
    }

    fn replace(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut temp = NamedTempFile::new_in(&self.dir)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    fn apply_move<T>(
        &self,
        change: Change,
        commit: impl FnOnce() -> Result<T, IndexError>,
    ) -> Result<T, IndexError> {
        let path = self.dir.join(MAP);
        if let Some(bytes) = change.update {
            // A zero-byte checkpoint means there was no map before this move.
            let prior = match fs::read(&path) {
                Ok(data) => data,
                Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
                Err(e) => return Err(e.into()),
            };
            self.replace(&change.backup, &prior)?;
            sync_dir(&self.dir)?;
            self.replace(&path, &bytes)?;
        }
        let result = sync_dir(&self.dir)
            .map_err(IndexError::from)
            .and_then(|()| commit());
        if let Err(error) = &result {
            let restore = || -> io::Result<()> {
                if fs::metadata(&change.backup)?.len() == 0 {
                    fs::remove_file(&path)?;
                } else {
                    fs::rename(&change.backup, &path)?;
                }
                sync_dir(&self.dir)
            };
            restore().map_err(|e| {
                IndexError::Invalid(format!(
                    "{error}；恢复编辑记录映射失败，请检查 {}：{e}",
                    change.backup.display()
                ))
            })?;
        }
        let _ = fs::remove_file(change.backup);
        result
    }
}

/// Hold the edit lock during verification, but publish the mapping only at commit.
pub(crate) struct EditRelocation {
    journal: Journal,
    change: Option<Change>,
}

impl EditRelocation {
    pub(crate) fn commit(self, commit: impl FnOnce() -> Result<(), IndexError>) -> Result<(), IndexError> {
        match self.change {
            Some(change) => self.journal.apply_move(change, commit),
            None => commit(),
        }
    }
}

impl Index {
    pub(crate) fn prepare_relocation(&self, old: &Path, new: &Path) -> Result<EditRelocation, IndexError> {
        let (old, new) = (dunce::simplified(old), dunce::simplified(new));
        let dir = self.journal_dir()?;
        if dunce::simplified(&resolve_output(&dir)?).starts_with(old) {
            return Err(IndexError::Invalid("编辑日志必须位于原库根之外".into()));
        }
        let invalid = |e: TxnError| IndexError::Invalid(format!("无法重定向编辑记录：{e}"));
        let journal = Journal::open(&dir, new).map_err(invalid)?;
        let change = journal.plan_move(old, new).map_err(invalid)?;
        Ok(EditRelocation { journal, change })
    }
}
