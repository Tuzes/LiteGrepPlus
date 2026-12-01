use std::{path::Path, process::Command};
#[test]
fn pipe_contract_and_config() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_litegrep"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let demo = "src-tauri/resources/demo";
    let matches = run(&["-e", "ERROR", "-e", "WARN", "-e", "timeout", "--", demo]);
    assert!(matches.status.success());
    let text = String::from_utf8(matches.stdout).unwrap();
    assert_eq!(text.lines().count(), 10);
    let config = run(&[
        "--config",
        "qa/fixtures/config/prototype-v1.json",
        "--",
        demo,
    ]);
    let config = String::from_utf8(config.stdout).unwrap();
    let mut a = text.lines().collect::<Vec<_>>();
    a.sort();
    let mut b = config.lines().collect::<Vec<_>>();
    b.sort();
    assert_eq!(a, b);
    for (args, code) in [
        (vec!["NO_HITS", demo], 1),
        (vec!["-E", "[", demo], 2),
        (vec!["-j", "0", "k", demo], 2),
        (vec!["ERROR", demo, "does-not-exist"], 2),
        (vec!["--nonexistent"], 2),
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(code));
        if code == 2 {
            assert!(!out.stderr.is_empty())
        }
    }
}
