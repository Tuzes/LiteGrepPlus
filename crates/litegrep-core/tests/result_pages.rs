mod support;
use std::{fs, io::Write};
#[test]
fn pages_checkpoints_and_source_change() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("large.txt");
    let mut file = fs::File::create(&path).unwrap();
    for n in 1..=5001 {
        writeln!(file, "{n} 🙂HIT\r").unwrap();
    }
    drop(file);
    let j = support::job(&[path.clone()], &["HIT"], tmp.path());
    assert_eq!(j.start_job(|_| {}).lines, 5001);
    let g = &j.store.read_groups(0, 1)[0];
    let mut samples = vec![];
    for start in [0, 3000, 5000] {
        let rows = j.store.read_rows(g.id, start, 10_000).unwrap();
        assert!(rows.len() <= 512);
        assert_eq!(rows[0].line_no, start + 1);
        assert_eq!(rows[0].text, format!("{} 🙂HIT", start + 1));
        samples.push(rows[0].clone());
    }
    support::evidence("page-oracle.json", samples);
    let ctx = j.store.source_window(g.id, 4091, 1, 1, &j.terms).unwrap();
    assert_eq!(
        ctx.iter().map(|r| r.line_no).collect::<Vec<_>>(),
        [4090, 4091, 4092]
    );
    support::evidence("source-windows.json", ctx);
    assert!(j.store.read_rows(g.id, 5001, 8).unwrap().is_empty());
    assert!(j.store.read_rows(99, 0, 1).is_err());
    fs::write(&path, "changed").unwrap();
    let err = j
        .store
        .source_window(g.id, 1, 0, 0, &j.terms)
        .unwrap_err()
        .to_string();
    assert!(err.contains("改变"));
    assert_eq!(
        j.store.read_rows(g.id, 5000, 1).unwrap()[0].text,
        "5001 🙂HIT"
    );
    support::evidence("stale-and-partial.json", err);
    if let Some(dir) = std::env::var_os("LITEGREP_EVIDENCE") {
        let index = fs::read_dir(j.store.work())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let conn = rusqlite::Connection::open(index).unwrap();
        let plan:String=conn.query_row("EXPLAIN QUERY PLAN SELECT * FROM matches WHERE ordinal>=5000 ORDER BY ordinal LIMIT 1",[],|r|r.get(3)).unwrap();
        assert!(plan.contains("PRIMARY KEY"));
        fs::write(std::path::PathBuf::from(dir).join("query-plan.txt"), plan).unwrap();
    }
}

#[test]
fn long_row_continuation_preserves_four_byte_characters() {
    use litegrep_core::results::RowPreview;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("long.txt");
    let text = format!("{}WARN", "字🙂".repeat(20_000));
    fs::write(&path, &text).unwrap();
    let job = support::job(&[path], &["WARN"], tmp.path());
    assert_eq!(job.start_job(|_| {}).lines, 1);
    let id = job.store.read_groups(0, 1)[0].id;
    let rows = job.store.read_previews(id, 0, 1).unwrap();
    let RowPreview::Deferred {
        text_bytes,
        span_bytes,
        ..
    } = rows[0]
    else {
        panic!("expected segmented row")
    };
    let load = |size: u64, spans: bool| {
        let mut bytes = vec![];
        while (bytes.len() as u64) < size {
            let part = job
                .store
                .row_part(id, 0, bytes.len() as u64, spans)
                .unwrap();
            assert!(!part.is_empty() && part.len() <= 65536);
            bytes.extend(part);
        }
        bytes
    };
    assert_eq!(load(text_bytes, false), text.as_bytes());
    let spans: Vec<litegrep_core::model::Span> =
        serde_json::from_slice(&load(span_bytes, true)).unwrap();
    assert_eq!(&text[spans[0].start..spans[0].end], "WARN");
}
