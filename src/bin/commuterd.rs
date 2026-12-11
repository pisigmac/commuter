use anyhow::Context;
use clap::Parser;
use commuter::daemon::{Daemon, default_root};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "commuterd", about = "Commuter transaction daemon")]
struct Args {
    #[arg(long, env = "COMMUTER_HOME")]
    home: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "commuterd=info,commuter=info".into()))
        .init();
    let args = Args::parse();
    let root = args.home.unwrap_or_else(default_root);
    let daemon = Daemon::start(root).await.context("start daemon")?;
    tokio::select! {
        result = daemon.serve() => result.context("serve daemon")?,
        result = tokio::signal::ctrl_c() => result.context("listen for shutdown")?,
    }
    Ok(())
}
