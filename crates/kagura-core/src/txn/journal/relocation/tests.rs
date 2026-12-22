use super::*;
use tempfile::tempdir;

const ID: &str = "00000000000000000000000002";
const STAGE: &str = "Library/Stages/Artist/Hall";
const MANIFEST: &str = "_asset.manifest.json";

fn empty(base: &Path, name: &str) -> PathBuf {
    let root = base.join(name);
    fs::create_dir(&root).unwrap();
    dunce::canonicalize(root).unwrap()
}

fn edited(base: &Path, name: &str) -> (Index, PathBuf, String) {
    let root = empty(base, name);
    let stage = root.join(STAGE);
    fs::create_dir_all(&stage).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mini_library")
        .join(STAGE);
    for file in [MANIFEST, "stage.txt"] {
        fs::copy(fixture.join(file), stage.join(file)).unwrap();
    }
    let mut index = Index::open_for_library(base.join(format!("{name}.sqlite")), &root).unwrap();
    index.set_edits_dir(base.join("edits"));
    index.update(&root).unwrap();
    let original = fs::read(stage.join(MANIFEST)).unwrap();
    let patch = serde_json::from_value(serde_json::json!({"note": name})).unwrap();
    let hash = blake3::hash(&original).to_hex();
    let entry = index.edit_manifest(&root, ID, patch, hash.as_str()).unwrap();
    (index, root, entry.entry_id)
}

#[test]
fn only_moved_entries_follow_the_library_including_undo() {
    let temp = tempdir().unwrap();
    let base = temp.path();
    let (mut index, from, entry) = edited(base, "original");
    let (mut other, foreign, unrelated) = edited(base, "another");
    let to = base.join("新目录");
    fs::rename(&from, &to).unwrap();
    index.reconnect_library(&from, &to, |_| Ok(())).unwrap();
    let history = index.list_edits(&to, 10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].entry_id, entry);
    assert!(index.undo_edit(&to, &unrelated).is_err());
    assert_eq!(other.list_edits(&foreign, 10).unwrap()[0].entry_id, unrelated);

    // Reusing the old path must not expose the migrated records.
    fs::create_dir(&from).unwrap();
    assert!(index.list_edits(&from, 10).unwrap().is_empty());
    index.undo_edit(&to, &entry).unwrap();
    assert!(index.list_edits(&to, 10).unwrap()[0].undone);
    assert!(index.list_edits(&from, 10).unwrap().is_empty());
    fs::rename(to.join("Library"), from.join("Library")).unwrap();
    index.reconnect_library(&to, &from, |_| Ok(())).unwrap();
    assert!(index.list_edits(&from, 10).unwrap()[0].undone);
}

#[test]
fn pending_at_either_end_or_existing_destination_history_blocks_reconnect() {
    let temp = tempdir().unwrap();
    let base = temp.path();
    let (mut index, from, entry) = edited(base, "source");
    let to = empty(base, "target");
    fs::rename(from.join("Library"), to.join("Library")).unwrap();
    let edits = base.join("edits");
    for root in [&from, &to] {
        let pending = Journal::pending_path(&edits, root);
        fs::write(&pending, b"unfinished").unwrap();
        let err = index
            .reconnect_library(&from, &to, |_| unreachable!())
            .unwrap_err();
        assert!(err.to_string().contains("待恢复"));
        assert_eq!(fs::read(&pending).unwrap(), b"unfinished");
        fs::remove_file(pending).unwrap();
    }
    let (_, occupied, _) = edited(base, "occupied");
    fs::rename(&occupied, base.join("away")).unwrap();
    fs::rename(&to, &occupied).unwrap();
    let err = index
        .reconnect_library(&from, &occupied, |_| unreachable!())
        .unwrap_err();
    assert!(err.to_string().contains("已有编辑记录"));
    assert_eq!(index.list_edits(&from, 10).unwrap()[0].entry_id, entry);
}

#[test]
fn failed_commit_restores_previous_mapping_or_its_absence() {
    let temp = tempdir().unwrap();
    let base = temp.path();
    let (mut index, from, entry) = edited(base, "a");
    let to = empty(base, "b");
    let next = empty(base, "c");
    let map = base.join("edits").join(MAP);
    let fail = || Err(IndexError::Invalid("test commit error".into()));
    assert!(index
        .prepare_relocation(&from, &to)
        .unwrap()
        .commit(fail)
        .is_err());
    assert!(!map.exists());
    assert_eq!(index.list_edits(&from, 10).unwrap()[0].entry_id, entry);
    fs::rename(from.join("Library"), to.join("Library")).unwrap();
    index.reconnect_library(&from, &to, |_| Ok(())).unwrap();
    let before = fs::read(&map).unwrap();
    assert!(index
        .prepare_relocation(&to, &next)
        .unwrap()
        .commit(fail)
        .is_err());
    assert_eq!(fs::read(map).unwrap(), before);
    index.undo_edit(&to, &entry).unwrap();
}

#[test]
fn interrupted_map_publication_allows_only_the_original_move_to_resume() {
    let temp = tempdir().unwrap();
    let base = temp.path();
    let (mut index, from, entry) = edited(base, "a");
    let to = empty(base, "b");
    let edits = base.join("edits");
    let journal = Journal::open(&edits, &to).unwrap();
    let change = journal.plan_move(&from, &to).unwrap().unwrap();
    journal.replace(&change.backup, b"").unwrap();
    journal
        .replace(&edits.join(MAP), &change.update.unwrap())
        .unwrap();
    drop(journal);
    let other = empty(base, "other");
    assert!(index.prepare_relocation(&other, &to).is_err());
    fs::rename(from.join("Library"), to.join("Library")).unwrap();
    index.reconnect_library(&from, &to, |_| Ok(())).unwrap();
    assert!(!change.backup.exists());
    index.undo_edit(&to, &entry).unwrap();
}
