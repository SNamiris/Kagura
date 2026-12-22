use super::*;
use crate::CLOSE_RUN;
use serde_json::json;

// Row 128 moves a package into a different song, retires its empty
// parent and edits both the keeper and the destination song.
struct Sample {
    tmp: tempfile::TempDir,
    batch: Batch,
    assets: BTreeMap<String, Asset>,
}

impl Sample {
    fn new() -> Result<Self> {
        let (mut batch, mut assets) = decisions()?;
        batch.items.retain(|item| item.rank == 128);
        let item = &batch.items[0];
        assets.retain(|id, _| id == &item.keep || id == &item.retire);
        batch
            .songs
            .retain(|s| assets.values().any(|a| a.manifest["song"] == s.id));
        batch
            .retired
            .retain(|id, _| assets.contains_key(id) || batch.songs.iter().any(|s| &s.id == id));
        Self::materialize(batch, assets)
    }

    fn materialize(batch: Batch, mut assets: BTreeMap<String, Asset>) -> Result<Self> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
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
        Ok(Self { tmp, batch, assets })
    }

    fn run(&self, undo: bool, dry: bool) -> Result<()> {
        let root = self.tmp.path();
        let mut journal = if dry {
            Journal::read(root, CLOSE_RUN)?
        } else {
            Journal::open(root, CLOSE_RUN)?
        };
        run_batch(root, &mut journal, undo, dry, &self.batch, &self.assets)
    }

    fn log(&self) -> std::path::PathBuf {
        self.tmp.path().join(CLOSE_RUN).join("log.jsonl")
    }

    fn archive(&self) -> std::path::PathBuf {
        self.tmp
            .path()
            .join(&self.batch.retired[&self.batch.items[0].retire])
    }

    fn plan(&self) -> Result<Vec<Step>> {
        prepare(self.tmp.path(), &mut View::default(), &self.batch, &self.assets)
    }

    fn check_retry(&self) -> Result<()> {
        let log = fs::read(self.log())?;
        self.run(true, true)?;
        let extra = self.archive().join("unexpected.txt");
        fs::write(&extra, b"new")?;
        for dry in [true, false] {
            let error = self.run(true, dry).unwrap_err().to_string();
            assert!(error.contains("文件数量变化"), "{error}");
        }
        assert_eq!(fs::read(self.log())?, log);
        fs::remove_file(extra)?;
        Ok(())
    }
}

#[test]
fn entire_closeout_with_synthetic_payloads_rechecks_before_each_move() -> Result<()> {
    let (batch, assets) = decisions()?;
    let sample = Sample::materialize(batch, assets)?;
    let root = sample.tmp.path();
    let steps = sample.plan()?;
    sample.run(false, false)?;
    // The published 99-line log depends on the exact manifest bytes and
    // step sequence. Only payloads are synthetic in this fixture.
    assert_eq!(
        format!("{:x}", Sha256::digest(fs::read(sample.log())?)),
        "c6cb4b00efc91c3f2f78ad0a57c0b1557698d627f3704e7d6b04d4668ce68b46"
    );
    sample.run(false, true)?;
    sample.run(true, true)?;

    // A file arrives after preflight. Other moves complete, but the affected
    // package must stay in the archive until the extra file is removed.
    let mut journal = Journal::open(root, CLOSE_RUN)?;
    let log = journal.single_group(root, 1, true)?;
    let extra = sample.archive().join("unexpected.txt");
    fs::write(&extra, b"late")?;
    let error = journal
        .finish_undo(root, false, log.undo, |from, to| {
            verify_undo_move(root, &sample.batch, &sample.assets, from, to)
        })
        .unwrap_err();
    assert!(error.to_string().contains("文件数量变化"), "{error}");
    drop(journal);
    assert!(sample.run(true, true).is_err());
    fs::remove_file(extra)?;
    sample.run(true, false)?;
    assert_eq!(steps, sample.plan()?);
    Ok(())
}

