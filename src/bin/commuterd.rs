use anyhow::{Context, bail};
use clap::{Parser, ValueEnum};
use commuter::daemon::{Daemon, default_root};
use commuter::sandbox::{ExecutionBackend, ExecutionConfig};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BackendArg {
    /// Trusted local commands only; no isolation.
    Direct,
    /// Bubblewrap namespaces, seccomp, and mandatory delegated cgroups.
    Bubblewrap,
}

#[derive(Debug, Parser)]
#[command(name = "commuterd", about = "Commuter transaction daemon")]
struct Args {
    #[arg(long, env = "COMMUTER_HOME")]
    home: Option<PathBuf>,
    #[arg(long, env = "COMMUTER_EXECUTION_BACKEND", value_enum, default_value = "direct")]
    execution_backend: BackendArg,
    /// Writable cgroup v2 directory delegated to this daemon user.
    #[arg(long, env = "COMMUTER_CGROUP_ROOT", required_if_eq("execution_backend", "bubblewrap"))]
    cgroup_root: Option<PathBuf>,
    #[arg(long, env = "COMMUTER_SANDBOX_MEMORY_BYTES", default_value_t = 512 * 1024 * 1024)]
    memory_bytes: u64,
    #[arg(long, env = "COMMUTER_SANDBOX_CPU_QUOTA_USEC", default_value_t = 50_000)]
    cpu_quota_usec: u64,
    #[arg(long, env = "COMMUTER_SANDBOX_CPU_PERIOD_USEC", default_value_t = 100_000)]
    cpu_period_usec: u64,
    #[arg(long, env = "COMMUTER_SANDBOX_PIDS_MAX", default_value_t = 128)]
    pids_max: u64,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "commuterd=info,commuter=info".into()))
        .init();
    let args = Args::parse();
    if matches!(args.execution_backend, BackendArg::Direct) && args.cgroup_root.is_some() {
        bail!("--cgroup-root requires --execution-backend bubblewrap");
    }
    let backend = match args.execution_backend {
        BackendArg::Direct => ExecutionBackend::Direct,
        BackendArg::Bubblewrap => ExecutionBackend::Bubblewrap,
    };
    let execution = ExecutionConfig {
        backend,
        cgroup_root: args.cgroup_root,
        memory_bytes: args.memory_bytes,
        cpu_quota_usec: args.cpu_quota_usec,
        cpu_period_usec: args.cpu_period_usec,
        pids_max: args.pids_max,
    };
    let root = args.home.unwrap_or_else(default_root);
    let daemon = Daemon::start_with_config(root, execution).await.context("start daemon")?;
    tokio::select! {
        result = daemon.serve() => result.context("serve daemon")?,
        result = tokio::signal::ctrl_c() => result.context("listen for shutdown")?,
    }
    Ok(())
}
