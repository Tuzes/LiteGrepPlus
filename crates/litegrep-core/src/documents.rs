//! Plugin host. File-format knowledge stays in the registered reader crates.
use crate::{
    cache::Members,
    matcher::CompiledTerms,
    model::FileGroup,
    results::{ResultSink, ResultStore},
    source::{Source, Stamp},
};
use anyhow::{ensure, Result};
use litegrep_plugin_api::{DocumentPlugin, Input};
use std::{
    path::Path,
    sync::{atomic::AtomicBool, Arc},
};

pub fn scan(
    plugin: &dyn DocumentPlugin,
    path: &Path,
    display: &str,
    extension: &str,
    pin: Option<Arc<Members>>,
    terms: &CompiledTerms,
    store: &ResultStore,
    cancel: &AtomicBool,
) -> Result<Option<FileGroup>> {
    let stamp = Stamp::read(path)?;
    let (id, index, mut db) = store.begin()?;
    let txn = db.transaction()?;
    let mut group = FileGroup {
        id,
        path: display.into(),
        rows: 0,
        hits: 0,
        total_lines: 0,
        counts: vec![0; terms.names.len()],
    };
    {
        let mut items = txn.prepare("INSERT INTO document_items VALUES (?,?,?)")?;
        let mut matches = txn.prepare("INSERT INTO matches VALUES (?,?,?,?)")?;
        let mut bytes = 0usize;
        plugin.extract(
            Input {
                path,
                extension,
                work: store.work(),
                cancel,
            },
            &mut |location, text| {
                crate::archive::check_cancel(cancel)?;
                bytes = bytes.saturating_add(text.len() + location.len());
                ensure!(
                    bytes <= 256 << 20 && group.total_lines < 2_000_000,
                    "文档文本索引超过容量限制"
                );
                group.total_lines += 1;
                items.execute((group.total_lines, location, text))?;
                let spans = terms.match_line(text);
                if !spans.is_empty() {
                    matches.execute((
                        group.rows,
                        group.total_lines,
                        text,
                        serde_json::to_string(&spans)?,
                    ))?;
                    group.rows += 1;
                    group.hits += spans.len() as u64;
                    for span in spans {
                        group.counts[span.term_id] += 1;
                    }
                }
                Ok(())
            },
        )?;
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
            path: path.into(),
            encoding: None,
            stamp,
            pin,
        },
        index,
    )?;
    Ok(Some(group))
}
