use super::*;

fn fixture(base: &Path) -> (Index, PathBuf, PathBuf) {
    let source = base.join("old");
    let target = base.join("新 库");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mini_library");
    for rel in crate::scan::scan_library_for_check(&fixture).files {
        let dest = source.join(&rel);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(fixture.join(rel), dest).unwrap();
    }
    fs::create_dir_all(source.join("_Duplicates/empty")).unwrap();
    fs::create_dir_all(source.join("_design/migration_runs")).unwrap();
    fs::write(source.join("_design/migration_runs/log"), "old path").unwrap();
    let mut db = Index::open_for_library(base.join("index.sqlite"), &source).unwrap();
    db.set_edits_dir(base.join("edits"));
    db.update(&source).unwrap();
    (db, source, target)
}

#[test]
fn manual_move_changes_only_meta_root_and_survives_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, source, target) = fixture(tmp.path());
    let hashed = db.hash_all(|_| {}).unwrap().hashed_files;
    assert!(hashed > 0);
    db.conn.execute("UPDATE meta SET last_scan=42", []).unwrap();
    let writes = db.conn.total_changes();
    fs::rename(&source, &target).unwrap();
    db.reconnect_library(&source, &target, |_| Ok(())).unwrap();
    assert_eq!(db.conn.total_changes() - writes, 1);
    assert_eq!(db.library_meta().unwrap().unwrap().last_scan, 42);
    assert!(!source.exists());
    assert!(target.join("_Duplicates/empty").is_dir());
    assert_eq!(
        fs::read(target.join("_design/migration_runs/log")).unwrap(),
        b"old path"
    );
    assert_eq!(db.search("Box", &Default::default(), 10, 0).unwrap().total, 1);
    drop(db);
    let mut db = Index::open_for_library(tmp.path().join("index.sqlite"), &target).unwrap();
    assert_eq!(db.resume(&target).unwrap(), crate::index::IndexChanges::default());
    assert_eq!(db.hash_all(|_| {}).unwrap().cached_files, hashed);
}

#[test]
fn retained_original_and_failed_save_leave_both_directories_intact() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, source, target) = fixture(tmp.path());
    let original = db.library_meta().unwrap().unwrap().root;
    for dest in [
        tmp.path(),
        &source,
        &source.join("Library"),
        &target,
        Path::new("relative"),
    ] {
        assert!(db.reconnect_library(&source, dest, |_| panic!()).is_err());
    }
    for rel in crate::scan::scan_library_for_check(&source).files {
        let from = source.join(&rel);
        let to = target.join(rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(&from, &to).unwrap();
        fs::File::options()
            .write(true)
            .open(to)
            .unwrap()
            .set_modified(fs::metadata(from).unwrap().modified().unwrap())
            .unwrap();
    }
    let note = target.join("user.txt");
    fs::write(&note, "keep").unwrap();
    let err = db
        .reconnect_library(&source, &target, |_| {
            Err(IndexError::Invalid("settings unavailable".into()))
        })
        .unwrap_err();
    assert_eq!(err.to_string(), "settings unavailable");
    assert_eq!(db.library_meta().unwrap().unwrap().root, original);
    db.reconnect_library(&source, &target, |_| Ok(())).unwrap();
    assert_eq!(fs::read(note).unwrap(), b"keep");
    assert!(source
        .join("Library/Models/Props/Builder/Box/model.txt")
        .is_file());
    assert!(source.join("_design/migration_runs/log").is_file());
    assert!(!target.join("_design").exists());
    assert!(db.reconnect_library(&source, &target, |_| panic!()).is_err());
}

#[test]
fn mismatched_manifest_or_payload_cannot_reuse_cached_hashes() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, source, target) = fixture(tmp.path());
    let original = db.library_meta().unwrap().unwrap().root;
    fs::rename(&source, &target).unwrap();
    let dir = target.join("Library/Models/Props/Builder/Box");
    let manifest = dir.join("_asset.manifest.json");
    let before = fs::read(&manifest).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&before).unwrap();
    value["note"] = "changed".into();
    fs::write(&manifest, serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(db.reconnect_library(&source, &target, |_| panic!()).is_err());
    fs::write(manifest, before).unwrap();
    let file = dir.join("model.txt");
    let meta = fs::metadata(&file).unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    assert!(db.reconnect_library(&source, &target, |_| panic!()).is_err());
    fs::write(&file, vec![0; meta.len() as usize + 1]).unwrap();
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(meta.modified().unwrap())
        .unwrap();
    assert!(db.reconnect_library(&source, &target, |_| panic!()).is_err());
    assert_eq!(db.library_meta().unwrap().unwrap().root, original);
}

#[test]
fn reconnect_never_initializes_or_replaces_an_old_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let (db, source, _) = fixture(tmp.path());
    let path = tmp.path().join("index.sqlite");
    let missing = tmp.path().join("missing.sqlite");
    assert!(Index::open_existing_for_library(&missing, &source).is_err());
    assert!(!missing.exists());
    db.conn.pragma_update(None, "user_version", 1).unwrap();
    assert!(Index::open_existing_for_library(&path, &source).is_err());
    assert_eq!(db.search("Box", &Default::default(), 10, 0).unwrap().total, 1);
}
