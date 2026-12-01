use clap::Parser;
use std::path::PathBuf;
#[derive(Parser)]
#[command(
    name = "litegrep",
    version,
    about = "搜索文件、目录和嵌套归档",
    override_usage = "litegrep [OPTIONS] PATTERN PATH...\n       litegrep -e PATTERN... [OPTIONS] PATH...\n       litegrep --config FILE [OPTIONS] PATH..."
)]
pub struct Args {
    #[arg(short = 'e', long = "pattern")]
    pub terms: Vec<String>,
    #[arg(short = 'E', long = "regex")]
    pub regex: bool,
    #[arg(short = 'j', long = "threads")]
    pub threads: Option<usize>,
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[arg(value_name = "PATTERN_OR_PATH", required = true)]
    pub inputs: Vec<PathBuf>,
}
