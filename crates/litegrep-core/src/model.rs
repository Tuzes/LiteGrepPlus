use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRequest {
    pub paths: Vec<PathBuf>,
    pub terms: Vec<String>,
    pub settings: crate::config::Settings,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub term_id: usize,
    pub start: usize,
    pub end: usize,
}
pub type SourceId = u64;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    pub line_no: u64,
    pub text: String,
    pub spans: Vec<Span>,
}
impl MatchRow {
    pub fn utf16(mut self) -> Self {
        let positions: std::collections::BTreeSet<_> =
            self.spans.iter().flat_map(|s| [s.start, s.end]).collect();
        let mut map = std::collections::HashMap::new();
        let mut prev = 0;
        let mut units = 0;
        for pos in positions {
            units += self.text[prev..pos].encode_utf16().count();
            map.insert(pos, units);
            prev = pos;
        }
        for span in &mut self.spans {
            span.start = map[&span.start];
            span.end = map[&span.end]
        }
        self
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileGroup {
    pub id: SourceId,
    pub path: String,
    pub rows: u64,
    pub hits: u64,
    pub total_lines: u64,
    pub counts: Vec<u64>,
}
#[derive(Default, Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSummary {
    pub status: String,
    pub files: u64,
    pub lines: u64,
    pub hits: u64,
    pub counts: Vec<u64>,
    pub valid: u64,
    pub skipped: u64,
    pub errors: Vec<String>,
    pub notices: Vec<String>,
    pub extracted: u64,
    pub cache_hits: u64,
}
