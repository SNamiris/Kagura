use super::*;
use journal::Journal;
use kagura_core::{consts::MANIFEST, manifest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

#[test]
fn confirmed_batch_pins_the_review_and_excludes_deferred_pairs() -> Result<()> {
    let report = plan::Report::confirmed_subsets(false)?;
    let ranks: BTreeSet<_> = report
        .eligible(&BTreeSet::new())?
        .iter()
        .map(|g| g.number())
        .collect();
    assert_eq!(ranks.len(), 103);
    assert!([75, 86, 113].iter().all(|n| ranks.contains(n)));
    assert!([74, 87, 114, 121, 122, 164].iter().all(|n| !ranks.contains(n)));
    assert!(report.eligible(&BTreeSet::from([75, 121])).is_err());
    let songs = plan::Report::confirmed_subsets(true)?;
    let other: BTreeSet<_> = songs
        .eligible(&BTreeSet::new())?
        .iter()
        .map(|g| g.number())
        .collect();
    assert!(other.is_disjoint(&ranks));
    assert_eq!(other, BTreeSet::from([143, 148, 149, 152, 160, 163]));
    Ok(())
}

const HALL: &str = "Library/Stages/Artist/Hall";
const OLD: &str = "Library/Stages/Artist/Double";
const NEW: &str = "Library/Stages/Artist/Canonical";
const KEEP: &str = "00000000000000000000000002";
const DROP: &str = "00000000000000000000000006";
const SONG: &str = "Library/Motions/Beat(Live)_Composer";
const MOTION: &str = "00000000000000000000000004";
const SONG_ID: &str = "00000000000000000000000003";
const WALK: &str = "Library/Motions/Beat(Live)_Composer/motion_Animator_take";
const DUP_WALK: &str = "Library/Motions/Beat(Live)_Composer/motion_Animator_copy";

fn fixture(root: &Path, dir: &str, file: &str) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mini_library");
    fs::create_dir_all(root.join(dir)).unwrap();
    fs::copy(source.join(dir).join(file), root.join(dir).join(file)).unwrap();
}

fn asset(root: &Path, dir: &str, file: &str, incoming: Value) -> Value {
    let raw = fs::read(root.join(dir).join(MANIFEST)).unwrap();
    let v = manifest::parse(&raw).unwrap();
    let payload = fs::read(root.join(dir).join(file)).unwrap();
    json!({
        "id": v["id"], "rel_dir":dir, "manifest":v,
        "manifest_sha256":format!("{:x}",Sha256::digest(&raw)),
        "manifest_blake3":journal::digest(&raw),
        "payload":[{"rel":file,"size":payload.len(),"blake3":journal::digest(&payload)}],
        "incoming":incoming,
    })
}

fn from_groups(groups: Value) -> plan::Report {
    serde_json::from_value(json!({"format":"kagura-duplicate-asset-review/v1","groups": groups})).unwrap()
}

