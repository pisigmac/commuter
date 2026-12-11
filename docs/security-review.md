# OWASP Top 10 security review — 0.1 + execution isolation

Date: 2026-12-12  
Scope: all Rust sources, CLI/daemon RPC, direct and Bubblewrap execution backends, seccomp and cgroup setup, workspace lifecycle, HTTP broker, persistence, tests, and deployment example.  
Supported boundary: single-user Linux running trusted local commands; Bubblewrap is an additional experimental isolation layer, not yet a complete hostile-agent boundary.  
Risk summary for the supported boundary: **RED High 0 | YELLOW Medium 0 | GREEN Low 0 | PASS 10**. Hostile-agent use remains explicitly outside the approved boundary.

## Resolved implementation findings

1. **Credential disclosure:** proxy tokens are redacted from management responses.
2. **DNS rebinding:** authorization returns the exact resolved addresses used for connection; no second DNS lookup occurs.
3. **Filesystem exposure:** state, audit, lock, broker-address, and socket permissions are restricted to the daemon user. Bubblewrap does not mount source, backup, daemon state, management socket, home, or unrelated host paths.
4. **Sensitive logging:** audit events omit staged URIs, headers, bodies, and proxy tokens.
5. **Request smuggling/resource abuse:** malformed lines, transfer encoding, oversized headers/bodies, and unauthenticated requests are rejected. Connections and dispatch have 60-second deadlines; responses are capped at 16 MiB. Deeper conflicting-header fuzzing remains pending.
6. **Policy bypass over TLS:** HTTPS CONNECT fails closed.
7. **Workspace mutation:** absolute real directories are required, hard links are not used, verification records a deterministic digest, ordinary runs invalidate verification, and commit rejects post-verification changes.
8. **Execution-environment leakage:** child commands start with `env_clear`, a minimal environment, and the private workspace as `HOME`.
9. **Duplicate delivery:** callers cannot choose colliding idempotency keys; Commuter generates stable transaction/effect keys and skips effects already recorded as committed.
10. **False success:** only upstream 2xx responses count as committed. Other statuses produce visible `commit_failed` state.
11. **Schema/dependency integrity:** unsupported state versions fail startup. `cargo audit` reports no vulnerability or unmaintained-dependency warning across 107 locked dependencies.
12. **Unrestricted direct execution presented as isolation:** the direct backend is explicitly trusted-only in CLI help, startup logs, and documentation. The daemon, not the agent, selects the backend.
13. **Host filesystem and privilege exposure in isolated mode:** Bubblewrap uses user/PID/UTS/IPC namespaces, namespace UID/GID 65534, a minimal root, read-only runtime mounts, one writable host workspace, zero capabilities, and enforced `NoNewPrivs`. Negative execution tests verify these properties.
14. **Syscall escalation surface:** architecture-checked seccomp blocks privileged kernel interfaces, mount APIs, ptrace/cross-process memory access, namespace escalation, BPF, perf, and io_uring. Namespace flags on `clone` are filtered and uninspectable `clone3` flags return `ENOSYS` for runtime fallback.
15. **Unbounded transaction resources:** isolated execution requires delegated cgroup v2 and writes memory, CPU, and PID limits before joining the transaction cgroup. Missing configuration or write failures prevent execution. Actual kernel enforcement still requires the deployment preflight.
16. **Shell injection in cgroup setup:** the launcher uses fixed shell source and positional arguments. Agent-controlled executable names and arguments are never interpolated into that source.
17. **Surviving descendants:** Bubblewrap uses parent-death notification, Tokio `kill_on_drop`, a new session, and PID namespace teardown. A cancelled background descendant was unable to perform its delayed workspace write.

## OWASP coverage

### PASS A01 — Broken access control
The management socket is local and mode `0600`; only one daemon can hold the state lock. Broker access requires a random per-transaction token and closed transactions are rejected. Isolated commands cannot see daemon state or the management socket through their mounted filesystem. Multi-user authorization is not claimed.

### PASS A02 — Cryptographic failures
UUIDv4 supplies high-entropy proxy credentials. SHA-256 protects workspace and audit integrity. No password hashing, custom encryption, or hardcoded application secret exists. Staged payloads are sensitive plaintext protected by Unix permissions; encryption at rest is future work.

### PASS A03 — Injection
Commands use argument arrays without implicit shell construction. The isolated launcher has fixed shell source and passes all variable data as positional arguments. Workspace operations use fixed `cp` arguments and `--`. SQL, templates, LDAP, and HTML rendering do not exist. HTTP header parsing rejects CR/LF injection.

### PASS A04 — Insecure design
Verification and workspace-digest gates prevent skipped or stale approval. Partial external failure is explicit rather than falsely atomic. Request/response sizes, deadlines, and retry skipping are implemented. Isolated mode fails closed when its backend prerequisites are absent and applies explicit resource configuration. Network isolation, real-cgroup evidence, concurrency quotas, and workspace synchronization remain mandatory before hostile use.

