use crate::{
    archive::{check_cancel, ArchiveBudget},
    cache::{ArchiveCache, Members},
    input::walk_roots,
    matcher::CompiledTerms,
    model::*,
    results::ResultStore,
    scheduler::{run_workers, scan_source},
    text::{inspect, Kind},
};
use anyhow::{ensure, Result};
use rayon::prelude::*;
use serde::Serialize;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobEvent {
    pub job_id: u64,
    pub seq: u64,
    pub sent_at_ms: u64,
    pub kind: String,
    pub summary: JobSummary,
    pub group: Option<FileGroup>,
}
static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct Job {
    trace: Option<crate::trace::WorkerTrace>,
    pub id: u64,
    pub terms: CompiledTerms,
    last_progress: Mutex<std::time::Instant>,
    pub store: ResultStore,
    pub cancel: AtomicBool,
    plugins: crate::plugins::Registry,
    request: SearchRequest,
    cache: ArchiveCache,
    state: Mutex<(u64, JobSummary)>,
}
impl Job {
    pub fn new(request: SearchRequest) -> Result<Arc<Self>> {
        ensure!(!request.paths.is_empty(), "请输入搜索路径");
        request.settings.validate()?;
        let terms = CompiledTerms::new(&request.terms, request.settings.regex)?;
        let state = JobSummary {
            status: "running".into(),
            counts: vec![0; terms.names.len()],
            ..JobSummary::default()
        };
        Ok(Arc::new(Self {
            plugins: crate::plugins::Registry::load()?,
            trace: crate::trace::WorkerTrace::open(),
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            last_progress: Mutex::new(std::time::Instant::now()),
            terms,
            cache: ArchiveCache::new(&request.settings),
            request,
            state: Mutex::new((0, state)),
            store: ResultStore::new()?,
            cancel: false.into(),
        }))
    }
    pub fn cancel_job(&self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
    pub fn summary(&self) -> JobSummary {
        self.state.lock().unwrap().1.clone()
    }
    fn event(
        &self,
        kind: &str,
        group: Option<FileGroup>,
        update: impl FnOnce(&mut JobSummary),
        emit: &(impl Fn(JobEvent) + Sync),
    ) {
        let mut state = self.state.lock().unwrap();
        update(&mut state.1);
        state.0 += 1;
        emit(JobEvent {
            job_id: self.id,
            seq: state.0,
            sent_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            kind: kind.into(),
            summary: state.1.clone(),
            group,
        });
    }
    fn error(&self, path: &str, err: &anyhow::Error, emit: &(impl Fn(JobEvent) + Sync)) {
        if !self.cancel.load(Ordering::Relaxed) {
            self.event(
                "diagnostic",
                None,
                |s| s.errors.push(format!("{path}: {err:#}")),
                emit,
            )
        }
    }
    fn visit(
        &self,
        path: &Path,
        display: &str,
        pin: Option<Arc<Members>>,
        budget: &mut ArchiveBudget,
        depth: usize,
        emit: &(impl Fn(JobEvent) + Sync),
    ) -> Result<()> {
        check_cancel(&self.cancel)?;
        let extension = Path::new(display)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let plugin = self.plugins.reader(&extension);
        if matches!(plugin, crate::plugins::Reader::Disabled) {
            let mut state = self.state.lock().unwrap();
            state.1.valid += 1;
            state.1.skipped += 1;
            return Ok(());
        }
        let group = if let crate::plugins::Reader::Enabled(plugin) = plugin {
            crate::documents::scan(
                plugin,
                path,
                display,
                &extension,
                pin,
                &self.terms,
                &self.store,
                &self.cancel,
            )?
        } else {
            let kind = inspect(&mut File::open(path)?)?;
            match kind {
                Kind::Text(enc, bom) => scan_source(
                    path,
                    display,
                    enc,
                    bom,
                    pin,
                    &self.terms,
                    &self.store,
                    &self.cancel,
                    self.trace.as_ref(),
                )?,
                Kind::Skip(_) => {
                    let mut s = self.state.lock().unwrap();
                    s.1.skipped += 1;
                    None
                }
                kind => {
                    ensure!(depth < budget.depth, "归档嵌套层数超限");
                    let name = display.rsplit("!/").next().unwrap_or(display);
                    let members = Arc::new(crate::trace::WorkerTrace::measure(
                        self.trace.as_ref(),
                        "archive",
                        || {
                            self.cache.get_or_build(
                                path,
                                name,
                                kind,
                                self.store.work(),
                                *budget,
                                &self.cancel,
                            )
                        },
                    )?);
                    let n = members.manifest.members.len() + members.manifest.skipped.len();
                    ensure!(n <= budget.members, "归档条目数量超限");
                    budget.members -= n;
                    let size = members
                        .manifest
                        .members
                        .iter()
                        .map(|m| m.bytes)
                        .sum::<u64>();
                    ensure!(size <= budget.bytes, "解压容量超限");
                    budget.bytes -= size;
                    {
                        let mut s = self.state.lock().unwrap();
                        s.1.skipped += members.manifest.skipped.len() as u64;
                        if members.temporary && s.1.notices.is_empty() {
                            s.1.notices
                                .push("缓存不可用或容量不足，本次使用临时存储".into());
                        }
                        if members.warm {
                            s.1.cache_hits += 1
                        } else {
                            s.1.extracted += 1
                        }
                    }
                    for (i, m) in members.manifest.members.iter().enumerate() {
                        check_cancel(&self.cancel)?;
                        let label = if kind == Kind::Gzip {
                            crate::archive::member_name(name)
                        } else {
                            m.name.clone()
                        };
                        let child = format!("{display}!/{label}");
                        if let Err(err) = self.visit(
                            &members.path.join(i.to_string()),
                            &child,
                            Some(members.clone()),
                            budget,
                            depth + 1,
                            emit,
                        ) {
                            self.error(&child, &err, emit)
                        }
                    }
                    None
                }
            }
        };
        if let Some(g) = group {
            self.event(
                "batch",
                Some(g.clone()),
                |s| {
                    s.valid += 1;
                    s.files += 1;
                    s.lines += g.rows;
                    s.hits += g.hits;
                    for (total, count) in s.counts.iter_mut().zip(g.counts) {
                        *total += count
                    }
                },
                emit,
            );
        } else {
            self.state.lock().unwrap().1.valid += 1
        }

        let mut last = self.last_progress.lock().unwrap();
        if last.elapsed() >= std::time::Duration::from_millis(100) {
            *last = std::time::Instant::now();
            drop(last);
            self.event("progress", None, |_| {}, emit);
        }
        Ok(())
    }
    pub fn start_job(&self, emit: impl Fn(JobEvent) + Sync) -> JobSummary {
        let mut excluded = vec![self.store.work().to_owned()];
        excluded.extend(self.cache.root.clone());
        let result = std::thread::scope(|scope| -> Result<()> {
            let (sender, receiver) =
                std::sync::mpsc::sync_channel::<PathBuf>(self.request.settings.max_threads * 2);
            let emit_ref = &emit;
            let producer = scope.spawn(move || {
                walk_roots(
                    &self.request.paths,
                    &excluded,
                    |path| {
                        sender
                            .send(path)
                            .map_err(|_| anyhow::anyhow!("扫描队列已关闭"))
                    },
                    |msg| self.event("diagnostic", None, |s| s.errors.push(msg), emit_ref),
                    || self.cancel.load(Ordering::Relaxed),
                )
            });
            run_workers(self.request.settings.max_threads, move || {
                receiver.into_iter().par_bridge().for_each(|path| {
                    let name = path.to_string_lossy();
                    if let Err(err) = self.visit(
                        &path,
                        &name,
                        None,
                        &mut ArchiveBudget::default(),
                        0,
                        emit_ref,
                    ) {
                        self.error(&name, &err, emit_ref);
                    }
                })
            })?;
            producer
                .join()
                .map_err(|_| anyhow::anyhow!("目录读取线程中断"))?
        });
        if let Err(err) = result {
            self.error("搜索", &err, &emit)
        }
        self.event(
            "terminal",
            None,
            |s| {
                s.status = if self.cancel.load(Ordering::Relaxed) {
                    "cancelled"
                } else if s.errors.is_empty() {
                    "complete"
                } else if s.valid > 0 {
                    "partial"
                } else {
                    "failed"
                }
                .into()
            },
            &emit,
        );
        self.summary()
    }
}
