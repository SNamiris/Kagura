//! Apply the audited migrations to the 2026-11-24 Python snapshot.
#![allow(dead_code)] // Each integration-test crate uses a different part of the shared baseline.

use std::collections::BTreeMap;

use kagura_core::layout;
use serde_json::Value;

fn legacy() -> bool {
    std::env::var("KAGURA_LIBRARY_SNAPSHOT").as_deref() == Ok("20261124")
}

fn december() -> bool {
    !matches!(
        std::env::var("KAGURA_LIBRARY_SNAPSHOT").as_deref(),
        Ok("20261124" | "20261126")
    )
}

fn reviewed() -> Vec<Value> {
    serde_json::from_str(include_str!(
        "../../../../docs/reviews/dup-assets-20261212-decisions.json"
    ))
    .expect("December decisions")
}

fn reviewed_asset<'a>(report: &'a Value, decision: &Value) -> &'a Value {
    let g = &report["groups"][decision["group"].as_u64().unwrap() as usize - 1];
    assert_eq!(g["group"], decision["group"]);
    g
}

fn keep_after_review(g: &Value, decision: &Value) -> Value {
    let mut kept = g["assets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == decision["keep"])
        .unwrap()["manifest"]
        .clone();
    kept.as_object_mut()
        .unwrap()
        .extend(decision["set"].as_object().unwrap().clone());
    kept
}

fn review() -> Value {
    serde_json::from_str(include_str!("../../../../docs/reviews/dup-assets-20261124.json"))
        .expect("committed duplicate review")
}

fn song_aliases() -> Vec<Value> {
    if !december()
        || matches!(
            std::env::var("KAGURA_LIBRARY_SNAPSHOT").as_deref(),
            Ok("20261212" | "20261220" | "20261222-subsets")
        )
    {
        return Vec::new();
    }
    let doc: Value = serde_json::from_str(include_str!(
        "../../../../docs/reviews/song-aliases-20261222-decisions.json"
    ))
    .expect("confirmed song alias decisions");
    let items = doc["items"].as_array().unwrap();
    assert_eq!(items.len(), 6);
    items.clone()
}

fn closeout() -> Option<Value> {
    match std::env::var("KAGURA_LIBRARY_SNAPSHOT").as_deref() {
        Ok("20261124" | "20261126" | "20261212" | "20261220" | "20261222-subsets" | "20261222-aliases") => {
            None
        }
        _ => Some(
            serde_json::from_str(include_str!(
                "../../../../docs/reviews/closeout-20261222-decisions.json"
            ))
            .expect("remaining subset decisions"),
        ),
    }
}

fn archived_subsets(mut visit: impl FnMut(&Value, &Value, &Value)) {
    if !december() || std::env::var("KAGURA_LIBRARY_SNAPSHOT").as_deref() == Ok("20261212") {
        return;
    }
    let report: Value = serde_json::from_str(include_str!(
        "../../../../docs/reviews/subset-review-20261220.json"
    ))
    .expect("committed subset review");
    let mut archived = 0;
    for pair in report["pairs"].as_array().unwrap() {
        let review = &pair["review"];
        if review["automatic_draft"] != true {
            continue;
        }
        assert!(matches!(review["category"].as_str(), Some("A1" | "A2" | "A3")));
        assert_eq!(review["archive_id"], pair["smaller_id"]);
        assert_eq!(review["keep_id"], pair["larger_id"]);
        let smaller = &report["assets"][review["archive_id"].as_str().unwrap()];
        let larger = &report["assets"][review["keep_id"].as_str().unwrap()];
        assert_eq!(smaller["manifest"]["id"], pair["smaller_id"]);
        assert_eq!(larger["manifest"]["id"], pair["larger_id"]);
        assert_eq!(smaller["manifest"]["type"], larger["manifest"]["type"]);
        visit(smaller, larger, &pair["plan"]);
        archived += 1;
    }
    assert_eq!(archived, 30);
    if std::env::var("KAGURA_LIBRARY_SNAPSHOT").as_deref() == Ok("20261220") {
        return;
    }
    let batch: Value = serde_json::from_str(include_str!(
        "../../../../docs/reviews/subset-20261222-decisions.json"
    ))
    .expect("confirmed subset decisions");
    let items = batch["items"].as_array().unwrap();
    assert_eq!(items.len(), 103);
    let mut decision = |retire: &Value, keep: &Value, fields: &Value, dir: &Value| {
        let removed = &report["assets"][text(retire)];
        let retained = &report["assets"][text(keep)];
        let updates:Vec<_>=fields.as_object().unwrap().iter().map(|(name,value)| {
            serde_json::json!({"pointer":format!("/{name}"),"before":retained["manifest"][name],"value":value})
        }).collect();
        visit(
            removed,
            retained,
            &serde_json::json!({
                "proposed_fields":updates, "proposed_target_dir":dir
            }),
        );
    };
    for item in items.iter().chain(song_aliases().iter()) {
        decision(
            &item["smaller_id"],
            &item["larger_id"],
            &item["fields"],
            &item["target_dir"],
        );
    }
    if let Some(batch) = closeout() {
        for item in batch["items"].as_array().unwrap() {
            decision(
                &item["retire"],
                &item["keep"],
                &batch["fields"][text(&item["keep"])],
                &item["to"],
            );
        }
    }
}

pub fn destinations() -> BTreeMap<String, (String, String)> {
    let mut rows: BTreeMap<_, _> = include_str!("../golden/destination.jsonl")
        .lines()
        .map(|line| {
            let val: Value = serde_json::from_str(line).expect("Python destination row");
            (text(&val["id"]), (text(&val["type"]), text(&val["dir"])))
        })
        .collect();
    if !legacy() {
        for g in automatic(&review()) {
            for id in g["review"]["candidate_archive_ids"].as_array().unwrap() {
                assert!(rows.remove(id.as_str().unwrap()).is_some());
            }
            rows.get_mut(g["review"]["keep_id"].as_str().unwrap()).unwrap().1 =
                text(&g["review"]["canonical_dir"]);
        }
    }
    if december() {
        let report = review();
        let mut songs: layout::SongMap = rows
            .iter()
            .filter(|(_, (ty, _))| ty == "song")
            .map(|(id, (_, dir))| (id.clone(), dir.clone()))
            .collect();
        for d in reviewed() {
            let g = reviewed_asset(&report, &d);
            let kept = keep_after_review(g, &d);
            assert!(rows.remove(&text(&d["retire"])).is_some());
            if let Some(song) = d.get("song") {
                let id = text(&song["keep"]);
                let dir = layout::song_dir(&song["key"]).unwrap();
                assert!(rows.remove(&text(&song["retire"])).is_some());
                rows.get_mut(&id).unwrap().1 = dir.clone();
                songs.insert(id, dir);
                songs.remove(&text(&song["retire"]));
            }
            rows.get_mut(&text(&d["keep"])).unwrap().1 = layout::destination(&kept, &songs).unwrap();
        }
    }
    archived_subsets(|smaller, larger, plan| {
        let removed = rows.remove(&text(&smaller["manifest"]["id"])).unwrap();
        assert_eq!(
            removed,
            (text(&smaller["manifest"]["type"]), text(&smaller["rel_dir"]))
        );
        let kept = rows.get_mut(&text(&larger["manifest"]["id"])).unwrap();
        assert_eq!(kept.0, text(&larger["manifest"]["type"]));
        assert_eq!(kept.1, text(&larger["rel_dir"]));
        kept.1 = text(&plan["proposed_target_dir"]);
    });
    for item in song_aliases() {
        let song = &item["decision"]["song"];
        let old = rows.remove(&text(&song["retire"])).unwrap();
        assert_eq!(old.0, "song");
        let kept = rows.get_mut(&text(&song["keep"])).unwrap();
        assert_eq!(kept.0, "song");
        kept.1 = layout::song_dir(&song["key"]).unwrap();
    }
    if let Some(batch) = closeout() {
        for song in batch["songs"].as_array().unwrap() {
            let id = text(&song["id"]);
            if batch["retired"].get(&id).is_some() {
                assert_eq!(rows.remove(&id), Some(("song".into(), text(&song["directory"]))));
            }
        }
    }
    rows
}

pub fn unknown_composers() -> usize {
    if !december() {
        return 2206;
    }
    let report = review();
    let mut unknown = 2206;
    for decision in reviewed() {
        if let Some(song) = decision.get("song") {
            let g = reviewed_asset(&report, &decision);
            for parent in g["parent_song_review"]["parents"].as_array().unwrap() {
                unknown -= usize::from(parent["key"]["composer"] == "_Unknown");
            }
            unknown += usize::from(song["key"]["composer"] == "_Unknown");
        }
    }
    for item in song_aliases() {
        for parent in item["parents"]["parents"].as_array().unwrap() {
            unknown -= usize::from(parent["manifest"]["key"]["composer"] == "_Unknown");
        }
        unknown += usize::from(item["decision"]["song"]["key"]["composer"] == "_Unknown");
    }
    if let Some(batch) = closeout() {
        for song in batch["songs"].as_array().unwrap() {
            if batch["retired"].get(text(&song["id"])).is_some() {
                unknown -= usize::from(song["manifest"]["key"]["composer"] == "_Unknown");
            }
        }
    }
    unknown
}

pub fn counts(rows: &BTreeMap<String, (String, String)>) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for (ty, _) in rows.values() {
        *counts.entry(ty.clone()).or_default() += 1;
    }
    counts
}