#[test]
fn fixture_merge_rekey_and_undo_restore_exact_bytes() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    for (dir, file) in [(HALL, MANIFEST), (HALL, "stage.txt")] {
        fixture(root, dir, file);
    }
    fs::create_dir(root.join(HALL).with_file_name("Double"))?;
    fs::create_dir(root.join("_Duplicates"))?;
    fs::copy(
        root.join(HALL).join("stage.txt"),
        root.join(OLD).join("stage.txt"),
    )?;
    let mut dup = manifest::read(&root.join(HALL).join(MANIFEST))?;
    dup["id"] = json!(DROP);
    dup["key"]["name"] = json!("Double");
    fs::write(
        root.join(OLD).join(MANIFEST),
        manifest::encode(&dup, Default::default())?.bytes,
    )?;
    let original = manifest::read(&root.join(HALL).join(MANIFEST))?;
    let format = manifest::DocumentFormat {
        bom: true,
        newline: manifest::NewlineStyle::Crlf,
    };
    let bytes = manifest::encode(&original, format)?.bytes;
    fs::write(root.join(HALL).join(MANIFEST), &bytes)?;
    let archived = fs::read(root.join(OLD).join(MANIFEST))?;

    let report = from_groups(json!([{
        "group":1,"assets":[asset(root,HALL,"stage.txt",json!([])),asset(root,OLD,"stage.txt",json!([]))],
        "review":{"automatic_draft":true,"category":"C","keep_id":KEEP,"canonical_dir":NEW,"candidate_archive_ids":[DROP]},
        "plan":{"actions":[
            {"step":1,"op":"merge","scope":"asset","keep_id":KEEP,"retire_ids":[DROP],"set_fields":[
                {"pointer":"/note","op":"add","before":null,"value":"原说明"}
            ],"redirects":[],"target_dir":NEW},
            {"step":2,"op":"quarantine","id":DROP,"from_dir":OLD},
            {"step":3,"op":"rekey","id":KEEP,"from_dir":HALL,"to_dir":NEW,"fields":[
                {"pointer":"/key","op":"replace","before":original["key"],"value":{"author":"Artist","name":"Canonical"}}
            ]}
        ]}
    },{
        "group":2,"assets":[],
        "review":{"automatic_draft":false,"category":"B","keep_id":null,"canonical_dir":null,"candidate_archive_ids":[]},
        "plan":{"actions":[{"step":1,"op":"add_alias"}]}
    }]));
    assert!(report.eligible(&BTreeSet::from([2])).is_err());
    let unread = Journal::read(root, RUN)?;
    let plans = plan::prepare(root, report.eligible(&BTreeSet::new())?, &unread.completed()?)?;
    assert_eq!(plans.len(), 1);
    assert!(!root.join(RUN).exists() && root.join(OLD).is_dir());
    let mut journal = Journal::open(root, RUN)?;
    for p in plans {
        journal.apply(root, p)?;
    }
    let completed = journal.completed()?;
    assert_eq!(completed, BTreeSet::from([1]));
    assert!(plan::prepare(root, report.eligible(&BTreeSet::new())?, &completed)?.is_empty());
    let after = manifest::read_document(&root.join(NEW).join(MANIFEST))?;
    assert_eq!(after.format, format);
    assert_eq!(after.value["updated"], DATE);
    assert_eq!(
        after.value["note"],
        format!("原说明\n{DATE} 合并同内容资产 {DROP}")
    );
    let retired = root.join(ARCHIVE).join("Stages/Artist/Double");
    assert_eq!(fs::read(retired.join(MANIFEST))?, archived);
    journal.undo(root, true)?;
    assert!(retired.is_dir() && !root.join(HALL).exists());
    journal.undo(root, false)?;
    assert!(journal.completed()?.is_empty());
    assert_eq!(fs::read(root.join(HALL).join(MANIFEST))?, bytes);
    assert_eq!(fs::read(root.join(OLD).join(MANIFEST))?, archived);
    assert!(!root.join(ARCHIVE).exists() && !root.join(NEW).exists());
    Ok(())
}

