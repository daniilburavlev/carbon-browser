use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
pub(crate) struct Cli {
    #[arg(long)]
    pub(crate) url: Option<String>,
    #[arg(long)]
    pub(crate) html: Option<PathBuf>,
    #[arg(long)]
    pub(crate) css: Option<PathBuf>,
}
