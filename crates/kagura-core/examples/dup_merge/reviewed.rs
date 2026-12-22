//! The December decisions are tied to exact pairs of IDs from the original review.
//! For a retiring song, archive its directory intact, including the one reviewed child.
use super::*;
use crate::REVIEWED_ARCHIVE;

#[cfg(test)]
#[path = "reviewed_tests.rs"]
mod tests;

const REVIEW_DATE: &str = "2026-12-12";
const DECISIONS: &str = include_str!("../../../../docs/reviews/dup-assets-20261212-decisions.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    group: u32,
    keep: String,
    retire: String,
    set: serde_json::Map<String, Value>,
    append_note: Option<String>,
    song: Option<SongDecision>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SongDecision {
    keep: String,
    retire: String,
    key: Value,
    title_alias: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Parents {
    keeper: String,
    retire: String,
    parents: Vec<Parent>,
}

#[derive(Deserialize)]
struct Parent {
    id: String,
    rel_dir: String,
    manifest: Value,
    direct_payload_files: Vec<Value>,
    children: Vec<Value>,
}

impl Report {
    pub fn select_reviewed(&mut self) -> Result<()> {
        let decisions: Vec<Decision> = serde_json::from_str(DECISIONS)?;
        self.groups.retain(|g| !g.review.automatic_draft);
        ensure(decisions.len() == self.groups.len(), || {
            "人工组与决定数量不符".into()
        })?;
        for d in decisions {
            let number = d.group;
            let g = self
                .groups
                .iter_mut()
                .find(|g| g.group == number)
                .ok_or_else(|| format!("报告缺少人工组 {number}"))?;
            ensure(g.decision.is_none(), || format!("重复决定：{number}"))?;
            g.review.candidate_archive_ids = vec![d.retire.clone()];
            g.decision = Some(d);
        }
        Ok(())
    }
}

fn archive_path(source: &str, aliases: bool) -> Result<String> {
    let inside = source.strip_prefix("Library/").ok_or("归档来源超出 Library")?;
    let archive = if aliases {
        crate::ALIAS_ARCHIVE
    } else {
        REVIEWED_ARCHIVE
    };
    Ok(format!("{archive}/{inside}"))
}

fn append(doc: &mut Document, line: &str) {
    let previous = doc.updated["note"].as_str().unwrap_or_default();
    doc.updated["note"] = if previous.is_empty() {
        Value::from(line)
    } else {
        Value::from(format!("{previous}\n{line}"))
    };
}

fn annotate(doc: &mut Document, id: &str, aliases: bool) {
    if aliases {
        append(
            doc,
            &format!("{} 合并同曲别名包，原记录 {id}", crate::CONFIRMED_DATE),
        );
    } else {
        append(doc, &format!("{REVIEW_DATE} 合并同内容资产 {id}"));
    }
}

fn move_to(root: &Path, view: &mut View, doc: &mut Document, target: String) -> Result<()> {
    if doc.path == target {
        return Ok(());
    }
    naming::check_rel(&target)?;
    view.parents(root, &target)?;
    view.add(
        root,
        Step::Move {
            from: doc.path.clone(),
            to: target.clone(),
            manifest_blake3: digest(doc.before.as_bytes()),
        },
    )?;
    doc.path = target;
    Ok(())
}

// A whole-song rename is permitted only with the original empty parent inventory and
// its one expected child. This also catches unindexed attachments and empty subfolders.
fn parent_document(
    root: &Path,
    lib: &Library,
    parents: &Parents,
    song_id: &str,
    child: &Document,
) -> Result<Document> {
    let snapshot = parents
        .parents
        .iter()
        .find(|p| p.id == song_id)
        .ok_or("缺少父歌快照")?;
    let (dir, v) = lib
        .records
        .get(song_id)
        .ok_or_else(|| format!("找不到父歌：{song_id}"))?;
    ensure(
        v == &snapshot.manifest
            && dir == &snapshot.rel_dir
            && v["type"] == "song"
            && child.updated["song"] == song_id
            && snapshot.direct_payload_files.is_empty()
            && snapshot.children.len() == 1
            && snapshot.children[0]["id"] == child.updated["id"]
            && snapshot.children[0]["rel_dir"] == child.path,
        || format!("父歌或素材归属与原报告不同：{song_id}"),
    )?;
    let file = format!("{dir}/{MANIFEST}");
    let before = View::default().bytes(root, &file)?;
    // Parent records in this report have ordered JSON but no separate raw hash.
    ensure(before == manifest::dumps(&snapshot.manifest)?.as_bytes(), || {
        format!("父歌字节与快照不同：{dir}")
    })?;
    let expected = BTreeSet::from([root.join(&file), root.join(&child.path)]);
    let actual = fs::read_dir(root.join(dir))?
        .map(|e| e.map(|f| f.path()))
        .collect::<std::io::Result<BTreeSet<_>>>()?;
    ensure(actual == expected, || format!("父歌含报告以外的子项：{dir}"))?;
    Ok(Document {
        path: dir.clone(),
        before: String::from_utf8(before)?,
        updated: v.clone(),
    })
}

fn no_surviving_refs(lib: &Library, id: &str, allowed_child: Option<&str>) -> Result<()> {
    let allowed = allowed_child.map(|child| (Some(child.to_owned()), "/song".to_owned()));
    for edge in lib.refs.get(id).into_iter().flatten() {
        ensure(Some(edge) == allowed.as_ref(), || {
            format!("待归档 ID {id} 有新增或未处理的入向引用：{edge:?}")
        })?;
    }
    Ok(())
}

fn validate_destination(root: &Path, lib: &Library, view: &View, original: &str, target: &str) -> Result<()> {
    naming::check_rel(target)?;
    let mut prefix = String::new();
    for component in target.split('/') {
        if !prefix.is_empty() {
            prefix.push('/')
        }
        prefix.push_str(component);
        if let Some(earlier) = lib.dirs.get(&UniCase::new(prefix.clone())) {
            ensure(earlier == &prefix, || {
                format!("目录大小写冲突：{earlier} / {prefix}")
            })?;
        }
    }
    if original != target {
        ensure(view.kind(root, target)?.is_none(), || {
            format!("目标已占用：{target}")
        })?;
        inspect_tree(root, original, target)?;
    }
    Ok(())
}

pub(super) fn plan_group(
    root: &Path,
    lib: &Library,
    group: &Group,
    d: &Decision,
    view: &mut View,
    previously_retired: &BTreeSet<String>,
) -> Result<()> {
    ensure(
        group.assets.len() == 2
            && d.keep != d.retire
            && group.review.keep_id.as_ref().is_none_or(|k| k == &d.keep),
        || "决定的保留方与报告有冲突".into(),
    )?;
    let mut docs = recheck(root, lib, group)?;
    let mut keep = docs.remove(&d.keep).ok_or("保留 ID 不在组内")?;
    let retire = docs.remove(&d.retire).ok_or("退役 ID 不在组内")?;
    no_surviving_refs(lib, &d.retire, None)?;
    let mut retired = BTreeSet::from([d.retire.clone()]);
    let mut songs = lib.songs.clone();
    let mut parent_edit = None;
    let source_parent = keep.path.rsplit_once('/').ok_or("缺少原父目录")?.0.to_owned();
    let original = keep.path.clone();
    let retired_parent = retire.path.rsplit_once('/').ok_or("缺少归档父目录")?.0.to_owned();
    let mut archive_from = retire.clone();
    let aliases = group.confirmed();
    let date = if aliases {
        crate::CONFIRMED_DATE
    } else {
        REVIEW_DATE
    };
    if aliases {
        ensure(
            d.group == group.group
                && d.song.is_some()
                && d.set.is_empty()
                && keep.updated["type"] == "motion_part"
                && retire.updated["type"] == "motion_part"
                && keep.updated["frames"] == retire.updated["frames"]
                && keep.updated["key"]["part"] == retire.updated["key"]["part"],
            || "歌曲素材或轨道类型不匹配".into(),
        )?;
    }

    if let Some(song) = &d.song {
        let parents = group.parent_song_review.as_ref().ok_or("缺少父歌复核记录")?;
        ensure(
            parents.keeper == song.keep && parents.retire == song.retire && song.keep != song.retire,
            || "保留与退役父歌 ID 不匹配".into(),
        )?;
        let mut parent = parent_document(root, lib, parents, &song.keep, &keep)?;
        archive_from = parent_document(root, lib, parents, &song.retire, &retire)?;
        no_surviving_refs(lib, &song.retire, Some(&d.retire))?;
        retired.insert(song.retire.clone());
        parent.updated["key"] = song.key.clone();
        parent.updated["title_alias"] = serde_json::to_value(&song.title_alias)?;
        annotate(&mut parent, &song.retire, aliases);
        let target = layout::song_dir(&song.key)?;
        if !(aliases && target == archive_from.path) {
            validate_destination(root, lib, view, &parent.path, &target)?;
        }
        songs.insert(song.keep.clone(), target);
        songs.remove(&song.retire);
        parent_edit = Some(parent);
    } else {
        ensure(group.parent_song_review.is_none(), || {
            "跨歌组缺少合并父歌的决定".into()
        })?;
    }
    let archive = archive_path(&archive_from.path, aliases)?;
    validate_destination(root, lib, view, &archive_from.path, &archive)?;
    move_to(root, view, &mut archive_from, archive)?;

    for (key, val) in &d.set {
        ensure(
            matches!(
                key.as_str(),
                "key"
                    | "song"
                    | "source"
                    | "files"
                    | "license"
                    | "preview"
                    | "author"
                    | "variants"
                    | "parts"
                    | "tags"
            ),
            || format!("决定包含超范围字段：{key}"),
        )?;
        keep.updated[key] = val.clone();
    }
    if let Some(note) = &d.append_note {
        append(&mut keep, note)
    }
    annotate(&mut keep, &d.retire, aliases);
    let target = layout::destination(&keep.updated, &songs)?;
    if aliases {
        ensure(group.review.canonical_dir.as_ref() == Some(&target), || {
            "歌曲目标路径不符".into()
        })?;
    }
    validate_destination(root, lib, view, &original, &target)?;
    if let Some(mut parent) = parent_edit {
        let final_song = layout::song_dir(&parent.updated["key"])?;
        if aliases {
            validate_destination(root, lib, view, &parent.path, &final_song)?;
        }
        move_to(root, view, &mut parent, final_song)?;
        let child_name = original.rsplit_once('/').ok_or("缺少素材名")?.1;
        keep.path = format!("{}/{child_name}", parent.path);
        add_edit(root, lib, view, parent, date, &retired, previously_retired)?;
    }
    move_to(root, view, &mut keep, target)?;
    add_edit(root, lib, view, keep, date, &retired, previously_retired)?;

    for dir in [source_parent, retired_parent] {
        if view.kind(root, &dir)?.is_some() {
            ensure(!view.is_empty(root, &dir)?, || format!("源父目录将留空：{dir}"))?;
        }
    }
    Ok(())
}

pub(super) fn check_completed(root: &Path, lib: &Library, group: &Group, d: &Decision) -> Result<()> {
    let (path, doc) = lib
        .records
        .get(&d.keep)
        .ok_or("日志记录已完成，但保留 ID 不在库中")?;
    ensure(
        layout::destination(doc, &lib.songs)? == *path && !lib.records.contains_key(&d.retire),
        || format!("已完成组 {} 的目录或退役状态发生变化", d.group),
    )?;
    let retired = group
        .assets
        .iter()
        .find(|a| a.id == d.retire)
        .ok_or("报告缺少归档 ID")?;
    let rel = format!(
        "{}/{MANIFEST}",
        archive_path(&retired.rel_dir, group.confirmed())?
    );
    naming::check_rel(&rel)?;
    let raw = View::default().bytes(root, &rel)?;
    ensure(
        format!("{:x}", Sha256::digest(&raw)) == retired.manifest_sha256,
        || format!("归档内容有变化：{rel}"),
    )?;
    let mut buffer = vec![0; 256 * 1024];
    for asset in &group.assets {
        let dir = if asset.id == d.keep {
            path.clone()
        } else {
            archive_path(&asset.rel_dir, group.confirmed())?
        };
        for file in &asset.payload {
            let rel = format!("{dir}/{}", file.rel);
            naming::check_rel(&rel)?;
            ensure(journal::kind(root, &rel)? == Some(Kind::File), || {
                format!("已完成组的文件缺失：{rel}")
            })?;
            let (size, hash) = hash_file(&root.join(&rel), &mut buffer)?;
            ensure(size == file.size && hash == file.blake3, || {
                format!("已完成组的文件摘要变化：{rel}")
            })?;
        }
    }
    if let Some(song) = &d.song {
        let retired = group
            .parent_song_review
            .as_ref()
            .and_then(|p| p.parents.iter().find(|p| p.id == song.retire))
            .ok_or("缺少退役歌快照")?;
        let rel = format!(
            "{}/{MANIFEST}",
            archive_path(&retired.rel_dir, group.confirmed())?
        );
        naming::check_rel(&rel)?;
        ensure(
            lib.songs.contains_key(&song.keep)
                && !lib.records.contains_key(&song.retire)
                && View::default().bytes(root, &rel)? == manifest::dumps(&retired.manifest)?.as_bytes(),
            || format!("父歌的归档状态有变化：{rel}"),
        )?;
    }
    Ok(())
}