#[test]
fn planned_parent_reference_updates_and_new_references_are_rejected() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    for (dir, file) in [(SONG, MANIFEST), (WALK, MANIFEST), (WALK, "walk.txt")] {
        fixture(root, dir, file)
    }
    fs::create_dir_all(root.join(SONG).join("_AuDiO"))?;
    fixture(root, &format!("{SONG}/_AuDiO"), "track.txt");
    fs::create_dir(root.join(DUP_WALK))?;
    fs::create_dir(root.join("_Duplicates"))?;
    fs::copy(
        root.join(WALK).join("walk.txt"),
        root.join(DUP_WALK).join("walk.txt"),
    )?;
    let mut duplicate = manifest::read(&root.join(WALK).join(MANIFEST))?;
    duplicate["id"] = json!(DROP);
    duplicate["key"]["suffix"] = json!("copy");
    fs::write(
        root.join(DUP_WALK).join(MANIFEST),
        manifest::encode(&duplicate, Default::default())?.bytes,
    )?;
    let songpath = root.join(SONG).join(MANIFEST);
    let mut song = manifest::read(&songpath)?;
    song["sets"][0]["motion"][0] = json!(DROP);
    let before = manifest::encode(&song, Default::default())?.bytes;
    fs::write(&songpath, &before)?;
    let pointer = "/sets/0/motion/0";
    let group = json!({
        "group":4,"assets":[asset(root,WALK,"walk.txt",json!([])),asset(root,DUP_WALK,"walk.txt",json!([{"from_id":SONG_ID,"pointer":pointer}]))],
        "review":{"automatic_draft":true,"category":"A","keep_id":MOTION,"canonical_dir":WALK,"candidate_archive_ids":[DROP]},
        "plan":{"actions":[
            {"step":1,"op":"merge","scope":"asset","keep_id":MOTION,"retire_ids":[DROP],"set_fields":[],
                "redirects":[{"from_id":SONG_ID,"pointer":pointer,"before":DROP,"after":MOTION}],"target_dir":WALK},
            {"step":2,"op":"quarantine","id":DROP,"from_dir":DUP_WALK}
        ]}
    });
    let report = from_groups(json!([group]));
    song["related"] = json!([DROP]);
    fs::write(&songpath, manifest::encode(&song, Default::default())?.bytes)?;
    assert!(plan::prepare(root, report.eligible(&BTreeSet::new())?, &BTreeSet::new())?.is_empty());
    fs::write(&songpath, &before)?;
    let raw = fs::read(root.join(DUP_WALK).join("walk.txt"))?;
    fs::write(root.join(DUP_WALK).join("walk.txt"), vec![b'!'; raw.len()])?;
    assert!(plan::prepare(root, report.eligible(&BTreeSet::new())?, &BTreeSet::new())?.is_empty());
    fs::write(root.join(DUP_WALK).join("walk.txt"), raw)?;
    let plans = plan::prepare(root, report.eligible(&BTreeSet::new())?, &BTreeSet::new())?;
    let mut journal = Journal::open(root, RUN)?;
    for p in plans {
        journal.apply(root, p)?;
    }
    assert_eq!(manifest::read(&songpath)?["sets"][0]["motion"][0], MOTION);
    journal.undo(root, true)?;
    journal.undo(root, false)?;
    assert_eq!(fs::read(songpath)?, before);
    assert!(root.join(DUP_WALK).is_dir());
    Ok(())
}

fn subset_case(root: &Path, rekey: bool) -> Result<Value> {
    fixture(root, HALL, MANIFEST);
    fixture(root, HALL, "stage.txt");
    fs::create_dir(root.join(OLD))?;
    fs::create_dir(root.join("_Duplicates"))?;
    let mut copy = manifest::read(&root.join(HALL).join(MANIFEST))?;
    copy["id"] = json!(DROP);
    copy["key"]["name"] = json!("Double");
    fs::write(
        root.join(OLD).join(MANIFEST),
        manifest::encode(&copy, Default::default())?.bytes,
    )?;
    fs::copy(
        root.join(HALL).join("stage.txt"),
        root.join(OLD).join("stage.txt"),
    )?;
    let mut original = manifest::read(&root.join(HALL).join(MANIFEST))?;
    original["note"] = json!("保留原注");
    let format = manifest::DocumentFormat {
        bom: true,
        newline: manifest::NewlineStyle::Crlf,
    };
    fs::write(
        root.join(HALL).join(MANIFEST),
        manifest::encode(&original, format)?.bytes,
    )?;
    fs::write(root.join(HALL).join("preview.png"), b"test image")?;
    let mut parent = asset(root, HALL, "stage.txt", json!([]));
    let image = asset(root, HALL, "preview.png", json!([]));
    parent["payload"]
        .as_array_mut()
        .unwrap()
        .push(image["payload"][0].clone());
    let dir = if rekey { OLD } else { HALL };
    let mut data = json!({
        "format":"kagura-subset-review","version":1,"date":SUBSET_DATE,
        "summary":{"automatic_ranks":[129]},
        "assets":{(KEEP):parent,(DROP):asset(root,OLD,"stage.txt",json!([]))},
        "pairs":[{"rank":129,"smaller_id":DROP,"larger_id":KEEP,"smaller_dir":OLD,"larger_dir":HALL,
            "review":{"category":"A1","automatic_draft":true,"keep_id":KEEP,"candidate_archive_ids":[DROP]},
            "plan":{"status":"draft_eligible","proposed_target_dir":dir,"proposed_fields":[],"actions":[
                {"op":"merge","step":1,"scope":"asset","keep_id":KEEP,"retire_ids":[DROP],"set_fields":[],"redirects":[],"target_dir":dir},
                {"op":"quarantine","step":2,"id":DROP,"from_dir":OLD,"to_dir":"_Duplicates/subset-review-20261220/Stages/Artist/Double"}
            ]}
        }]
    });
    if rekey {
        let fields = json!([{"op":"replace","pointer":"/key","before":original["key"],"value":copy["key"]}]);
        let plan = &mut data["pairs"][0]["plan"];
        plan["proposed_fields"] = fields.clone();
        plan["actions"].as_array_mut().unwrap().push(json!({
            "op":"rekey","step":3,"id":KEEP,"from_dir":HALL,"to_dir":OLD,"fields":fields
        }));
    }
    Ok(data)
}

