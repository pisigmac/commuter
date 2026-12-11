use crate::audit::AuditLog;
use crate::error::{CommuterError, Result};
use crate::model::{State, Transaction};
use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug)]
pub struct Store {
    root: PathBuf,
    state_path: PathBuf,
    state: State,
    audit: AuditLog,
    _daemon_lock: File,
}

impl Store {
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        std::fs::create_dir_all(&root)?;
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .mode(0o600)
            .read(true)
            .write(true)
            .open(root.join("daemon.lock"))?;
        lock.try_lock_exclusive()
            .map_err(|_| CommuterError::Storage("another commuterd holds the state lock".into()))?;
        let state_path = root.join("state.json");
        let state: State = if state_path.exists() {
            let bytes = std::fs::read(&state_path)?;
            serde_json::from_slice(&bytes)?
        } else {
            State::default()
        };
        if state.version != 1 {
            return Err(CommuterError::Storage(format!("unsupported state version {}", state.version)));
        }
        let audit = AuditLog::open(root.join("audit.jsonl"))?;
        Ok(Self {
            root,
            state_path,
            state,
            audit,
            _daemon_lock: lock,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn list(&self) -> Vec<Transaction> {
        self.state.transactions.values().cloned().collect()
    }
    pub fn get(&self, id: Uuid) -> Result<&Transaction> {
        self.state
            .transactions
            .get(&id)
            .ok_or_else(|| CommuterError::NotFound(id.to_string()))
    }
    pub fn get_mut(&mut self, id: Uuid) -> Result<&mut Transaction> {
        self.state
            .transactions
            .get_mut(&id)
            .ok_or_else(|| CommuterError::NotFound(id.to_string()))
    }
    pub fn insert(&mut self, transaction: Transaction) -> Result<()> {
        if self.state.transactions.values().any(|tx| {
            tx.source == transaction.source
                && !matches!(
                    tx.state,
                    crate::model::TransactionState::Committed | crate::model::TransactionState::Aborted
                )
        }) {
            return Err(CommuterError::InvalidState("source already has an active transaction".into()));
        }
        self.state.transactions.insert(transaction.id, transaction);
        self.save()
    }
    pub fn save(&self) -> Result<()> {
        let temporary = self.root.join("state.json.tmp");
        let bytes = serde_json::to_vec_pretty(&self.state)?;
        {
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .mode(0o600)
                .open(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        std::fs::rename(&temporary, &self.state_path)?;
        std::fs::set_permissions(&self.state_path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
    pub fn event(&mut self, id: Option<Uuid>, action: &str, detail: serde_json::Value) -> Result<()> {
        self.audit.append(id, action, detail)
    }
}
