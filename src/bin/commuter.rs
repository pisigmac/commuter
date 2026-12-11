use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use commuter::daemon::default_root;
use commuter::model::{Request, Response};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use uuid::Uuid;

#[derive(Debug, Parser)]
#[command(name = "commuter", version, about = "Verification-gated transactions for autonomous agents")]
struct Cli {
    #[arg(long, global = true, env = "COMMUTER_HOME")]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}
#[derive(Debug, Subcommand)]
enum Command {
    Begin {
        #[arg(long)]
        name: String,
        #[arg(long)]
        workspace: PathBuf,
        #[arg(long = "allow-host")]
        allow_hosts: Vec<String>,
        #[arg(long)]
        allow_private: bool,
    },
    Run {
        id: Uuid,
        #[arg(required = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    Verify {
        id: Uuid,
        #[arg(required = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    Commit {
        id: Uuid,
    },
    Abort {
        id: Uuid,
    },
    Status {
        id: Uuid,
    },
    List,
    Ping,
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let request = match cli.command {
        Command::Begin {
            name,
            workspace,
            allow_hosts,
            allow_private,
        } => Request::Begin {
            name,
            workspace: workspace.canonicalize().context("resolve workspace")?,
            allow_hosts,
            allow_private,
        },
        Command::Run { id, args } => Request::Run { id, args },
        Command::Verify { id, args } => Request::Verify { id, args },
        Command::Commit { id } => Request::Commit { id },
        Command::Abort { id } => Request::Abort { id },
        Command::Status { id } => Request::Status { id },
        Command::List => Request::List,
        Command::Ping => Request::Ping,
    };
    let home = cli.home.unwrap_or_else(default_root);
    let mut stream = UnixStream::connect(home.join("commuterd.sock"))
        .await
        .context("connect to commuterd; start commuterd first")?;
    let mut payload = serde_json::to_vec(&request)?;
    payload.push(b'\n');
    stream.write_all(&payload).await?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await?;
    let response: Response = serde_json::from_slice(&response).context("decode daemon response")?;
    if !response.ok {
        bail!(response.error.unwrap_or_else(|| "unknown daemon error".into()));
    }
    if let Some(data) = response.data {
        println!("{}", serde_json::to_string_pretty(&data)?);
    }
    Ok(())
}
