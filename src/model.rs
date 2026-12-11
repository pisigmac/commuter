use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionState {
    Open,
    Running,
    Committing,
    Committed,
    Aborted,
    CommitFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub name: String,
    pub state: TransactionState,
    pub source: PathBuf,
    pub workspace: PathBuf,
    pub backup: PathBuf,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub verified: bool,
    pub verified_digest: Option<String>,
    pub workspace_committed: bool,
    pub proxy_token: String,
    pub allow_hosts: Vec<String>,
    pub allow_private: bool,
    pub last_exit_code: Option<i32>,
    pub staged_effects: Vec<StagedEffect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedEffect {
    pub id: Uuid,
    pub method: String,
    pub uri: String,
    pub headers: BTreeMap<String, String>,
    pub body_base64: String,
    pub created_at: OffsetDateTime,
    pub status: EffectStatus,
    pub response_status: Option<u16>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectStatus {
    Staged,
    Dispatching,
    Committed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub version: u32,
    pub transactions: BTreeMap<Uuid, Transaction>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: 1,
            transactions: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    Begin {
        name: String,
        workspace: PathBuf,
        allow_hosts: Vec<String>,
        allow_private: bool,
    },
    Run {
        id: Uuid,
        args: Vec<String>,
    },
    Verify {
        id: Uuid,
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

#[derive(Debug, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    pub protocol: u8,
    pub data: Option<serde_json::Value>,
    pub error: Option<String>,
}

impl Response {
    pub fn success<T: Serialize>(value: T) -> Self {
        Self {
            ok: true,
            protocol: crate::PROTOCOL_VERSION,
            data: serde_json::to_value(value).ok(),
            error: None,
        }
    }

    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            protocol: crate::PROTOCOL_VERSION,
            data: None,
            error: Some(error.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunResult {
    pub id: Uuid,
    pub exit_code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrokerInfo {
    pub address: String,
}
