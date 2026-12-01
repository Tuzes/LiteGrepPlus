//! Installed local readers and their per-user activation state. Each job takes a snapshot.
use anyhow::{bail, ensure, Context, Result};
use litegrep_plugin_api::{DocumentPlugin, Input};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub extensions: Vec<String>,
    pub executable: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Local {
    manifest: Manifest,
    executable: PathBuf,
    enabled: bool,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default)]
    office_disabled: bool,
    #[serde(default)]
    local: Vec<Local>,
}
#[derive(Serialize)]
pub struct Entry {
    id: String,
    name: String,
    extensions: Vec<String>,
    enabled: bool,
    builtin: bool,
}
pub(crate) enum Reader<'a> {
    Enabled(&'a dyn DocumentPlugin),
    Disabled,
    Unregistered,
}
impl Registry {
    fn path() -> Result<PathBuf> {
        Ok(directories::BaseDirs::new()
            .context("找不到用户配置目录")?
            .config_dir()
            .join("app.litegrep.plus/plugins.json"))
    }
    pub fn load() -> Result<Self> {
        match fs::read(Self::path()?) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).context("插件注册表无效")?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn update(change: impl FnOnce(&mut Self) -> Result<()>) -> Result<Vec<Entry>> {
        let path = Self::path()?;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(dir.join("plugins.lock"))?;
        fs2::FileExt::lock_exclusive(&lock)?;
        let mut state = Self::load()?;
        change(&mut state)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, &state)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(state.entries())
    }
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        #[cfg(feature = "office-search")]
        entries.push(Entry {
            id: "office-search".into(),
            name: "Office 与 PDF 文档搜索".into(),
            extensions: litegrep_office_search::EXTENSIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            enabled: !self.office_disabled,
            builtin: true,
        });
        entries.extend(self.local.iter().map(|p| Entry {
            id: p.manifest.id.clone(),
            name: p.manifest.name.clone(),
            extensions: p.manifest.extensions.clone(),
            enabled: p.enabled,
            builtin: false,
        }));
        entries
    }
    pub(crate) fn reader(&self, ext: &str) -> Reader<'_> {
        #[cfg(feature = "office-search")]
        if litegrep_office_search::EXTENSIONS.contains(&ext) {
            return if self.office_disabled {
                Reader::Disabled
            } else {
                Reader::Enabled(&litegrep_office_search::OfficeSearch)
            };
        }
        match self
            .local
            .iter()
            .find(|p| p.manifest.extensions.iter().any(|e| e == ext))
        {
            Some(p) if p.enabled => Reader::Enabled(p),
            Some(_) => Reader::Disabled,
            None => Reader::Unregistered,
        }
    }
    pub fn add(path: &Path) -> Result<Vec<Entry>> {
        let mut data = String::new();
        File::open(path)?.take(65537).read_to_string(&mut data)?;
        ensure!(data.len() <= 65536, "插件清单过大");
        let mut m: Manifest = serde_json::from_str(&data).context("插件清单格式无效")?;
        ensure!(
            m.version == 1
                && !m.id.is_empty()
                && m.id.len() <= 80
                && m.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && m.id != "office-search",
            "插件版本或标识无效"
        );
        ensure!(
            !m.name.trim().is_empty() && m.name.len() <= 200,
            "插件名称无效"
        );
        ensure!(
            !m.extensions.is_empty() && m.extensions.len() <= 64,
            "需要 1 至 64 个扩展名"
        );
        for e in &mut m.extensions {
            e.make_ascii_lowercase();
            ensure!(
                !e.is_empty() && e.len() <= 32 && e.bytes().all(|b| b.is_ascii_alphanumeric()),
                "扩展名无效"
            );
        }
        m.extensions.sort();
        m.extensions.dedup();
        let dir = path.parent().context("清单路径无效")?.canonicalize()?;
        let relative = Path::new(&m.executable);
        ensure!(
            relative
                .components()
                .all(|p| matches!(p, std::path::Component::Normal(_))),
            "入口须在插件目录内"
        );
        let executable = dir
            .join(relative)
            .canonicalize()
            .context("找不到插件入口文件")?;
        ensure!(
            executable.starts_with(dir) && executable.is_file(),
            "入口文件无效"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                fs::metadata(&executable)?.permissions().mode() & 0o111 != 0,
                "入口缺少执行权限"
            );
        }
        Self::update(move |r| {
            for e in r.entries() {
                ensure!(e.id != m.id, "该插件已添加");
                ensure!(
                    !m.extensions.iter().any(|ext| e.extensions.contains(ext)),
                    "扩展名已由插件 {} 管理",
                    e.name
                );
            }
            r.local.push(Local {
                manifest: m,
                executable,
                enabled: true,
            });
            Ok(())
        })
    }
    pub fn set_enabled(id: &str, enabled: bool) -> Result<Vec<Entry>> {
        Self::update(|r| {
            #[cfg(feature = "office-search")]
            if id == "office-search" {
                r.office_disabled = !enabled;
                return Ok(());
            }
            r.local
                .iter_mut()
                .find(|p| p.manifest.id == id)
                .context("找不到插件")?
                .enabled = enabled;
            Ok(())
        })
    }
    pub fn remove(id: &str) -> Result<Vec<Entry>> {
        Self::update(|r| {
            let index = r
                .local
                .iter()
                .position(|p| p.manifest.id == id)
                .context("只能移除已添加的本地插件")?;
            r.local.remove(index);
            Ok(())
        })
    }
}
impl DocumentPlugin for Local {
    fn extract(
        &self,
        input: Input<'_>,
        emit: &mut dyn FnMut(&str, &str) -> Result<()>,
    ) -> Result<()> {
        let work = tempfile::tempdir_in(input.work)?;
        let output = work.path().join("items.jsonl");
        let mut cmd = Command::new(&self.executable);
        cmd.arg(input.path.canonicalize()?)
            .arg(input.extension)
            .arg(&output);
        litegrep_plugin_api::process::run(
            cmd,
            work.path(),
            &output,
            input.cancel,
            &self.manifest.name,
        )?;
        #[derive(Deserialize)]
        struct Item {
            location: String,
            text: String,
        }
        let mut reader = BufReader::new(File::open(output)?);
        let mut line = String::new();
        loop {
            line.clear();
            if reader.by_ref().take(16 << 20).read_line(&mut line)? == 0 {
                break;
            }
            ensure!(line.len() < 16 << 20, "插件返回行过长");
            let item: Item =
                serde_json::from_str(&line).context("插件应返回 JSON Lines 位置与正文")?;
            if item.location.is_empty() || item.text.contains(['\r', '\n']) {
                bail!("插件位置或正文字段无效");
            }
            emit(&item.location, &item.text)?;
        }
        Ok(())
    }
}
