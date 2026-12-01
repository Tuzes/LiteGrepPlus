use litegrep_core::{
    job::{Job, JobEvent},
    model::{FileGroup, MatchRow, SearchRequest},
};
use std::sync::{Arc, Mutex};
use tauri::{ipc::Channel, path::BaseDirectory, AppHandle, Manager, State};

#[derive(Default)]
pub struct Workbench {
    jobs: Mutex<Vec<Arc<Job>>>,
    slot: Arc<Mutex<()>>,
}
impl Workbench {
    fn job(&self, id: u64) -> Result<Arc<Job>, String> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .find(|job| job.id == id)
            .cloned()
            .ok_or_else(|| "作业已过期".into())
    }
}
#[tauri::command]
pub fn start_search(
    mut request: SearchRequest,
    channel: Channel<JobEvent>,
    demo: bool,
    retain_job: Option<u64>,
    app: AppHandle,
    state: State<Workbench>,
) -> Result<u64, String> {
    if demo {
        let dir = app
            .path()
            .resolve("resources/demo", BaseDirectory::Resource)
            .map_err(|e| e.to_string())?;
        request.paths = ["logs/app.log", "logs/worker.log", "config/logging.yml"]
            .into_iter()
            .map(|p| dir.join(p))
            .collect();
        request.terms = vec!["ERROR".into(), "WARN".into(), "timeout".into()];
        request.settings.regex = false;
    }
    let job = Job::new(request).map_err(|e| format!("{e:#}"))?;
    let id = job.id;
    let mut jobs = state.jobs.lock().unwrap();
    if let Some(prev) = jobs.last() {
        prev.cancel_job()
    }
    jobs.retain(|previous| Some(previous.id) == retain_job);
    jobs.push(job.clone());
    drop(jobs);
    let slot = state.slot.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _worker = slot.lock().unwrap();
        job.start_job(|event| {
            let _ = channel.send(event);
        });
    });
    Ok(id)
}
#[tauri::command]
pub fn cancel_search(job_id: u64, state: State<Workbench>) -> Result<(), String> {
    state.job(job_id)?.cancel_job();
    Ok(())
}
#[tauri::command]
pub fn get_groups(
    job_id: u64,
    first: usize,
    limit: usize,
    state: State<Workbench>,
) -> Result<Vec<FileGroup>, String> {
    Ok(state.job(job_id)?.store.read_groups(first, limit))
}
#[tauri::command]
pub async fn get_rows(
    job_id: u64,
    source_id: u64,
    first_ordinal: u64,
    limit: usize,
    state: State<'_, Workbench>,
) -> Result<Vec<litegrep_core::results::RowPreview>, String> {
    let job = state.job(job_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        job.store
            .read_previews(source_id, first_ordinal, limit)
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn get_source_window(
    job_id: u64,
    source_id: u64,
    anchor_line: u64,
    before: u64,
    after: u64,
    state: State<'_, Workbench>,
) -> Result<Vec<MatchRow>, String> {
    let job = state.job(job_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        job.store
            .source_window(source_id, anchor_line, before, after, &job.terms)
            .map(|rows| rows.into_iter().map(MatchRow::utf16).collect())
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_row_part(
    job_id: u64,
    source_id: u64,
    ordinal: u64,
    offset: u64,
    spans: bool,
    state: State<'_, Workbench>,
) -> Result<tauri::ipc::Response, String> {
    let job = state.job(job_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        job.store
            .row_part(source_id, ordinal, offset, spans)
            .map(tauri::ipc::Response::new)
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_source_file(
    job_id: u64,
    source_id: u64,
    state: State<'_, Workbench>,
) -> Result<(), String> {
    let job = state.job(job_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let path = job
            .store
            .external_path(source_id)
            .map_err(|e| format!("{e:#}"))?;
        open_default(&path).map_err(|e| format!("系统默认应用打开失败：{e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(not(windows))]
fn open_default(path: &std::path::Path) -> std::io::Result<()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let status = std::process::Command::new(opener).arg(path).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("{opener} {status}")))
    }
}
#[cfg(windows)]
fn open_default(path: &std::path::Path) -> std::io::Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            operation: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<_> = "open".encode_utf16().chain([0]).collect();
    let result = unsafe { ShellExecuteW(0, verb.as_ptr(), name.as_ptr(), null(), null(), 1) };
    if result > 32 {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("ShellExecuteW {result}")))
    }
}
