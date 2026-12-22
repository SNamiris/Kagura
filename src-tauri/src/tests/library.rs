use std::{fs, path::Path};

use kagura_core::index::IndexChanges;
use serde_json::json;
use tauri::Manager;

use super::{copy_mini_library, create_box, invoke_on, mini_library, mock_app, mock_window};
use crate::desktop::Desktop;

#[test]
fn library_commands_use_the_mini_library_and_reject_external_paths() {
    let temp = tempfile::tempdir().unwrap();
    let root = mini_library();
    let database = temp.path().join("appdata/index.sqlite");
    let app = mock_app();
    let window = mock_window(&app, &database);
    let invoke = |cmd, body| invoke_on(&window, cmd, body);
    assert_eq!(invoke("get_settings", json!({})).unwrap(), json!({"root": null}));
    assert_eq!(invoke("stats", json!({})).unwrap_err()["code"], "library_closed");
    let invalid = invoke("open_library", json!({"root": root, "restore": "true"})).unwrap_err();
    assert_eq!(invalid["code"], "invalid_argument", "{invalid}");
    assert!(invalid["message"].as_str().unwrap().contains("restore"));
    assert!(!database.exists());
    let library = invoke("open_library", json!({"root": root})).unwrap();
    assert_eq!(library["total"], 5);
    assert!(database.is_file());
    assert_eq!(
        invoke("get_settings", json!({})).unwrap()["root"],
        library["root"]
    );
    let page = invoke(
        "search",
        json!({
            "query":"Box", "filters":{}, "sort":{"field":"name","descending":false}, "limit":200, "offset":0
        }),
    )
    .unwrap();
    assert_eq!(page["total"], 1);
    let asset = invoke("get_asset", json!({"id":page["items"][0]["id"]})).unwrap();
    assert_eq!(asset["manifest"]["key"]["name"], "Box");
    assert!(asset["file_count"].as_u64().unwrap() > 0);
    assert!(Path::new(asset["absolute_path"].as_str().unwrap())
        .join("_asset.manifest.json")
        .is_file());
    for bad in ["../escape", "C:\\Windows", "00000000000000000000000999"] {
        assert_eq!(
            invoke("open_folder", json!({"id":bad})).unwrap_err()["code"],
            "asset_not_found"
        );
    }
    for malformed in [json!({"path":"C:\\Windows"}), json!({"id":42})] {
        let error = invoke("open_folder", malformed).unwrap_err();
        assert_eq!(error["code"], "invalid_argument");
        assert!(error["message"].as_str().unwrap().contains("id"));
    }
    let id = &asset["summary"]["id"];
    assert_eq!(
        invoke("open_copy_folder", json!({"id":id,"rel":"missing/file.txt"})).unwrap_err()["code"],
        "file_not_found"
    );
    assert_eq!(
        invoke("open_copy_folder", json!({"id":id,"rel":"../escape.txt"})).unwrap_err()["code"],
        "index_error"
    );
    assert_eq!(
        invoke("rescan", json!({})).unwrap(),
        serde_json::to_value(IndexChanges::default()).unwrap()
    );
    super::wait_for_completion(&window, "parse_status");
    let empty = temp.path().join("not-a-library");
    fs::create_dir(&empty).unwrap();
    assert_eq!(
        invoke("open_library", json!({"root":empty})).unwrap_err()["code"],
        "invalid_root"
    );
    let bad_stage = empty.join("Library/Stages/Artist/Stage");
    fs::create_dir_all(&bad_stage).unwrap();
    fs::write(bad_stage.join("_asset.manifest.json"), "{").unwrap();
    assert!(invoke("open_library", json!({"root":empty})).is_err());
    assert_eq!(invoke("stats", json!({})).unwrap()["root"], library["root"]);
    assert_eq!(
        invoke("get_settings", json!({})).unwrap()["root"],
        library["root"]
    );
    let settings = database.with_file_name("settings.json");
    fs::write(&settings, b"broken settings\n").unwrap();
    assert_eq!(
        invoke("get_settings", json!({})).unwrap_err()["code"],
        "settings_invalid"
    );
    assert!(invoke("open_library", json!({"root":empty})).is_err());
    assert_eq!(fs::read(&settings).unwrap(), b"broken settings\n");
    invoke("open_library", json!({"root":root})).unwrap();
    assert_eq!(
        invoke("get_settings", json!({})).unwrap()["root"],
        library["root"]
    );
}

#[test]
fn song_children_lists_only_the_requested_song_and_grants_its_preview() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("mmd");
    copy_mini_library(&root);
    let motion = root.join("Library/Motions/Beat(Live)_Composer/motion_Animator_take");
    let preview = motion.join("preview.png");
    fs::write(&preview, b"preview").unwrap();
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
    let scope = app.asset_protocol_scope();
    let invoke = |cmd, body| invoke_on(&window, cmd, body);
    invoke("open_library", json!({"root": root})).unwrap();

    let song = "00000000000000000000000003";
    let child = "00000000000000000000000004";
    let invalid = invoke("song_children", json!({"songId": 42})).unwrap_err();
    assert_eq!(invalid["code"], "invalid_argument");
    assert_eq!(
        invoke("song_children", json!({"songId": child})).unwrap(),
        json!([])
    );
    assert!(!scope.is_allowed(&preview));
    let children = invoke("song_children", json!({"songId": song})).unwrap();
    assert_eq!(children.as_array().unwrap().len(), 1);
    assert_eq!(children[0]["id"], child);
    assert_eq!(children[0]["asset_type"], "motion_part");
    assert_eq!(children[0]["part"], "motion");
    assert_eq!(
        children[0]["preview_path"],
        crate::ipc::display(&preview.canonicalize().unwrap())
    );
    assert!(scope.is_allowed(&preview));
    assert!(!scope.is_allowed(motion.join("walk.txt")));
}

