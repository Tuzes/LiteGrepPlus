mod gzip;
mod rar;
mod tar;
mod zip;

use crate::text::Kind;
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy)]
pub struct ArchiveBudget {
    pub bytes: u64,
    pub members: usize,
    pub depth: usize,
}
impl Default for ArchiveBudget {
    fn default() -> Self {
        Self {
            bytes: 8 * 1024 * 1024 * 1024,
            members: 100_000,
            depth: 16,
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Member {
    pub name: String,
    pub bytes: u64,
    pub hash: String,
}
#[derive(Serialize, Deserialize, Default)]
pub struct Manifest {
    pub members: Vec<Member>,
    pub skipped: Vec<String>,
}
pub(crate) type Visit<'a> = dyn FnMut(&str, Option<&mut dyn Read>) -> Result<()> + 'a;

pub fn visit_archive(
    path: &Path,
    name: &str,
    kind: Kind,
    out: &Path,
    budget: ArchiveBudget,
    cancel: &AtomicBool,
) -> Result<Manifest> {
    let mut manifest = Manifest::default();
    let mut used = 0;
    let mut collect = |member: &str, reader: Option<&mut dyn Read>| -> Result<()> {
        check_cancel(cancel)?;
        ensure!(
            manifest.members.len() + manifest.skipped.len() < budget.members,
            "归档成员超限"
        );
        let normalized = member.replace('\\', "/");
        if reader.is_none()
            || normalized.starts_with('/')
            || normalized.split('/').any(|c| c == "..")
            || normalized.as_bytes().get(1) == Some(&b':')
        {
            manifest.skipped.push(member.to_owned());
            return Ok(());
        }
        let mut file = File::create(out.join(manifest.members.len().to_string()))?;
        let (bytes, hash) = copy_hash(reader.unwrap(), &mut file, budget.bytes - used, cancel)?;
        used += bytes;
        manifest.members.push(Member {
            name: member.to_owned(),
            bytes,
            hash,
        });
        Ok(())
    };
    match kind {
        Kind::Zip => zip::read_zip(path, &mut collect)?,
        Kind::Rar => rar::read_rar(path, &mut collect)?,
        Kind::Tar => tar::read_tar(path, &mut collect)?,
        Kind::Gzip => gzip::read_gzip(path, name, &mut collect)?,
        _ => bail!("未知归档类型"),
    }
    Ok(manifest)
}
pub(crate) fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    ensure!(!cancel.load(Ordering::Relaxed), "搜索已取消");
    Ok(())
}
pub(crate) fn copy_hash(
    input: &mut dyn Read,
    out: &mut dyn Write,
    limit: u64,
    cancel: &AtomicBool,
) -> Result<(u64, String)> {
    let mut buf = [0; 65536];
    let mut size = 0;
    let mut hash = Sha256::new();
    loop {
        check_cancel(cancel)?;
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        ensure!(size <= limit, "解压容量超限");
        hash.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    Ok((size, format!("{:x}", hash.finalize())))
}

pub use gzip::member_name;
