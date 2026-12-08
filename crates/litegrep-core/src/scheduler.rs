use crate::cache::Members;
use crate::{
    archive::check_cancel,
    matcher::CompiledTerms,
    model::*,
    results::{ResultSink, ResultStore},
    source::{Source, Stamp},
    text::{read_from, Encoding, LineCheckpoint, LogicalLine},
};
use anyhow::{ensure, Result};
use rayon::prelude::*;
use std::path::Path;
use std::sync::{atomic::AtomicBool, Arc};

pub fn run_workers<T: Send>(threads: usize, work: impl FnOnce() -> T + Send) -> Result<T> {
    use std::sync::{Mutex, OnceLock};
    static WORKERS: OnceLock<Mutex<Option<Arc<rayon::ThreadPool>>>> = OnceLock::new();
    let pool = {
        let mut shared = WORKERS.get_or_init(Default::default).lock().unwrap();
        if shared
            .as_ref()
            .is_none_or(|pool| pool.current_num_threads() != threads)
        {
            *shared = Some(Arc::new(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()?,
            ));
        }
        shared.as_ref().unwrap().clone()
    };
    Ok(pool.install(work))
}
pub fn scan_source(
    path: &Path,
    display: &str,
    encoding: Encoding,
    bom: usize,
    pin: Option<Arc<Members>>,
    terms: &CompiledTerms,
    store: &ResultStore,
    cancel: &AtomicBool,
    trace: Option<&crate::trace::WorkerTrace>,
) -> Result<Option<FileGroup>> {
    let stamp = Stamp::read(path)?;
    let (id, index, mut db) = store.begin()?;
    let txn = db.transaction()?;
    let mut group = FileGroup {
        id,
        path: display.to_owned(),
        rows: 0,
        hits: 0,
        total_lines: 0,
        counts: vec![0; terms.names.len()],
    };
    {
        let mut checkpoint = txn.prepare("INSERT INTO checkpoints VALUES (?,?)")?;
        let mut insert = txn.prepare("INSERT INTO matches VALUES (?,?,?,?)")?;
        let mut block = Vec::with_capacity(1024);
        let mut bytes = 0;
        let mut flush = |block: &mut Vec<LogicalLine>, group: &mut FileGroup| -> Result<()> {
            check_cancel(cancel)?;
            let rows: Vec<_> = block
                .par_chunks(64)
                .map(|chunk| {
                    crate::trace::WorkerTrace::measure(trace, "match", || {
                        chunk
                            .iter()
                            .map(|line| terms.match_decoded_line(line))
                            .collect::<Vec<_>>()
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .flatten()
                .collect();
            for (line, spans) in block.drain(..).zip(rows) {
                if spans.is_empty() {
                    continue;
                }
                for span in &spans {
                    group.counts[span.term_id] += 1
                }
                group.hits += spans.len() as u64;
                insert.execute(rusqlite::params![
                    group.rows,
                    line.line_no,
                    line.text,
                    serde_json::to_string(&spans)?
                ])?;
                group.rows += 1;
            }
            Ok(())
        };
        read_from(
            path,
            encoding,
            LineCheckpoint {
                line_no: 1,
                offset: bom as u64,
            },
            |line| {
                if line.line_no % 1024 == 1 {
                    check_cancel(cancel)?;
                    checkpoint.execute([line.line_no, line.offset])?;
                }
                group.total_lines = line.line_no;
                bytes += line.text.len();
                block.push(line);
                if block.len() >= 1024 || bytes >= 1024 * 1024 {
                    flush(&mut block, &mut group)?;
                    bytes = 0
                }
                Ok(true)
            },
        )?;
        flush(&mut block, &mut group)?;
    }
    ensure!(stamp == Stamp::read(path)?, "源文件在扫描期间发生改变");
    if group.rows == 0 {
        return Ok(None);
    }
    txn.commit()?;
    drop(db);
    store.publish(
        group.clone(),
        Source {
            path: path.to_owned(),
            stamp,
            encoding: Some(encoding),
            pin,
        },
        index,
    )?;
    Ok(Some(group))
}
