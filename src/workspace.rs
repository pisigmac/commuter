use crate::error::{CommuterError, Result};
use crate::model::Transaction;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

pub fn create_transaction_workspace(source: &Path, id: uuid::Uuid) -> Result<(PathBuf, PathBuf)> {
    let source = validate_source(source)?;
    let parent = source
        .parent()
        .ok_or_else(|| CommuterError::Workspace("workspace has no parent".into()))?;
    let name = source
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(|| CommuterError::Workspace("workspace name is not valid UTF-8".into()))?;
    let workspace = parent.join(format!(".commuter-{name}-{id}.work"));
    let backup = parent.join(format!(".commuter-{name}-{id}.backup"));
    if workspace.exists() || backup.exists() {
        return Err(CommuterError::Workspace("transaction paths already exist".into()));
    }
    let status = Command::new("cp")
        .args(["-a", "--reflink=auto", "--"])
        .arg(&source)
        .arg(&workspace)
        .status()?;
    if !status.success() {
        return Err(CommuterError::Workspace(format!("workspace copy failed with {status}")));
    }
    Ok((workspace, backup))
}

pub fn digest(root: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    hash_path(root, root, &mut hasher)?;
    Ok(hex_encode(&hasher.finalize()))
}

fn hash_path(root: &Path, path: &Path, hasher: &mut Sha256) -> Result<()> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| CommuterError::Workspace("digest path escaped workspace".into()))?;
    let relative = relative
        .to_str()
        .ok_or_else(|| CommuterError::Workspace("workspace contains a non-UTF-8 path".into()))?;
    hash_field(hasher, relative.as_bytes());
    let metadata = std::fs::symlink_metadata(path)?;
    let mode = metadata.permissions().mode();
    hash_field(hasher, &mode.to_be_bytes());
    if metadata.is_dir() {
        hash_field(hasher, b"directory");
        let mut entries = std::fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            hash_path(root, &entry.path(), hasher)?;
        }
    } else if metadata.file_type().is_symlink() {
        hash_field(hasher, b"symlink");
        let target = std::fs::read_link(path)?;
        hash_field(hasher, target.as_os_str().as_encoded_bytes());
    } else if metadata.is_file() {
        hash_field(hasher, b"file");
        hash_field(hasher, &metadata.len().to_be_bytes());
        let mut file = std::fs::File::open(path)?;
        let mut buffer = [0_u8; 128 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
    } else {
        return Err(CommuterError::Workspace("special files cannot be verified or committed".into()));
    }
    Ok(())
}

fn hash_field(hasher: &mut Sha256, value: &[u8]) {
    hasher.update((value.len() as u64).to_be_bytes());
    hasher.update(value);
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

pub fn commit_workspace(transaction: &mut Transaction) -> Result<()> {
    if transaction.workspace_committed {
        return Ok(());
    }
    if !transaction.workspace.is_dir() {
        return Err(CommuterError::Workspace("private workspace is missing".into()));
    }
    std::fs::rename(&transaction.source, &transaction.backup)?;
    if let Err(error) = std::fs::rename(&transaction.workspace, &transaction.source) {
        let _ = std::fs::rename(&transaction.backup, &transaction.source);
        return Err(CommuterError::Workspace(format!("publish failed; source restored: {error}")));
    }
    transaction.workspace_committed = true;
    Ok(())
}

pub fn remove_private_workspace(transaction: &Transaction) -> Result<()> {
    if transaction.workspace_committed {
        return Ok(());
    }
    if transaction.workspace.exists() {
        std::fs::remove_dir_all(&transaction.workspace)?;
    }
    Ok(())
}

pub fn recover(transaction: &mut Transaction) -> Result<()> {
    if transaction.workspace_committed {
        return Ok(());
    }
    if !transaction.source.exists() && transaction.backup.exists() {
        std::fs::rename(&transaction.backup, &transaction.source)?;
        return Ok(());
    }
    if transaction.source.exists() && !transaction.workspace.exists() && transaction.backup.exists() {
        transaction.workspace_committed = true;
    }
    Ok(())
}

fn validate_source(source: &Path) -> Result<PathBuf> {
    if !source.is_absolute() || source.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(CommuterError::Workspace("workspace must be a normalized absolute path".into()));
    }
    let metadata = std::fs::symlink_metadata(source)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(CommuterError::Workspace("source must be a real directory, not a symlink".into()));
    }
    Ok(source.to_path_buf())
}
