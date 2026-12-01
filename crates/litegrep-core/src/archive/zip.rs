use super::Visit;
use anyhow::Result;
use std::{fs::File, path::Path};
pub fn read_zip(path: &Path, visit: &mut Visit) -> Result<()> {
    let mut zip = ::zip::ZipArchive::new(File::open(path)?)?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name().to_owned();
        if entry.is_file() && !entry.is_symlink() {
            visit(&name, Some(&mut entry))?
        } else {
            visit(&name, None)?
        }
    }
    Ok(())
}
