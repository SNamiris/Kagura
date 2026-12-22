use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::{json, Value};
use tauri::{
    test::{mock_builder, mock_context, noop_assets, MockRuntime},
    App, Manager, WebviewWindow, WebviewWindowBuilder,
};

use crate::desktop::Desktop;

mod bindings;
mod jobs;
mod library;
mod reconnect;

const BOX_DIR: &str = "Library/Models/Props/Builder/Box";
const BOX_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../crates/kagura-core/tests/fixtures/mini_library/Library/Models/Props/Builder/Box/_asset.manifest.json"
));

fn mini_library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/kagura-core/tests/fixtures/mini_library")
}

fn copy_mini_library(root: &Path) {
    let fixture = mini_library();
    for rel in kagura_core::scan::scan_library_for_check(&fixture).files {
        let target = root.join(&rel);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(fixture.join(rel), target).unwrap();
    }
}

fn create_box(root: &Path) -> PathBuf {
    let dir = root.join(BOX_DIR);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("_asset.manifest.json"), BOX_MANIFEST).unwrap();
    dir
}

fn write_empty_motion(path: &Path) {
    let mut motion = b"Vocaloid Motion Data 0002".to_vec();
    motion.resize(74, 0);
    fs::write(path, motion).unwrap();
}

fn mock_app() -> App<MockRuntime> {
    mock_builder()
        .invoke_handler(crate::handlers())
        .build(mock_context(noop_assets()))
        .unwrap()
}

fn mock_window(app: &App<MockRuntime>, database: &Path) -> WebviewWindow<MockRuntime> {
    app.manage(Mutex::new(Desktop::new(database.to_owned())));
    WebviewWindowBuilder::new(app, "main", Default::default())
        .build()
        .unwrap()
}

fn invoke_on(window: &WebviewWindow<MockRuntime>, cmd: &str, body: Value) -> Result<Value, Value> {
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

fn wait_for_completion(window: &WebviewWindow<MockRuntime>, cmd: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let status = invoke_on(window, cmd, json!({})).unwrap();
        if status["phase"] == "complete" {
            return status;
        }
        assert!(
            status["phase"] == "running" && Instant::now() < deadline,
            "{cmd}: {status}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
