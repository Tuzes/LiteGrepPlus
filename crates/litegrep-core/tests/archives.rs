mod support;
use litegrep_core::{
    archive::{visit_archive, ArchiveBudget},
    text::{inspect, Kind},
};
use std::{
    fs::{self, File},
    sync::atomic::AtomicBool,
};
#[test]
fn formats_nested_members_and_bounds() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("data");
    support::profile("mixed", &path);
    let job = support::job(
        &[path.clone()],
        &["ERROR", "test", "libarchive"],
        temp.path(),
    );
    let summary = job.start_job(|_| {});
    assert_eq!(summary.status, "complete", "{:?}", summary.errors);
    let groups = job.store.read_groups(0, 512);
    for (suffix, line, text) in [
        ("outer.zip!/inner.log.gz!/inner.log", 2, "命中 ERROR HIT"),
        ("rar4.rar!/test.txt", 1, "test text document"),
        (
            "rar5.rar!/helloworld.txt",
            1,
            "hello libarchive test suite!",
        ),
        (
            "logs.tar.gz!/logs.tar!/folder/test.log",
            2,
            "命中 ERROR HIT",
        ),
        ("multi.gz!/multi", 3, "命中 ERROR HIT"),
    ] {
        let g = groups.iter().find(|g| g.path.ends_with(suffix)).unwrap();
        let r = job.store.read_rows(g.id, 0, 1).unwrap();
        assert_eq!(r[0].text, text);
        assert_eq!(r[0].line_no, line);
    }
    support::evidence("format-matrix.json", &groups);
    support::evidence("member-tree.json", &summary);
    let bad = path.join("broken.rar");
    fs::write(&bad, b"Rar!\x1a\x07\0").unwrap();
    let job = support::job(&[bad, path.join("ok.txt")], &["ERROR"], temp.path());
    let partial = job.start_job(|_| {});
    assert_eq!(partial.status, "partial");
    assert_eq!(partial.lines, 1);
    let out = tempfile::tempdir().unwrap();
    let file = path.join("outer.zip");
    assert_eq!(inspect(&mut File::open(&file).unwrap()).unwrap(), Kind::Zip);
    let err = visit_archive(
        &file,
        "outer.zip",
        Kind::Zip,
        out.path(),
        ArchiveBudget {
            bytes: 4,
            ..Default::default()
        },
        &AtomicBool::new(false),
    )
    .err()
    .unwrap();
    support::evidence(
        "archive-errors.json",
        serde_json::json!({"partial":partial,"limited":err.to_string()}),
    );
}

#[test]
fn duplicate_zip_members_keep_their_own_source_window() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("same.zip");
    let py = std::env::var_os("PYTHON").unwrap_or_else(|| "python3".into());
    assert!(std::process::Command::new(py).args(["-c","import sys,zipfile; z=zipfile.ZipFile(sys.argv[1],'w'); z.writestr('same.txt','first HIT'); z.writestr('same.txt','second HIT'); z.close()"]).arg(&path).status().unwrap().success());
    let job = support::job(&[path], &["HIT"], tmp.path());
    let summary = job.start_job(|_| {});
    assert_eq!(summary.files, 2);
    let groups = job.store.read_groups(0, 2);
    assert_eq!(groups[0].path, groups[1].path);
    assert_ne!(groups[0].id, groups[1].id);
    let lines: Vec<_> = groups
        .iter()
        .map(|g| {
            job.store
                .source_window(g.id, 1, 0, 0, &job.terms)
                .unwrap()
                .remove(0)
                .text
        })
        .collect();
    assert_eq!(lines, ["first HIT", "second HIT"]);
}
