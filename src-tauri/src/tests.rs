use std::{fs, path::Path, sync::Mutex};

use kagura_core::{
    check::CheckReport,
    index::{AssetDetail, AssetSummary, IndexChanges, SearchPage},
    txn::{EditPatch, EditResult},
};
use serde_json::{json, Value};
use tauri::{
    test::{mock_builder, mock_context, noop_assets},
    Manager,
};
use ts_rs::{Config, TS};

use crate::{
    commands::*,
    desktop::{ApiError, Desktop, LibraryStats, Settings, SortSpec, UiFilters},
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
            crate::parse_jobs::ParseStatus,
            crate::hash_jobs::HashStatus,
            crate::duplicates::ExportedReport,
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

fn invoke_on(
    window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    cmd: &str,
    body: Value,
) -> Result<Value, Value> {
    let request = tauri::webview::InvokeRequest {
        cmd: cmd.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        }
        .parse()
        .unwrap(),
        body: tauri::ipc::InvokeBody::Json(body),
        headers: Default::default(),
        invoke_key: tauri::test::INVOKE_KEY.to_owned(),
    };
    tauri::test::get_ipc_response(window, request).map(|r| r.deserialize::<Value>().unwrap())
}

#[test]
fn library_commands_use_the_mini_library_and_reject_external_paths() {
    let temp = tempfile::tempdir().unwrap();
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/kagura-core/tests/fixtures/mini_library");
    let database = temp.path().join("appdata/index.sqlite");
    let app = mock_builder()
        .manage(Mutex::new(Desktop::new(database.clone())))
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let invoke = |cmd, body| invoke_on(&window, cmd, body);
    assert_eq!(invoke("get_settings", json!({})).unwrap(), json!({"root": null}));
    assert_eq!(invoke("stats", json!({})).unwrap_err()["code"], "library_closed");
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
fn editing_commands_roundtrip_through_ipc() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("mmd");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/kagura-core/tests/fixtures/mini_library");
    for rel in kagura_core::scan::scan_library_for_check(&fixture).files {
        let target = root.join(&rel);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(fixture.join(rel), target).unwrap();
    }
    let app = mock_builder()
        .manage(Mutex::new(Desktop::new(temp.path().join("appdata/index.sqlite"))))
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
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
fn duplicates_ipc_uses_cached_hashes_and_exports_outside_the_library() {
    use kagura_core::index::dedup::DuplicateReport;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library-root");
    let dir = root.join("Library/Models/Props/Builder/Box");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("_asset.manifest.json"),
        include_bytes!("../../crates/kagura-core/tests/fixtures/mini_library/Library/Models/Props/Builder/Box/_asset.manifest.json")).unwrap();
    for name in ["first.bin", "second.bin"] {
        fs::write(dir.join(name), vec![17; 8192]).unwrap();
    }
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_builder()
        .manage(Mutex::new(Desktop::new(db.clone())))
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let call = |cmd, body| invoke_on(&window, cmd, body);
    assert_eq!(
        call("start_hash", json!({"threads":2})).unwrap_err()["code"],
        "library_closed"
    );
    call("open_library", json!({"root":root})).unwrap();
    assert_eq!(
        call("start_hash", json!({"threads":0})).unwrap_err()["code"],
        "invalid_argument"
    );
    let page = || {
        call(
            "dedup_page",
            json!({"options":{},"section":"within","offset":0,"limit":12}),
        )
        .unwrap()
    };
    assert_eq!(page()["summary"]["hashed_files"], 0);
    assert_eq!(
        call("start_hash", json!({"threads":2})).unwrap()["phase"],
        "running"
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let status = call("hash_status", json!({})).unwrap();
        assert_ne!(status["phase"], "failed", "{status}");
        if status["phase"] == "complete" {
            assert_eq!(status["completed_bytes"], 16384);
            assert_eq!(status["completed_files"], 2);
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{status}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let ready = page();
    assert_eq!(ready["file_groups"][0]["reclaim_bytes"], 8192);
    assert_eq!(ready["summary"]["within"]["groups"], 1);
    let report = DuplicateReport::read_cache(&db, Default::default()).unwrap();
    let outside = temp.path().join("report.json");
    crate::duplicates::write_export(&report, &outside).unwrap();
    let exported: Value = serde_json::from_slice(&fs::read(outside).unwrap()).unwrap();
    assert_eq!(exported["within"], ready["file_groups"]);
    for path in [
        root.join("bad.json"),
        dir.join("nested.json"),
        temp.path().join("bad.csv"),
    ] {
        assert_eq!(
            crate::duplicates::write_export(&report, &path).unwrap_err().code,
            "export_location"
        );
        assert!(!path.exists());
    }
    let other = temp.path().join("empty-root");
    fs::create_dir_all(other.join("Library")).unwrap();
    call("open_library", json!({"root":other})).unwrap();
    assert_eq!(page()["total"], 0);
    assert_eq!(call("hash_status", json!({})).unwrap()["completed_files"], 0);
}

#[test]
fn background_parse_reports_generations_and_file_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("one");
    let model = root.join("Library/Models/Props/Builder/Box");
    fs::create_dir_all(&model).unwrap();
    fs::write(model.join("_asset.manifest.json"),
        include_bytes!("../../crates/kagura-core/tests/fixtures/mini_library/Library/Models/Props/Builder/Box/_asset.manifest.json")).unwrap();
    fs::write(model.join("damaged.pmx"), b"PMX ").unwrap();
    let mut motion = b"Vocaloid Motion Data 0002".to_vec();
    motion.resize(74, 0);
    fs::write(model.join("sample.vmd"), motion).unwrap();
    let app = mock_builder()
        .manage(Mutex::new(Desktop::new(temp.path().join("cache/index.sqlite"))))
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let call = |cmd, body| invoke_on(&window, cmd, body).unwrap();
    let until_complete = |generation: u32| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let state = call("parse_status", json!({}));
            assert_ne!(state["phase"], "failed", "{state}");
            if state["phase"] == "complete" && state["generation"] == generation {
                break state;
            }
            assert!(std::time::Instant::now() < deadline, "{state}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    assert_eq!(call("parse_status", json!({}))["phase"], "idle");
    call("open_library", json!({"root":root}));
    let browse = call(
        "search",
        json!({"query":"Box","filters":{}, "sort":{"field":"name","descending":false},"limit":5,"offset":0}),
    );
    assert_eq!(browse["total"], 1);
    let state = until_complete(1);
    assert_eq!(
        (state["total"].as_u64(), state["failed"].as_u64()),
        (Some(2), Some(1))
    );
    let detail = call("get_asset", json!({"id":browse["items"][0]["id"]}));
    assert_eq!(detail["model_info"][0]["parse_error"]["section"], "header");
    assert_eq!(detail["motion_info"][0]["max_frame"], 0);
    call("rescan", json!({}));
    assert_eq!(until_complete(2)["cached"], 2);
    let other = temp.path().join("two");
    fs::create_dir_all(other.join("Library")).unwrap();
    let switched = call("open_library", json!({"root":other}));
    let empty = until_complete(3);
    assert_eq!(
        (empty["root"].as_str(), empty["total"].as_u64()),
        (switched["root"].as_str(), Some(0))
    );
}

#[test]
fn preview_permissions_apply_to_only_the_active_library() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("first");
    let dir = root.join("Library/Models/Props/Builder/Box");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("_asset.manifest.json"),
        include_bytes!("../../crates/kagura-core/tests/fixtures/mini_library/Library/Models/Props/Builder/Box/_asset.manifest.json")).unwrap();
    fs::write(dir.join("preview.png"), b"preview bytes").unwrap();
    fs::write(dir.join("private.txt"), b"private").unwrap();
    let other = temp.path().join("other");
    fs::create_dir_all(other.join("Library")).unwrap();
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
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

const BOX_MANIFEST: &[u8] = include_bytes!(
    "../../crates/kagura-core/tests/fixtures/mini_library/Library/Models/Props/Builder/Box/_asset.manifest.json"
);

#[test]
fn reconnect_open_library_keeps_caches_previews_and_undo_after_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("新库");
    let rel = "Library/Models/Props/Builder/Box";
    let dir = source.join(rel);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("_asset.manifest.json"), BOX_MANIFEST).unwrap();
    fs::write(dir.join("preview.png"), b"preview").unwrap();
    let mut motion = b"Vocaloid Motion Data 0002".to_vec();
    motion.resize(74, 0);
    fs::write(dir.join("clip.vmd"), motion).unwrap();
    let db = tmp.path().join("cache/index.sqlite");
    let app = mock_builder()
        .manage(Mutex::new(Desktop::new(db.clone())))
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let call = |cmd, body| invoke_on(&window, cmd, body).unwrap();
    let wait = |cmd| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let status = call(cmd, json!({}));
            if status["phase"] == "complete" {
                break status;
            }
            assert!(
                status["phase"] == "running" && std::time::Instant::now() < deadline,
                "{status}"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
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
    let new_root = crate::desktop::display(&target.canonicalize().unwrap());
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
    assert!(scope.is_allowed(target.join(rel).join("preview.png")));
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
        fs::read(target.join(rel).join("_asset.manifest.json")).unwrap(),
        BOX_MANIFEST
    );
}

#[test]
fn reconnect_a_manually_moved_library_requires_a_matching_inventory() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("old");
    let target = tmp.path().join("moved");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/kagura-core/tests/fixtures/mini_library");
    for rel in kagura_core::scan::scan_library_for_check(&fixture).files {
        let path = source.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixture.join(rel), path).unwrap();
    }
    let app = mock_builder()
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap();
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
    app.manage(Mutex::new(Desktop::new(db)));
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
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
        crate::desktop::display(&target.canonicalize().unwrap())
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
    let dir = root.join("Library/Models/Props/Builder/Box");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("_asset.manifest.json"), BOX_MANIFEST).unwrap();
    fs::write(dir.join("model.txt"), "cached").unwrap();
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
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
    let dir = old.join("Library/Models/Props/Builder/Box");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("_asset.manifest.json"), BOX_MANIFEST).unwrap();
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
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
