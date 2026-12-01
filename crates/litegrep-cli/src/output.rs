use litegrep_core::model::MatchRow;
use std::io::{self, Write};
pub fn write_match(out: &mut impl Write, path: &str, row: MatchRow) -> io::Result<()> {
    writeln!(
        out,
        "{path}:{}:{}",
        row.location.unwrap_or_else(|| row.line_no.to_string()),
        row.text
    )
}
