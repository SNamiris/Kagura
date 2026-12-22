//! Opt-in checks against the same library and audited snapshot.
mod live_baseline;

use std::{collections::BTreeMap, env, error::Error, fs, path::PathBuf, time::Instant};

use kagura_core::{
    check::check_library,
    consts::MANIFEST,
    index::{Index, SearchFilters},
    layout::destination,
    manifest::{encode, metadata_role, parse_document, AssetView, MetadataRole, NewlineStyle},
    scan::{scan_library, scan_library_for_check, song_map, SkipReason},
    schema::Schemas,
};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};

fn library_root() -> PathBuf {
    env::var_os("KAGURA_LIBRARY")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .expect("set KAGURA_LIBRARY to the library root")
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_index() -> Result<(), Box<dyn Error>> {
    let root = library_root();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("index.sqlite");

    let start = Instant::now();
    let mut index = Index::open_for_library(&path, &root)?;
    let scan = scan_library_for_check(&root);
    let scanned = start.elapsed();
    index.rebuild(&scan)?;
    let rebuilt = start.elapsed();
    drop(scan);
    drop(index);
    println!(
        "SQLite {} | rebuild {:.3}s (including scan {:.3}s) | database {} bytes",
        rusqlite::version(),
        rebuilt.as_secs_f64(),
        scanned.as_secs_f64(),
        fs::metadata(&path)?.len()
    );

    let mut index = Index::open_for_library(&path, &root)?;
    let start = Instant::now();
    let delta = index.update(&root)?;
    println!(
        "unchanged update {:.3}s | {delta:?}",
        start.elapsed().as_secs_f64()
    );
    assert_eq!(
        (
            delta.inserted,
            delta.updated,
            delta.deleted,
            delta.files_changed,
            delta.files_deleted
        ),
        (0, 0, 0, 0, 0)
    );

    let stats = index.stats()?;
    println!("stats: {stats:?}");
    assert_eq!(
        stats.counts,
        live_baseline::counts(&live_baseline::destinations())
    );
    let (unknown_author, explicit_license) = live_baseline::author_license_counts();
    for (kind, expected) in unknown_author {
        assert_eq!(stats.unknown_author.get(&kind), Some(&expected), "{kind}");
    }
    assert_eq!(stats.unknown_composer, live_baseline::unknown_composers());
    for (kind, expected) in explicit_license {
        assert_eq!(stats.explicit_license.get(&kind), Some(&expected), "{kind}");
    }

    for query in ["ミク", "初音", "小苹果", "Tda", "ECHO"] {
        let page = index.search(query, &SearchFilters::default(), 3, 0)?;
        assert_eq!(page.used_like, query.chars().count() < 3);
        assert_eq!(page.items.len(), page.total.min(3));
        let first: Vec<_> = page.items.iter().map(|a| &a.rel_dir).collect();
        println!(
            "search {query} | {} | {} | {first:?}",
            if page.used_like { "LIKE" } else { "FTS5" },
            page.total
        );
    }

    let audit = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let enabled: bool = audit.query_row("SELECT sqlite_compileoption_used('ENABLE_FTS5')", [], |row| {
        row.get(0)
    })?;
    let journal: String = audit.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
    assert!(rusqlite::version_number() >= 3_034_000 && enabled);
    assert_eq!(journal, "wal");
    let files: i64 = audit.query_row("SELECT COUNT(*) FROM files", [], |row| row.get(0))?;
    let prehashed: i64 = audit.query_row("SELECT COUNT(blake3) FROM files", [], |row| row.get(0))?;
    println!("inventory {files} payload files | hashes after rebuild/update {prehashed} | {journal}");
    assert_eq!(prehashed, 0);

    // Opt in separately to reading payload bytes on a real library.
    if env::var_os("KAGURA_INDEX_HASH_SAMPLE").as_deref() == Some(std::ffi::OsStr::new("1")) {
        let mut select = audit.prepare(
            "SELECT a.id FROM assets a JOIN files f ON f.asset_id = a.id WHERE a.type = ?1
             GROUP BY a.id HAVING SUM(f.size) BETWEEN 1 AND 67108864 ORDER BY a.id LIMIT 5",
        )?;
        let mut ids = Vec::new();
        for kind in ["model", "stage", "song", "motion_part"] {
            let group = select
                .query_map([kind], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            assert_eq!(group.len(), 5, "{kind} hash sample");
            ids.extend(group);
        }
        let start = Instant::now();
        let mut files = 0;
        let mut bytes = 0;
        for id in &ids {
            let result = index.hash_asset(id)?;
            files += result.hashed_files;
            bytes += result.bytes_hashed;
            assert_eq!(result.cached_files, 0);
        }
        println!(
            "BLAKE3 {} assets | {files} files | {bytes} bytes | {:.3}s",
            ids.len(),
            start.elapsed().as_secs_f64()
        );
        let start = Instant::now();
        let mut cached = 0;
        for id in ids {
            let result = index.hash_asset(&id)?;
            assert_eq!((result.hashed_files, result.bytes_hashed), (0, 0));
            cached += result.cached_files;
        }
        assert_eq!(cached, files);
        println!(
            "BLAKE3 cache hit {cached} files | {:.3}s",
            start.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_library_is_consistent() {
    let report = check_library(&library_root());
    assert_eq!(
        report.counts,
        live_baseline::counts(&live_baseline::destinations())
    );
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_library_manifest_roundtrip() {
    let root = library_root();
    let schemas = Schemas::load().unwrap();
    let mut exact = 0;
    let mut total = 0;
    let (mut crlf, mut lf, mut mixed, mut bom) = (0, 0, 0, 0);
    let mut examples = Vec::new();
    let expected = live_baseline::destinations();
    for (id, (ty, directory)) in &expected {
        let relative = format!("{directory}/{MANIFEST}");
        let raw = std::fs::read(root.join(&relative)).unwrap_or_else(|e| panic!("{relative}: {e}"));
        let document = parse_document(&raw).unwrap_or_else(|e| panic!("{relative}: {e}"));
        assert_eq!(metadata_role(&document.value), MetadataRole::Asset, "{relative}");
        let issues = schemas.validate_asset(&document.value, 8).unwrap();
        assert!(issues.is_empty(), "{relative}: {issues:?}");
        let view = AssetView::new(&document.value).unwrap();
        assert_eq!((view.id, view.ty), (id.as_str(), ty.as_str()), "{relative}");

        match document.format.newline {
            NewlineStyle::Crlf => crlf += 1,
            NewlineStyle::Lf => lf += 1,
            NewlineStyle::Mixed { .. } => mixed += 1,
        }
        if document.format.bom {
            bom += 1;
        }
        let written = encode(&document.value, document.format).unwrap();
        total += 1;
        if raw == written.bytes {
            exact += 1;
        } else if examples.len() < 10 {
            examples.push((relative, document.format));
        }
    }
    println!("manifest total={total}, byte_exact={exact}, CRLF={crlf}, LF={lf}, Mixed={mixed}, BOM={bom}, no_BOM={}", total - bom);
    assert_eq!(total, expected.len());
    assert_eq!(exact, total, "前 10 个字节不一致的文件：{examples:?}");
    assert_eq!(lf, total, "迁移后的真实库应全部使用 LF");
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_scan_and_destinations_match_python() {
    let report = scan_library(&library_root());
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let songs = song_map(&report.records).unwrap();
    let mut actual = BTreeMap::new();
    let mut counts = BTreeMap::new();
    for record in &report.records {
        let ty = record.value["type"].as_str().unwrap();
        let id = record.value["id"].as_str().unwrap();
        *counts.entry(ty.to_owned()).or_insert(0usize) += 1;
        assert!(
            actual
                .insert(id.to_owned(), (ty.to_owned(), record.dir.clone()))
                .is_none(),
            "duplicate ID {id}"
        );
        assert_eq!(destination(&record.value, &songs).unwrap(), record.dir, "{id}");
    }
    let summary: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/scan_summary.json"
    )))
    .unwrap();
    let expected = live_baseline::destinations();
    assert_eq!(counts, live_baseline::counts(&expected));
    let skipped: Vec<_> = report
        .skipped
        .iter()
        .map(|s| {
            let reason = match s.reason {
                SkipReason::SourceJson => "source_json",
                SkipReason::ForeignManifest => "foreign_manifest",
                SkipReason::RuntimeConfig => "source_runtime_config",
                other => panic!("额外跳过 {:?}：{}", other, s.path),
            };
            json!({"reason": reason, "path":s.path})
        })
        .collect();
    assert_eq!(json!(skipped), summary["skipped"]);
    let verified = expected.len();
    assert_eq!(actual, expected);
    let reserved = report
        .pruned
        .iter()
        .filter(|r| r.reason == SkipReason::Reserved)
        .count();
    let reparse = report
        .pruned
        .iter()
        .filter(|r| r.reason == SkipReason::Reparse)
        .count();
    println!("scan: {counts:?}; destinations={verified}, songs={}, skipped={}, reserved={reserved}, reparse={reparse}, errors={}", songs.len(), report.skipped.len(), report.errors.len());
}
