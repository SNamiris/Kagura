use std::{
    fs,
    sync::{atomic::Ordering, Arc, Mutex},
};

use kagura_core::index::dedup::{DedupOptions, DuplicateReport};
use serde_json::{json, Value};
use tauri::Manager;

use super::{create_box, invoke_on, mock_app, mock_window, wait_for_completion, write_empty_motion};
use crate::{
    commands::duplicates::write_export,
    desktop::{Desktop, ReportRequest},
    jobs::hash::HashJobs,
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
    let ReportRequest::Build { revision, .. } = library.report_request(options).unwrap() else {
        panic!("a newly opened library cannot have a cached report");
    };
    let report = Arc::new(DuplicateReport::read_cache(&database, options).unwrap());
    library.cache_report(revision, options, report.clone()).unwrap();
    assert!(matches!(
        library.report_request(options).unwrap(),
        ReportRequest::Ready(saved) if Arc::ptr_eq(&saved, &report)
    ));
    let include_small = DedupOptions {
        include_small: true,
        ..options
    };
    assert!(matches!(
        library.report_request(include_small).unwrap(),
        ReportRequest::Build { .. }
    ));

    // Simulate an inventory change between reading a report and acquiring the desktop lock again.
    fs::write(dir.join("new.bin"), b"new payload").unwrap();
    library.index.update(&root).unwrap();
    let ReportRequest::Build { revision: latest, .. } = library.report_request(options).unwrap() else {
        panic!("the inventory change must invalidate the cached report");
    };
    let fresh = Arc::new(DuplicateReport::read_cache(&database, options).unwrap());
    library.cache_report(latest, options, fresh.clone()).unwrap();
    library.cache_report(revision, options, report.clone()).unwrap();
    assert!(matches!(
        library.report_request(options).unwrap(),
        ReportRequest::Ready(saved) if Arc::ptr_eq(&saved, &fresh)
    ));

    let other = temp.path().join("second");
    create_box(&other);
    desktop.open(&other, &scope, false).unwrap();
    let result = desktop.current().unwrap().cache_report(revision, options, report);
    assert!(matches!(result, Err(error) if error.code == "library_changed"));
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
    call("open_library", json!({"root":other})).unwrap();
    assert_eq!(page()["total"], 0);
    assert_eq!(call("hash_status", json!({})).unwrap()["completed_files"], 0);
}

fn check_hash_control(steps: &[(&str, &str)]) {
    let temp = tempfile::tempdir().unwrap();
    let app = mock_app();
    let window = mock_window(&app, &temp.path().join("cache/index.sqlite"));
    // Simulate a running job without racing a worker that could finish before IPC arrives.
    let (jobs, stop) = HashJobs::running_for_test();
    app.state::<Mutex<Desktop>>().lock().unwrap().hash_jobs = jobs;
    let call = |cmd| invoke_on(&window, cmd, json!({})).unwrap();
    assert_eq!(call("hash_status")["phase"], "running");
    assert!(!stop.load(Ordering::Acquire));
    for &(cmd, phase) in steps {
        let status = call(cmd);
        assert_eq!(status["phase"], phase, "{cmd}");
        assert!(stop.load(Ordering::Acquire), "{cmd}");
        assert_eq!(call("hash_status"), status);
    }
}

#[test]
fn pause_hash_signals_the_worker_and_can_be_upgraded_to_cancellation() {
    check_hash_control(&[("pause_hash", "pausing"), ("cancel_hash", "cancelling")]);
}

#[test]
fn cancel_hash_signals_the_worker_and_takes_precedence_over_pause() {
    check_hash_control(&[("cancel_hash", "cancelling"), ("pause_hash", "cancelling")]);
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
