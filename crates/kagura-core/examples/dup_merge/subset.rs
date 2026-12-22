//! Adapt a strict subset review to the shared merge planner. An asset can
//! participate in several manual pairs, but in at most one automatic pair.
use super::*;

pub(super) const FORMAT: &str = "kagura-subset-review";

#[derive(Deserialize)]
struct SubsetReport {
    format: String,
    version: u32,
    date: String,
    summary: Summary,
    assets: BTreeMap<String, Value>,
    pairs: Vec<Pair>,
}

#[derive(Deserialize)]
struct Summary {
    automatic_ranks: Vec<u32>,
}

#[derive(Deserialize)]
struct Pair {
    rank: u32,
    smaller_id: String,
    larger_id: String,
    smaller_dir: String,
    larger_dir: String,
    review: Review,
    plan: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    date: String,
    source_sha256: String,
    items: Vec<Selection>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    rank: u32,
    smaller_id: String,
    larger_id: String,
    target_dir: String,
    fields: BTreeMap<String, Value>,
    parents: Option<reviewed::Parents>,
    decision: Option<reviewed::Decision>,
}

// Pin both ends to the original inventory. Never treat a C/D pair as an automatic A draft.
impl Report {
    pub fn confirmed_subsets(aliases: bool) -> Result<Self> {
        let (decisions, expected): (&[u8], &str) = if aliases {
            (
                include_bytes!("../../../../docs/reviews/song-aliases-20261222-decisions.json"),
                "49ee75ad9b2cdf2f84fc7fd9173eb7fdda67a0a8a44eb33a8c4fdd2161c64c1c",
            )
        } else {
            (
                include_bytes!("../../../../docs/reviews/subset-20261222-decisions.json"),
                "86be30d3c0484229921838f5af651c0e582a6d160bb870dce482ccabb094b0ba",
            )
        };
        ensure(format!("{:x}", Sha256::digest(decisions)) == expected, || {
            "本批决定清单有变动，请另建批次".into()
        })?;
        let batch: Batch = serde_json::from_slice(decisions)?;
        let raw = include_bytes!("../../../../docs/reviews/subset-review-20261220.json");
        ensure(
            batch.date == crate::CONFIRMED_DATE
                && !batch.items.is_empty()
                && batch.source_sha256 == format!("{:x}", Sha256::digest(raw)),
            || "复核基线已变化".into(),
        )?;
        let mut original: SubsetReport = serde_json::from_slice(raw)?;
        ensure(
            original.format == FORMAT && original.version == 1 && original.date == SUBSET_DATE,
            || "子集报告不匹配".into(),
        )?;
        let mut groups = Vec::new();
        for item in batch.items {
            let n = item.rank;
            ensure(
                item.parents.is_some() == aliases && item.decision.is_some() == aliases,
                || format!("第 {n} 对父歌确认与批次不符"),
            )?;
            let pair = original
                .pairs
                .iter()
                .find(|p| p.rank == n)
                .ok_or("原报告缺少指定编号")?;
            ensure(
                !pair.review.automatic_draft
                    && matches!(pair.review.category.as_str(), "C" | "D")
                    && item.smaller_id == pair.smaller_id
                    && item.larger_id == pair.larger_id,
                || format!("第 {n} 对 ID 或类别不符"),
            )?;
            let mut assets = Vec::new();
            for (id, dir) in [
                (&pair.smaller_id, &pair.smaller_dir),
                (&pair.larger_id, &pair.larger_dir),
            ] {
                let mut entry = original.assets.remove(id).ok_or("重复参与归档或缺失资产")?;
                ensure(
                    entry["manifest"]["id"] == id.as_str()
                        && entry["rel_dir"] == dir.as_str()
                        && entry["manifest_blake3"].is_string(),
                    || format!("第 {n} 对快照不符"),
                )?;
                entry["id"] = Value::String(id.clone());
                assets.push(serde_json::from_value::<Asset>(entry)?);
            }
            let before = &assets[1].manifest;
            let mut fields = Vec::new();
            let mut keys = Vec::new();
            for (field, value) in item.fields {
                let edit = serde_json::json!({"op": if before.get(&field).is_some() {"replace"}else{"add"},
                    "pointer":format!("/{field}"), "before":before[&field], "value":value});
                if field == "key" {
                    keys.push(edit);
                } else {
                    fields.push(edit);
                }
            }
            let relative = pair
                .smaller_dir
                .strip_prefix("Library/")
                .ok_or("不在 Library 内")?;
            let mut actions = vec![
                serde_json::json!({"step":1,"op":"merge","scope":"asset","keep_id":pair.larger_id,
                    "retire_ids":[pair.smaller_id],"set_fields":fields,"redirects":[],"target_dir":item.target_dir}),
                serde_json::json!({"step":2,"op":"quarantine","id":pair.smaller_id,"from_dir":pair.smaller_dir,
                    "to_dir":format!("{}/{relative}",crate::CONFIRMED_ARCHIVE)}),
            ];
            if !keys.is_empty() {
                actions.push(serde_json::json!({"step":3,"op":"rekey","id":pair.larger_id,
                    "from_dir":pair.larger_dir,"to_dir":item.target_dir,"fields":keys}));
                fields.extend(keys);
            }
            groups.push(Group {
                group: n,
                assets,
                review: Review {
                    automatic_draft: false,
                    category: "confirmed-20261222".into(),
                    keep_id: Some(item.larger_id),
                    candidate_archive_ids: vec![item.smaller_id],
                    canonical_dir: Some(item.target_dir),
                },
                plan: serde_json::json!({"actions":actions,"proposed_fields":fields}),
                parent_song_review: item.parents,
                decision: item.decision,
                subset: true,
            });
        }
        Ok(Self {
            format: FORMAT.into(),
            groups,
        })
    }
}

