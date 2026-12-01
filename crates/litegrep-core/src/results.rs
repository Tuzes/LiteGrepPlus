use crate::{
    matcher::CompiledTerms,
    model::*,
    source::{self, Source},
    text::LineCheckpoint,
};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OpenFlags};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tempfile::{NamedTempFile, TempDir};

pub trait ResultSink: Send + Sync {
    fn publish(&self, group: FileGroup, source: Source, index: NamedTempFile) -> Result<()>;
}
struct Published {
    group: FileGroup,
    source: Source,
    index: NamedTempFile,
}
pub struct ResultStore {
    sources: Mutex<BTreeMap<SourceId, Arc<Published>>>,
    ordered: Mutex<Vec<FileGroup>>,
    next: AtomicU64,
    work: TempDir,
}
impl ResultStore {
    pub fn new() -> Result<Self> {
        Ok(Self {
            work: tempfile::Builder::new().prefix("litegrep-job-").tempdir()?,
            sources: Mutex::default(),
            ordered: Mutex::default(),
            next: AtomicU64::new(1),
        })
    }
    pub fn work(&self) -> &Path {
        self.work.path()
    }
    pub fn begin(&self) -> Result<(SourceId, NamedTempFile, Connection)> {
        let tmp = NamedTempFile::new_in(self.work())?;
        let db = Connection::open(tmp.path())?;
        db.execute_batch(include_str!("result_schema.sql"))?;
        Ok((self.next.fetch_add(1, Ordering::Relaxed), tmp, db))
    }
    pub fn read_groups(&self, first: usize, limit: usize) -> Vec<FileGroup> {
        self.ordered
            .lock()
            .unwrap()
            .iter()
            .skip(first)
            .take(limit.min(512))
            .cloned()
            .collect()
    }
    fn open(&self, id: SourceId) -> Result<(Arc<Published>, Connection)> {
        let source = self
            .sources
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .context("未知来源")?;
        let db =
            Connection::open_with_flags(source.index.path(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok((source, db))
    }
    pub fn external_path(&self, id: SourceId) -> Result<std::path::PathBuf> {
        let (entry, _) = self.open(id)?;
        let source = &entry.source;
        ensure!(
            source::Stamp::read(&source.path)? == source.stamp,
            "源文件已改变，请重新搜索"
        );
        if source.pin.is_none() {
            return Ok(std::path::absolute(&source.path)?);
        }
        // The archive cache uses numeric filenames. Give external viewers a separate copy
        // with the member's real extension and never expose a writable cache entry.
        let filename = entry
            .group
            .path
            .rsplit(['/', '\\'])
            .next()
            .context("缺少归档文件名")?;
        ensure!(
            Path::new(filename).components().count() == 1
                && matches!(
                    Path::new(filename).components().next(),
                    Some(std::path::Component::Normal(_))
                ),
            "归档文件名无效"
        );
        let dir = tempfile::Builder::new()
            .prefix("open-")
            .tempdir_in(self.work())?;
        let copy = dir.path().join(filename);
        std::fs::copy(&source.path, &copy)?;
        let _ = dir.keep();
        Ok(copy)
    }
    pub fn read_rows(&self, id: SourceId, first: u64, limit: usize) -> Result<Vec<MatchRow>> {
        let (_, db) = self.open(id)?;
        let mut stmt = db.prepare(
            "SELECT line_no,matches.text,spans,location FROM matches LEFT JOIN document_items USING(line_no) WHERE ordinal>=?1 ORDER BY ordinal LIMIT ?2",
        )?;
        let mut cursor = stmt.query(params![first, limit.min(512)])?;
        let mut result = Vec::new();
        while let Some(row) = cursor.next()? {
            result.push(MatchRow {
                line_no: row.get(0)?,
                location: row.get(3)?,
                text: row.get(1)?,
                spans: serde_json::from_str(&row.get::<_, String>(2)?)?,
            });
        }
        Ok(result)
    }
    pub fn source_window(
        &self,
        id: SourceId,
        anchor: u64,
        before: u64,
        after: u64,
        terms: &CompiledTerms,
    ) -> Result<Vec<MatchRow>> {
        let (source, db) = self.open(id)?;
        ensure!(
            anchor >= 1 && anchor <= source.group.total_lines,
            "源行号越界"
        );
        let first = anchor.saturating_sub(before.min(255)).max(1);
        let last = anchor
            .saturating_add(after.min(256))
            .min(source.group.total_lines);
        if source.source.encoding.is_none() {
            ensure!(
                source::Stamp::read(&source.source.path)? == source.source.stamp,
                "源文件已改变，请重新搜索"
            );
            let mut query = db.prepare("SELECT line_no, location, text FROM document_items WHERE line_no BETWEEN ? AND ? ORDER BY line_no")?;
            let rows = query
                .query_map([first, last], |r| {
                    let text: String = r.get(2)?;
                    Ok(MatchRow {
                        line_no: r.get(0)?,
                        location: r.get(1)?,
                        spans: terms.match_line(&text),
                        text,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            return Ok(rows);
        }
        let checkpoint=db.query_row("SELECT line_no,byte_offset FROM checkpoints WHERE line_no<=? ORDER BY line_no DESC LIMIT 1",[first],|r|Ok(LineCheckpoint{line_no:r.get(0)?,offset:r.get(1)?}))?;
        source::read_source_window(&source.source, checkpoint, first, last, terms)
    }
}
impl ResultSink for ResultStore {
    fn publish(&self, group: FileGroup, source: Source, index: NamedTempFile) -> Result<()> {
        self.sources.lock().unwrap().insert(
            group.id,
            Arc::new(Published {
                group: group.clone(),
                source,
                index,
            }),
        );
        self.ordered.lock().unwrap().push(group);
        Ok(())
    }
}

/// Large text and interval arrays are fetched separately, in bounded byte slices.
#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum RowPreview {
    Inline(MatchRow),
    Deferred {
        #[serde(rename = "lineNo")]
        line_no: u64,
        location: Option<String>,
        ordinal: u64,
        #[serde(rename = "textBytes")]
        text_bytes: u64,
        #[serde(rename = "spanBytes")]
        span_bytes: u64,
    },
}
impl ResultStore {
    pub fn read_previews(&self, id: SourceId, first: u64, limit: usize) -> Result<Vec<RowPreview>> {
        let (_, db) = self.open(id)?;
        let mut stmt = db.prepare(
            "SELECT ordinal,line_no,length(CAST(text AS BLOB)),length(CAST(spans AS BLOB)),
          CASE WHEN length(CAST(text AS BLOB))+length(spans)<=16384 THEN text END,
          CASE WHEN length(CAST(text AS BLOB))+length(spans)<=16384 THEN spans END,
          (SELECT location FROM document_items WHERE line_no=matches.line_no)
          FROM matches WHERE ordinal>=? ORDER BY ordinal LIMIT ?",
        )?;
        let mut rows = stmt.query(params![first, limit.min(512)])?;
        let mut previews = Vec::new();
        while let Some(row) = rows.next()? {
            let line_no = row.get(1)?;
            previews.push(match row.get::<_, Option<String>>(4)? {
                Some(text) => RowPreview::Inline(
                    MatchRow {
                        line_no,
                        location: row.get(6)?,
                        text,
                        spans: serde_json::from_str(&row.get::<_, String>(5)?)?,
                    }
                    .utf16(),
                ),
                None => RowPreview::Deferred {
                    location: row.get(6)?,
                    ordinal: row.get(0)?,
                    line_no,
                    text_bytes: row.get(2)?,
                    span_bytes: row.get(3)?,
                },
            });
        }
        Ok(previews)
    }
    pub fn row_part(
        &self,
        id: SourceId,
        ordinal: u64,
        offset: u64,
        spans: bool,
    ) -> Result<Vec<u8>> {
        let (_, db) = self.open(id)?;
        let query = if spans {
            "SELECT substr(CAST(spans AS BLOB),?+1,65536) FROM matches WHERE ordinal=?"
        } else {
            "SELECT substr(CAST(text AS BLOB),?+1,65536) FROM matches WHERE ordinal=?"
        };
        Ok(db.query_row(query, params![offset, ordinal], |r| r.get(0))?)
    }
}
