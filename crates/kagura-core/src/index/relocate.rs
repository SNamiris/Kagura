//! Rebind an existing cache after a manual move. Neither library directory is modified.
use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::TransactionBehavior;

use super::{outside_library, store, Index, IndexError};
use crate::scan::is_reparse;

type Result<T> = std::result::Result<T, IndexError>;

#[cfg(test)]
mod tests;

fn directory(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || is_reparse(&meta) {
        return Err(IndexError::Invalid(format!("需要普通目录：{}", path.display())));
    }
    Ok(())
}

// Compare the complete inventory without reading or hashing payload contents.
fn verify_existing(tx: &rusqlite::Transaction<'_>, target: &Path) -> Result<()> {
    let scan = crate::scan::scan_for_update(target, &Default::default());
    store::validate_report(&scan)?;
    let matches: bool = tx.query_row(
        "SELECT path_digest=? AND (SELECT count(*) FROM assets)=? FROM parse_state WHERE id=1",
        rusqlite::params![store::path_digest(&scan.stamps), scan.records.len() as i64],
        |row| row.get(0),
    )?;
    if !matches || scan.records.is_empty() {
        return Err(IndexError::Invalid(
            "资产数量或相对路径与原索引不符，请确认选中了完整搬迁的原库".into(),
        ));
    }
    let mut manifest =
        tx.prepare("SELECT EXISTS(SELECT 1 FROM assets WHERE rel_dir=? AND manifest_json=?)")?;
    for record in scan.records {
        let same: bool = manifest.query_row([&record.dir, &serde_json::to_string(&record.value)?], |r| {
            r.get(0)
        })?;
        if !same {
            return Err(IndexError::Invalid(format!(
                "资产清单与原索引不符：{}",
                record.dir
            )));
        }
    }
    let mut files =
        tx.prepare("SELECT rel_dir || '/' || rel, mtime, size FROM files JOIN assets ON asset_id=id")?;
    let mut rows = files.query([])?;
    while let Some(row) = rows.next()? {
        let path: String = row.get(0)?;
        if scan.stamps.get(&path) != Some(&(row.get(1)?, row.get(2)?)) {
            return Err(IndexError::Invalid(format!(
                "文件大小或修改时间与原索引不符：{path}"
            )));
        }
    }
    Ok(())
}

impl Index {
    /// The old root may be missing, empty or retained as a backup. If committing
    /// fails after persist succeeds, the caller must restore the previous settings.
    pub fn reconnect_library(
        &mut self,
        previous: &Path,
        target: &Path,
        persist: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<PathBuf> {
        let stored: String = self
            .conn
            .query_row("SELECT root FROM meta WHERE id=1", [], |row| row.get(0))?;
        let source = Path::new(&stored);
        if dunce::simplified(source) != dunce::simplified(previous) {
            return Err(IndexError::Invalid("原库根与索引不一致，请检查库设置".into()));
        }
        if !target.is_absolute() {
            return Err(IndexError::Invalid("库根必须使用绝对路径".into()));
        }
        directory(target)?;
        let target = target.canonicalize()?;
        if target == source {
            return Err(IndexError::Invalid("请选择与原库根不同的文件夹".into()));
        }
        outside_library(&self.path, &target)?;
        if !target.join("Library").is_dir() {
            return Err(IndexError::Invalid("请选择包含 Library 子目录的新库根".into()));
        }
        let new_root = target
            .to_str()
            .ok_or_else(|| IndexError::Invalid("库根路径编码无效".into()))?;
        let edits = self.prepare_relocation(source, &target)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        verify_existing(&tx, &target)?;
        if tx.execute(
            "UPDATE meta SET root=? WHERE id=1 AND root=?",
            [new_root, &stored],
        )? != 1
        {
            return Err(IndexError::Invalid("索引已切换至其他库，已停止重定向".into()));
        }
        persist(&target)?;
        edits.commit(|| Ok(tx.commit()?))?;
        Ok(target)
    }
}
