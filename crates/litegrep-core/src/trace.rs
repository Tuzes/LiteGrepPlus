//! Optional worker timing for QA; disabled unless a trace file is requested.
use serde::Serialize;
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::Mutex,
    time::Instant,
};
pub struct WorkerTrace {
    start: Instant,
    out: Mutex<BufWriter<File>>,
}
#[derive(Serialize)]
struct Interval<'a> {
    operation: &'a str,
    worker: Option<usize>,
    start_ns: u128,
    end_ns: u128,
}
impl WorkerTrace {
    pub fn open() -> Option<Self> {
        let path = PathBuf::from(std::env::var_os("LITEGREP_WORKER_TRACE")?);
        Some(Self {
            start: Instant::now(),
            out: Mutex::new(BufWriter::new(
                File::options().append(true).create(true).open(path).ok()?,
            )),
        })
    }
    pub fn measure<T>(trace: Option<&Self>, operation: &str, run: impl FnOnce() -> T) -> T {
        let Some(trace) = trace else { return run() };
        let start_ns = trace.start.elapsed().as_nanos();
        let result = run();
        let end_ns = trace.start.elapsed().as_nanos();
        let record = Interval {
            operation,
            worker: rayon::current_thread_index(),
            start_ns,
            end_ns,
        };
        let mut log = trace.out.lock().unwrap();
        let _ = serde_json::to_writer(&mut *log, &record);
        let _ = writeln!(&mut *log);
        result
    }
}
