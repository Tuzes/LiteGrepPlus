use super::Visit;
use anyhow::Result;
use std::{fs::File, path::Path};
pub fn read_gzip(path: &Path, name: &str, visit: &mut Visit) -> Result<()> {
    let mut data = flate2::read::MultiGzDecoder::new(File::open(path)?);
    visit(&member_name(name), Some(&mut data))
}
pub fn member_name(name: &str) -> String {
    let name = Path::new(name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".tgz") {
        format!("{}.tar", &name[..name.len() - 4])
    } else if lower.ends_with(".gz") {
        name[..name.len() - 3].to_string()
    } else {
        "data".into()
    }
}
