use std::{
    fs,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};

use kagura_core::index::dedup::{DedupOptions, DuplicateReport};
use serde_json::{json, Value};
use tauri::{test::MockRuntime, App, Listener, Manager};

use super::{create_box, invoke_on, mock_app, mock_window, wait_for_completion, write_empty_motion};
use crate::{
    commands::duplicates::write_export,
    desktop::{Desktop, ReportRequest},
};

#[test]
fn report_cache_checks_options_revision_and_library_when_a_worker_returns() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("first");
    let dir = create_box(&root);
    let database = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let mut desktop = Desktop::new(database.clone());
    desktop.open(&root, &scope, false).unwrap();

    let library = desktop.current().unwrap();
    let options = DedupOptions::default();
    let ReportRequest::Build { revision, .. } = library.report_request(options, None, true).unwrap() else {
        panic!("a newly opened library cannot have a cached report");
    };
    let report = Arc::new(DuplicateReport::read_cache(&database, options).unwrap());
    library.cache_report(&revision, report.clone()).unwrap();
    assert!(matches!(
        library.report_request(options, None, true).unwrap(),
        ReportRequest::Ready(saved) if Arc::ptr_eq(&saved, &report)
    ));
    let include_small = DedupOptions {
        include_small: true,
        ..options
    };
    assert!(matches!(
        library.report_request(include_small, None, true).unwrap(),
        ReportRequest::Build { .. }
    ));

    // Simulate an inventory change between reading a report and acquiring the desktop lock again.
    fs::write(dir.join("new.bin"), b"new payload").unwrap();
    library.index.update(&root).unwrap();
    let ReportRequest::Build { revision: latest, .. } = library.report_request(options, None, true).unwrap()
    else {
        panic!("the inventory change must invalidate the cached report");
    };
    let fresh = Arc::new(DuplicateReport::read_cache(&database, options).unwrap());
    library.cache_report(&latest, fresh.clone()).unwrap();
    library.cache_report(&revision, report.clone()).unwrap();
    assert!(matches!(
        library.report_request(options, None, true).unwrap(),
        ReportRequest::Ready(saved) if Arc::ptr_eq(&saved, &fresh)
    ));

    let other = temp.path().join("second");
    create_box(&other);
    desktop.open(&other, &scope, false).unwrap();
    let result = desktop.current().unwrap().cache_report(&revision, report);
    assert!(matches!(result, Err(error) if error.code == "library_changed"));
}

#[test]
fn reopening_the_same_root_rejects_late_reports_even_with_equal_change_counters() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library");
    fs::write(create_box(&root).join("one.bin"), b"payload").unwrap();
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let scope = app.asset_protocol_scope();
    let mut desktop = Desktop::new(db.clone());
    desktop.open(&root, &scope, false).unwrap();
    // Prime the index first so both connections perform the same no-change scan.
    desktop.open(&root, &scope, false).unwrap();
    let options = DedupOptions::default();
    let library = desktop.current().unwrap();
    let counters = library.index.dedup_revision().unwrap();
    let ReportRequest::Build { revision, .. } = library.report_request(options, None, true).unwrap() else {
        panic!("expected an uncached report")
    };
    let original = Arc::new(DuplicateReport::read_cache(&db, options).unwrap());
    let mut writer = kagura_core::index::Index::open_for_library(&db, &root).unwrap();
    assert_eq!(writer.hash_all(|_| {}).unwrap().hashed_files, 1);
    desktop.open(&root, &scope, false).unwrap();
    let reopened = desktop.current().unwrap();
    assert_eq!(counters, reopened.index.dedup_revision().unwrap());
    let result = reopened.cache_report(&revision, original);
    assert!(matches!(result, Err(e) if e.code == "library_changed"));
    assert!(matches!(
        reopened.report_request(options, None, true).unwrap(),
        ReportRequest::Build { .. }
    ));
}

