mod support;
use litegrep_core::{input::walk_roots, text::*};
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
