mod odf;
mod process;

use anyhow::{bail, ensure, Context, Result};
use litegrep_plugin_api::{DocumentPlugin, Input};
use std::{
    fs,
    io::{BufReader, Read},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex,
    },
    time::Duration,
};

pub struct OfficeSearch;
pub(crate) const MAX_TEXT: u64 = 64 << 20;
type Emit<'a> = dyn FnMut(&str, &str) -> Result<()> + 'a;

// LibreOffice conversions and parsed XML trees each have a substantial working set.
static ACTIVE: Mutex<usize> = Mutex::new(0);
static AVAILABLE: Condvar = Condvar::new();
struct ConversionSlot;
impl ConversionSlot {
    fn acquire(cancel: &AtomicBool) -> Result<Self> {
        let mut active = ACTIVE.lock().unwrap();
        while *active >= 2 {
            ensure!(!cancel.load(Ordering::Relaxed), "搜索已取消");
            active = AVAILABLE
                .wait_timeout(active, Duration::from_millis(80))
                .unwrap()
                .0;
        }
        ensure!(!cancel.load(Ordering::Relaxed), "搜索已取消");
        *active += 1;
        Ok(Self)
    }
}
impl Drop for ConversionSlot {
    fn drop(&mut self) {
        *ACTIVE.lock().unwrap() -= 1;
        AVAILABLE.notify_one();
    }
}

pub const EXTENSIONS: &[&str] = &["doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf"];

impl DocumentPlugin for OfficeSearch {
    fn extract(&self, input: Input<'_>, emit: &mut Emit<'_>) -> Result<()> {
        let _slot = ConversionSlot::acquire(input.cancel)?;
        let dir = tempfile::tempdir_in(input.work)?;
        let work = dir.path();
        let mut checked_emit = |location: &str, text: &str| {
            ensure!(!input.cancel.load(Ordering::Relaxed), "搜索已取消");
            emit(location, text)
        };
        if input.extension == "pdf" {
            let out = work.join("pages.txt");
            let mut cmd = Command::new(process::tool("LITEGREP_PDFTOTEXT", "pdftotext"));
            cmd.args(["-layout", "-enc", "UTF-8"])
                .arg(input.path.canonicalize()?)
                .arg(&out);
            process::run(cmd, work, &out, input.cancel, "Poppler pdftotext")?;
            let text = bounded_read(fs::File::open(out)?)?;
            for (p, page) in text.split('\x0c').enumerate() {
                for (l, line) in page.lines().enumerate() {
                    checked_emit(&format!("第 {} 页 · 第 {} 行", p + 1, l + 1), line)?;
                }
            }
            return Ok(());
        }

        let format = match input.extension {
            "doc" | "docx" => "odt",
            "xls" | "xlsx" => "ods",
            "ppt" | "pptx" => "odp",
            _ => bail!("未知文档类型"),
        };
        // A virtual archive member has an ordinal filename. Restore its extension for import.
        let source = if input
            .path
            .extension()
            .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case(input.extension))
        {
            input.path.canonicalize()?
        } else {
            let alias = work.join(format!("document.{}", input.extension));
            fs::copy(input.path, &alias)?;
            alias
        };
        let out = work
            .join(source.file_name().context("缺少文档文件名")?)
            .with_extension(format);
        let profile = work.join("profile");
        let profile_url =
            url::Url::from_directory_path(&profile).map_err(|_| anyhow::anyhow!("配置路径无效"))?;
        let mut cmd = Command::new(process::tool("LITEGREP_SOFFICE", "soffice"));
        cmd.arg(format!("-env:UserInstallation={profile_url}"))
            .args([
                "--headless",
                "--norestore",
                "--convert-to",
                format,
                "--outdir",
            ])
            .arg(work)
            .arg(source);
        process::run(cmd, work, &out, input.cancel, "LibreOffice soffice")?;
        let mut package = zip::ZipArchive::new(BufReader::new(fs::File::open(out)?))?;
        let content = package.by_name("content.xml")?;
        ensure!(content.size() <= MAX_TEXT, "文档正文超过 64 MiB");
        odf::extract(&bounded_read(content)?, format, &mut checked_emit)
    }
}

fn bounded_read(reader: impl Read) -> Result<String> {
    let mut text = String::new();
    reader
        .take(MAX_TEXT + 1)
        .read_to_string(&mut text)
        .context("读取文档文本失败")?;
    ensure!(text.len() as u64 <= MAX_TEXT, "文档正文超过 64 MiB");
    Ok(text)
}