### PASS A05 — Security misconfiguration
Broker binding is loopback-only, HTTPS is denied, non-public targets are denied by default, private targets require explicit opt-in, and management files use restrictive permissions. Direct mode is visibly trusted-only; Bubblewrap cannot be selected without a cgroup root. The systemd example uses a dedicated unprivileged account and delegated daemon subgroup.

### PASS A06 — Vulnerable and outdated components
`cargo audit` completed against 107 locked dependencies with no vulnerability or unmaintained-dependency warning. Rust 1.88 is the minimum because patched `time` releases require it. Bubblewrap 0.8.0 was exercised by the execution tests.

### PASS A07 — Identification and authentication failures
Random transaction tokens are required, invalid/missing credentials fail closed, and tokens are not returned by the API. No interactive account system, session cookie, JWT, or MFA claim exists.

### PASS A08 — Software and data integrity failures
State has a schema version and atomic replacement. Workspace content is digest-checked. Audit records are hash chained and verified at startup. Seccomp validates the execution architecture before allowing syscalls. Release verification uses locked dependencies, two Rust toolchains, automated tests, and a locked release build.

### PASS A09 — Security logging and monitoring failures
Lifecycle, verification, staging, commit, abort, and dispatch outcomes produce structured hash-chained events. Tokens, URIs, headers, and bodies are excluded from audit detail. Direct-mode startup emits an explicit trusted-only warning; cgroup cleanup failures are logged. Monitoring and retention limitations are documented under `docs/ops/`.

### PASS A10 — Server-side request forgery
Only absolute HTTP URIs are accepted by the broker. Exact host allowlists are mandatory. Private, loopback, link-local, shared, benchmarking, documentation, multicast, reserved, and non-global-unicast destinations are denied unless private access is explicitly enabled. Authorized DNS answers are reused for connection. Redirects are not followed and HTTPS tunnels are denied. This broker control does not constrain raw sockets opened by a command; mandatory network namespaces remain unresolved for hostile execution.

## Residual design boundaries — outside the approved security claim

- **Hostile networking:** both backends share the host network namespace. Commands can bypass proxy variables, reach host loopback or metadata services, and open arbitrary raw connections. A separate network namespace and forced broker route are mandatory.
- **Direct execution:** the default backend is not a sandbox. Same-user commands can access source/state, spawn descendants, and consume resources. It is approved only for trusted automation.
- **Resource verification:** the build environment denied writable cgroup delegation. Automated tests verify exact simulated writes and membership, not actual kernel throttling, OOM, or PID-limit behavior.
- **Identity scope:** UID/GID 65534 is a namespace identity mapped by Bubblewrap, not a separately provisioned host Unix account. Host filesystem exposure is removed by mount namespaces rather than discretionary permissions alone.
- **Concurrent writers:** digest calculation does not lock out other same-user writers outside the sandbox. It detects changes between operations, not an actively malicious writer during hashing.
- **Seccomp policy:** this is a reviewed denylist for x86_64 and AArch64, not a complete allowlist or proof against all kernel attack surface. Adversarial fuzzing and independent review remain pending.
- **Daemon lifecycle:** Bubblewrap parent-death/PID namespace behavior prevents surviving descendants, but graceful broker/dispatch draining and restart tests remain separate operational work.
- **Distributed atomicity:** idempotency cannot eliminate every duplicate when a crash occurs after remote acceptance but before local recording. Reconciliation remains necessary.
- **Audit authority:** the chain is tamper-evident against naive edits, not tamper-proof against root or complete-log replacement.
- **At-rest secrets:** staged headers and bodies rely on file permissions, not encryption.

## Verification evidence

Passed on stable Rust 1.100.1 and Rust 1.88.0: formatting, all 12 tests with `--locked`, and strict Clippy with warnings denied. Stable locked release build passed. `cargo audit` passed against 107 dependencies. Bubblewrap 0.8.0 execution tests passed for identity, filesystem hiding, read-only runtime mounts, capability removal, `NoNewPrivs`, nested namespace denial, cgroup writes/cleanup, and cancellation.

The systemd unit could not be fully verified by `systemd-analyze` in this unprivileged environment because `/run/systemd` was unavailable. Real cgroup delegation and the service preflight must be exercised on the target Linux host. No result here is represented as an independent penetration test.

## Release decision

The direct backend remains approved as **experimental software for trusted local commands**. The Bubblewrap backend may be released as an **experimental isolation implementation** with its deployment prerequisites and missing boundaries prominently documented. No hostile-agent, complete sandbox, HTTPS, globally atomic, or exactly-once claim is approved.
