use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{io::Write, path::Path};

type Extras = Map<String, Value>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub cache_path: String,
    pub cache_limit_mb: u64,
    pub max_threads: usize,
    pub theme: String,
    pub highlight_transparency: u8,
    pub wrap_lines: bool,
    pub show_line_numbers: bool,
    pub regex: bool,
    #[serde(default = "font_size")]
    pub font_size_px: u8,
    #[serde(flatten)]
    pub extra: Extras,
}
fn font_size() -> u8 {
    13
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KeywordNode {
    pub name: String,
    pub checked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<KeywordNode>>,
    #[serde(flatten)]
    pub extra: Extras,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AppConfig {
    pub version: u32,
    pub keywords: Vec<KeywordNode>,
    pub settings: Settings,
    #[serde(flatten)]
    pub extra: Extras,
}
impl Default for AppConfig {
    fn default() -> Self {
        serde_json::from_str(include_str!("default-config.json")).expect("bundled configuration")
    }
}
impl Default for Settings {
    fn default() -> Self {
        AppConfig::default().settings
    }
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.cache_limit_mb > 0 && self.cache_limit_mb <= u64::MAX / 1_000_000,
            "缓存容量无效"
        );
        ensure!(
            self.max_threads > 0 && self.max_threads <= 1024,
            "工作线程数必须在 1–1024 之间"
        );
        ensure!(matches!(self.theme.as_str(), "dark" | "light"), "主题无效");
        ensure!(self.highlight_transparency <= 100, "高亮透明度无效");
        ensure!(
            (10..=32).contains(&self.font_size_px),
            "字号必须在 10–32 之间"
        );
        Ok(())
    }
}
pub fn parse_config(text: &str) -> Result<AppConfig> {
    let raw: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).context("配置 JSON 无效")?;
    ensure!(raw["version"] == 1, "不支持的配置版本");
    fn validate(nodes: &Value) -> Result<()> {
        for node in nodes.as_array().context("关键词列表应为数组")? {
            let name = node["name"].as_str().context("关键词名称无效")?;
            ensure!(
                !name.trim().is_empty() && name.encode_utf16().count() <= 100,
                "关键词名称长度无效"
            );
            if let Some(children) = node.get("children") {
                ensure!(node["open"].is_boolean(), "分组缺少展开状态");
                validate(children)?;
            } else if node.get("open").is_some() {
                bail!("分组缺少子项");
            }
        }
        Ok(())
    }
    validate(&raw["keywords"])?;
    let cfg: AppConfig = serde_json::from_value(raw)?;
    cfg.settings.validate()?;
    Ok(cfg)
}
impl AppConfig {
    pub fn terms(&self) -> Vec<String> {
        fn collect(nodes: &[KeywordNode], out: &mut Vec<String>) {
            for node in nodes {
                if let Some(children) = &node.children {
                    collect(children, out)
                } else if node.checked {
                    out.push(node.name.clone())
                }
            }
        }
        let mut terms = Vec::new();
        collect(&self.keywords, &mut terms);
        terms
    }
}
pub fn save_atomic(path: &Path, config: &impl Serialize) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut tmp, config)?;
    tmp.flush()?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
