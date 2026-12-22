use super::*;
use crate::CLOSE_RUN;

// Keep the reviewed manifests and use small, distinct payloads in the temporary library.
fn materialize(root: &Path, batch: &Batch, assets: &mut BTreeMap<String, Asset>) -> Result<()> {
    fs::create_dir(root.join("_Duplicates"))?;
    let write_manifest = |dir: &str, value: &Value| -> Result<()> {
        fs::create_dir_all(root.join(dir))?;
        fs::write(root.join(dir).join(MANIFEST), manifest::dumps(value)?)?;
        Ok(())
    };
    for song in &batch.songs {
        write_manifest(&song.directory, &song.manifest)?;
        for rel in declared_paths(&song.manifest) {
            let path = root.join(&song.directory).join(rel);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, b"audio")?;
        }
    }
    for asset in assets.values_mut() {
        write_manifest(&asset.rel_dir, &asset.manifest)?;
        if asset.manifest["song"].is_null() {
            fs::write(root.join(&asset.rel_dir).with_file_name("sibling.txt"), b"other")?;
        }
        for file in &mut asset.payload {
            let path = root.join(&asset.rel_dir).join(&file.rel);
            fs::create_dir_all(path.parent().unwrap())?;
            let bytes = file.blake3.as_bytes();
            fs::write(path, bytes)?;
            file.size = bytes.len() as u64;
            file.blake3 = digest(bytes);
        }
    }
    Ok(())
}

#[test]
fn published_closeout_log_reopens_and_undo_protects_new_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let (batch, mut assets) = decisions()?;
    materialize(root, &batch, &mut assets)?;
    let run = |undo: bool, dry: bool| -> Result<()> {
        let mut journal = if dry {
            Journal::read(root, CLOSE_RUN)?
        } else {
            Journal::open(root, CLOSE_RUN)?
        };
        run_batch(root, &mut journal, undo, dry, &batch, &assets)
    };

    let original = prepare(root, &mut View::default(), &batch, &assets)?;
    run(false, false)?;
    let log = root.join(CLOSE_RUN).join("log.jsonl");
    let archived = fs::read(&log)?;
    // Match the on-disk journal recorded in docs/reviews/closeout-20261222-applied.md.
    assert_eq!(
        format!("{:x}", Sha256::digest(&archived)),
        "c6cb4b00efc91c3f2f78ad0a57c0b1557698d627f3704e7d6b04d4668ce68b46"
    );
    run(true, true)?;
    assert_eq!(fs::read(&log)?, archived);

    let archive = root.join(&batch.retired[&batch.items[0].retire]);
    let extra = archive.join("new.txt");
    fs::write(&extra, b"new")?;
    let error = run(true, false).unwrap_err();
    assert!(error.to_string().contains("文件数量变化"), "{error}");
    assert_eq!(fs::read(&extra)?, b"new");
    assert_eq!(fs::read(&log)?, archived);

    fs::remove_file(extra)?;
    run(true, false)?;
    assert!(!root.join(CLOSE_ARCHIVE).exists());
    assert_eq!(prepare(root, &mut View::default(), &batch, &assets)?, original);
    Ok(())
}
