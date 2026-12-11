//! Optional Bubblewrap execution with fail-closed namespace and cgroup setup.
//!
//! The direct backend is intentionally trusted-only. This module does not claim
//! network isolation; that is a separate mandatory boundary for hostile agents.

use crate::error::{CommuterError, Result};
use crate::model::Transaction;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

const BWRAP: &str = "/usr/bin/bwrap";
const SANDBOX_UID: &str = "65534";
const SANDBOX_GID: &str = "65534";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionBackend {
    Direct,
    Bubblewrap,
}

#[derive(Debug, Clone)]
pub struct ExecutionConfig {
    pub backend: ExecutionBackend,
    pub cgroup_root: Option<PathBuf>,
    pub memory_bytes: u64,
    pub cpu_quota_usec: u64,
    pub cpu_period_usec: u64,
    pub pids_max: u64,
}

impl ExecutionConfig {
    pub fn direct() -> Self {
        Self {
            backend: ExecutionBackend::Direct,
            cgroup_root: None,
            memory_bytes: 512 * 1024 * 1024,
            cpu_quota_usec: 50_000,
            cpu_period_usec: 100_000,
            pids_max: 128,
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.backend == ExecutionBackend::Direct {
            return Ok(());
        }
        let root = self
            .cgroup_root
            .as_deref()
            .ok_or_else(|| CommuterError::Sandbox("bubblewrap requires --cgroup-root delegated to the daemon user".into()))?;
        if !root.is_absolute() || !root.is_dir() {
            return Err(CommuterError::Sandbox("cgroup root must be an existing absolute directory".into()));
        }
        if self.memory_bytes == 0 || self.cpu_quota_usec == 0 || self.cpu_period_usec == 0 || self.pids_max < 2 {
            return Err(CommuterError::Sandbox(
                "memory, CPU, and PID limits must be positive; pids-max must be at least 2".into(),
            ));
        }
        let delegated = std::fs::read_to_string(root.join("cgroup.subtree_control"))
            .map_err(|error| CommuterError::Sandbox(format!("cannot read delegated cgroup controllers: {error}")))?;
        let controllers: Vec<_> = delegated.split_whitespace().collect();
        for required in ["cpu", "memory", "pids"] {
            if !controllers.contains(&required) {
                return Err(CommuterError::Sandbox(format!(
                    "cgroup root does not delegate the {required} controller"
                )));
            }
        }
        if !Path::new(BWRAP).is_file() {
            return Err(CommuterError::Sandbox("bubblewrap is required at /usr/bin/bwrap".into()));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct PreparedCommand {
    command: Command,
    _cgroup: Option<Cgroup>,
}

impl PreparedCommand {
    pub fn command(&mut self) -> &mut Command {
        &mut self.command
    }
}

#[derive(Debug)]
struct Cgroup {
    path: PathBuf,
}

impl Cgroup {
    fn create(config: &ExecutionConfig, transaction: &Transaction) -> Result<Self> {
        let root = config
            .cgroup_root
            .as_deref()
            .ok_or_else(|| CommuterError::Sandbox("missing cgroup root".into()))?;
        let path = root.join(format!("commuter-{}", transaction.id));
        std::fs::create_dir(&path)
            .map_err(|error| CommuterError::Sandbox(format!("cannot create transaction cgroup {}: {error}", path.display())))?;
        let cgroup = Self { path };
        #[cfg(test)]
        for name in ["memory.max", "cpu.max", "pids.max", "cgroup.procs"] {
            File::create(cgroup.path.join(name))?;
        }
        let writes = [
            ("memory.max", config.memory_bytes.to_string()),
            ("cpu.max", format!("{} {}", config.cpu_quota_usec, config.cpu_period_usec)),
            ("pids.max", config.pids_max.to_string()),
        ];
        for (file, value) in writes {
            if let Err(error) = cgroup.write_file(file, &value) {
                return Err(CommuterError::Sandbox(format!("cannot apply cgroup limit {file}: {error}")));
            }
        }
        Ok(cgroup)
    }

    fn write_file(&self, name: &str, value: &str) -> std::io::Result<()> {
        let mut file = OpenOptions::new().write(true).open(self.path.join(name))?;
        file.write_all(value.as_bytes())
    }
}

impl Drop for Cgroup {
    fn drop(&mut self) {
        #[cfg(test)]
        for name in ["memory.max", "cpu.max", "pids.max", "cgroup.procs"] {
            let _ = std::fs::remove_file(self.path.join(name));
        }
        if let Err(error) = std::fs::remove_dir(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(path = %self.path.display(), %error, "transaction cgroup cleanup failed");
        }
    }
}

pub fn prepare(config: &ExecutionConfig, transaction: &Transaction, args: &[String], broker: SocketAddr) -> Result<PreparedCommand> {
    if args.is_empty() || args[0].is_empty() {
        return Err(CommuterError::InvalidRequest("an executable is required".into()));
    }
    match config.backend {
        ExecutionBackend::Direct => prepare_direct(transaction, args, broker),
        ExecutionBackend::Bubblewrap => prepare_bubblewrap(config, transaction, args, broker),
    }
}

fn prepare_direct(transaction: &Transaction, args: &[String], broker: SocketAddr) -> Result<PreparedCommand> {
    let mut command = Command::new(&args[0]);
    command.args(&args[1..]).current_dir(&transaction.workspace).kill_on_drop(true);
    apply_environment(&mut command, transaction, broker);
    Ok(PreparedCommand { command, _cgroup: None })
}

fn apply_environment(command: &mut Command, transaction: &Transaction, broker: SocketAddr) {
    let proxy = format!("http://{}@{broker}", transaction.proxy_token);
    command.env_clear();
    command
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("HOME", &transaction.workspace)
        .env("LANG", "C.UTF-8")
        .env("COMMUTER_TRANSACTION_ID", transaction.id.to_string())
        .env("HTTP_PROXY", &proxy)
        .env("http_proxy", &proxy)
        .env("NO_PROXY", "")
        .env("no_proxy", "");
}

fn prepare_bubblewrap(config: &ExecutionConfig, transaction: &Transaction, args: &[String], broker: SocketAddr) -> Result<PreparedCommand> {
    config.validate()?;
    reject_host_system_paths(transaction)?;
    let cgroup = Cgroup::create(config, transaction)?;
    let seccomp = seccomp_file()?;

    let mut bwrap_args: Vec<OsString> = [
        "--clearenv",
        "--tmpfs",
        "/",
        "--ro-bind",
        "/usr",
        "/usr",
        "--symlink",
        "usr/bin",
        "/bin",
        "--symlink",
        "usr/bin",
        "/sbin",
        "--dir",
        "/etc",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    for path in ["/lib", "/lib64"] {
        if Path::new(path).exists() {
            bwrap_args.extend([OsString::from("--ro-bind"), path.into(), path.into()]);
        }
    }
    for path in ["/etc/ld.so.cache", "/etc/resolv.conf", "/etc/nsswitch.conf", "/etc/hosts"] {
        if Path::new(path).is_file() {
            bwrap_args.extend([OsString::from("--ro-bind"), path.into(), path.into()]);
        }
    }
    bwrap_args.extend([
        OsString::from("--bind"),
        transaction.workspace.as_os_str().to_owned(),
        OsString::from("/workspace"),
        OsString::from("--tmpfs"),
        OsString::from("/tmp"),
        OsString::from("--proc"),
        OsString::from("/proc"),
        OsString::from("--dev"),
        OsString::from("/dev"),
        OsString::from("--chdir"),
        OsString::from("/workspace"),
        OsString::from("--unshare-user"),
        OsString::from("--uid"),
        OsString::from(SANDBOX_UID),
        OsString::from("--gid"),
        OsString::from(SANDBOX_GID),
        OsString::from("--unshare-pid"),
        OsString::from("--unshare-uts"),
        OsString::from("--unshare-ipc"),
        OsString::from("--die-with-parent"),
        OsString::from("--new-session"),
        OsString::from("--cap-drop"),
        OsString::from("ALL"),
        OsString::from("--seccomp"),
        OsString::from("0"),
        OsString::from("--setenv"),
        OsString::from("PATH"),
        OsString::from("/usr/local/bin:/usr/bin:/bin"),
        OsString::from("--setenv"),
        OsString::from("HOME"),
        OsString::from("/workspace"),
        OsString::from("--setenv"),
        OsString::from("LANG"),
        OsString::from("C.UTF-8"),
        OsString::from("--setenv"),
        OsString::from("COMMUTER_TRANSACTION_ID"),
        OsString::from(transaction.id.to_string()),
    ]);
    let proxy = format!("http://{}@{broker}", transaction.proxy_token);
    for name in ["HTTP_PROXY", "http_proxy"] {
        bwrap_args.extend([OsString::from("--setenv"), OsString::from(name), OsString::from(&proxy)]);
    }
    for name in ["NO_PROXY", "no_proxy"] {
        bwrap_args.extend([OsString::from("--setenv"), OsString::from(name), OsString::new()]);
    }
    bwrap_args.push(OsString::from("--"));
    bwrap_args.extend(args.iter().map(OsString::from));

    // This fixed launcher joins the delegated cgroup before exec'ing bubblewrap.
    // No agent-controlled string is interpolated into shell source.
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("printf '%s\\n' \"$$\" > \"$1/cgroup.procs\" || exit 125\nshift\nexec \"$@\"")
        .arg("commuter-sandbox-launcher")
        .arg(&cgroup.path)
        .arg(BWRAP)
        .args(bwrap_args)
        .current_dir(&transaction.workspace)
        .stdin(Stdio::from(seccomp.try_clone()?))
        .kill_on_drop(true)
        .env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin");
    Ok(PreparedCommand {
        command,
        _cgroup: Some(cgroup),
    })
}

fn reject_host_system_paths(transaction: &Transaction) -> Result<()> {
    for prefix in ["/usr", "/lib", "/lib64", "/etc"] {
        if transaction.source.starts_with(prefix) || transaction.workspace.starts_with(prefix) {
            return Err(CommuterError::Sandbox(format!(
                "transactions under {prefix} are not supported by the isolated backend"
            )));
        }
    }
    Ok(())
}

fn seccomp_file() -> Result<File> {
    let mut file = tempfile::tempfile()?;
    let bytes = seccomp_program();
    file.write_all(&bytes)?;
    file.seek(SeekFrom::Start(0))?;
    file.sync_all()?;
    Ok(file)
}

const BPF_LD: u16 = 0x00;
const BPF_W: u16 = 0x00;
const BPF_ABS: u16 = 0x20;
const BPF_JMP: u16 = 0x05;
const BPF_JEQ: u16 = 0x10;
const BPF_K: u16 = 0x00;
const BPF_ALU: u16 = 0x04;
const BPF_AND: u16 = 0x50;
const BPF_RET: u16 = 0x06;
const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH_X86_64: u32 = 0xc000_003e;
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH_AARCH64: u32 = 0xc000_00b7;

fn seccomp_program() -> Vec<u8> {
    // struct seccomp_data: nr at byte 0, architecture at byte 4.
    let mut filters = vec![
        filter(BPF_LD | BPF_W | BPF_ABS, 0, 0, 4),
        filter(BPF_JMP | BPF_JEQ | BPF_K, 1, 0, audit_arch()),
        filter(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ERRNO | 1),
        filter(BPF_LD | BPF_W | BPF_ABS, 0, 0, 0),
        // clone(2) is needed for processes and threads, so reject only namespace
        // creation flags. clone3(2) is denied because seccomp cannot inspect its
        // flags pointer; runtimes that probe it can fall back to clone(2).
        filter(BPF_JMP | BPF_JEQ | BPF_K, 0, 4, clone_syscall()),
        filter(BPF_LD | BPF_W | BPF_ABS, 0, 0, 16),
        filter(BPF_ALU | BPF_AND | BPF_K, 0, 0, 0x7e02_0080),
        filter(BPF_JMP | BPF_JEQ | BPF_K, 1, 0, 0),
        filter(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ERRNO | 1),
        filter(BPF_JMP | BPF_JEQ | BPF_K, 0, 1, 435),
        filter(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ERRNO | 38),
    ];
    for syscall in blocked_syscalls() {
        filters.push(filter(BPF_JMP | BPF_JEQ | BPF_K, 0, 1, syscall));
        filters.push(filter(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ERRNO | 1));
    }
    filters.push(filter(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ALLOW));
    let mut bytes = Vec::with_capacity(filters.len() * 8);
    for (code, jt, jf, k) in filters {
        bytes.extend(code.to_ne_bytes());
        bytes.push(jt);
        bytes.push(jf);
        bytes.extend(k.to_ne_bytes());
    }
    bytes
}

fn filter(code: u16, jt: u8, jf: u8, k: u32) -> (u16, u8, u8, u32) {
    (code, jt, jf, k)
}

#[cfg(target_arch = "x86_64")]
const fn audit_arch() -> u32 {
    AUDIT_ARCH_X86_64
}

#[cfg(target_arch = "aarch64")]
const fn audit_arch() -> u32 {
    AUDIT_ARCH_AARCH64
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("the isolated backend currently supports only x86_64 and aarch64 Linux");

#[cfg(target_arch = "x86_64")]
const fn clone_syscall() -> u32 {
    56
}

#[cfg(target_arch = "aarch64")]
const fn clone_syscall() -> u32 {
    220
}

#[cfg(target_arch = "x86_64")]
fn blocked_syscalls() -> Vec<u32> {
    vec![
        101, // ptrace
        155, // pivot_root
        156, // _sysctl
        161, // chroot
        163, // acct
        165, 166, // mount, umount2
        167, 168, // swapon, swapoff
        169, // reboot
        172, 173, // iopl, ioperm
        174, 175, 176, // create_module, init_module, delete_module
        177, 178, // get_kernel_syms, query_module
        212, // lookup_dcookie
        246, // kexec_load
        248, 249, 250, // add_key, request_key, keyctl
        272, // unshare
        298, // perf_event_open
        303, 304, // name_to_handle_at, open_by_handle_at
        308, // setns
        310, 311, 312, // process_vm_readv, process_vm_writev, kcmp
        313, // finit_module
        320, // kexec_file_load
        321, // bpf
        323, // userfaultfd
        425, 426, 427, // io_uring_setup, io_uring_enter, io_uring_register
        428, 429, 430, 431, 432, // open_tree, move_mount, fsopen, fsconfig, fsmount
        438, // pidfd_getfd
        440, // process_madvise
        442, // mount_setattr
        448, // process_mrelease
    ]
}

#[cfg(target_arch = "aarch64")]
fn blocked_syscalls() -> Vec<u32> {
    vec![
        39, 40,  // umount2, mount
        41,  // pivot_root
        51,  // chroot
        89,  // acct
        97,  // unshare
        104, // kexec_load
        105, 106, // init_module, delete_module
        117, // ptrace
        142, // reboot
        217, 218, 219, // add_key, request_key, keyctl
        224, 225, // swapon, swapoff
        241, // perf_event_open
        264, 265, // name_to_handle_at, open_by_handle_at
        268, // setns
        270, 271, 272, // process_vm_readv, process_vm_writev, kcmp
        273, // finit_module
        280, // bpf
        282, // userfaultfd
        294, // kexec_file_load
        425, 426, 427, // io_uring_setup, io_uring_enter, io_uring_register
        428, 429, 430, 431, 432, // open_tree, move_mount, fsopen, fsconfig, fsmount
        438, // pidfd_getfd
        440, // process_madvise
        442, // mount_setattr
        448, // process_mrelease
    ]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use time::OffsetDateTime;
    use uuid::Uuid;

    #[test]
    fn seccomp_program_is_structurally_valid() {
        let bytes = seccomp_program();
        assert_eq!(bytes.len() % 8, 0);
        assert!(bytes.len() > 8 * 10);
        assert_eq!(&bytes[bytes.len() - 4..], &SECCOMP_RET_ALLOW.to_ne_bytes());
    }

    #[test]
    fn direct_backend_does_not_require_cgroups() {
        ExecutionConfig::direct().validate().expect("direct backend");
    }

    #[test]
    fn isolated_backend_requires_cgroup_root() {
        let error = ExecutionConfig {
            backend: ExecutionBackend::Bubblewrap,
            ..ExecutionConfig::direct()
        }
        .validate()
        .expect_err("missing cgroup root");
        assert!(error.to_string().contains("cgroup-root"));
    }

    struct Fixture {
        _temporary: tempfile::TempDir,
        transaction: Transaction,
        config: ExecutionConfig,
        cgroup_path: PathBuf,
    }

    fn fixture() -> Fixture {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let source = temporary.path().join("source");
        let state = temporary.path().join("state");
        std::fs::create_dir(&source).expect("source");
        std::fs::create_dir(&state).expect("state");
        std::fs::write(source.join("secret"), "do-not-read").expect("source secret");
        std::fs::write(state.join("token"), "do-not-read").expect("state secret");
        let id = Uuid::new_v4();
        let (workspace, backup) = crate::workspace::create_transaction_workspace(&source, id).expect("workspace");
        let now = OffsetDateTime::now_utc();
        let transaction = Transaction {
            id,
            name: "sandbox-test".into(),
            state: crate::model::TransactionState::Open,
            source,
            workspace,
            backup,
            created_at: now,
            updated_at: now,
            verified: false,
            verified_digest: None,
            workspace_committed: false,
            proxy_token: Uuid::new_v4().to_string(),
            allow_hosts: vec![],
            allow_private: false,
            last_exit_code: None,
            staged_effects: vec![],
        };
        let root = temporary.path().join("cgroup");
        std::fs::create_dir(&root).expect("cgroup root");
        std::fs::write(root.join("cgroup.subtree_control"), "cpu memory pids\n").expect("controllers");
        let config = ExecutionConfig {
            backend: ExecutionBackend::Bubblewrap,
            cgroup_root: Some(root),
            ..ExecutionConfig::direct()
        };
        let cgroup_path = config.cgroup_root.as_deref().expect("cgroup root").join(format!("commuter-{id}"));
        Fixture {
            _temporary: temporary,
            transaction,
            config,
            cgroup_path,
        }
    }

    #[tokio::test]
    async fn bubblewrap_hides_host_paths_and_drops_privileges() {
        if !Path::new(BWRAP).is_file() {
            eprintln!("bubblewrap is not installed; skipping execution test");
            return;
        }
        let fixture = fixture();
        let state = fixture.transaction.source.parent().expect("parent").join("state");
        let script = concat!(
            "set -eu\n",
            "test \"$(id -u)\" = 65534\n",
            "test \"$(id -g)\" = 65534\n",
            "test ! -e \"$1\"\n",
            "test ! -e \"$2\"\n",
            "test ! -e /etc/passwd\n",
            "test ! -w /usr\n",
            "printf changed > result.txt\n",
            "test \"$(cat result.txt)\" = changed\n",
            "grep -Eq '^NoNewPrivs:[[:space:]]+1$' /proc/self/status\n",
            "capeff=\n",
            "while read -r key value rest; do if test \"$key\" = CapEff:; then capeff=$value; fi; done < /proc/self/status\n",
            "test \"$capeff\" = 0000000000000000\n",
            "if unshare -Ur true 2>/dev/null; then exit 91; fi\n"
        );
        let args = vec![
            "sh".into(),
            "-c".into(),
            script.into(),
            "test".into(),
            fixture.transaction.source.to_string_lossy().into_owned(),
            state.to_string_lossy().into_owned(),
        ];
        let mut prepared = prepare(
            &fixture.config,
            &fixture.transaction,
            &args,
            "127.0.0.1:8080".parse().expect("broker"),
        )
        .expect("prepare sandbox");
        let output = prepared.command().output().await.expect("run sandbox");
        assert!(
            output.status.success(),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let joined = std::fs::read_to_string(fixture.cgroup_path.join("cgroup.procs")).expect("joined cgroup");
        assert!(!joined.trim().is_empty());
        assert_eq!(
            std::fs::read_to_string(fixture.cgroup_path.join("memory.max")).expect("memory limit"),
            (512 * 1024 * 1024).to_string()
        );
        assert_eq!(
            std::fs::read_to_string(fixture.cgroup_path.join("cpu.max")).expect("CPU limit"),
            "50000 100000"
        );
        assert_eq!(
            std::fs::read_to_string(fixture.cgroup_path.join("pids.max")).expect("PID limit"),
            "128"
        );
        drop(prepared);
        assert!(!fixture.cgroup_path.exists(), "transaction cgroup was not removed");
        assert_eq!(
            std::fs::read_to_string(fixture.transaction.workspace.join("result.txt")).expect("workspace write"),
            "changed"
        );
        assert!(
            !fixture.transaction.source.join("result.txt").exists(),
            "workspace write leaked into source"
        );
    }

    #[tokio::test]
    async fn cancelling_bubblewrap_kills_descendants() {
        if !Path::new(BWRAP).is_file() {
            eprintln!("bubblewrap is not installed; skipping cancellation test");
            return;
        }
        let fixture = fixture();
        let args = vec![
            "sh".into(),
            "-c".into(),
            "(sleep 2; printf survived > cancelled-marker) & wait".into(),
        ];
        let mut prepared = prepare(
            &fixture.config,
            &fixture.transaction,
            &args,
            "127.0.0.1:8080".parse().expect("broker"),
        )
        .expect("prepare sandbox");
        let mut child = prepared.command().spawn().expect("spawn sandbox");
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        child.start_kill().expect("kill sandbox");
        let _ = child.wait().await.expect("wait sandbox");
        tokio::time::sleep(std::time::Duration::from_millis(2300)).await;
        assert!(!fixture.transaction.workspace.join("cancelled-marker").exists());
    }
}
