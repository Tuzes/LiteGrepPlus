mod support;
use litegrep_core::{matcher::CompiledTerms, model::MatchRow};
use serde_json::json;
fn matcher(words: &[&str], re: bool) -> CompiledTerms {
    CompiledTerms::new(
        &words.iter().map(ToString::to_string).collect::<Vec<_>>(),
        re,
    )
    .unwrap()
}
#[test]
fn occurrences_unicode_overlaps_and_invalid_patterns() {
    let m = matcher(&["ERROR", "timeout", "ERROR"], false);
    let hits = m.match_line("ERROR timeout ERROR");
    assert_eq!(hits.len(), 3);
    assert_eq!(m.names.len(), 2);
    assert_eq!(matcher(&["a.b"], false).match_line("a.b aXb").len(), 1);
    assert_eq!(
        matcher(&["ERR.*R|WARN"], true)
            .match_line("WARN ERROR")
            .len(),
        2
    );
    assert_eq!(matcher(&["^$"], true).match_line("").len(), 1);
    let overlaps = matcher(&["foo", "foobar"], false).match_line("foobar");
    assert_eq!(overlaps.len(), 2);
    support::evidence("matches.json", json!({"repeated":hits,"overlaps":overlaps}));
    let text = "🙂中文timeout";
    let spans = m.match_line(text);
    assert_eq!(spans[0].start, 10);
    let row = MatchRow {
        line_no: 1,
        location: None,
        text: text.into(),
        spans: spans.clone(),
    }
    .utf16();
    assert_eq!((row.spans[0].start, row.spans[0].end), (4, 11));
    support::evidence("unicode-spans.json", json!({"utf8":spans,"utf16":row}));
    let errors: Vec<_> = [vec!["[".into()], vec![], vec!["".into()]]
        .iter()
        .map(|v| CompiledTerms::new(v, true).err().unwrap().to_string())
        .collect();
    support::evidence("invalid-patterns.json", errors);
}
