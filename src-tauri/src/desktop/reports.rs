use std::{path::PathBuf, sync::Arc};

use kagura_core::index::dedup::{DedupOptions, DuplicateReport};

use super::Library;
use crate::ipc::{ApiError, Reply};

#[derive(Default)]
pub(super) struct ReportCache {
    // SQLite change counters are comparable only within the same connection.
    connection: Arc<()>,
    latest: Option<SavedReport>,
    view: Option<ReportView>,
}

struct SavedReport {
    changes: (i64, u64),
    options: DedupOptions,
    report: Arc<DuplicateReport>,
}

// Only the current dialog pins a report. A refresh replaces it, even if the
// previous read is still running. Pages, tabs and export share the same Arc.
struct ReportView {
    id: String,
    options: DedupOptions,
    report: Option<Arc<DuplicateReport>>,
}

pub(crate) struct ReportRevision {
    connection: Arc<()>,
    changes: (i64, u64),
    options: DedupOptions,
    view: Option<String>,
}

pub(crate) enum ReportRequest {
    Ready(Arc<DuplicateReport>),
    Build { root: PathBuf, revision: ReportRevision },
}

fn expired() -> ApiError {
    ApiError::new("report_expired", "报告已过期，请从第一页重新加载")
}

impl Library {
    pub fn report_request(
        &mut self,
        options: DedupOptions,
        view: Option<String>,
        first_page: bool,
    ) -> Reply<ReportRequest> {
        let cache = &mut self.reports;
        if let Some(id) = &view {
            if let Some(current) = cache.view.as_ref().filter(|v| v.id == *id) {
                if current.options != options {
                    return Err(expired());
                }
                if let Some(report) = &current.report {
                    return Ok(ReportRequest::Ready(report.clone()));
                }
            }
            if !first_page {
                return Err(expired());
            }
        }
        let changes = self.index.dedup_revision()?;
        if cache
            .latest
            .as_ref()
            .is_some_and(|saved| saved.changes != changes)
        {
            cache.latest = None;
        }
        let hit = cache.latest.as_ref().filter(|saved| saved.options == options);
        if let Some(id) = &view {
            cache.view = Some(ReportView {
                id: id.clone(),
                options,
                report: hit.map(|saved| saved.report.clone()),
            });
        }
        if let Some(saved) = hit {
            return Ok(ReportRequest::Ready(saved.report.clone()));
        }
        Ok(ReportRequest::Build {
            root: self.root.clone(),
            revision: ReportRevision {
                connection: cache.connection.clone(),
                changes,
                options,
                view,
            },
        })
    }

    pub fn cache_report(
        &mut self,
        revision: &ReportRevision,
        report: Arc<DuplicateReport>,
    ) -> Reply<Arc<DuplicateReport>> {
        let cache = &mut self.reports;
        if !Arc::ptr_eq(&revision.connection, &cache.connection) || self.root != report.root() {
            return Err(ApiError::new("library_changed", "资产库已切换，请重新打开报告"));
        }
        let unchanged = self.index.dedup_revision()? == revision.changes;
        if let Some(id) = &revision.view {
            let current = cache
                .view
                .as_mut()
                .filter(|v| v.id == *id && v.options == revision.options)
                .ok_or_else(expired)?;
            if let Some(pinned) = &current.report {
                return Ok(pinned.clone());
            }
            current.report = Some(report.clone());
        }
        // A concurrent write invalidates reuse by a new view, not this view's pages.
        if unchanged {
            cache.latest = Some(SavedReport {
                changes: revision.changes,
                options: revision.options,
                report: report.clone(),
            });
        }
        Ok(report)
    }
}
