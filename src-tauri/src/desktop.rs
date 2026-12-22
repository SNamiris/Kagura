use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use kagura_core::index::{AssetSummary, Index, IndexError};
use serde::{Deserialize, Serialize};
use tauri::scope::fs::Scope;

mod reports;
pub(crate) use reports::ReportRequest;

use crate::{
    ipc::{display, ApiError, Reply},
    jobs::{
        hash::HashJobs,
        parse::{ParseJobs, ParsePhase},
    },
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct Settings {
    pub root: Option<String>,
}

// Only the desktop reads this field. The public settings command still returns { root }.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Switch,
    Reconnect,
}

#[derive(Serialize, Deserialize)]
struct Transition {
    operation: Operation,
    from: String,
    to: String,
}

#[derive(Serialize, Deserialize)]
struct Selection {
    root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending: Option<Transition>,
}

impl Selection {
    fn encode(root: &Path, change: Option<(Operation, &str)>) -> serde_json::Result<Vec<u8>> {
        let root = display(root);
        let pending = change.map(|(operation, from)| Transition {
            operation,
            from: from.to_owned(),
            to: root.clone(),
        });
        let mut bytes = serde_json::to_vec_pretty(&Self { root, pending })?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct LibraryStats {
    pub root: String,
    pub total: usize,
    #[cfg_attr(test, ts(type = "number"))]
    pub last_scan: i64,
    pub counts: BTreeMap<String, usize>,
    pub unknown_author: BTreeMap<String, usize>,
    pub unknown_composer: usize,
    pub explicit_license: BTreeMap<String, usize>,
}

pub(crate) struct Library {
    reports: reports::ReportCache,
    pub root: PathBuf,
    pub index: Index,
    granted_previews: bool,
}

impl Library {
    fn new(root: PathBuf, index: Index) -> Self {
        Self {
            root,
            index,
            reports: Default::default(),
            granted_previews: false,
        }
    }

    pub fn stats(&self) -> Reply<LibraryStats> {
        let stats = self.index.stats()?;
        let meta = self
            .index
            .library_meta()?
            .ok_or_else(|| ApiError::new("library_closed", "请先打开资产库"))?;
        Ok(LibraryStats {
            root: display(&self.root),
            total: stats.counts.values().sum(),
            last_scan: meta.last_scan,
            counts: stats.counts,
            unknown_author: stats.unknown_author,
            unknown_composer: stats.unknown_composer,
            explicit_license: stats.explicit_license,
        })
    }

    pub fn authorize_previews(&mut self, scope: &Scope, items: &mut [AssetSummary]) -> Reply<()> {
        self.index.load_previews(&self.root, items)?;
        for item in items {
            self.grant_preview(scope, item)?;
        }
        Ok(())
    }

    pub fn grant_preview(&mut self, scope: &Scope, item: &AssetSummary) -> Reply<()> {
        if let Some(path) = &item.preview_path {
            if !scope.is_allowed(path) {
                scope
                    .allow_file(path)
                    .map_err(|e| ApiError::new("preview_scope", e))?;
            }
            self.granted_previews = true;
        }
        Ok(())
    }

    fn revoke_previews(&self, scope: &Scope) -> Reply<()> {
        if self.granted_previews {
            // Tauri gives forbidden patterns precedence for the lifetime of this process.
            scope
                .forbid_directory(self.root.join("Library"), true)
                .map_err(|e| ApiError::new("preview_scope", e))?;
        }
        Ok(())
    }
}

pub(crate) struct Desktop {
    pub hash_jobs: HashJobs,
    pub parse_jobs: ParseJobs,
    database: PathBuf,
    settings: PathBuf,
    active: Option<Library>,
}

impl Desktop {
    pub fn new(database: PathBuf) -> Self {
        Self {
            settings: database.with_file_name("settings.json"),
            parse_jobs: Default::default(),
            hash_jobs: Default::default(),
            database,
            active: None,
        }
    }

    fn settings_bytes(&self) -> Reply<Option<Vec<u8>>> {
        match fs::read(&self.settings) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(ApiError::new("settings_read", e)),
        }
    }

    pub fn settings(&self) -> Reply<Settings> {
        self.settings_bytes()?
            .map(|bytes| serde_json::from_slice(&bytes))
            .transpose()
            .map(Option::unwrap_or_default)
            .map_err(|e| ApiError::new("settings_invalid", e))
    }

    fn write_settings(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let dir = path.parent().expect("settings has a parent");
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }

    fn save_settings(&self, bytes: &[u8]) -> Reply<()> {
        Self::write_settings(&self.settings, bytes).map_err(|e| ApiError::new("settings_write", e))
    }

    fn restore_settings(&self, written: &[u8], previous: Option<&[u8]>) -> Reply<()> {
        if self.settings_bytes()?.as_deref() != Some(written) {
            return Err(ApiError::new(
                "library_changed",
                "库设置已被修改，无法恢复先前的设置",
            ));
        }
        match previous {
            Some(bytes) => self.save_settings(bytes),
            None => fs::remove_file(&self.settings).map_err(|e| ApiError::new("settings_write", e)),
        }
    }

    // A crash after SQLite commit can leave a pending marker. Once meta.root matches,
    // the marker is inert and can be cleared on the next successful open.
    fn finish_transition(path: &Path, expected: &[u8], root: &Path) {
        if fs::read(path).is_ok_and(|bytes| bytes == expected) {
            if let Ok(bytes) = Selection::encode(root, None) {
                let _ = Self::write_settings(path, &bytes);
            }
        }
    }

    fn require_idle(&self) -> Reply<()> {
        if self.hash_jobs.status()?.phase.active() {
            return Err(ApiError::new(
                "hash_busy",
                "请先在「重复」中暂停哈希任务，等待读取结束后重试",
            ));
        }
        if self.parse_jobs.status()?.phase == ParsePhase::Running {
            return Err(ApiError::new("parse_busy", "请等待模型与动作解析完成后重试"));
        }
        Ok(())
    }

    pub fn current(&mut self) -> Reply<&mut Library> {
        self.active
            .as_mut()
            .ok_or_else(|| ApiError::new("library_closed", "请先打开资产库"))
    }

    pub fn database(&self) -> &Path {
        &self.database
    }

    pub fn hash_inventory(&self) -> Reply<()> {
        if let Some(lib) = &self.active {
            self.hash_jobs
                .inventory(&lib.root, &lib.index.hash_coverage_for_library(&lib.root)?)?;
        }
        Ok(())
    }

    pub fn parse_background<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) -> Reply<()> {
        let lib = self
            .active
            .as_ref()
            .ok_or_else(|| ApiError::new("library_closed", "请先打开资产库"))?;
        self.parse_jobs
            .start(app.clone(), lib.root.clone(), self.database.clone())
    }

