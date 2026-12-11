use thiserror::Error;

#[derive(Debug, Error)]
pub enum CommuterError {
    #[error("transaction not found: {0}")]
    NotFound(String),
    #[error("invalid transaction state: {0}")]
    InvalidState(String),
    #[error("verification is required before commit")]
    VerificationRequired,
    #[error("policy denied: {0}")]
    PolicyDenied(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("workspace error: {0}")]
    Workspace(String),
    #[error("sandbox error: {0}")]
    Sandbox(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, CommuterError>;
