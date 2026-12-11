use crate::broker::{self, Broker};
use crate::error::{CommuterError, Result};
use crate::model::*;
use crate::sandbox::{self, ExecutionConfig};
use crate::store::Store;
use crate::workspace;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::OffsetDateTime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DaemonPaths {
    pub root: PathBuf,
    pub socket: PathBuf,
    pub broker_address: PathBuf,
}
impl DaemonPaths {
    pub fn new(root: PathBuf) -> Self {
        Self {
            socket: root.join("commuterd.sock"),
            broker_address: root.join("broker.addr"),
            root,
        }
    }
}
#[derive(Debug)]
pub struct Daemon {
    paths: DaemonPaths,
    store: Arc<Mutex<Store>>,
    broker: Broker,
    execution: ExecutionConfig,
}

impl Daemon {
    pub async fn start(root: PathBuf) -> Result<Self> {
        Self::start_with_config(root, ExecutionConfig::direct()).await
    }

    pub async fn start_with_config(root: PathBuf, execution: ExecutionConfig) -> Result<Self> {
        execution.validate()?;
        if execution.backend == sandbox::ExecutionBackend::Direct {
            tracing::warn!("direct execution backend selected; commands are trusted-only and not sandboxed");
        }
        std::fs::create_dir_all(&root)?;
        let store = Arc::new(Mutex::new(Store::open(&root)?));
        {
            let mut guard = store.lock().await;
            let mut transactions = guard.list();
            let mut changed = false;
            for transaction in &mut transactions {
                workspace::recover(transaction)?;
                let previous = (transaction.state, transaction.workspace_committed);
                if matches!(transaction.state, TransactionState::Running) {
                    transaction.state = TransactionState::Open;
                } else if matches!(transaction.state, TransactionState::Committing) {
                    transaction.state = TransactionState::CommitFailed;
                }
                if previous != (transaction.state, transaction.workspace_committed) {
                    let replacement = transaction.clone();
                    *guard.get_mut(transaction.id)? = replacement;
                    changed = true;
                }
            }
            if changed {
                guard.save()?;
            }
        }
        let broker = Broker::start(store.clone()).await?;
        let paths = DaemonPaths::new(root);
        std::fs::write(&paths.broker_address, broker.address.to_string())?;
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&paths.broker_address, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(Self {
            paths,
            store,
            broker,
            execution,
        })
    }

    pub async fn serve(self) -> Result<()> {
        if self.paths.socket.exists() {
            let metadata = std::fs::symlink_metadata(&self.paths.socket)?;
            if !metadata.file_type().is_socket() {
                return Err(CommuterError::Storage("socket path exists and is not a socket".into()));
            }
            std::fs::remove_file(&self.paths.socket)?;
        }
        let listener = UnixListener::bind(&self.paths.socket)?;
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.paths.socket, std::fs::Permissions::from_mode(0o600))?;
        }
        tracing::info!(socket = %self.paths.socket.display(), broker = %self.broker.address, "commuterd listening");
        loop {
            let (stream, _) = listener.accept().await?;
            let store = self.store.clone();
            let broker = self.broker.address;
            let execution = self.execution.clone();
            tokio::spawn(async move {
                if let Err(error) = handle_client(stream, store, broker, execution).await {
                    tracing::warn!(%error, "client request failed");
                }
            });
        }
    }
}

async fn handle_client(
    mut stream: UnixStream,
    store: Arc<Mutex<Store>>,
    broker: std::net::SocketAddr,
    execution: ExecutionConfig,
) -> Result<()> {
    let bytes = read_rpc(&mut stream).await?;
    let response = match serde_json::from_slice::<Request>(&bytes) {
        Ok(request) => match execute(request, store, broker, execution).await {
            Ok(value) => Response {
                ok: true,
                protocol: crate::PROTOCOL_VERSION,
                data: Some(value),
                error: None,
            },
            Err(error) => Response::failure(error.to_string()),
        },
        Err(error) => Response::failure(format!("invalid protocol request: {error}")),
    };
    let mut encoded = serde_json::to_vec(&response)?;
    encoded.push(b'\n');
    stream.write_all(&encoded).await?;
    Ok(())
}

