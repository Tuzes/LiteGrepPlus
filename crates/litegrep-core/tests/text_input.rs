mod support;
use litegrep_core::{config::Settings, input::walk_roots, job::Job, model::SearchRequest, text::*};
use std::{
    fs,
    io::{self, BufReader, Read},
};
struct Broken;
impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("injected read error"))
    }
}
#[test]
fn dedup_decode_and_filter() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("中文 路径");
    support::profile("mixed", &dir);
    #[cfg(unix)]
    std::os::unix::fs::symlink(&dir, dir.join("loop")).unwrap();
    let mut sources = vec![];
    let mut errors = vec![];
    walk_roots(
        &[dir.clone(), dir.join("gbk"), dir.join("missing")],
        &[],
        |p| {
            sources.push(p);
            Ok(())
        },
        |e| errors.push(e),
        || false,
    )
    .unwrap();
    assert_eq!(sources.iter().filter(|p| p.ends_with("gbk")).count(), 1);
    assert_eq!(errors.len(), 1);
    support::evidence("sources.json", &sources);
    let mut decoded = serde_json::Map::new();
    for name in ["utf-8", "utf-16le", "utf-16be", "gbk"] {
        let path = dir.join(name);
        let Kind::Text(enc, bom) = inspect(&mut fs::File::open(&path).unwrap()).unwrap() else {
            panic!()
        };
        let mut lines = vec![];
        read_from(
            &path,
            enc,
            LineCheckpoint {
                line_no: 1,
                offset: bom as u64,
            },
            |line| {
                lines.push(line.text);
                Ok(true)
            },
        )
        .unwrap();
        assert_eq!(lines, ["就绪", "命中 ERROR HIT", "末行"]);
        decoded.insert(name.into(), serde_json::json!(lines));
    }
    support::evidence("decoded-lines.json", decoded);
    for input in [b"".as_slice(), b"\x89PNG\r\n", b"abc\0xyz"] {
        assert!(matches!(classify_source(input), Kind::Skip(_)))
    }
    let failure =
        decode_lines(BufReader::new(Broken), Encoding::Utf8, 1, 0, |_| Ok(true)).unwrap_err();
    errors.push(failure.to_string());
    support::evidence("skips-and-errors.json", errors);
}

#[test]
fn malformed_log_bytes_do_not_discard_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("android.log");
    let mut data = b"bootstrap\n".repeat(1024);
    data.extend_from_slice(
        b"HIT before\nLEFT\xffRIGHT HIT\nX\0\0Y HIT\xffZ\nHIT after \xef\xbf\xbd\n",
    );
    fs::write(&path, data).unwrap();
    let job = Job::new(SearchRequest {
        paths: vec![path],
        terms: [
            "^HIT",
            "LEFT.*RIGHT",
            "^RIGHT",
            "LEFT$",
            ".*HIT",
            "�",
            "X.*Y",
        ]
        .map(str::to_owned)
        .to_vec(),
        settings: Settings {
            regex: true,
            ..Settings::default()
        },
    })
    .unwrap();
    let summary = job.start_job(|_| {});
    assert_eq!(summary.status, "complete");
    assert!(summary.errors.is_empty());
    let groups = job.store.read_groups(0, 10);
    assert_eq!(groups.len(), 1);
    let rows = job.store.read_rows(groups[0].id, 0, 10).unwrap();
    assert_eq!(
        rows.iter().map(|row| row.line_no).collect::<Vec<_>>(),
        [1025, 1026, 1027, 1028]
    );
    let damaged = &rows[1];
    assert_eq!(damaged.text, "LEFT�RIGHT HIT");
    assert_eq!(damaged.spans.len(), 1);
    let span = &damaged.spans[0];
    assert_eq!(span.term_id, 4);
    assert_eq!(&damaged.text[span.start..span.end], "RIGHT HIT");
    assert_eq!(rows[2].text, "X�Y HIT�Z");
    assert_eq!(rows[2].spans.len(), 1);
    assert_eq!(
        &rows[2].text[rows[2].spans[0].start..rows[2].spans[0].end],
        "Y HIT"
    );
    assert!(rows[3].spans.iter().any(|span| span.term_id == 5));
    let context = job
        .store
        .source_window(groups[0].id, 1026, 1, 1, &job.terms)
        .unwrap();
    assert_eq!(context[1].text, damaged.text);
    assert_eq!(context[1].spans, damaged.spans);
}

#[test]
fn sparse_damage_in_the_detection_sample_and_trailing_units() {
    let utf8 = b"12-02 HIT \xff before the log continues\n";
    assert_eq!(classify_source(utf8), Kind::Text(Encoding::Utf8, 0));
    let mut rows = Vec::new();
    let utf16 = [b'A', 0, 0, 0xd8, b'B', 0, b'\n', 0, b'C', 0, 0xff];
    decode_lines(
        BufReader::with_capacity(1, &utf16[..]),
        Encoding::Utf16Le,
        1,
        0,
        |line| {
            rows.push((line.offset, line.text, line.malformed));
            Ok(true)
        },
    )
    .unwrap();
    assert_eq!(
        rows,
        [(0, "A�B".into(), vec![1..4]), (8, "C�".into(), vec![1..4])]
    );
}
