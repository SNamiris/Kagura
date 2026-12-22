use std::{fs, path::Path};

use serde_json::json;
use tauri::Manager;

use super::{
    copy_mini_library, create_box, invoke_on, mock_app, mock_window, wait_for_completion, write_empty_motion,
    BOX_DIR, BOX_MANIFEST,
};
use crate::desktop::Desktop;

fn edit_box(desktop: &mut Desktop) -> String {
    let library = desktop.current().unwrap();
    let id = "00000000000000000000000001";
    let detail = library.index.asset_detail(&library.root, id).unwrap().unwrap();
    let patch = serde_json::from_value(json!({"tags":["before-switch"]})).unwrap();
    library
        .index
        .edit_manifest(&library.root, id, patch, &detail.base_hash)
        .unwrap()
        .entry_id
}

#[test]
fn reconnect_open_library_keeps_caches_previews_and_undo_after_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("新库");
    let dir = create_box(&source);
    fs::write(dir.join("preview.png"), b"preview").unwrap();
    write_empty_motion(&dir.join("clip.vmd"));
    let db = tmp.path().join("cache/index.sqlite");
    let app = mock_app();
    let window = mock_window(&app, &db);
    let call = |cmd, body| invoke_on(&window, cmd, body).unwrap();
    let wait = |cmd| wait_for_completion(&window, cmd);
    let stats = call("open_library", json!({"root":source}));
    assert_eq!(wait("parse_status")["processed"], 1);
    let id = "00000000000000000000000001";
    let before = call("get_asset", json!({"id":id}));
    let scope = app.asset_protocol_scope();
    assert!(scope.is_allowed(dir.join("preview.png")));
    let edit = call(
        "edit_asset",
        json!({"id":id,"patch":{"tags":["moving"]},"baseHash":before["base_hash"]}),
    );
    call("start_hash", json!({"threads":1}));
    let hashed = wait("hash_status");
    assert!(hashed["completed_files"].as_u64().unwrap() > 0);
    let report = json!({"options":{},"section":"within","limit":12,"offset":0});
    call("dedup_page", report.clone());
    let stale = invoke_on(
        &window,
        "reconnect_library",
        json!({"source":"old","target":target}),
    )
    .unwrap_err();
    assert_eq!(stale["code"], "library_changed");
    assert!(invoke_on(
        &window,
        "reconnect_library",
        json!({"source":stats["root"],"target":target})
    )
    .is_err());
    assert!(dir.join("preview.png").is_file());
    assert!(!target.exists());
    fs::rename(&source, &target).unwrap();
    let result = call(
        "reconnect_library",
        json!({"source":stats["root"],"target":target}),
    );
    assert!(!source.exists());
    assert_eq!(result["last_scan"], stats["last_scan"]);
    let new_root = crate::ipc::display(&target.canonicalize().unwrap());
    assert_eq!(result["root"], new_root);
    assert_eq!(call("get_settings", json!({}))["root"], new_root);
    assert_eq!(wait("parse_status")["cached"], 1);
    let coverage = call("hash_status", json!({}));
    assert_eq!(coverage["root"], new_root);
    assert_eq!(coverage["completed_files"], hashed["completed_files"]);
    assert_eq!(
        call("dedup_page", report)["summary"]["hashed_files"],
        hashed["completed_files"]
    );
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("preview.png"), b"another library").unwrap();
    assert!(!scope.is_allowed(dir.join("preview.png")));
    let current = call("get_asset", json!({"id":id}));
    assert!(Path::new(current["absolute_path"].as_str().unwrap()).starts_with(&new_root));
    assert!(scope.is_allowed(target.join(BOX_DIR).join("preview.png")));
    assert_eq!(current["motion_info"][0]["max_frame"], 0);
    let mut reopened = Desktop::new(db);
    let saved = reopened.settings().unwrap().root.unwrap();
    reopened.open(Path::new(&saved), &scope, true).unwrap();
    let lib = reopened.current().unwrap();
    assert_eq!(lib.index.hash_all(|_| {}).unwrap().hashed_files, 0);
    assert_eq!(
        lib.index.list_edits(&lib.root, 5).unwrap()[0].entry_id,
        edit["entry_id"]
    );
    lib.index
        .undo_edit(&lib.root, edit["entry_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        fs::read(target.join(BOX_DIR).join("_asset.manifest.json")).unwrap(),
        BOX_MANIFEST
    );
}