impl Report {
    pub fn from_subset(bytes: &[u8]) -> Result<Self> {
        let mut report: SubsetReport = serde_json::from_slice(bytes)?;
        ensure(
            report.format == FORMAT && report.version == 1 && report.date == SUBSET_DATE,
            || "不支持的子集报告版本或日期".into(),
        )?;
        let mut ranks = BTreeSet::new();
        let mut groups = Vec::new();
        for pair in report.pairs {
            let mut review = pair.review;
            if !review.automatic_draft {
                continue;
            }
            let rank = pair.rank;
            ensure(
                ranks.insert(rank)
                    && matches!(review.category.as_str(), "A1" | "A2" | "A3")
                    && pair.plan["status"] == "draft_eligible"
                    && review.keep_id.as_ref() == Some(&pair.larger_id)
                    && review.candidate_archive_ids == [pair.smaller_id.as_str()],
                || format!("第 {rank} 对不符合自动归档条件"),
            )?;
            let mut assets = Vec::new();
            for (id, dir) in [
                (pair.smaller_id, pair.smaller_dir),
                (pair.larger_id, pair.larger_dir),
            ] {
                let mut entry = report
                    .assets
                    .remove(&id)
                    .ok_or_else(|| format!("第 {rank} 对缺少资产或与其他候选重叠：{id}"))?;
                ensure(
                    entry["manifest"]["id"] == id
                        && entry["rel_dir"] == dir
                        && entry["manifest_blake3"].is_string(),
                    || format!("第 {rank} 对资产快照不一致：{id}"),
                )?;
                entry["id"] = Value::String(id);
                assets.push(serde_json::from_value(entry)?);
            }
            review.canonical_dir = pair.plan["proposed_target_dir"].as_str().map(String::from);
            groups.push(Group {
                group: rank,
                assets,
                review,
                plan: pair.plan,
                parent_song_review: None,
                decision: None,
                subset: true,
            });
        }
        ensure(
            !groups.is_empty() && ranks.iter().copied().eq(report.summary.automatic_ranks),
            || "自动归档组号与报告汇总不一致".into(),
        )?;
        Ok(Self {
            format: report.format,
            groups,
        })
    }
}

pub(super) fn validate(lib: &Library, group: &Group) -> Result<()> {
    let [small, large] = group.assets.as_slice() else {
        return Err("子集必须恰好有两端".into());
    };
    let a = &small.manifest;
    let b = &large.manifest;
    ensure(
        matches!(a["type"].as_str(), Some("model" | "stage" | "motion_part"))
            && a["type"] == b["type"]
            && a["kind"] == b["kind"]
            && a["song"] == b["song"],
        || "资产类型、分类或所属歌不一致".into(),
    )?;
    ensure(!lib.refs.contains_key(&small.id), || {
        format!("子集 {} 仍有入向引用：{:?}", small.id, lib.refs[&small.id])
    })?;

    let plan = &group.plan;
    let actions = plan["actions"].as_array().ok_or("缺少子集操作序列")?;
    let rekey = actions.len() == 3;
    let inside = small
        .rel_dir
        .strip_prefix("Library/")
        .ok_or("子集路径超出库范围")?;
    // The report names a placeholder quarantine root. Only preserve its Library-relative suffix.
    let prefix = if group.confirmed() {
        crate::CONFIRMED_ARCHIVE
    } else {
        "_Duplicates/subset-review-20261220"
    };
    ensure(
        matches!(actions.len(), 2 | 3)
            && actions[0]["op"] == "merge"
            && actions[0]["redirects"].as_array().is_some_and(Vec::is_empty)
            && actions[1]["op"] == "quarantine"
            && actions[1]["to_dir"] == format!("{prefix}/{inside}")
            && (!rekey
                || (actions[2]["op"] == "rekey"
                    && (if group.confirmed() {
                        actions[2]["to_dir"].as_str() == group.review.canonical_dir.as_deref()
                    } else {
                        actions[2]["to_dir"] == small.rel_dir
                    }))),
        || "不支持的子集操作顺序、引用重定向或移动范围".into(),
    )?;
    let mut edits = actions[0]["set_fields"].as_array().ok_or("缺少字段清单")?.clone();
    ensure(
        edits.iter().all(|e| {
            matches!(
                e["pointer"].as_str(),
                Some("/name_original" | "/preview" | "/note" | "/license")
            ) || (group.confirmed()
                && matches!(
                    e["pointer"].as_str(),
                    Some("/author" | "/character" | "/series" | "/source" | "/variants" | "/parts")
                ))
        }),
        || "子集字段超出本批授权范围".into(),
    )?;
    if rekey {
        edits.extend_from_slice(actions[2]["fields"].as_array().ok_or("缺少 rekey 字段")?);
    }
    ensure(plan["proposed_fields"] == Value::Array(edits), || {
        "子集操作和字段建议不一致".into()
    })?;

    // ID edges do not cover song.audio or other relative file paths.
    if let Some(song) = a["song"].as_str() {
        let (parent, value) = lib.records.get(song).ok_or("父歌缺失")?;
        for file in declared_paths(value) {
            let path = format!("{parent}/{}", file.replace('\\', "/"));
            ensure(
                journal::tail(&path, &small.rel_dir).is_none()
                    && (!rekey || journal::tail(&path, &large.rel_dir).is_none()),
                || format!("父歌仍引用待移动目录：{path}"),
            )?;
        }
    }
    Ok(())
}
