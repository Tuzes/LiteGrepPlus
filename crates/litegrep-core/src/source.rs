use crate::{
    cache::Members,
    matcher::CompiledTerms,
    model::MatchRow,
    text::{self, Encoding, LineCheckpoint},
};
use anyhow::{ensure, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
#[derive(PartialEq, Eq, Clone)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}
impl Stamp {
    pub fn read(path: &Path) -> Result<Self> {
        let m = fs::metadata(path)?;
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            len: m.len(),
            modified: m.modified().ok(),
            #[cfg(unix)]
            identity: (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()),
        })
    }
}
pub struct Source {
    pub path: PathBuf,
    pub encoding: Option<Encoding>,
    pub stamp: Stamp,
    pub pin: Option<Arc<Members>>,
}
pub fn read_source_window(
    source: &Source,
    at: LineCheckpoint,
    first: u64,
    last: u64,
    terms: &CompiledTerms,
) -> Result<Vec<MatchRow>> {
    ensure!(
        Stamp::read(&source.path)? == source.stamp,
        "源文件已改变，请重新搜索"
    );
    let mut rows = Vec::new();
    text::read_from(
        &source.path,
        source
            .encoding
            .ok_or_else(|| anyhow::anyhow!("来源不是文本文件"))?,
        at,
        |line| {
            if line.line_no >= first {
                rows.push(MatchRow {
                    line_no: line.line_no,
                    location: None,
                    spans: terms.match_decoded_line(&line),
                    text: line.text,
                });
            }
            Ok(line.line_no < last)
        },
    )?;
    ensure!(
        Stamp::read(&source.path)? == source.stamp,
        "源文件已改变，请重新搜索"
    );
    Ok(rows)
}