#[test]
fn refreshed_view_rejects_a_late_read_and_shares_the_first_completed_result() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library");
    create_box(&root);
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let mut desktop = Desktop::new(db.clone());
    desktop.open(&root, &app.asset_protocol_scope(), false).unwrap();
    let lib = desktop.current().unwrap();
    let options = DedupOptions::default();
    let mut request = |id: &str| {
        let ReportRequest::Build { revision, .. } =
            lib.report_request(options, Some(id.into()), true).unwrap()
        else {
            panic!("the report is still being built")
        };
        revision
    };
    let old = request("old");
    let current = request("current");
    let second_tab = request("current");
    let read = || Arc::new(DuplicateReport::read_cache(&db, options).unwrap());
    let pinned = lib.cache_report(&current, read()).unwrap();
    assert!(matches!(lib.cache_report(&old, read()), Err(e) if e.code == "report_expired"));
    let tab = lib.cache_report(&second_tab, read()).unwrap();
    assert!(Arc::ptr_eq(&tab, &pinned));
    let changed = DedupOptions {
        include_small: true,
        ..options
    };
    assert!(
        matches!(lib.report_request(changed, Some("current".into()), false),
        Err(e) if e.code == "report_expired")
    );
}

#[test]
fn report_pages_share_one_inventory_until_refresh_and_expire_together() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library");
    let dir = create_box(&root);
    for name in ["first.bin", "second.bin"] {
        fs::write(dir.join(name), vec![17; 8192]).unwrap();
    }
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
    invoke_on(&window, "open_library", json!({"root":root})).unwrap();
    let page = |id, section, offset| {
        invoke_on(
            &window,
            "dedup_page",
            json!({
                "snapshotId":id, "options":{}, "section":section, "offset":offset, "limit":1
            }),
        )
    };
    assert_eq!(page("a", "cross", 0).unwrap()["summary"]["hashed_files"], 0);
    invoke_on(&window, "start_hash", json!({"threads":1})).unwrap();
    wait_for_completion(&window, "hash_status");
    assert_eq!(page("a", "within", 0).unwrap()["total"], 0);
    assert_eq!(page("a", "within", 1).unwrap()["summary"]["hashed_files"], 0);
    let new = page("b", "within", 0).unwrap();
    assert_eq!(new["summary"]["hashed_files"], 2);
    assert_eq!(new["total"], 1);
    assert_eq!(page("a", "within", 1).unwrap_err()["code"], "report_expired");
    assert_eq!(
        invoke_on(
            &window,
            "export_duplicates",
            json!({"snapshotId":"a", "options":{}})
        )
        .unwrap_err()["code"],
        "report_expired"
    );
}

#[test]
fn duplicates_ipc_uses_cached_hashes_and_exports_outside_the_library() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library-root");
    let dir = create_box(&root);
    for name in ["first.bin", "second.bin"] {
        fs::write(dir.join(name), vec![17; 8192]).unwrap();
    }
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let window = mock_window(&app, &db);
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
    let status = wait_for_completion(&window, "hash_status");
    assert_eq!(status["completed_bytes"], 16384);
    assert_eq!(status["completed_files"], 2);
    let ready = page();
    assert_eq!(ready["file_groups"][0]["reclaim_bytes"], 8192);
    assert_eq!(ready["summary"]["within"]["groups"], 1);
    let report = DuplicateReport::read_cache(&db, Default::default()).unwrap();
    let outside = temp.path().join("report.json");
    write_export(&report, &outside).unwrap();
    let exported: Value = serde_json::from_slice(&fs::read(outside).unwrap()).unwrap();
    assert_eq!(exported["within"], ready["file_groups"]);
    for path in [
        root.join("bad.json"),
        dir.join("nested.json"),
        temp.path().join("bad.csv"),
    ] {
        assert_eq!(write_export(&report, &path).unwrap_err().code, "export_location");
        assert!(!path.exists());
    }
    let other = temp.path().join("empty-root");
    fs::create_dir_all(other.join("Library")).unwrap();
    wait_for_completion(&window, "parse_status");
    call("open_library", json!({"root":other})).unwrap();
    assert_eq!(page()["total"], 0);
    assert_eq!(call("hash_status", json!({})).unwrap()["completed_files"], 0);
}

fn hash_results(app: &App<MockRuntime>) -> mpsc::Receiver<Value> {
    let (send, results) = mpsc::channel();
    app.listen("hash-progress", move |event| {
        let status: Value = serde_json::from_str(event.payload()).unwrap();
        if matches!(
            status["phase"].as_str(),
            Some("paused" | "cancelled" | "complete" | "failed")
        ) {
            let _ = send.send(status);
        }
    });
    results
}

