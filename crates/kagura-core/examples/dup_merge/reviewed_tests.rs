use super::*;
use crate::{journal::Journal, REVIEWED_RUN};
use serde_json::json;

#[test]
fn reviewed_and_automatic_ids_are_disjoint() -> Result<()> {
    let mut report: Report =
        serde_json::from_str(include_str!("../../../../docs/reviews/dup-assets-20261124.json"))?;
    assert_eq!(report.eligible(&BTreeSet::new())?.len(), 78);
    assert!(report.eligible(&BTreeSet::from([7])).is_err());
    report.select_reviewed()?;
    assert_eq!(report.eligible(&BTreeSet::new())?.len(), 16);
    assert!(report.eligible(&BTreeSet::from([1])).is_err());
    for g in &report.groups {
        let d = g.decision.as_ref().unwrap();
        let ids: BTreeSet<_> = g.assets.iter().map(|a| &a.id).collect();
        assert_eq!(ids, BTreeSet::from([&d.keep, &d.retire]));
        assert_eq!(d.song.is_some(), g.parent_song_review.is_some());
    }
    Ok(())
}

#[test]
fn nested_song_merge_checks_membership_and_undo_restores_both_trees() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    fs::create_dir(root.join("_Duplicates"))?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mini_library/Library/Motions/Beat(Live)_Composer");
    let mut song = manifest::read(&source.join(MANIFEST))?;
    let mut part = manifest::read(&source.join("motion_Animator_take").join(MANIFEST))?;
    let payload = fs::read(source.join("motion_Animator_take/walk.txt"))?;
    song.as_object_mut().unwrap().remove("sets");
    song.as_object_mut().unwrap().remove("audio");
    let mut snapshots = Vec::new();
    let mut members = Vec::new();
    let mut originals = Vec::new();
    for (i, title) in ["Beat", "Other"].into_iter().enumerate() {
        let sid = format!("{:026}", 3 + i * 2);
        let id = format!("{:026}", 4 + i * 2);
        song["id"] = json!(sid);
        song["key"]["title"] = json!(title);
        part["id"] = json!(id);
        part["song"] = json!(sid);
        let dir = layout::song_dir(&song["key"])?;
        let child = format!("{dir}/motion_Animator_take");
        fs::create_dir_all(root.join(&child))?;
        let before = manifest::dumps(&song)?;
        let bytes = manifest::encode(
            &part,
            manifest::DocumentFormat {
                bom: true,
                newline: manifest::NewlineStyle::Crlf,
            },
        )?
        .bytes;
        fs::write(root.join(&dir).join(MANIFEST), &before)?;
        fs::write(root.join(&child).join(MANIFEST), &bytes)?;
        fs::write(root.join(&child).join("walk.txt"), &payload)?;
        snapshots.push(
            json!({"id":sid,"manifest":song,"rel_dir":dir,"direct_payload_files":[],
            "children":[{"id":id,"rel_dir":child}]}),
        );
        members.push(json!({"id":id,"manifest":part,"rel_dir":child,"manifest_sha256":format!("{:x}",Sha256::digest(&bytes)),
            "payload":[{"rel":"walk.txt","size":payload.len(),"blake3":digest(&payload)}],"incoming":[]}));
        originals.push((dir, child, before, bytes));
    }
    let mut group: Group = serde_json::from_value(json!({
        "group":4,"review":{"category":"B","automatic_draft":false,"keep_id":members[0]["id"],"candidate_archive_ids":[members[1]["id"]]},
        "parent_song_review":{"keeper":snapshots[0]["id"],"retire":snapshots[1]["id"],"parents":snapshots},
        "assets":members,"plan":{"actions":[]}
    }))?;
    group.decision = Some(serde_json::from_value(json!({
        "group":4,"keep":members[0]["id"],"retire":members[1]["id"],
        "set":{"key":{"part":"motion","author":"OtherAnimator"}},
        "song":{"keep":snapshots[0]["id"],"retire":snapshots[1]["id"],
        "key":{"title":"Merged","composer":"Singer"},"title_alias":["Beat","Other"]}
    }))?);
    let extra = root.join(&originals[1].0).join("extra.txt");
    fs::write(&extra, "outside report")?;
    assert!(prepare(root, vec![&group], &BTreeSet::new())?.is_empty());
    fs::remove_file(extra)?;
    let mut plans = prepare(root, vec![&group], &BTreeSet::new())?;
    assert_eq!(plans.len(), 1);
    let mut log = Journal::open(root, REVIEWED_RUN)?;
    log.apply(root, plans.pop().unwrap())?;
    drop(log);
    let mut log = Journal::open(root, REVIEWED_RUN)?;
    assert!(prepare(root, vec![&group], &log.completed()?)?.is_empty());
    let final_song = root.join("Library/Motions/Merged_Singer");
    let final_part = final_song.join("motion_OtherAnimator");
    let part = manifest::read_document(&final_part.join(MANIFEST))?;
    assert!(part.format.bom);
    assert_eq!(part.format.newline, manifest::NewlineStyle::Crlf);
    assert_eq!(part.value["updated"], REVIEW_DATE);
    assert_eq!(part.value["song"], snapshots[0]["id"]);
    assert_eq!(
        manifest::read(&final_song.join(MANIFEST))?["title_alias"],
        json!(["Beat", "Other"])
    );
    assert_eq!(
        fs::read(root.join(archive_path(&originals[1].1, false)?).join(MANIFEST))?,
        originals[1].3
    );
    log.undo(root, true)?;
    log.undo(root, false)?;
    for (song, part, before, bytes) in originals {
        assert_eq!(fs::read_to_string(root.join(song).join(MANIFEST))?, before);
        assert_eq!(fs::read(root.join(&part).join(MANIFEST))?, bytes);
        assert_eq!(fs::read(root.join(part).join("walk.txt"))?, payload);
    }
    assert!(!final_song.exists() && !root.join(REVIEWED_ARCHIVE).exists());
    Ok(())
}
