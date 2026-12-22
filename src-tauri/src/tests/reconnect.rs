use std::{fs, path::Path};

use serde_json::json;
use tauri::Manager;

use super::{
    copy_mini_library, create_box, invoke_on, mock_app, mock_window, wait_for_completion, write_empty_motion,
    BOX_DIR, BOX_MANIFEST,
};
use crate::desktop::Desktop;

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
    desktop.open(&root, &scope, false).unwrap();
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
    fs::write(
        db.with_file_name("settings.json"),
        json!({"root":target}).to_string(),
    )
    .unwrap();
    let mut reopened = Desktop::new(db);
    let extra = target.join("Library/other.txt");
    fs::write(&extra, "other").unwrap();
    assert!(reopened.open(&target, &scope, true).is_err());
    fs::remove_file(extra).unwrap();
    reopened.open(&target, &scope, true).unwrap();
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