#[test]
fn failed_hash_reports_committed_files_and_rescan_clears_the_error() {
    for replace_missing_file in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("library");
        let dir = create_box(&root);
        let second = dir.join("second.bin");
        fs::write(dir.join("first.bin"), b"first").unwrap();
        fs::write(&second, b"second").unwrap();
        let app = mock_app();
        let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
        let call = |cmd, body| invoke_on(&window, cmd, body).unwrap();
        let check_report = |status: &Value| {
            let page = call(
                "dedup_page",
                json!({"options":{},"section":"within","offset":0,"limit":12}),
            );
            assert_eq!(page["summary"]["hashed_files"], status["completed_files"]);
            assert_eq!(page["summary"]["total_files"], status["total_files"]);
        };
        call("open_library", json!({"root":root}));
        wait_for_completion(&window, "parse_status");
        fs::remove_file(&second).unwrap();
        let results = hash_results(&app);
        call("start_hash", json!({"threads":1}));
        let failed = results.recv_timeout(Duration::from_secs(15)).unwrap();
        assert_eq!(failed, call("hash_status", json!({})));
        assert_eq!(failed["phase"], "failed");
        assert!(failed["error"].as_str().unwrap().contains("second.bin"));
        assert_eq!(failed["completed_files"], 1);
        assert_eq!(failed["total_files"], 2);
        assert_eq!(failed["completed_bytes"], 5);
        assert_eq!(failed["total_bytes"], 11);
        check_report(&failed);

        if replace_missing_file {
            fs::write(&second, b"new").unwrap();
        }
        call("rescan", json!({}));
        wait_for_completion(&window, "parse_status");
        let fresh = call("hash_status", json!({}));
        assert_ne!(fresh["generation"], failed["generation"]);
        assert!(fresh["error"].is_null());
        assert_eq!(fresh["completed_files"], 1);
        assert_eq!(fresh["completed_bytes"], 5);
        check_report(&fresh);
        if replace_missing_file {
            assert_eq!(fresh["phase"], "idle");
            call("start_hash", json!({"threads":1}));
            let resumed = wait_for_completion(&window, "hash_status");
            assert_eq!(resumed["cached_files"], 1);
            assert_eq!(resumed["completed_files"], 2);
            assert_eq!(resumed["completed_bytes"], 8);
            assert!(resumed["error"].is_null());
            check_report(&resumed);
        } else {
            assert_eq!(fresh["phase"], "complete");
            assert_eq!(fresh["total_files"], 1);
            assert_eq!(fresh["total_bytes"], 5);
        }
    }
}

#[test]
fn failed_hash_does_not_import_coverage_from_a_replaced_index() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("first");
    fs::write(create_box(&root).join("one.bin"), b"one").unwrap();
    let other = temp.path().join("second");
    create_box(&other);
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let window = mock_window(&app, &db);
    let opened = invoke_on(&window, "open_library", json!({"root":root})).unwrap();
    wait_for_completion(&window, "parse_status");

    // Simulate another process switching the shared cache after the worker took its snapshot.
    let mut replacement = kagura_core::index::Index::open_for_library(&db, &other).unwrap();
    let jobs = app.state::<Mutex<Desktop>>().lock().unwrap().hash_jobs.clone();
    jobs.before_read_for_test(move || {
        replacement.update(&other).unwrap();
    });
    let results = hash_results(&app);
    invoke_on(&window, "start_hash", json!({"threads":1})).unwrap();
    let failed = results.recv_timeout(Duration::from_secs(15)).unwrap();
    assert_eq!(failed["phase"], "failed");
    assert!(failed["error"].as_str().unwrap().contains("one.bin"));
    assert_eq!(failed["root"], opened["root"]);
    assert_eq!(failed["total_files"], 1);
    assert_eq!(failed["total_bytes"], 3);
    assert_eq!(failed["completed_files"], 0);
}