    /// Returns true when reopening a library whose previous preview permissions were revoked.
    pub fn open(&mut self, root: &Path, scope: &Scope, restore: bool) -> Reply<(LibraryStats, bool)> {
        let root = root.canonicalize().map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                ApiError::new("root_missing", format!("找不到库根 {}", display(root)))
            } else {
                ApiError::new("invalid_root", e)
            }
        })?;
        if !root.join("Library").is_dir() {
            return Err(ApiError::new(
                "invalid_root",
                "请选择包含 Library 子目录的库根目录",
            ));
        }
        // No old worker may still be committing to this database during activation.
        self.require_idle()?;
        let previous = self.settings_bytes()?;
        let saved = previous
            .as_deref()
            .and_then(|raw| serde_json::from_slice::<Selection>(raw).ok());
        let target = display(&root);
        let changed = saved.as_ref().is_none_or(|s| s.root != target);
        if restore && changed {
            return Err(ApiError::new("library_changed", "已保存的库根已变更，请重新打开"));
        }
        let pending = saved.as_ref().and_then(|s| s.pending.as_ref());
        let mut index = if restore && (self.database.is_file() || pending.is_some()) {
            Index::open_existing_for_library(&self.database, &root)?
        } else {
            Index::open_for_library(&self.database, &root)?
        };
        index.set_edits_dir(self.settings.with_file_name("edits"));
        let meta = index.library_meta()?;
        let indexed = meta.as_ref().map(|m| m.root.as_str());
        let source = indexed.filter(|s| *s != target);
        // An identical copy is still a separate library. Only an explicit, matching
        // reconnect may transfer edit history. Preserve ambiguous legacy caches.
        let resume = match (restore, indexed, pending) {
            (false, _, _) | (true, None, None) => None,
            (true, Some(path), _) if path == target => None,
            (true, Some(from), Some(change)) if change.from == from && change.to == target => {
                Some(change.operation)
            }
            _ => {
                return Err(ApiError::new(
                    "library_changed",
                    "无法确认上次切库的操作，请手动选择库文件夹",
                ));
            }
        };
        let written = if !restore && (changed || pending.is_some() || source.is_some()) {
            let bytes = Selection::encode(&root, source.map(|from| (Operation::Switch, from)))
                .map_err(|e| ApiError::new("settings_write", e))?;
            self.save_settings(&bytes)?;
            Some(bytes)
        } else {
            None
        };
        let ready = match (resume, source) {
            (Some(Operation::Reconnect), Some(from)) => index
                .reconnect_library(Path::new(from), &root, |_| Ok(()))
                .map(|_| ())
                .map_err(ApiError::from),
            _ => index
                .update_and_recover(&root, restore && resume.is_none())
                .map_err(ApiError::from),
        };
        if let Err(error) = ready {
            if let Some(bytes) = &written {
                self.restore_settings(bytes, previous.as_deref())?;
            }
            return Err(error);
        }
        if (restore && pending.is_some()) || (!restore && source.is_some()) {
            if let Some(bytes) = written.as_deref().or(previous.as_deref()) {
                Self::finish_transition(&self.settings, bytes, &root);
            }
        }
        let mut library = Library::new(root, index);
        let mut restart = false;
        if let Some(old) = &self.active {
            if old.root == library.root {
                library.granted_previews = old.granted_previews;
            } else {
                // The database has committed. Restart to drop stale permissions on failure.
                restart = old.revoke_previews(scope).is_err();
            }
        }
        restart |= scope.is_forbidden(library.root.join("Library"));
        let result = library.stats()?;
        self.active = Some(library);
        self.hash_inventory()?;
        Ok((result, restart))
    }

    pub fn reconnect(&mut self, source: &str, target: &Path, scope: &Scope) -> Reply<(LibraryStats, bool)> {
        let changed = || ApiError::new("library_changed", "当前库根已变更，请重新确认路径");
        let previous = self.settings_bytes()?.ok_or_else(changed)?;
        if serde_json::from_slice::<Settings>(&previous)
            .ok()
            .and_then(|s| s.root)
            .as_deref()
            != Some(source)
        {
            return Err(changed());
        }
        self.require_idle()?;

        // A missing root cannot be opened at startup. Never run open/update on a
        // proposed replacement until it has been compared to the original cache.
        let mut offline = None;
        let lib = match &mut self.active {
            Some(lib) if display(&lib.root) == source => lib,
            Some(_) => return Err(changed()),
            None => {
                if !self.database.is_file() {
                    return Err(ApiError::new(
                        "index_missing",
                        "找不到原索引，请使用「打开其他库」",
                    ));
                }
                let mut index = Index::open_existing_for_library(&self.database, target)?;
                index.set_edits_dir(self.settings.with_file_name("edits"));
                offline.insert(Library::new(PathBuf::from(source), index))
            }
        };
        let mut library = lib.stats()?;
        let coverage = lib.index.hash_coverage()?;
        let mut saved = None;
        let save = |path: &Path| {
            if fs::read(&self.settings)? != previous {
                return Err(IndexError::Invalid("核对期间库设置已被修改".into()));
            }
            let bytes = Selection::encode(path, Some((Operation::Reconnect, source)))?;
            Self::write_settings(&self.settings, &bytes)?;
            saved = Some(bytes);
            Ok(())
        };
        let destination = match lib.index.reconnect_library(&lib.root, target, save) {
            Ok(path) => path,
            Err(error) => {
                if let Some(bytes) = &saved {
                    self.restore_settings(bytes, Some(&previous))?;
                }
                return Err(ApiError::new(
                    "reconnect_failed",
                    format!("无法重定向库根：{error}"),
                ));
            }
        };
        if let Some(bytes) = saved {
            Self::finish_transition(&self.settings, &bytes, &destination);
        }
        library.root = display(&destination);
        // Reconnection is committed. Restart if the old permissions could not be revoked.
        let restart = lib.revoke_previews(scope).is_err() || scope.is_forbidden(destination.join("Library"));
        lib.root = destination;
        lib.reports = Default::default();
        lib.granted_previews = false;
        self.hash_jobs.inventory(&lib.root, &coverage)?;
        if offline.is_some() {
            self.active = offline;
        }
        Ok((library, restart))
    }
}
