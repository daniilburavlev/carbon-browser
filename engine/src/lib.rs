use clap::Parser;

use crate::cli::Cli;

mod cli;
mod local;
mod net;
mod remote;

pub async fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if let Some(url) = cli.url {
        remote::run(url).await?;
    } else if let Some(html) = cli.html {
        local::run(html, cli.css)?;
    }
    Ok(())
}