fn check_hash_control(steps: &[(&str, &str)], terminal: &str) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("first");
    fs::write(create_box(&root).join("one.bin"), b"one").unwrap();
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
    invoke_on(&window, "open_library", json!({"root":root})).unwrap();
    wait_for_completion(&window, "parse_status");
    // Block at the worker's initial progress callback, before any reader can finish.
    let (ready, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let jobs = app.state::<Mutex<Desktop>>().lock().unwrap().hash_jobs.clone();
    jobs.before_read_for_test(move || {
        let _ = ready.send(());
        let _ = wait.recv();
    });
    let results = hash_results(&app);
    let initial = invoke_on(&window, "start_hash", json!({"threads":1})).unwrap();
    started.recv_timeout(Duration::from_secs(15)).unwrap();
    let call = |cmd| invoke_on(&window, cmd, json!({})).unwrap();
    assert_eq!(call("hash_status")["phase"], "running");
    if steps.is_empty() {
        let other = temp.path().join("second");
        create_box(&other);
        let error = invoke_on(&window, "open_library", json!({"root":other})).unwrap_err();
        assert_eq!(error["code"], "hash_busy");
    }
    for &(cmd, phase) in steps {
        let status = call(cmd);
        assert_eq!(status["phase"], phase, "{cmd}");
        assert_eq!(call("hash_status"), status);
    }
    release.send(()).unwrap();
    let status = results.recv_timeout(Duration::from_secs(15)).unwrap();
    assert_eq!(status, call("hash_status"));
    assert_eq!(status["root"], initial["root"]);
    assert_eq!(status["generation"], initial["generation"]);
    assert_eq!(status["phase"], terminal);
    assert_eq!(status["completed_files"], usize::from(terminal == "complete"));
    if terminal == "paused" {
        let cancelled = call("cancel_hash");
        assert_eq!(cancelled["phase"], "cancelled");
        assert_eq!(call("hash_status"), cancelled);
    }
}

#[test]
fn rejected_library_switch_leaves_the_hash_worker_running() {
    check_hash_control(&[], "complete");
}

#[test]
fn paused_worker_can_be_cancelled_without_restarting() {
    check_hash_control(&[("pause_hash", "pausing")], "paused");
}

#[test]
fn pause_hash_signals_the_worker_and_can_be_upgraded_to_cancellation() {
    check_hash_control(
        &[("pause_hash", "pausing"), ("cancel_hash", "cancelling")],
        "cancelled",
    );
}

#[test]
fn cancel_hash_signals_the_worker_and_takes_precedence_over_pause() {
    check_hash_control(
        &[("cancel_hash", "cancelling"), ("pause_hash", "cancelling")],
        "cancelled",
    );
}

#[test]
fn switching_does_not_contend_with_a_parse_worker_waiting_for_the_database() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("first");
    let other = temp.path().join("second");
    create_box(&root);
    create_box(&other);
    let db = temp.path().join("cache/index.sqlite");
    let app = mock_app();
    let window = mock_window(&app, &db);
    let opened = invoke_on(&window, "open_library", json!({"root":root})).unwrap();
    wait_for_completion(&window, "parse_status");
    // Hold an independent writer until open_library returns, then roll it back.
    // This keeps the real parser in Running without sleeps or large fixtures.
    let mut writer = kagura_core::index::Index::open_for_library(&db, &root).unwrap();
    writer.set_edits_dir(db.with_file_name("edits"));
    let result = writer.reconnect_library(&root, &other, |_| {
        app.state::<Mutex<Desktop>>()
            .lock()
            .unwrap()
            .parse_background(app.handle())
            .unwrap();
        let error = invoke_on(&window, "open_library", json!({"root":other})).unwrap_err();
        assert_eq!(error["code"], "parse_busy");
        Err(kagura_core::index::IndexError::Invalid("test rollback".into()))
    });
    assert!(result.is_err());
    let parsed = wait_for_completion(&window, "parse_status");
    assert_eq!(parsed["generation"], 2);
    assert_eq!(parsed["root"], opened["root"]);
    assert_eq!(
        invoke_on(&window, "get_settings", json!({})).unwrap()["root"],
        opened["root"]
    );
}

#[test]
fn background_parse_reports_generations_and_file_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("one");
    let model = create_box(&root);
    fs::write(model.join("damaged.pmx"), b"PMX ").unwrap();
    write_empty_motion(&model.join("sample.vmd"));
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
    let call = |cmd, body| invoke_on(&window, cmd, body).unwrap();
    let until_complete = |generation: u32| {
        let state = wait_for_completion(&window, "parse_status");
        assert_eq!(state["generation"], generation);
        state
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
