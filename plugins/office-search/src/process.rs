pub use litegrep_plugin_api::process::run;
use std::ffi::OsString;

pub fn tool(variable: &str, fallback: &str) -> OsString {
    std::env::var_os(variable).unwrap_or_else(|| fallback.into())
}