#[test]
fn subset_quarantine_optional_rekey_and_reopen_for_undo() -> Result<()> {
    for rekey in [false, true] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let data = subset_case(root, rekey)?;
        let report = plan::Report::from_subset(&serde_json::to_vec(&data)?)?;
        let before = fs::read(root.join(HALL).join(MANIFEST))?;
        let retired = fs::read(root.join(OLD).join(MANIFEST))?;
        let groups = plan::prepare(root, report.eligible(&BTreeSet::new())?, &BTreeSet::new())?;
        assert_eq!(groups.len(), 1);
        assert!(!root.join(SUBSET_ARCHIVE).exists());
        let mut log = Journal::open(root, SUBSET_RUN)?;
        for group in groups {
            log.apply(root, group)?;
        }
        drop(log);
        let archive = root.join(SUBSET_ARCHIVE).join("Stages/Artist/Double");
        assert_eq!(fs::read(archive.join(MANIFEST))?, retired);
        let dest = root.join(if rekey { OLD } else { HALL });
        assert_eq!(fs::read(dest.join("preview.png"))?, b"test image");
        if rekey {
            let doc = manifest::read_document(&dest.join(MANIFEST))?;
            assert_eq!(doc.format, manifest::DocumentFormat::detect(&before));
            assert_eq!(doc.value["id"], KEEP);
            assert_eq!(doc.value["key"]["name"], "Double");
            assert_eq!(doc.value["updated"], SUBSET_DATE);
            assert_eq!(
                doc.value["note"],
                format!("保留原注\n{SUBSET_DATE} 归档子集 {DROP}（内容为本资产子集）")
            );
        } else {
            assert_eq!(fs::read(dest.join(MANIFEST))?, before);
        }
        let mut log = Journal::open(root, SUBSET_RUN)?;
        assert!(plan::prepare(root, report.eligible(&BTreeSet::new())?, &log.completed()?)?.is_empty());
        log.undo(root, true)?;
        assert!(archive.is_dir());
        log.undo(root, false)?;
        assert_eq!(fs::read(root.join(HALL).join(MANIFEST))?, before);
        assert_eq!(fs::read(root.join(OLD).join(MANIFEST))?, retired);
        assert!(!root.join(SUBSET_ARCHIVE).exists());
    }
    Ok(())
}

#[test]
fn subset_rejects_equal_sets_changed_payload_incoming_refs_and_conflicts() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let data = subset_case(root, false)?;
    let refused = |input: &Value| -> Result<()> {
        let report = plan::Report::from_subset(&serde_json::to_vec(input)?)?;
        assert!(plan::prepare(root, report.eligible(&BTreeSet::new())?, &BTreeSet::new())?.is_empty());
        Ok(())
    };
    let image = root.join(HALL).join("preview.png");
    fs::write(&image, b"TEST IMAGE")?;
    refused(&data)?;
    fs::remove_file(&image)?;
    let mut equal = data.clone();
    equal["assets"][KEEP]["payload"].as_array_mut().unwrap().pop();
    refused(&equal)?;
    fs::write(&image, b"test image")?;
    let project = root.join("Projects");
    fs::create_dir(&project)?;
    fs::write(
        project.join("test.json"),
        serde_json::to_vec(&json!({"base_assets":[{"id":DROP}]}))?,
    )?;
    refused(&data)?;
    fs::remove_file(project.join("test.json"))?;
    fs::create_dir_all(root.join(SUBSET_ARCHIVE).join("Stages/Artist/Double"))?;
    refused(&data)?;
    let mut manual = data;
    manual["pairs"][0]["review"]["category"] = json!("C");
    assert!(plan::Report::from_subset(&serde_json::to_vec(&manual)?).is_err());
    assert!(!root.join(SUBSET_RUN).exists());
    Ok(())
}
