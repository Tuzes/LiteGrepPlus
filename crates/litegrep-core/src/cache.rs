use crate::{
    archive::{check_cancel, copy_hash, visit_archive, ArchiveBudget, Manifest},
    config::Settings,
    text::Kind,
};
use anyhow::{ensure, Context, Result};
use fs2::FileExt;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};
use tempfile::TempDir;

pub struct ArchiveCache {
    pub root: Option<PathBuf>,
    limit: u64,
}
pub struct Members {
    pub path: PathBuf,
    pub manifest: Manifest,
    pub warm: bool,
    pub temporary: bool,
    _work: Option<TempDir>,
    _pin: Option<File>,
}
fn lock_file(path: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?)
}
fn exclusive(lock: &File, cancel: &AtomicBool) -> Result<()> {
    loop {
        check_cancel(cancel)?;
        match lock.try_lock_exclusive() {
            Ok(()) => return Ok(()),
            Err(err) if err.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                std::thread::sleep(Duration::from_millis(15))
            }
            Err(err) => return Err(err.into()),
        }
    }
}
fn validate(dir: &Path, cancel: &AtomicBool) -> Result<Manifest> {
    let manifest: Manifest = serde_json::from_reader(File::open(dir.join("manifest.json"))?)?;
    for (i, m) in manifest.members.iter().enumerate() {
        let mut f = File::open(dir.join(i.to_string()))?;
        ensure!(f.metadata()?.len() == m.bytes, "缓存成员大小已改变");
        let (_, hash) = copy_hash(&mut f, &mut std::io::sink(), m.bytes, cancel)?;
        ensure!(hash == m.hash, "缓存成员摘要已改变");
    }
    Ok(manifest)
}
impl ArchiveCache {
    pub fn new(settings: &Settings) -> Self {
        let root = if settings.cache_path.is_empty() {
            directories::ProjectDirs::from("app", "LiteGrep", "LiteGrepPlus")
                .map(|p| p.cache_dir().to_owned())
        } else {
            Some(PathBuf::from(&settings.cache_path))
        };
        Self {
            root: root.map(|p| p.join("litegrep-archive-v1")),
            limit: settings.cache_limit_mb.saturating_mul(1_000_000),
        }
    }
    pub fn get_or_build(
        &self,
        path: &Path,
        name: &str,
        kind: Kind,
        work: &Path,
        budget: ArchiveBudget,
        cancel: &AtomicBool,
    ) -> Result<Members> {
        let mut snapshot = tempfile::NamedTempFile::new_in(work)?;
        let stamp = crate::source::Stamp::read(path)?;
        let (_, hash) = copy_hash(&mut File::open(path)?, &mut snapshot, u64::MAX, cancel)?;
        ensure!(
            stamp == crate::source::Stamp::read(path)?,
            "归档在读取期间发生改变"
        );
        snapshot.flush()?;
        let private = || -> Result<Members> {
            let temp = tempfile::tempdir_in(work)?;
            let manifest = visit_archive(snapshot.path(), name, kind, temp.path(), budget, cancel)?;
            Ok(Members {
                path: temp.path().to_owned(),
                manifest,
                warm: false,
                temporary: true,
                _work: Some(temp),
                _pin: None,
            })
        };
        let Some(root) = &self.root else {
            return private();
        };
        if fs::create_dir_all(root).is_err() {
            return private();
        }
        let gate = match lock_file(&root.join(format!("{hash}.build"))) {
            Ok(f) => f,
            Err(_) => return private(),
        };
        exclusive(&gate, cancel)?;
        let prefix = format!(".{hash}-");
        for e in fs::read_dir(root)?.flatten() {
            if e.file_type()?.is_dir() && e.file_name().to_string_lossy().starts_with(&prefix) {
                fs::remove_dir_all(e.path())?;
            }
        }
        let quota = lock_file(&root.join("quota.lock"))?;
        exclusive(&quota, cancel)?;
        self.reserve_bytes(root, 0)?;
        FileExt::unlock(&quota)?;
        let dir = root.join(&hash);
        let pin = match lock_file(&root.join(format!("{hash}.pin"))) {
            Ok(f) => f,
            Err(_) => return private(),
        };
        FileExt::lock_shared(&pin)?;
        if let Ok(manifest) = validate(&dir, cancel) {
            let _ = File::create(dir.join("used"));
            return Ok(Members {
                path: dir,
                manifest,
                warm: true,
                temporary: false,
                _pin: Some(pin),
                _work: None,
            });
        }
        FileExt::unlock(&pin)?;
        check_cancel(cancel)?;
        let built = private()?;
        let size = built.manifest.members.iter().map(|m| m.bytes).sum::<u64>()
            + serde_json::to_vec(&built.manifest)?.len() as u64;
        if size > self.limit {
            return Ok(built);
        }
        let quota = lock_file(&root.join("quota.lock"))?;
        exclusive(&quota, cancel)?;
        if FileExt::try_lock_exclusive(&pin).is_err() {
            return Ok(built);
        }
        if dir.exists() {
            fs::remove_dir_all(&dir)?
        }
        if !self.reserve_bytes(root, size)? {
            return Ok(built);
        }
        let temp = tempfile::Builder::new()
            .prefix(&format!(".{hash}-"))
            .tempdir_in(root)?;
        for i in 0..built.manifest.members.len() {
            check_cancel(cancel)?;
            let file = i.to_string();
            fs::copy(built.path.join(&file), temp.path().join(file))?;
        }
        serde_json::to_writer(
            File::create(temp.path().join("manifest.json"))?,
            &built.manifest,
        )?;
        File::create(temp.path().join("used"))?;
        fs::rename(temp.path(), &dir).context("发布归档缓存")?;
        FileExt::unlock(&pin)?;
        FileExt::lock_shared(&pin)?;
        Ok(Members {
            path: dir,
            manifest: built.manifest,
            warm: false,
            temporary: false,
            _pin: Some(pin),
            _work: None,
        })
    }
    fn reserve_bytes(&self, root: &Path, incoming: u64) -> Result<bool> {
        let mut entries = Vec::new();
        let mut used = 0;
        for entry in fs::read_dir(root)? {
            let path = entry?.path();
            if !path.is_dir()
                || !path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit())
                || path.file_name().unwrap_or_default().len() != 64
            {
                continue;
            }
            let size = fs::read_dir(&path)?
                .filter_map(|d| d.ok()?.metadata().ok())
                .map(|m| m.len())
                .sum::<u64>();
            used += size;
            entries.push((
                fs::metadata(path.join("used"))
                    .and_then(|m| m.modified())
                    .ok(),
                path,
                size,
            ));
        }
        entries.sort_by_key(|e| e.0);
        for (_, path, size) in entries {
            if used + incoming <= self.limit {
                break;
            }
            let pin = lock_file(&path.with_extension("pin"))?;
            if FileExt::try_lock_exclusive(&pin).is_ok() {
                fs::remove_dir_all(path)?;
                used -= size;
            }
        }
        Ok(used + incoming <= self.limit)
    }
}
