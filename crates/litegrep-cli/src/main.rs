mod args;
mod output;
use anyhow::{Context, Result};
use clap::Parser;
use litegrep_core::{config::*, job::Job, model::SearchRequest};
use std::{
    io::{self, Write},
    sync::Mutex,
};
fn run(mut args: args::Args) -> Result<i32> {
    let config = if let Some(path) = &args.config {
        parse_config(&std::fs::read_to_string(path)?)?
    } else {
        AppConfig::default()
    };
    let terms = if !args.terms.is_empty() {
        args.terms
    } else if args.config.is_some() {
        config.terms()
    } else {
        vec![args
            .inputs
            .remove(0)
            .into_os_string()
            .into_string()
            .ok()
            .context("关键词须为 Unicode")?]
    };
    let mut settings = config.settings;
    settings.regex |= args.regex;
    if let Some(n) = args.threads {
        settings.max_threads = n
    }
    let job = Job::new(SearchRequest {
        paths: args.inputs,
        terms,
        settings,
    })?;
    let active = std::sync::Arc::downgrade(&job);
    ctrlc::set_handler(move || {
        if let Some(job) = active.upgrade() {
            job.cancel_job()
        }
    })?;
    let failure = Mutex::new(None);
    let summary = job.start_job(|event| {
        let Some(group) = event.group else { return };
        let result = (|| -> Result<()> {
            let mut out = io::BufWriter::new(io::stdout().lock());
            for first in (0..group.rows).step_by(512) {
                if job.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                for row in job.store.read_rows(group.id, first, 512)? {
                    output::write_match(&mut out, &group.path, row)?
                }
            }
            out.flush()?;
            Ok(())
        })();
        if let Err(err) = result {
            job.cancel_job();
            *failure.lock().unwrap() = Some(err)
        }
    });
    if let Some(err) = failure.into_inner().unwrap() {
        return Err(err);
    }
    for error in &summary.errors {
        eprintln!("{error}")
    }
    Ok(match summary.status.as_str() {
        "cancelled" => 130,
        "partial" | "failed" => 2,
        _ if summary.hits == 0 => 1,
        _ => 0,
    })
}
fn main() {
    let args = args::Args::parse();
    std::process::exit(match run(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e:#}");
            2
        }
    })
}
