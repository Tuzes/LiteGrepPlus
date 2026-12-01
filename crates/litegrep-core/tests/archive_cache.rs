mod support;
use litegrep_core::{archive::ArchiveBudget, cache::ArchiveCache, config::Settings, text::Kind};
use std::fs::{self, OpenOptions};
use std::sync::atomic::AtomicBool;
#[test]
fn content_key_pins_repair_and_concurrent_build() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("data");
    support::profile("mixed", &dir);
    let job = |terms: &[&str]| support::job(&[dir.join("outer.zip")], terms, tmp.path());
    let cold = job(&["HIT"]).start_job(|_| {});
    let warm = job(&["ERROR"]).start_job(|_| {});
    assert_eq!(cold.extracted, 2);
    assert_eq!(warm.extracted, 0);
    assert_eq!(warm.cache_hits, 2);
    support::evidence("cold-warm.json", [cold, warm]);
    let settings = Settings {
        cache_path: tmp.path().to_string_lossy().into(),
        ..Settings::default()
    };
    let cache = ArchiveCache::new(&settings);
    let src = dir.join("rar5.rar");
    let cancel = AtomicBool::new(false);
    let fetch = || {
        cache
            .get_or_build(
                &src,
                "rar5.rar",
                Kind::Rar,
                tmp.path(),
                ArchiveBudget::default(),
                &cancel,
            )
            .unwrap()
    };
    let results = std::thread::scope(|s| {
        let a = s.spawn(fetch);
        let b = s.spawn(fetch);
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|x| !x.warm).count(), 1);
    support::evidence(
        "concurrent-build.json",
        results.iter().map(|x| x.warm).collect::<Vec<_>>(),
    );
    let path = results[0].path.clone();
    drop(results);
    fs::remove_file(path.join("0")).unwrap();
    assert!(!fetch().warm);
    let original = fs::read(&src).unwrap();
    let mtime = src.metadata().unwrap().modified().unwrap();
    let mut changed = original.clone();
    changed[0] = 0;
    fs::write(&src, changed).unwrap();
    OpenOptions::new()
        .write(true)
        .open(&src)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    let rejected = cache
        .get_or_build(
            &src,
            "rar5.rar",
            Kind::Rar,
            tmp.path(),
            ArchiveBudget::default(),
            &cancel,
        )
        .err()
        .unwrap();
    support::evidence(
        "same-metadata-change.json",
        serde_json::json!({"bytes":original.len(),"error":rejected.to_string()}),
    );
    fs::write(&src, original).unwrap();
    let blocked = tmp.path().join("a-file");
    fs::write(&blocked, "keep").unwrap();
    let fallback = ArchiveCache::new(&Settings {
        cache_path: blocked.to_string_lossy().into(),
        ..settings
    });
    let held = fallback
        .get_or_build(
            &src,
            "rar5.rar",
            Kind::Rar,
            tmp.path(),
            ArchiveBudget::default(),
            &cancel,
        )
        .unwrap();
    let transient = held.path.clone();
    assert!(transient.exists());
    drop(held);
    assert!(!transient.exists());
    assert_eq!(fs::read_to_string(blocked).unwrap(), "keep");
    support::evidence(
        "quota-recovery.json",
        serde_json::json!({"fallbackRemoved":!transient.exists(),"repaired":path.join("0").exists()}),
    );
}

#[test]
fn changed_valid_content_and_active_quota() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings {
        cache_path: tmp.path().to_string_lossy().into_owned(),
        cache_limit_mb: 1,
        ..Settings::default()
    };
    let cache = ArchiveCache::new(&settings);
    let source = tmp.path().join("entry.gz");
    let put = |byte: u8, n: usize| {
        let mut gz = flate2::write::GzEncoder::new(
            fs::File::create(&source).unwrap(),
            flate2::Compression::none(),
        );
        gz.write_all(&vec![byte; n]).unwrap();
        gz.finish().unwrap();
    };
    let get = || {
        cache
            .get_or_build(
                &source,
                "entry.gz",
                Kind::Gzip,
                tmp.path(),
                ArchiveBudget::default(),
                &AtomicBool::new(false),
            )
            .unwrap()
    };
    put(b'a', 700000);
    let first = get();
    let original = source.metadata().unwrap();
    let mtime = original.modified().unwrap();
    put(b'b', 700000);
    OpenOptions::new()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    assert_eq!(source.metadata().unwrap().len(), original.len());
    let second = get();
    assert!(second.temporary);
    assert!(!second.warm);
    assert_eq!(fs::read(first.path.join("0")).unwrap()[0], b'a');
    assert_eq!(fs::read(second.path.join("0")).unwrap()[0], b'b');
    support::evidence(
        "valid-same-metadata.json",
        serde_json::json!({"length":original.len(),"sameMtime":source.metadata().unwrap().modified().unwrap()==mtime,"pinned":first.path,"temporary":second.path}),
    );
    let pinned = first.path.clone();
    drop(first);
    let saved = get();
    assert!(!saved.temporary);
    assert!(!pinned.exists());
    drop(saved);
    put(b'c', 1_000_001);
    let oversized = get();
    assert!(oversized.temporary);
}