pub fn author_license_counts() -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    let map = |pairs: &[(&str, usize)]| {
        pairs
            .iter()
            .map(|&(k, n)| (k.to_owned(), n))
            .collect::<BTreeMap<_, _>>()
    };
    let mut unknown = map(&[("model", 1289), ("stage", 725), ("motion_part", 2898)]);
    let mut license = map(&[("model", 433), ("stage", 65)]);
    if !legacy() {
        for g in automatic(&review()) {
            let keep = g["review"]["keep_id"].as_str().unwrap();
            for item in g["assets"].as_array().unwrap() {
                let orig = &item["manifest"];
                let t = orig["type"].as_str().unwrap();
                let mut edited = orig.clone();
                if item["id"] == keep {
                    for action in g["plan"]["actions"].as_array().unwrap() {
                        if let Some(fields) = action["set_fields"]
                            .as_array()
                            .or_else(|| action["fields"].as_array())
                        {
                            for edit in fields {
                                let k = edit["pointer"].as_str().unwrap().strip_prefix('/').unwrap();
                                edited[k] = edit["value"].clone();
                            }
                        }
                    }
                }
                let survives = item["id"] == keep;
                let entries = [
                    (
                        &mut unknown,
                        orig["key"]["author"] == "_Unknown",
                        survives && edited["key"]["author"] == "_Unknown",
                    ),
                    (&mut license, explicit(orig), survives && explicit(&edited)),
                ];
                for (i, (counts, before, after)) in entries.into_iter().enumerate() {
                    if i == 1 && !matches!(t, "model" | "stage") {
                        continue;
                    }
                    match (before, after) {
                        (true, false) => *counts.entry(t.to_owned()).or_default() -= 1,
                        (false, true) => *counts.entry(t.to_owned()).or_default() += 1,
                        _ => (),
                    }
                }
            }
        }
    }
    if december() {
        let report = review();
        for d in reviewed() {
            let g = reviewed_asset(&report, &d);
            let kept = keep_after_review(g, &d);
            let ty = kept["type"].as_str().unwrap();
            let ty_unknown = unknown.get_mut(ty).unwrap();
            for asset in g["assets"].as_array().unwrap() {
                let old = &asset["manifest"];
                *ty_unknown -= usize::from(old["key"]["author"] == "_Unknown");
                if let Some(count) = license.get_mut(ty) {
                    *count -= usize::from(explicit(old));
                }
            }
            *ty_unknown += usize::from(kept["key"]["author"] == "_Unknown");
            if let Some(count) = license.get_mut(ty) {
                *count += usize::from(explicit(&kept));
            }
        }
    }
    archived_subsets(|smaller, larger, plan| {
        let removed = &smaller["manifest"];
        let before = &larger["manifest"];
        let mut kept = before.clone();
        for edit in plan["proposed_fields"].as_array().unwrap() {
            let field = edit["pointer"].as_str().unwrap().strip_prefix('/').unwrap();
            assert_eq!(kept[field], edit["before"]);
            kept[field] = edit["value"].clone();
        }
        let ty = removed["type"].as_str().unwrap();
        let missing = |v: &Value| usize::from(v["key"]["author"] == "_Unknown");
        let count = unknown.get_mut(ty).unwrap();
        *count = *count - missing(removed) - missing(before) + missing(&kept);
        if let Some(count) = license.get_mut(ty) {
            let known = |v: &Value| usize::from(explicit(v));
            *count = *count - known(removed) - known(before) + known(&kept);
        }
    });
    license.retain(|key, _| matches!(key.as_str(), "model" | "stage"));
    (unknown, license)
}

fn explicit(v: &Value) -> bool {
    ["commercial", "modify", "redistribute"]
        .into_iter()
        .any(|k| v["license"][k].is_boolean())
}

fn automatic(review: &Value) -> impl Iterator<Item = &Value> {
    review["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["review"]["automatic_draft"] == true)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}
