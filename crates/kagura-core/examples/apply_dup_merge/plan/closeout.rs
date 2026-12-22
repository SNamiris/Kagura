//! The last 23 review rows contain 22 retirements. Plan the whole batch before
//! writing: two songs share both camera pairs and several old names are reused.
use super::*;
use crate::{CLOSE_ARCHIVE, CONFIRMED_DATE};
use journal::Journal;

const DECISIONS: &[u8] = include_bytes!(review_path!("closeout-20261222-decisions.json"));
const INVENTORY: &[u8] = include_bytes!(review_path!("subset-review-20261220.json"));

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    date: String,
    source_sha256: String,
    items: Vec<Item>,
    songs: Vec<Song>,
    fields: BTreeMap<String, serde_json::Map<String, Value>>,
    retired: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Item {
    rank: u32,
    keep: String,
    retire: String,
    to: String,
}

#[derive(Deserialize)]
struct Song {
    id: String,
    directory: String,
    sha256: String,
    manifest: Value,
}

fn decisions() -> Result<(Batch, BTreeMap<String, Asset>)> {
    ensure(
        format!("{:x}", Sha256::digest(DECISIONS))
            == "25a765a145fb5bfae3a907b896fbceda3890f2a3e7c7eb807daabedbeff12a5f",
        || "归档决定已变更，请另建批次".into(),
    )?;
    let batch: Batch = serde_json::from_slice(DECISIONS)?;
    ensure(
        batch.date == CONFIRMED_DATE && batch.source_sha256 == format!("{:x}", Sha256::digest(INVENTORY)),
        || "审查基线不匹配".into(),
    )?;
    let mut original: Value = serde_json::from_slice(INVENTORY)?;
    let mut assets = BTreeMap::new();
    for item in &batch.items {
        let pair = original["pairs"]
            .as_array()
            .ok_or("缺少原审查表")?
            .iter()
            .find(|p| p["rank"] == item.rank)
            .ok_or("缺少审查编号")?;
        // 126 adds only desktop caches. 165 adds a checked RAR of the same files.
        let (small, large) = if matches!(item.rank, 126 | 165) {
            (&item.keep, &item.retire)
        } else {
            (&item.retire, &item.keep)
        };
        ensure(
            pair["smaller_id"] == small.as_str()
                && pair["larger_id"] == large.as_str()
                && batch.retired.contains_key(&item.retire)
                && batch.fields.contains_key(&item.keep),
            || format!("第 {} 对的保留决定不匹配", item.rank),
        )?;
        for id in [small, large] {
            let mut value = original["assets"][id].take();
            ensure(value["manifest"]["id"] == id.as_str(), || {
                format!("重复或缺少资产 {id}")
            })?;
            value["id"] = Value::String(id.clone());
            assets.insert(id.clone(), serde_json::from_value::<Asset>(value)?);
        }
        let hashes = |id: &String| {
            assets[id]
                .payload
                .iter()
                .map(|f| &f.blake3)
                .collect::<BTreeSet<_>>()
        };
        let a = hashes(small);
        let b = hashes(large);
        ensure(!a.is_empty() && a.len() < b.len() && a.is_subset(&b), || {
            "原始内容关系不符".into()
        })?;
    }
    Ok((batch, assets))
}

// Check every byte, including control files and the two Windows cache files.
// Also run before undo, so subsequently added payloads cannot be silently moved.
fn verify_files(root: &Path, dir: &str, asset: &Asset) -> Result<()> {
    fn visit(root: &Path, dir: &str, files: &mut BTreeSet<String>) -> Result<()> {
        for entry in fs::read_dir(root.join(dir))? {
            let entry = entry?;
            let path = format!(
                "{dir}/{}",
                entry.file_name().into_string().map_err(|_| "非法文件名")?
            );
            let meta = fs::symlink_metadata(entry.path())?;
            ensure(!is_reparse(&meta), || format!("重解析点 {path}"))?;
            if meta.is_dir() {
                visit(root, &path, files)?;
            } else {
                ensure(meta.is_file(), || format!("非常规文件 {path}"))?;
                files.insert(path);
            }
        }
        Ok(())
    }
    let mut files = BTreeSet::new();
    visit(root, dir, &mut files)?;
    ensure(
        files.remove(&format!("{dir}/{MANIFEST}")) && files.len() == asset.payload.len(),
        || format!("文件数量变化 {dir}"),
    )?;
    let mut buffer = vec![0; 256 * 1024];
    for f in &asset.payload {
        naming::check_rel(&f.rel)?;
        let path = format!("{dir}/{}", f.rel);
        ensure(files.remove(&path), || format!("路径变化 {path}"))?;
        let (size, hash) = hash_file(&root.join(&path), &mut buffer)?;
        ensure(size == f.size && hash == f.blake3, || format!("文件变化 {path}"))?;
    }
    Ok(())
}

