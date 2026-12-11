use crate::error::{CommuterError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct AuditEvent {
    pub sequence: u64,
    pub timestamp: OffsetDateTime,
    pub transaction_id: Option<Uuid>,
    pub action: String,
    pub detail: serde_json::Value,
    pub previous_hash: String,
    pub hash: String,
}

#[derive(Debug)]
pub struct AuditLog {
    path: PathBuf,
    sequence: u64,
    previous_hash: String,
}

impl AuditLog {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if !path.exists() {
            return Ok(Self {
                path,
                sequence: 0,
                previous_hash: "0".repeat(64),
            });
        }
        let file = File::open(&path)?;
        let mut sequence = 0;
        let mut previous_hash = "0".repeat(64);
        for line in BufReader::new(file).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let event: AuditEvent = serde_json::from_str(&line)?;
            let expected = event_hash(
                event.sequence,
                event.timestamp,
                event.transaction_id,
                &event.action,
                &event.detail,
                &event.previous_hash,
            )?;
            if event.hash != expected || event.previous_hash != previous_hash || event.sequence != sequence + 1 {
                return Err(CommuterError::Storage("audit chain verification failed".into()));
            }
            sequence = event.sequence;
            previous_hash = event.hash;
        }
        Ok(Self {
            path,
            sequence,
            previous_hash,
        })
    }

    pub fn append(&mut self, transaction_id: Option<Uuid>, action: &str, detail: serde_json::Value) -> Result<()> {
        let timestamp = OffsetDateTime::now_utc();
        let sequence = self.sequence + 1;
        let hash = event_hash(sequence, timestamp, transaction_id, action, &detail, &self.previous_hash)?;
        let event = AuditEvent {
            sequence,
            timestamp,
            transaction_id,
            action: action.into(),
            detail,
            previous_hash: self.previous_hash.clone(),
            hash,
        };
        let mut file = OpenOptions::new().create(true).append(true).mode(0o600).open(&self.path)?;
        serde_json::to_writer(&mut file, &event)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        self.sequence = sequence;
        self.previous_hash = event.hash;
        Ok(())
    }
}

fn event_hash(
    sequence: u64,
    timestamp: OffsetDateTime,
    transaction_id: Option<Uuid>,
    action: &str,
    detail: &serde_json::Value,
    previous_hash: &str,
) -> Result<String> {
    let canonical = serde_json::to_vec(&(sequence, timestamp, transaction_id, action, detail, previous_hash))?;
    Ok(hex_encode(&Sha256::digest(&canonical)))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 15) as usize] as char);
    }
    output
}