async fn execute(
    request: Request,
    store: Arc<Mutex<Store>>,
    broker: std::net::SocketAddr,
    execution: ExecutionConfig,
) -> Result<serde_json::Value> {
    match request {
        Request::Ping => Ok(serde_json::json!({"service":"commuterd","protocol":crate::PROTOCOL_VERSION})),
        Request::List => {
            let result: Vec<_> = store.lock().await.list().into_iter().map(redact).collect();
            Ok(serde_json::to_value(result)?)
        }
        Request::Status { id } => {
            let result = redact(store.lock().await.get(id)?.clone());
            Ok(serde_json::to_value(result)?)
        }
        Request::Begin {
            name,
            workspace: source,
            allow_hosts,
            allow_private,
        } => {
            validate_name(&name)?;
            let id = Uuid::new_v4();
            let (workspace_path, backup) = workspace::create_transaction_workspace(&source, id)?;
            let now = OffsetDateTime::now_utc();
            let transaction = Transaction {
                id,
                name,
                state: TransactionState::Open,
                source,
                workspace: workspace_path,
                backup,
                created_at: now,
                updated_at: now,
                verified: false,
                verified_digest: None,
                workspace_committed: false,
                proxy_token: Uuid::new_v4().to_string(),
                allow_hosts: allow_hosts
                    .into_iter()
                    .map(|h| h.trim_end_matches('.').to_ascii_lowercase())
                    .collect(),
                allow_private,
                last_exit_code: None,
                staged_effects: Vec::new(),
            };
            let mut store = store.lock().await;
            if let Err(error) = store.insert(transaction.clone()) {
                let _ = std::fs::remove_dir_all(&transaction.workspace);
                return Err(error);
            }
            store.event(Some(id), "transaction_begun", serde_json::json!({"source": transaction.source}))?;
            Ok(serde_json::to_value(redact(transaction))?)
        }
        Request::Run { id, args } => Ok(serde_json::to_value(
            run_in_transaction(store.clone(), id, args, broker, false, &execution).await?,
        )?),
        Request::Verify { id, args } => Ok(serde_json::to_value(
            run_in_transaction(store.clone(), id, args, broker, true, &execution).await?,
        )?),
        Request::Abort { id } => {
            let mut store = store.lock().await;
            let transaction = store.get(id)?.clone();
            if transaction.state != TransactionState::Open
                && (transaction.state != TransactionState::CommitFailed || transaction.workspace_committed)
            {
                return Err(CommuterError::InvalidState(
                    "only an unpublished open transaction can be aborted".into(),
                ));
            }
            workspace::remove_private_workspace(&transaction)?;
            let transaction = store.get_mut(id)?;
            transaction.state = TransactionState::Aborted;
            transaction.updated_at = OffsetDateTime::now_utc();
            store.save()?;
            store.event(Some(id), "transaction_aborted", serde_json::json!({}))?;
            Ok(serde_json::json!({"id":id,"state":"aborted"}))
        }
        Request::Commit { id } => {
            commit(store, id).await?;
            Ok(serde_json::json!({"id":id,"state":"committed"}))
        }
    }
}

async fn run_in_transaction(
    store: Arc<Mutex<Store>>,
    id: Uuid,
    args: Vec<String>,
    broker: std::net::SocketAddr,
    verify: bool,
    execution: &ExecutionConfig,
) -> Result<RunResult> {
    if args.is_empty() || args[0].is_empty() {
        return Err(CommuterError::InvalidRequest("an executable is required".into()));
    }
    let transaction = {
        let mut guard = store.lock().await;
        if guard.get(id)?.state != TransactionState::Open {
            return Err(CommuterError::InvalidState("transaction must be open".into()));
        }
        let transaction = guard.get_mut(id)?;
        transaction.state = TransactionState::Running;
        transaction.verified = false;
        transaction.verified_digest = None;
        let snapshot = transaction.clone();
        guard.save()?;
        snapshot
    };
    let mut prepared = sandbox::prepare(execution, &transaction, &args, broker)?;
    let status = prepared.command().status().await;
    drop(prepared);
    let digest = match &status {
        Ok(status) if verify && status.success() => workspace::digest(&transaction.workspace).map(Some),
        _ => Ok(None),
    };
    let mut guard = store.lock().await;
    let outcome = match status {
        Ok(status) => {
            let code = status.code().unwrap_or(-1);
            let transaction = guard.get_mut(id)?;
            transaction.state = TransactionState::Open;
            transaction.updated_at = OffsetDateTime::now_utc();
            transaction.last_exit_code = Some(code);
            if verify {
                transaction.verified = code == 0 && digest.is_ok();
                transaction.verified_digest = digest.as_ref().ok().cloned().flatten();
            }
            Ok(code)
        }
        Err(error) => {
            let transaction = guard.get_mut(id)?;
            transaction.state = TransactionState::Open;
            transaction.updated_at = OffsetDateTime::now_utc();
            transaction.last_exit_code = Some(-1);
            transaction.verified = false;
            Err(error)
        }
    };
    guard.save()?;
    match outcome {
        Ok(code) => {
            guard.event(
                Some(id),
                if verify { "verification_finished" } else { "execution_finished" },
                serde_json::json!({"exit_code":code}),
            )?;
            if verify && code != 0 {
                return Err(CommuterError::InvalidState(format!("verification failed with exit code {code}")));
            }
            digest?;
            Ok(RunResult { id, exit_code: code })
        }
        Err(error) => Err(error.into()),
    }
}

