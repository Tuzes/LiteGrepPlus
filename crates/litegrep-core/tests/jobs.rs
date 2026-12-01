mod support;
use litegrep_core::{config::Settings, job::Job, model::SearchRequest};
use std::sync::Mutex;
#[test]
fn worker_limits_equivalence_terminal_and_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("mixed");
    support::profile("mixed", &dir);
    let mut runs = vec![];
    for n in [1, 2, 4] {
        let j = Job::new(SearchRequest {
            paths: vec![dir.clone()],
            terms: vec!["ERROR".into(), "test".into()],
            settings: Settings {
                max_threads: n,
                cache_path: tmp.path().to_string_lossy().into_owned(),
                ..Settings::default()
            },
        })
        .unwrap();
        let events = Mutex::new(vec![]);
        let summary = j.start_job(|e| events.lock().unwrap().push((e.seq, e.kind)));
        assert_eq!(summary.status, "complete");
        let events = events.into_inner().unwrap();
        assert_eq!(events.last().unwrap().1, "terminal");
        assert!(events.windows(2).all(|w| w[1].0 == w[0].0 + 1));
        let mut lines = vec![];
        for g in j.store.read_groups(0, 512) {
            for r in j.store.read_rows(g.id, 0, 512).unwrap() {
                lines.push((g.path.clone(), r.line_no, r.text));
            }
        }
        lines.sort();
        runs.push(lines);
    }
    assert_eq!(runs[0], runs[1]);
    assert_eq!(runs[1], runs[2]);
    support::evidence("one-vs-four.json", &runs);
    let j = support::job(&[dir.clone()], &["ERROR"], tmp.path());
    let cancelled = j.start_job(|e| {
        if e.kind == "batch" {
            j.cancel_job();
            j.cancel_job()
        }
    });
    assert_eq!(cancelled.status, "cancelled");
    let restart = support::job(&[dir], &["ERROR"], tmp.path()).start_job(|_| {});
    assert_eq!(restart.status, "complete");
    support::evidence("cancel-and-restart.json", [cancelled, restart]);
}
