use std::fs;
use std::path::{Path, PathBuf};

use kagura_core::consts::MANIFEST;
use kagura_core::layout::{destination, LayoutError};
use kagura_core::scan::{scan_library, scan_library_for_check, song_map, SkipReason};

fn mini() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mini_library")
}

#[test]
fn mini_records_skip_original_and_reserved() {
    let report = scan_library(&mini());
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.records.len(), 5);
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].reason, SkipReason::UnexpectedDepth);
    assert!(report.skipped[0].path.ends_with("/original/_asset.manifest.json"));
    assert_eq!(report.pruned.len(), 1);
    assert_eq!(report.pruned[0].reason, SkipReason::Reserved);
    assert!(report.pruned[0].path.ends_with("/_AuDiO"));
    assert!(report.files.iter().any(|p| p.ends_with("original/info.json")));
    assert!(!report.files.iter().any(|p| p.contains("/_AuDiO/")));
    let songs = song_map(&report.records).unwrap();
    for record in &report.records {
        assert_eq!(destination(&record.value, &songs).unwrap(), record.dir);
    }
    let inventory = scan_library_for_check(&mini());
    assert_eq!(inventory.records.len(), report.records.len());
    assert_eq!(inventory.skipped.len(), report.skipped.len());
    assert!(inventory.files.iter().any(|p| p.ends_with("/_AuDiO/track.txt")));
}

#[test]
fn song_index_rejects_duplicate_id_and_wrong_directory() {
    let report = scan_library(&mini());
    let song = report
        .records
        .into_iter()
        .find(|r| r.value["type"] == "song")
        .unwrap();
    let mut other = song.clone();
    other.dir = "Library/Motions/wrong".into();
    assert!(matches!(
        song_map(&[other]),
        Err(LayoutError::SongDirectory { .. })
    ));
    assert!(matches!(
        song_map(&[song.clone(), song]),
        Err(LayoutError::DuplicateSong(_))
    ));
}

#[test]
fn skipped_foreign_and_errors_remain_visible() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join("Library/Stages/Author");
    let misplaced =
        include_str!("fixtures/mini_library/Library/Models/Props/Builder/Box/_asset.manifest.json");
    for (sub, raw) in [
        ("foreign", r#"{"schema":1,"format":"another"}"#),
        ("character", include_str!("fixtures/runtime_character.json")),
        ("stage", include_str!("fixtures/runtime_stage.json")),
        ("other", r#"{"name":"Hall","version":"1.0"}"#),
        (
            "invalid_schema",
            r#"{"format":"kagura-asset-manifest","schema":1,"type":"stage"}"#,
        ),
        ("invalid_json", "{"),
        ("misplaced", misplaced),
    ] {
        let dir = base.join(sub);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MANIFEST), raw).unwrap();
    }
    let report = scan_library(root.path());
    assert!(report.records.is_empty());
    assert_eq!(report.errors.len(), 3, "{:?}", report.errors);
    assert_eq!(report.skipped.len(), 4, "{:?}", report.skipped);
    for (sub, reason) in [
        ("foreign", SkipReason::ForeignManifest),
        ("character", SkipReason::RuntimeConfig),
        ("stage", SkipReason::RuntimeConfig),
        ("other", SkipReason::SourceJson),
    ] {
        let path = format!("Library/Stages/Author/{sub}/{MANIFEST}");
        assert!(
            report
                .skipped
                .iter()
                .any(|s| s.path == path && s.reason == reason),
            "{path}"
        );
    }
}

#[cfg(any(windows, unix))]
#[test]
fn reparse_subtrees_are_not_followed() {
    let root = tempfile::tempdir().unwrap();
    let lib = root.path().join("Library");
    let target = root.path().join("outside");
    let link = lib.join("link");
    fs::create_dir(&lib).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join(MANIFEST), b"{").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).unwrap();
    #[cfg(windows)]
    {
        // A junction does not require Developer Mode or symlink privileges.
        let output = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let report = scan_library(root.path());
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.files.is_empty());
    assert!(report.skipped.is_empty());
    assert_eq!(report.pruned.len(), 1);
    assert_eq!(report.pruned[0].path, "Library/link");
    assert_eq!(report.pruned[0].reason, SkipReason::Reparse);
}
