use crate::{model::Span, text::LogicalLine};
use anyhow::{ensure, Context, Result};
use regex::RegexSet;
use regex_automata::{meta::Regex, Input};
use std::{collections::HashSet, ops::Range};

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
        let mut expressions = Vec::new();
        // Keep the same limits as regex::Regex while allowing bounded searches.
        let mut builder = Regex::builder();
        builder.configure(
            Regex::config()
                .nfa_size_limit(Some(10 * (1 << 20)))
                .hybrid_cache_capacity(2 * (1 << 20)),
        );
        for name in &names {
            ensure!(!name.is_empty(), "关键词不能为空");
            let pattern = if regex_mode {
                name.clone()
            } else {
                regex::escape(name)
            };
            patterns.push(
                builder
                    .build(&pattern)
                    .with_context(|| format!("无效表达式 {name}"))?,
            );
            expressions.push(pattern);
        }
        let candidates = RegexSet::new(expressions)?;
        Ok(Self {
            names,
            patterns,
            candidates,
        })
    }
    pub fn match_line(&self, text: &str) -> Vec<Span> {
        self.match_spans(text, &[])
    }
    pub(crate) fn match_decoded_line(&self, line: &LogicalLine) -> Vec<Span> {
        self.match_spans(&line.text, &line.malformed)
    }
    fn match_spans(&self, text: &str, malformed: &[Range<usize>]) -> Vec<Span> {
        let mut spans = Vec::new();
        for term_id in self.candidates.matches(text).iter() {
            let mut search = |range| {
                let input = Input::new(text).span(range);
                spans.extend(self.patterns[term_id].find_iter(input).map(|m| Span {
                    term_id,
                    start: m.start(),
                    end: m.end(),
                }));
            };
            if malformed.is_empty() {
                search(0..text.len());
                continue;
            }
            // Bounded searches preserve line anchors without bridging malformed bytes.
            let mut start = 0;
            for bad in malformed {
                if start < bad.start {
                    search(start..bad.start);
                }
                start = bad.end;
            }
            if start < text.len() {
                search(start..text.len());
            }
        }
        spans.sort_by_key(|s| (s.start, s.term_id));
        spans
    }
}