#[test]
fn reconnect_a_manually_moved_library_requires_a_matching_inventory() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("old");
    let target = tmp.path().join("moved");
    copy_mini_library(&source);
    let app = mock_app();
    let db = tmp.path().join("cache/index.sqlite");
    let mut original = Desktop::new(db.clone());
    let stats = original
        .open(&source, &app.asset_protocol_scope(), false)
        .unwrap()
        .0;
    let count = original
        .current()
        .unwrap()
        .index
        .hash_all(|_| {})
        .unwrap()
        .hashed_files;
    drop(original);
    let window = mock_window(&app, &db);
    let call = |cmd, body| invoke_on(&window, cmd, body);
    let connect = || call("reconnect_library", json!({"source":stats.root,"target":target}));
    fs::rename(&source, &target).unwrap();
    assert_eq!(
        call("open_library", json!({"root":source,"restore":true})).unwrap_err()["code"],
        "root_missing"
    );
    fs::create_dir(&source).unwrap();
    assert_eq!(
        call("open_library", json!({"root":source,"restore":true})).unwrap_err()["code"],
        "invalid_root"
    );
    fs::create_dir_all(source.join("Library/Models")).unwrap();
    assert!(call("open_library", json!({"root":source,"restore":true})).is_err());
    let extra = target.join("Library/extra.txt");
    fs::write(&extra, "other").unwrap();
    assert!(connect().is_err());
    assert_eq!(call("get_settings", json!({})).unwrap()["root"], stats.root);
    fs::remove_file(extra).unwrap();
    let result = connect().unwrap();
    assert_eq!(
        result["root"],
        crate::ipc::display(&target.canonicalize().unwrap())
    );
    assert_eq!(result["last_scan"], stats.last_scan);
    assert_eq!(call("hash_status", json!({})).unwrap()["completed_files"], count);
    assert!(source.join("Library/Models").is_dir());
    assert!(target.join("Library").exists());
}

#[test]
fn startup_checks_an_interrupted_redirect_before_reusing_the_cache() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("old");
    let target = temp.path().join("moved");
    let dir = create_box(&root);
    fs::write(dir.join("model.txt"), "cached").unwrap();
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let mut desktop = Desktop::new(db.clone());
    let (stats, _) = desktop.open(&root, &scope, false).unwrap();
    let entry = edit_box(&mut desktop);
    assert_eq!(
        desktop
            .current()
            .unwrap()
            .index
            .hash_all(|_| {})
            .unwrap()
            .hashed_files,
        1
    );
    drop(desktop);
    fs::rename(&root, &target).unwrap();
    let settings = db.with_file_name("settings.json");
    let to = crate::ipc::display(&target.canonicalize().unwrap());
    let pending = json!({"root":to,"pending":{"operation":"reconnect","from":stats.root,"to":to}});
    fs::write(&settings, pending.to_string()).unwrap();
    let mut reopened = Desktop::new(db);
    let extra = target.join("Library/other.txt");
    fs::write(&extra, "other").unwrap();
    assert!(reopened.open(&target, &scope, true).is_err());
    assert_eq!(fs::read_to_string(&settings).unwrap(), pending.to_string());
    fs::remove_file(extra).unwrap();
    reopened.open(&target, &scope, true).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(saved, json!({"root":to}));
    let lib = reopened.current().unwrap();
    assert_eq!(lib.index.list_edits(&lib.root, 5).unwrap()[0].entry_id, entry);
    assert_eq!(
        reopened
            .current()
            .unwrap()
            .index
            .hash_all(|_| {})
            .unwrap()
            .cached_files,
        1
    );
}

