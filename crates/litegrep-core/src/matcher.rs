use crate::model::Span;
use anyhow::{ensure, Context, Result};
use regex::{Regex, RegexSet};
use std::collections::HashSet;

pub struct CompiledTerms {
    pub names: Vec<String>,
    patterns: Vec<Regex>,
    candidates: RegexSet,
}
impl CompiledTerms {
    pub fn new(names: &[String], regex_mode: bool) -> Result<Self> {
        ensure!(!names.is_empty(), "请至少勾选一个关键词");
        let mut seen = HashSet::new();
        let names: Vec<_> = names.iter().filter(|s| seen.insert(*s)).cloned().collect();
        let mut patterns = Vec::new();
        for name in &names {
            ensure!(!name.is_empty(), "关键词不能为空");
            let pattern = if regex_mode {
                name.clone()
            } else {
                regex::escape(name)
            };
            patterns.push(Regex::new(&pattern).with_context(|| format!("无效表达式 {name}"))?);
        }
        let candidates = RegexSet::new(patterns.iter().map(Regex::as_str))?;
        Ok(Self {
            names,
            patterns,
            candidates,
        })
    }
    pub fn match_line(&self, text: &str) -> Vec<Span> {
        let mut spans = Vec::new();
        for term_id in self.candidates.matches(text).iter() {
            spans.extend(self.patterns[term_id].find_iter(text).map(|m| Span {
                term_id,
                start: m.start(),
                end: m.end(),
            }));
        }
        spans.sort_by_key(|s| (s.start, s.term_id));
        spans
    }
}