fn move_dir(root: &Path, view: &mut View, doc: &mut Document, target: &str) -> Result<()> {
    if doc.path == target {
        return Ok(());
    }
    naming::check_rel(target)?;
    inspect_tree(root, &view.disk_dir(root, &doc.path)?, target)?;
    view.parents(root, target)?;
    view.add(
        root,
        Step::Move {
            from: doc.path.clone(),
            to: target.into(),
            manifest_blake3: digest(doc.before.as_bytes()),
        },
    )?;
    doc.path = target.into();
    Ok(())
}

fn verify_song_entries(root: &Path, current: &str, child: Option<&str>) -> Result<()> {
    let mut entries = fs::read_dir(root.join(current))?.collect::<std::io::Result<Vec<_>>>()?;
    entries.retain(|e| e.file_name() != MANIFEST);
    ensure(
        match child {
            Some(path) => entries.len() == 1 && entries[0].path() == root.join(path),
            None => entries.is_empty(),
        },
        || format!("歌曲仍含其他内容 {current}"),
    )
}

fn verify_retiring_song(
    root: &Path,
    lib: &Library,
    assets: &BTreeMap<String, Asset>,
    id: &str,
    current: &str,
) -> Result<()> {
    // The child moves before its song, but its /song field changes only
    // after all moves. These two facts must be checked independently.
    let mut children = assets.values().filter(|a| a.manifest["song"] == id);
    let child = children.next().ok_or("旧歌曲缺少子项")?;
    ensure(children.next().is_none(), || format!("旧歌曲有多个子项 {id}"))?;
    let record = lib.records.get(&child.id);
    let has_child = record.is_some_and(|(path, _)| path == &child.rel_dir);
    ensure(!lib.files.contains_key(id), || {
        format!("旧歌曲包含附件 {current}")
    })?;
    verify_song_entries(root, current, has_child.then_some(&child.rel_dir))?;
    let expected = record
        .filter(|(_, value)| value["song"] == id)
        .map(|_| BTreeSet::from([(Some(child.id.clone()), "/song".to_owned())]));
    ensure(lib.refs.get(id) == expected.as_ref(), || {
        format!("歌曲有额外引用 {current}")
    })
}

fn verify_undo_move(
    root: &Path,
    batch: &Batch,
    assets: &BTreeMap<String, Asset>,
    from: &str,
    to: &str,
) -> Result<()> {
    ensure(journal::kind(root, from)? == Some(Kind::Dir), || {
        format!("撤回目录缺失 {from}")
    })?;
    if let Some(asset) = assets.values().find(|asset| asset.rel_dir == to) {
        verify_files(root, from, asset)
    } else {
        ensure(batch.songs.iter().any(|song| song.directory == to), || {
            format!("未知撤回目录 {to}")
        })?;
        verify_song_entries(root, from, None)
    }
}

// Project the outstanding undo operations first. Read original manifests
// through this view, but scan references and hash payloads where they are now.
fn prepare(
    root: &Path,
    view: &mut View,
    batch: &Batch,
    assets: &BTreeMap<String, Asset>,
) -> Result<Vec<Step>> {
    let start = view.0.len();
    let lib = Library::read(root)?;
    let retired: BTreeSet<_> = batch.retired.keys().cloned().collect();
    let mut docs = BTreeMap::new();
    let mut destinations: BTreeMap<_, _> = batch
        .items
        .iter()
        .map(|item| (item.keep.clone(), item.to.clone()))
        .collect();
    destinations.extend(batch.retired.clone());
    for song in &batch.songs {
        destinations
            .entry(song.id.clone())
            .or_insert_with(|| song.directory.clone());
    }
    for (id, dir, hash, original) in assets
        .values()
        .map(|a| (&a.id, &a.rel_dir, &a.manifest_sha256, &a.manifest))
        .chain(
            batch
                .songs
                .iter()
                .map(|s| (&s.id, &s.directory, &s.sha256, &s.manifest)),
        )
    {
        let target = &destinations[id];
        let gone = retired.contains(id);
        if gone {
            ensure(target.starts_with(&format!("{CLOSE_ARCHIVE}/")), || {
                "归档路径越界".into()
            })?;
        }
        naming::check_rel(dir)?;
        let current = view.disk_dir(root, dir)?;
        let file = format!("{dir}/{MANIFEST}");
        let before = view.bytes(root, &file)?;
        let mut updated = original.clone();
        if let Some(changes) = batch.fields.get(id) {
            ensure(!gone, || "不能修改归档清单".into())?;
            for (k, v) in changes {
                ensure(
                    matches!(
                        k.as_str(),
                        "key"
                            | "author"
                            | "name_original"
                            | "note"
                            | "license"
                            | "tags"
                            | "variants"
                            | "title_alias"
                            | "related"
                            | "song"
                            | "updated"
                    ),
                    || format!("未认可的字段 {k}"),
                )?;
                updated[k] = v.clone();
            }
        }
        ensure(format!("{:x}", Sha256::digest(&before)) == *hash, || {
            format!("原清单变化 {file}")
        })?;
        ensure(manifest::parse(&before)? == *original, || {
            format!("清单内容不一致 {current}")
        })?;
        if gone && current == *target {
            ensure(!lib.records.contains_key(id), || format!("退役记录仍在库中 {id}"))?;
        } else {
            let (path, value) = lib.records.get(id).ok_or("索引缺少待复核记录")?;
            let expected = if view.writes(&file) { &updated } else { original };
            ensure(path == &current && value == expected, || {
                format!("索引路径不一致 {id}")
            })?;
        }
        if let Some(asset) = assets.get(id) {
            verify_files(root, &current, asset)?;
            ensure(!lib.refs.contains_key(id), || format!("素材被引用 {id}"))?;
        } else if gone {
            verify_retiring_song(root, &lib, assets, id, &current)?;
        }
        if !gone {
            ensure(
                layout::destination(&updated, &lib.songs)? == *target && target.starts_with("Library/"),
                || format!("目标和识别键不匹配 {target}"),
            )?;
        }
        docs.insert(
            id.clone(),
            Document {
                path: dir.clone(),
                before: String::from_utf8(before)?,
                updated,
            },
        );
    }
    // Move both packages before retiring their now-empty song, without moving sibling tracks.
    for item in &batch.items {
        for id in [&item.retire, &item.keep] {
            move_dir(root, view, docs.get_mut(id).ok_or("素材缺失")?, &destinations[id])?;
        }
    }
    for s in &batch.songs {
        if retired.contains(&s.id) {
            move_dir(
                root,
                view,
                docs.get_mut(&s.id).ok_or("父歌缺失")?,
                &destinations[&s.id],
            )?;
        }
    }
    for a in assets.values() {
        let parent = a.rel_dir.rsplit_once('/').ok_or("非法目录")?.0;
        if view.kind(root, parent)?.is_some() {
            ensure(!view.is_empty(root, parent)?, || format!("留下空目录 {parent}"))?;
        }
    }
    for (id, doc) in docs {
        if retired.contains(&id) {
            continue;
        }
        if batch.fields.contains_key(&id) {
            add_edit(root, &lib, view, doc, CONFIRMED_DATE, &retired, &BTreeSet::new())?;
        } else {
            validate_document(root, &lib, view, &doc, &retired, &BTreeSet::new())?;
        }
    }
    Ok(view.0.split_off(start))
}

