#![allow(dead_code)]
use litegrep_core::{config::Settings, job::Job, model::SearchRequest};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
pub fn demo() -> PathBuf {
    root().join("src-tauri/resources/demo")
}
pub fn profile(name: &str, out: &Path) {
    let python = std::env::var_os("PYTHON").unwrap_or_else(|| "python3".into());
    assert!(std::process::Command::new(python)
        .arg(root().join("qa/fixtures/generate.py"))
        .arg(name)
        .arg(out)
        .status()
        .unwrap()
        .success());
}
pub fn job(paths: &[PathBuf], terms: &[&str], tmp: &Path) -> Arc<Job> {
    Job::new(SearchRequest {
        paths: paths.to_vec(),
        terms: terms.iter().map(|s| s.to_string()).collect(),
        settings: Settings {
            cache_path: tmp.to_string_lossy().into_owned(),
            ..Settings::default()
        },
    })
    .unwrap()
}
pub fn evidence(name: &str, value: impl serde::Serialize) {
    if let Some(dir) = std::env::var_os("LITEGREP_EVIDENCE") {
        std::fs::write(
            PathBuf::from(dir).join(name),
            serde_json::to_vec_pretty(&value).unwrap(),
        )
        .unwrap();
    }
}
