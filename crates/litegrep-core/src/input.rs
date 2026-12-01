pub use crate::text::classify_source;
use anyhow::{Context, Result};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

pub fn walk_roots(
    roots: &[PathBuf],
    excluded: &[PathBuf],
    mut visit: impl FnMut(PathBuf) -> Result<()>,
    mut diagnostic: impl FnMut(String),
    cancelled: impl Fn() -> bool,
) -> Result<()> {
    let mut seen = HashSet::new();
    let excluded: Vec<_> = excluded
        .iter()
        .filter_map(|p| fs::canonicalize(p).or_else(|_| std::path::absolute(p)).ok())
        .collect();
    let allowed = |p: &Path| !excluded.iter().any(|dir| p.starts_with(dir));
    for root in roots {
        if cancelled() {
            break;
        }
        let root = match fs::canonicalize(root).with_context(|| root.display().to_string()) {
            Ok(p) => p,
            Err(err) => {
                diagnostic(format!("{err:#}"));
                continue;
            }
        };
        for entry in WalkDir::new(root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| allowed(e.path()))
        {
            if cancelled() {
                break;
            }
            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    diagnostic(err.to_string());
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.into_path();
            #[cfg(unix)]
            let identity = {
                use std::os::unix::fs::MetadataExt;
                match fs::metadata(&path) {
                    Ok(m) => (m.dev(), m.ino()),
                    Err(e) => {
                        diagnostic(e.to_string());
                        continue;
                    }
                }
            };
            #[cfg(not(unix))]
            let identity = path.clone();
            if seen.insert(identity) {
                visit(path)?
            }
        }
    }
    Ok(())
}
