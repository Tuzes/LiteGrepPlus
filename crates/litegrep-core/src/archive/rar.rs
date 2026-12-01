use super::Visit;
use anyhow::Result;
use std::path::Path;
pub fn read_rar(path: &Path, visit: &mut Visit) -> Result<()> {
    let mut archive = litegrep_archive_sys::Rar::open(path)?;
    while let Some((name, regular, mut data)) = archive.next_member()? {
        if regular {
            visit(&name, Some(&mut data))?
        } else {
            visit(&name, None)?
        }
    }
    Ok(())
}
