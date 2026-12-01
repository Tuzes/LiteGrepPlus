use super::Visit;
use anyhow::Result;
use std::{fs::File, path::Path};
pub fn read_tar(path: &Path, visit: &mut Visit) -> Result<()> {
    for entry in ::tar::Archive::new(File::open(path)?).entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().into_owned();
        if entry.header().entry_type().is_file() {
            visit(&name, Some(&mut entry))?
        } else {
            visit(&name, None)?
        }
    }
    Ok(())
}
