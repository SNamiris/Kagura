//! December 22 batches require --root and explicit --apply, including for undo.
//! Pick one of --confirmed-subset, --song-aliases or --closeout. The prior --reviewed
//! and --subset batches still require --dry-run for a preview.

macro_rules! review_path {
    ($name:literal) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/reviews/", $name)
    };
}

mod journal;
mod plan;
#[cfg(test)]
mod tests;

use kagura_core::index::Index;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{collections::BTreeSet, env, fs, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DATE: &str = "2026-11-26";
const ARCHIVE: &str = "_Duplicates/dup-assets-20261126";
const RUN: &str = "_design/migration_runs/dup-assets-20261126";
const REVIEWED_ARCHIVE: &str = "_Duplicates/dup-assets-20261212";
const REVIEWED_RUN: &str = "_design/migration_runs/dup-assets-20261212";
const SUBSET_ARCHIVE: &str = "_Duplicates/subset-20261220";
const SUBSET_RUN: &str = "_design/migration_runs/subset-20261220";
const SUBSET_DATE: &str = "2026-12-20";
const CONFIRMED_ARCHIVE: &str = "_Duplicates/subset-20261222";
const CONFIRMED_RUN: &str = "_design/migration_runs/subset-20261222";
const CONFIRMED_DATE: &str = "2026-12-22";
const ALIAS_ARCHIVE: &str = "_Duplicates/song-aliases-20261222";
const ALIAS_RUN: &str = "_design/migration_runs/song-aliases-20261222";
const CLOSE_ARCHIVE: &str = "_Duplicates/closeout-20261222";
const CLOSE_RUN: &str = "_design/migration_runs/closeout-20261222";

fn ensure(condition: bool, message: impl FnOnce() -> String) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message().into())
    }
}

fn desktop_index_guard(root: &std::path::Path) -> Result<Option<Connection>> {
    let Ok(path) = Index::default_path() else {
        return Ok(None);
    };
    if !path.is_file() {
        return Ok(None);
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(std::time::Duration::ZERO)?;
    let library: Option<String> = conn
        .query_row("SELECT root FROM meta WHERE id=1", [], |r| r.get(0))
        .optional()?;
    if library
        .as_deref()
        .and_then(|p| dunce::canonicalize(p).ok())
        .as_deref()
        != Some(root)
    {
        return Ok(None);
    }
    #[cfg(windows)]
    {
        let out = std::process::Command::new("tasklist.exe")
            .args(["/FI", "IMAGENAME eq kagura.exe", "/FO", "CSV", "/NH"])
            .output()?;
        ensure(out.status.success(), || "无法确认 Kagura 桌面进程状态".into())?;
        ensure(
            !String::from_utf8_lossy(&out.stdout)
                .to_ascii_lowercase()
                .contains("\"kagura.exe\""),
            || "请先关闭 Kagura 桌面应用".into(),
        )?;
    }
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|e| format!("无法锁定桌面索引的写入事务：{e}"))?;
    Ok(Some(conn))
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let mut root = PathBuf::from(r"G:\MMD");
    let mut report = None;
    let mut only = BTreeSet::new();
    let mut dry_run = false;
    let mut undo = false;
    let mut reviewed = false;
    let mut subset = false;
    let mut confirmed = false;
    let mut aliases = false;
    let mut closeout = false;
    let mut explicit_root = false;
    let mut apply = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => {
                root = args.next().ok_or("缺少库根路径")?.into();
                explicit_root = true;
            }
            "--confirmed-subset" => confirmed = true,
            "--song-aliases" => aliases = true,
            "--closeout" => closeout = true,
            "--apply" => apply = true,
            "--dry-run" => dry_run = true,
            "--undo" => undo = true,
            "--reviewed" => reviewed = true,
            "--subset" => subset = true,
            "--only" => {
                for group in args.next().ok_or("缺少组号")?.split(',') {
                    only.insert(group.parse::<u32>()?);
                }
            }
            _ if arg.starts_with('-') || report.is_some() => return Err(format!("未知参数：{arg}").into()),
            _ => report = Some(PathBuf::from(arg)),
        }
    }
    ensure(
        [aliases, confirmed, closeout].into_iter().filter(|v| *v).count() <= 1,
        || "不能同时指定两个确认批次".into(),
    )?;
    confirmed |= aliases || closeout;
    ensure(
        !(reviewed && subset) && (!confirmed || (!reviewed && !subset)),
        || "一次只能选择一个历史批次".into(),
    )?;
    ensure(!apply || (confirmed && !dry_run), || {
        "--apply 只用于本次确认批次，不能同时指定 --dry-run".into()
    })?;
    if confirmed {
        ensure(
            explicit_root && root.is_absolute() && report.is_none() && only.is_empty(),
            || {
                "用法：(--confirmed-subset | --song-aliases | --closeout) --root <绝对库根> [--undo] [--dry-run | --apply]，只接受内置清单"
                    .into()
            },
        )?;
        dry_run = !apply;
    }
    let usage = "用法：apply_dup_merge <报告 JSON> [--reviewed|--subset] [--root <库根>] [--dry-run] [--only <组号,...>]；撤回使用 --undo [--reviewed|--subset] [--dry-run]";
    let report = if undo || closeout {
        ensure(only.is_empty(), || {
            "--undo 撤回整次迁移，不能与 --only 一起使用".into()
        })?;
        None
    } else if confirmed {
        Some(plan::Report::confirmed_subsets(aliases)?)
    } else {
        let raw = fs::read(report.ok_or(usage)?)?;
        let mut report = if subset {
            plan::Report::from_subset(&raw)?
        } else {
            serde_json::from_slice::<plan::Report>(&raw)?
        };
        if reviewed {
            report.select_reviewed()?;
        }
        Some(report)
    };
    let eligible = report.as_ref().map(|report| report.eligible(&only)).transpose()?;
    let root = dunce::canonicalize(root)?;
    let _desk = desktop_index_guard(&root)?;
    let (run, archive) = if closeout {
        (CLOSE_RUN, CLOSE_ARCHIVE)
    } else if aliases {
        (ALIAS_RUN, ALIAS_ARCHIVE)
    } else if confirmed {
        (CONFIRMED_RUN, CONFIRMED_ARCHIVE)
    } else if subset {
        (SUBSET_RUN, SUBSET_ARCHIVE)
    } else if reviewed {
        (REVIEWED_RUN, REVIEWED_ARCHIVE)
    } else {
        (RUN, ARCHIVE)
    };
    journal::check_run_paths(&root, run, archive)?;
    if undo {
        ensure(root.join(run).join("log.jsonl").metadata()?.len() > 0, || {
            "撤回日志为空".into()
        })?;
    }
    let mut journal = if dry_run {
        journal::Journal::read(&root, run)?
    } else {
        journal::Journal::open(&root, run)?
    };
    if closeout {
        return plan::closeout::run(&root, &mut journal, undo, dry_run);
    }
    let Some(eligible) = eligible else {
        return journal.undo(&root, dry_run);
    };
    let applied = journal.completed()?;
    if confirmed {
        ensure(
            applied.iter().all(|n| eligible.iter().any(|g| g.number() == *n)),
            || "已有日志包含未确认的编号".into(),
        )?;
    }
    let prepared = plan::prepare(&root, eligible, &applied)?;
    if !dry_run {
        for group in prepared {
            journal.apply(&root, group)?;
        }
    }
    Ok(())
}
