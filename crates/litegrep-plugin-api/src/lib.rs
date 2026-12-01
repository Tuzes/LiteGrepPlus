//! A reader emits logical lines in document order. Locations are display metadata.
pub mod process;
use anyhow::Result;
use std::{path::Path, sync::atomic::AtomicBool};

pub struct Input<'a> {
    pub path: &'a Path,
    pub extension: &'a str,
    pub work: &'a Path,
    pub cancel: &'a AtomicBool,
}

pub trait DocumentPlugin: Sync {
    fn extract(
        &self,
        input: Input<'_>,
        emit: &mut dyn FnMut(&str, &str) -> Result<()>,
    ) -> Result<()>;
}
