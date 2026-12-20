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
    ensure(
        matches!(actions.len(), 2 | 3)
            && actions[0]["op"] == "merge"
            && actions[0]["redirects"].as_array().is_some_and(Vec::is_empty)
            && actions[1]["op"] == "quarantine"
            && actions[1]["to_dir"] == format!("_Duplicates/subset-review-20261220/{inside}")
            && (!rekey || (actions[2]["op"] == "rekey" && actions[2]["to_dir"] == small.rel_dir)),
        || "不支持的子集操作顺序、引用重定向或移动范围".into(),
    )?;
    let mut edits = actions[0]["set_fields"].as_array().ok_or("缺少字段清单")?.clone();
    ensure(
        edits.iter().all(|e| {
            matches!(
                e["pointer"].as_str(),
                Some("/name_original" | "/preview" | "/note" | "/license")
            )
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
