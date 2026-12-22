//! 手动检查当前库。只读取资产，索引和抽样哈希写入临时目录。

use std::{collections::HashMap, env, error::Error, fs, path::PathBuf};

use kagura_core::{
    check::check_library,
    consts::MANIFEST,
    index::{Index, IndexChanges, IndexStats, SearchFilters},
    manifest::encode,
    scan::{scan_library, scan_library_for_check},
    schema::ASSET_TYPES,
};
use rusqlite::{Connection, OpenFlags};

fn library_root() -> PathBuf {
    env::var_os("KAGURA_LIBRARY")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .expect("set KAGURA_LIBRARY to the library root")
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_library_is_consistent() {
    let report = check_library(&library_root());
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    assert!(!report.counts.is_empty(), "未找到资产清单");
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_library_manifest_roundtrip() -> Result<(), Box<dyn Error>> {
    let root = library_root();
    let scan = scan_library(&root);
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
    assert!(!scan.records.is_empty(), "未找到资产清单");
    for record in scan.records {
        let path = root.join(record.dir).join(MANIFEST);
        let encoded = encode(&record.value, record.format)?;
        assert!(
            encoded.bytes == fs::read(&path)?,
            "清单往返后字节变化：{}",
            path.display()
        );
    }
    Ok(())
}

#[test]
#[ignore = "set KAGURA_LIBRARY to the library root and run with --ignored"]
fn real_index() -> Result<(), Box<dyn Error>> {
    let root = library_root();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("index.sqlite");
    let scan = scan_library_for_check(&root);
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
    assert!(!scan.records.is_empty(), "未找到资产清单");

    let mut index = Index::open_for_library(&path, &root)?;
    index.rebuild(&scan)?;
    drop(index);
    let mut index = Index::open_for_library(&path, &root)?;
    assert_eq!(index.update(&root)?, IndexChanges::default());

    let mut expected = IndexStats::default();
    let mut directories = HashMap::new();
    for record in &scan.records {
        let value = &record.value;
        let id = value["id"].as_str().unwrap();
        let ty = value["type"].as_str().unwrap();
        assert!(
            directories.insert(id, (ty, record.dir.as_str())).is_none(),
            "重复 ID {id}"
        );
        *expected.counts.entry(ty.into()).or_default() += 1;
        *expected.unknown_author.entry(ty.into()).or_default() +=
            usize::from(value["key"]["author"] == "_Unknown");
        expected.unknown_composer += usize::from(value["key"]["composer"] == "_Unknown");
        let explicit = ["commercial", "modify", "redistribute"]
            .iter()
            .any(|field| value["license"][field].is_boolean());
        *expected.explicit_license.entry(ty.into()).or_default() += usize::from(explicit);
    }
    assert_eq!(index.stats()?, expected);
    let page = index.search("", &SearchFilters::default(), directories.len(), 0)?;
    assert_eq!(page.total, directories.len());
    for item in page.items {
        assert_eq!(
            directories.remove(item.id.as_str()),
            Some((item.asset_type.as_str(), item.rel_dir.as_str())),
            "索引与扫描结果不一致：{}",
            item.id
        );
    }
    assert!(directories.is_empty(), "索引缺少 {} 份资产", directories.len());

    if env::var_os("KAGURA_INDEX_HASH_SAMPLE").as_deref() == Some(std::ffi::OsStr::new("1")) {
        let audit = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        check_hash_sample(&mut index, &audit)?;
    }
    Ok(())
}

fn check_hash_sample(index: &mut Index, db: &Connection) -> Result<(), Box<dyn Error>> {
    // hash_asset 会读取整个资产包，每类最多抽取五份总大小不超过 64 MiB 的资产。
    let mut select = db.prepare(
        "SELECT a.id FROM assets a JOIN files f ON f.asset_id = a.id
         WHERE a.type = ? GROUP BY a.id HAVING sum(f.size) BETWEEN 1 AND 67108864
         ORDER BY a.id LIMIT 5",
    )?;
    let mut files = 0;
    for kind in ASSET_TYPES {
        let ids = select
            .query_map([kind], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for id in ids {
            let first = index.hash_asset(&id)?;
            assert_eq!(first.cached_files, 0);
            let cached = index.hash_asset(&id)?;
            assert_eq!((cached.hashed_files, cached.bytes_hashed), (0, 0));
            assert_eq!(cached.cached_files, first.hashed_files);
            files += first.hashed_files;
        }
    }
    assert!(files > 0, "未找到可抽样的资产文件");
    Ok(())
}