#[test]
fn interrupted_switch_to_an_identical_copy_does_not_transfer_edit_history() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("original");
    let target = temp.path().join("copy");
    let source = create_box(&root).join("_asset.manifest.json");
    let db = temp.path().join("cache/index.sqlite");
    let settings = db.with_file_name("settings.json");
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let mut desktop = Desktop::new(db.clone());
    let (stats, _) = desktop.open(&root, &scope, false).unwrap();
    let entry = edit_box(&mut desktop);
    drop(desktop);
    let dest = create_box(&target).join("_asset.manifest.json");
    fs::copy(&source, &dest).unwrap();
    fs::File::options()
        .write(true)
        .open(&dest)
        .unwrap()
        .set_modified(fs::metadata(&source).unwrap().modified().unwrap())
        .unwrap();
    let to = crate::ipc::display(&target.canonicalize().unwrap());
    let mut reopened = Desktop::new(db);
    for invalid in [
        json!({"root":to}),
        json!({"root":to,"pending":{"operation":"reconnect","from":"wrong","to":to}}),
        json!({"root":to,"pending":{"operation":"reconnect","from":stats.root,"to":"wrong"}}),
    ] {
        fs::write(&settings, invalid.to_string()).unwrap();
        assert_eq!(
            reopened.open(&target, &scope, true).unwrap_err().code,
            "library_changed"
        );
        assert_eq!(fs::read_to_string(&settings).unwrap(), invalid.to_string());
    }
    let pending = json!({"root":to,"pending":{"operation":"switch","from":stats.root,"to":to}});
    fs::write(&settings, pending.to_string()).unwrap();
    reopened.open(&target, &scope, true).unwrap();
    let lib = reopened.current().unwrap();
    assert!(lib.index.list_edits(&target, 5).unwrap().is_empty());
    assert_eq!(lib.index.list_edits(&root, 5).unwrap()[0].entry_id, entry);
    reopened.open(&root, &scope, false).unwrap();
    reopened
        .current()
        .unwrap()
        .index
        .undo_edit(&root, &entry)
        .unwrap();
    assert_eq!(fs::read(source).unwrap(), BOX_MANIFEST);
    assert_ne!(fs::read(dest).unwrap(), BOX_MANIFEST);
}

#[test]
fn failed_switch_keeps_settings_hashes_parsed_files_and_worker_status() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("original");
    let target = temp.path().join("other");
    write_empty_motion(&create_box(&root).join("clip.vmd"));
    create_box(&target);
    let db = temp.path().join("cache/index.sqlite");
    let lock = db.with_file_name("edits").join(".lock");
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let mut desktop = Desktop::new(db);
    let (stats, _) = desktop.open(&root, &scope, false).unwrap();
    let lib = desktop.current().unwrap();
    assert_eq!(lib.index.hash_all(|_| {}).unwrap().hashed_files, 1);
    assert_eq!(lib.index.parse_files(&root, |_| true).unwrap().processed, 1);
    desktop.hash_inventory().unwrap();
    let before = serde_json::to_value(desktop.hash_jobs.status().unwrap()).unwrap();
    assert_eq!(before["completed_files"], 1);
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    assert_eq!(desktop.open(&target, &scope, false).unwrap_err().code, "edit_io");
    assert_eq!(desktop.settings().unwrap().root, Some(stats.root.clone()));
    assert_eq!(
        serde_json::to_value(desktop.hash_jobs.status().unwrap()).unwrap(),
        before
    );
    let lib = desktop.current().unwrap();
    assert_eq!(lib.stats().unwrap().root, stats.root);
    assert_eq!(
        lib.index
            .hash_coverage_for_library(&root)
            .unwrap()
            .completed_files,
        1
    );
    assert_eq!(lib.index.parse_files(&root, |_| true).unwrap().cached, 1);
}

#[test]
fn reconnect_after_restart_with_no_old_directory_requires_an_existing_cache() {
    let temp = tempfile::tempdir().unwrap();
    let old = temp.path().join("old");
    let new = temp.path().join("new");
    create_box(&old);
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let (stats, _) = Desktop::new(db.clone()).open(&old, &scope, false).unwrap();
    fs::rename(&old, &new).unwrap();
    let mut desktop = Desktop::new(db.clone());
    let backup = db.with_extension("bak");
    fs::rename(&db, &backup).unwrap();
    assert_eq!(
        desktop.reconnect(&stats.root, &new, &scope).unwrap_err().code,
        "index_missing"
    );
    assert!(!db.exists());
    assert_eq!(
        desktop.settings().unwrap().root.as_deref(),
        Some(stats.root.as_str())
    );
    fs::rename(&backup, &db).unwrap();
    let (connected, _) = desktop.reconnect(&stats.root, &new, &scope).unwrap();
    assert_eq!(connected.total, 1);
    assert_eq!(connected.last_scan, stats.last_scan);
    assert!(!old.exists());
    assert_eq!(desktop.settings().unwrap().root, Some(connected.root));
}