pub(crate) fn run(root: &Path, journal: &mut Journal, undo: bool, dry: bool) -> Result<()> {
    let (batch, assets) = decisions()?;
    run_batch(root, journal, undo, dry, &batch, &assets)
}

fn run_batch(
    root: &Path,
    journal: &mut Journal,
    undo: bool,
    dry: bool,
    batch: &Batch,
    assets: &BTreeMap<String, Asset>,
) -> Result<()> {
    // All operations form a single dependency unit, including shared parent edits.
    let mut log = journal.single_group(root, 1, undo)?;
    let steps = if undo && log.steps.is_empty() {
        Vec::new()
    } else {
        prepare(root, &mut log.undo.view, batch, assets)?
    };
    if !log.steps.is_empty() {
        ensure(
            steps.starts_with(&log.steps) && (!log.committed || steps.len() == log.steps.len()),
            || "归档日志与确认的操作顺序或内容不符".into(),
        )?;
    }
    if undo {
        return journal.finish_undo(root, dry, log.undo, |from, to| {
            verify_undo_move(root, batch, assets, from, to)
        });
    }
    if !log.steps.is_empty() {
        println!("已完成，全部保留方与归档方复核通过，待执行 0 步");
        return Ok(());
    }
    println!(
        "预检通过，共 {} 步，移动 {}、写回 {}、建目录 {}",
        steps.len(),
        steps.iter().filter(|s| matches!(s, Step::Move { .. })).count(),
        steps.iter().filter(|s| matches!(s, Step::Write { .. })).count(),
        steps.iter().filter(|s| matches!(s, Step::Mkdir { .. })).count()
    );
    if !dry {
        journal.apply(root, Prepared { number: 1, steps })?;
    }
    Ok(())
}

#[cfg(test)]
mod recovery_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_remaining_rows_have_exactly_one_decision_per_child() -> Result<()> {
        let (plan, assets) = decisions()?;
        assert_eq!(
            (
                plan.items.len(),
                assets.len(),
                plan.retired.len(),
                plan.fields.len()
            ),
            (22, 44, 27, 29)
        );
        let ranks: BTreeSet<_> = plan.items.iter().map(|t| t.rank).collect();
        assert_eq!(ranks.len(), 22);
        assert!(ranks.contains(&121) && !ranks.contains(&122));
        assert!(!assets.contains_key("01M822G4488G71DD263HYADNC5"));
        for item in &plan.items {
            if matches!(item.rank, 126 | 165) {
                let keep = &assets[&item.keep];
                let extra: BTreeSet<_> = assets[&item.retire]
                    .payload
                    .iter()
                    .filter(|f| !keep.payload.iter().any(|k| k.blake3 == f.blake3))
                    .map(|f| f.rel.as_str())
                    .collect();
                assert_eq!(
                    extra,
                    if item.rank == 126 {
                        BTreeSet::from(["moon/Thumbs.db", "moon/desktop.ini"])
                    } else {
                        BTreeSet::from(["tda miku nude mmd.rar"])
                    }
                );
            }
        }
        Ok(())
    }
}