#[test]
fn run_check_reports_missing_files_without_a_rescan() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("mmd");
    copy_mini_library(&root);
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
    let check = || invoke_on(&window, "run_check", json!({}));
    assert_eq!(check().unwrap_err()["code"], "library_closed");
    invoke_on(&window, "open_library", json!({"root": root})).unwrap();
    let clean = check().unwrap();
    assert_eq!(clean["counts"]["song"], 1);
    assert_eq!(clean["findings"], json!([]));

    let song = "Library/Motions/Beat(Live)_Composer";
    fs::remove_file(root.join(song).join("_AuDiO/track.txt")).unwrap();
    let report = check().unwrap();
    assert_eq!(report["check_counts"]["files_exist"], 1);
    let issue = &report["findings"][0];
    assert_eq!(issue["check"], "files_exist");
    assert_eq!(issue["path"], song);
    assert!(issue["detail"].as_str().unwrap().contains("audio[0].file"));
}

#[test]
fn editing_commands_roundtrip_through_ipc() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("mmd");
    copy_mini_library(&root);
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("appdata/index.sqlite"));
    let invoke = |cmd, body| invoke_on(&window, cmd, body);
    invoke("open_library", json!({"root":root})).unwrap();
    let id = "00000000000000000000000001";
    let detail = invoke("get_asset", json!({"id":id})).unwrap();
    let base = &detail["base_hash"];
    let original_path = Path::new(detail["absolute_path"].as_str().unwrap()).join("_asset.manifest.json");
    let original = fs::read(&original_path).unwrap();
    assert_eq!(base.as_str().unwrap().len(), 64);
    assert!(invoke("edit_asset", json!({"id":id,"patch":{"key":{}},"baseHash":base})).is_err());
    let patch = json!({"tags":["ipc-test"],"rating":4,"note":"一行\n二行","source":{"url":"https://example.org/asset"}});
    let result = invoke("edit_asset", json!({"id":id,"patch":patch,"baseHash":base})).unwrap();
    let saved = invoke("get_asset", json!({"id":id})).unwrap();
    assert_eq!(saved["base_hash"], result["new_hash"]);
    assert_eq!(saved["manifest"]["source"]["url"], patch["source"]["url"]);
    assert_eq!(saved["summary"]["rating"], 4);
    assert_eq!(
        invoke("suggest_tags", json!({"query":"ipc","limit":10})).unwrap(),
        json!(["ipc-test"])
    );
    let conflict = invoke(
        "edit_asset",
        json!({"id":id,"patch":{"note":"stale"},"baseHash":base}),
    )
    .unwrap_err();
    assert_eq!(conflict["code"], "conflict");
    let history = invoke("list_edits", json!({"limit":5})).unwrap();
    assert_eq!(history[0]["entry_id"], result["entry_id"]);
    let undone = invoke("undo_edit", json!({"entryId":result["entry_id"]})).unwrap();
    assert_eq!(&undone["new_hash"], base);
    assert_eq!(fs::read(original_path).unwrap(), original);
    assert_eq!(
        invoke("get_asset", json!({"id":id})).unwrap()["manifest"],
        detail["manifest"]
    );
    assert_eq!(
        invoke("suggest_tags", json!({"query":"ipc","limit":10})).unwrap(),
        json!([])
    );
    assert_eq!(
        invoke("list_edits", json!({"limit":1})).unwrap()[0]["undone"],
        true
    );
}

#[test]
fn preview_permissions_apply_to_only_the_active_library() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("first");
    let dir = create_box(&root);
    fs::write(dir.join("preview.png"), b"preview bytes").unwrap();
    fs::write(dir.join("private.txt"), b"private").unwrap();
    let other = temp.path().join("other");
    fs::create_dir_all(other.join("Library")).unwrap();
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let mut desktop = Desktop::new(temp.path().join("cache/index.sqlite"));
    assert!(!desktop.open(&root, &scope, false).unwrap().1);
    assert!(!scope.is_allowed(dir.join("preview.png")));
    let library = desktop.current().unwrap();
    let mut page = library.index.search("", &Default::default(), 200, 0).unwrap();
    library.authorize_previews(&scope, &mut page.items).unwrap();
    assert!(scope.is_allowed(dir.join("preview.png")));
    assert!(!scope.is_allowed(dir.join("private.txt")));
    assert!(!desktop.open(&other, &scope, false).unwrap().1);
    assert!(!scope.is_allowed(dir.join("preview.png")));
    assert!(desktop.open(&root, &scope, false).unwrap().1);
}
