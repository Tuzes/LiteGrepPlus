use anyhow::{bail, Context, Result};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

fn stop(child: &mut Child) {
    #[cfg(unix)]
    unsafe {
        // The child leads its own process group, including conversion helpers.
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &child.id().to_string()])
        .output();
    let _ = child.kill();
    let _ = child.wait();
}

pub fn run(
    mut cmd: Command,
    work: &Path,
    out: &Path,
    cancel: &AtomicBool,
    name: &str,
) -> Result<()> {
    let errors = work.join("stderr");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(&errors)?);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .spawn()
        .with_context(|| format!("无法启动 {name}，请安装并配置插件依赖"))?;
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed)
            || started.elapsed() > Duration::from_secs(120)
            || fs::metadata(out).is_ok_and(|m| m.len() > 256 << 20)
        {
            stop(&mut child);
            bail!("{name} 转换已取消、超时或超出输出容量");
        }
        if let Some(status) = child.try_wait()? {
            if status.success() && out.is_file() {
                return Ok(());
            }
            let mut message = Vec::new();
            File::open(errors)?.take(2048).read_to_end(&mut message)?;
            bail!(
                "{name} 无法读取文档（可能损坏、加密或缺少格式组件） {}",
                String::from_utf8_lossy(&message).trim()
            );
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}