#[test]
fn retry_before_and_after_the_first_reverted_event() -> Result<()> {
    for recorded in [false, true] {
        let sample = Sample::new()?;
        let root = sample.tmp.path();
        let steps = sample.plan()?;
        sample.run(false, false)?;
        sample.run(false, true)?;
        sample.check_retry()?;
        let Step::Write { path, before, .. } = steps.last().unwrap() else {
            panic!()
        };
        fs::write(root.join(path), before)?;
        if recorded {
            let log = fs::read_to_string(sample.log())?;
            let event = json!({"event": "reverted", "intent": steps.len()});
            fs::write(sample.log(), format!("{log}{event}\n"))?;
        }
        assert!(sample.run(false, true).is_err());
        sample.check_retry()?;

        let retired = &sample.assets[&sample.batch.items[0].retire];
        let payload = sample.archive().join(&retired.payload[0].rel);
        let bytes = fs::read(&payload)?;
        fs::write(&payload, vec![0; bytes.len()])?;
        assert!(sample.run(true, false).is_err());
        fs::write(&payload, bytes)?;
        let project = root.join("Projects");
        fs::create_dir(&project)?;
        fs::write(
            project.join("test.json"),
            json!({"base_assets":[{"id": retired.id}]}).to_string(),
        )?;
        assert!(sample.run(true, true).is_err());
        fs::remove_file(project.join("test.json"))?;

        sample.run(true, false)?;
        assert!(!root.join(CLOSE_ARCHIVE).exists());
        assert_eq!(steps, sample.plan()?);
        let restored = fs::read(sample.log())?;
        sample.run(true, false)?;
        assert_eq!(fs::read(sample.log())?, restored);
        sample.run(false, false)?;
        sample.run(true, false)?;
        assert_eq!(steps, sample.plan()?);
    }
    Ok(())
}

#[test]
fn interrupted_apply_accepts_only_the_last_pending_move_on_either_side() -> Result<()> {
    for landed in [false, true] {
        let sample = Sample::new()?;
        let root = sample.tmp.path();
        let steps = sample.plan()?;
        let last_move = steps
            .iter()
            .rposition(|s| matches!(s, Step::Move { .. }))
            .unwrap();
        let prefix = steps[..last_move + usize::from(landed)].to_vec();
        Journal::open(root, CLOSE_RUN)?.apply(
            root,
            Prepared {
                number: 1,
                steps: prefix,
            },
        )?;
        let raw = fs::read_to_string(sample.log())?;
        let mut log = raw[..raw.rfind("{\"event\":\"commit\"").unwrap()].to_owned();
        if !landed {
            let event = json!({"event":"intent", "step":steps[last_move]});
            log.push_str(&format!("{event}\n"));
        }
        fs::write(sample.log(), &log)?;
        assert!(sample.run(false, true).is_err());
        sample.check_retry()?;
        sample.run(true, false)?;
        assert_eq!(steps, sample.plan()?);
    }
    Ok(())
}

#[test]
fn malformed_history_and_multiple_unlogged_reversals_are_rejected() -> Result<()> {
    let sample = Sample::new()?;
    let steps = sample.plan()?;
    sample.run(false, false)?;
    let log = fs::read_to_string(sample.log())?;
    for corrupt in [
        log.replace("\"group\":1", "\"group\":2"),
        format!("{log}{}\n", json!({"event":"reverted","intent":1})),
        format!("{log}{}\n", json!({"event":"begin","group":1})),
        log.replace("\"event\":\"commit\"", "\"event\":\"begin\""),
    ] {
        fs::write(sample.log(), &corrupt)?;
        assert!(sample.run(true, false).is_err());
        assert_eq!(fs::read_to_string(sample.log())?, corrupt);
    }
    // Matching hashes and parsed values alone do not authorize different bytes.
    let last = steps.last().unwrap();
    let Step::Write {
        path, before, after, ..
    } = last
    else {
        panic!()
    };
    let edited = format!("{after} ");
    let forged = Step::edit(path.clone(), before.clone(), edited.clone());
    let corrupt = log.replace(&serde_json::to_string(last)?, &serde_json::to_string(&forged)?);
    fs::write(sample.log(), &corrupt)?;
    fs::write(sample.tmp.path().join(path), edited)?;
    let error = sample.run(true, false).unwrap_err().to_string();
    assert!(error.contains("操作顺序或内容不符"), "{error}");
    assert_eq!(fs::read_to_string(sample.log())?, corrupt);

    fs::write(sample.log(), &log)?;
    for step in steps.iter().rev().take(2) {
        let Step::Write { path, before, .. } = step else {
            panic!()
        };
        fs::write(sample.tmp.path().join(path), before)?;
    }
    assert!(sample.run(true, false).is_err());
    assert_eq!(fs::read_to_string(sample.log())?, log);
    Ok(())
}
