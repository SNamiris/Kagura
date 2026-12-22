use std::{fs, path::Path};

use kagura_core::{
    check::CheckReport,
    index::{AssetDetail, AssetSummary, IndexChanges, SearchPage},
    txn::{EditPatch, EditResult},
};
use ts_rs::{Config, TS};

use crate::{
    commands::{FolderOpened, RecentEdits, SongChildren, TagSuggestions},
    desktop::{LibraryStats, Settings},
    ipc::{ApiError, SortSpec, UiFilters},
};

fn sync_types(actual: &Path, checked_in: &Path, write: bool) {
    if write {
        fs::create_dir_all(checked_in).unwrap();
    }
    for file in fs::read_dir(actual).unwrap() {
        let entry = file.unwrap();
        let target = checked_in.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            sync_types(&entry.path(), &target, write);
        } else {
            // ts-rs can leave a space before a field's multiline documentation.
            let raw = fs::read_to_string(entry.path()).unwrap();
            let mut expected = String::with_capacity(raw.len());
            for line in raw.lines() {
                expected.push_str(line.trim_end());
                expected.push('\n');
            }
            if write {
                fs::write(&target, &expected).unwrap();
            }
            assert_eq!(
                expected,
                fs::read_to_string(&target).unwrap_or_else(|error| panic!(
                    "{}: {error}; run npm run types:generate",
                    target.display()
                )),
                "{} is stale; run npm run types:generate",
                target.display()
            );
        }
    }
}

#[test]
fn command_typescript() {
    fn export(dir: &Path) {
        let config = Config::new().with_out_dir(dir);
        macro_rules! export {
            ($($ty:ty),+) => { $(<$ty>::export_all(&config).unwrap();)+ };
        }
        export!(
            Settings,
            ApiError,
            LibraryStats,
            crate::jobs::parse::ParseStatus,
            crate::jobs::hash::HashStatus,
            crate::commands::duplicates::ExportedReport,
            kagura_core::index::dedup::DedupPage,
            kagura_core::index::dedup::DedupSection,
            kagura_core::index::dedup::DedupOptions,
            IndexChanges,
            UiFilters,
            SortSpec,
            SearchPage,
            AssetDetail,
            AssetSummary,
            CheckReport,
            SongChildren,
            FolderOpened,
            EditPatch,
            EditResult,
            RecentEdits,
            TagSuggestions
        );
    }
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/generated");
    let write = std::env::var("KAGURA_EXPORT_TYPES").as_deref() == Ok("1");
    let temp = tempfile::tempdir().unwrap();
    export(temp.path());
    sync_types(temp.path(), &target, write);
}