async fn commit(store: Arc<Mutex<Store>>, id: Uuid) -> Result<()> {
    {
        let mut guard = store.lock().await;
        let current = guard.get(id)?;
        if !current.verified {
            return Err(CommuterError::VerificationRequired);
        }
        if !matches!(current.state, TransactionState::Open | TransactionState::CommitFailed) {
            return Err(CommuterError::InvalidState(
                "transaction cannot be committed from its current state".into(),
            ));
        }
        if !current.workspace_committed {
            let actual = workspace::digest(&current.workspace)?;
            if current.verified_digest.as_ref() != Some(&actual) {
                return Err(CommuterError::InvalidState("workspace changed after verification".into()));
            }
        }
        guard.get_mut(id)?.state = TransactionState::Committing;
        guard.save()?;
    }
    let mut transaction = {
        let mut guard = store.lock().await;
        let current = guard.get_mut(id)?;
        workspace::commit_workspace(current)?;
        current.updated_at = OffsetDateTime::now_utc();
        let snapshot = current.clone();
        guard.save()?;
        guard.event(Some(id), "workspace_committed", serde_json::json!({}))?;
        snapshot
    };
    for index in 0..transaction.staged_effects.len() {
        if transaction.staged_effects[index].status == EffectStatus::Committed {
            continue;
        }
        let effect = {
            let mut guard = store.lock().await;
            let current = guard.get_mut(id)?;
            current.staged_effects[index].status = EffectStatus::Dispatching;
            current.staged_effects[index].error = None;
            let effect = current.staged_effects[index].clone();
            guard.save()?;
            effect
        };
        let result = match tokio::time::timeout(std::time::Duration::from_secs(60), broker::dispatch_effect(&transaction, &effect)).await {
            Ok(result) => result,
            Err(_) => Err(CommuterError::InvalidState("external dispatch timed out".into())),
        };
        let mut guard = store.lock().await;
        {
            let current = guard.get_mut(id)?;
            match result {
                Ok(status) => {
                    current.staged_effects[index].status = EffectStatus::Committed;
                    current.staged_effects[index].response_status = Some(status);
                }
                Err(ref error) => {
                    current.staged_effects[index].status = EffectStatus::Failed;
                    current.staged_effects[index].error = Some(error.to_string());
                    current.state = TransactionState::CommitFailed;
                }
            }
            transaction = current.clone();
        }
        guard.save()?;
        match result {
            Ok(status) => guard.event(
                Some(id),
                "effect_committed",
                serde_json::json!({"effect_id":effect.id,"status":status}),
            )?,
            Err(error) => {
                guard.event(
                    Some(id),
                    "effect_failed",
                    serde_json::json!({"effect_id":effect.id,"error":error.to_string()}),
                )?;
                return Err(error);
            }
        }
    }
    let mut guard = store.lock().await;
    {
        let current = guard.get_mut(id)?;
        current.state = TransactionState::Committed;
        current.updated_at = OffsetDateTime::now_utc();
    }
    guard.save()?;
    guard.event(Some(id), "transaction_committed", serde_json::json!({}))?;
    Ok(())
}

fn redact(mut transaction: Transaction) -> Transaction {
    transaction.proxy_token.clear();
    transaction
}
fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > 80 || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        return Err(CommuterError::InvalidRequest(
            "name must contain 1-80 ASCII letters, digits, dots, dashes, or underscores".into(),
        ));
    }
    Ok(())
}
async fn read_rpc(stream: &mut UnixStream) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut byte = [0_u8; 1];
    loop {
        let count = stream.read(&mut byte).await?;
        if count == 0 {
            break;
        }
        if byte[0] == b'\n' {
            break;
        }
        bytes.push(byte[0]);
        if bytes.len() > crate::MAX_RPC_BYTES {
            return Err(CommuterError::InvalidRequest("RPC request too large".into()));
        }
    }
    if bytes.is_empty() {
        return Err(CommuterError::InvalidRequest("empty RPC request".into()));
    }
    Ok(bytes)
}
pub fn default_root() -> PathBuf {
    if let Some(root) = std::env::var_os("COMMUTER_HOME") {
        return PathBuf::from(root);
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(".").to_path_buf())
        .join(".commuter")
}
