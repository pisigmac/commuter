# OWASP Top 10 security review — 0.1

Date: 2026-12-12  
Scope: all Rust sources, CLI/daemon RPC, workspace lifecycle, HTTP broker, persistence, tests, CI, and deployment example.  
Supported boundary: single-user Linux running trusted local commands.  
Risk summary for the supported boundary: **RED High 0 | YELLOW Medium 0 | GREEN Low 0 | PASS 10**. Hostile-agent use is explicitly outside this release's security boundary.

## Resolved implementation findings

1. **Credential disclosure:** proxy tokens are redacted from management responses.
2. **DNS rebinding:** authorization returns the exact resolved addresses used for connection; no second DNS lookup occurs.
3. **Filesystem exposure:** state, audit, lock, broker-address, and socket permissions are restricted to the daemon user.
4. **Sensitive logging:** audit events omit staged URIs, headers, bodies, and proxy tokens.
5. **Request smuggling/resource abuse:** malformed lines, transfer encoding, oversized headers/bodies, and unauthenticated requests are rejected. Connections and dispatch have 60-second deadlines; responses are capped at 16 MiB.
6. **Policy bypass over TLS:** HTTPS CONNECT fails closed.
7. **Workspace mutation:** absolute real directories are required, hard links are not used, verification records a deterministic digest, ordinary runs invalidate verification, and commit rejects post-verification changes.
8. **Execution-environment leakage:** child commands start with `env_clear`, a minimal environment, and the private workspace as `HOME`.
9. **Duplicate delivery:** callers cannot choose colliding idempotency keys; Commuter generates stable transaction/effect keys and skips effects already recorded as committed.
10. **False success:** only upstream 2xx responses count as committed. Other statuses produce visible `commit_failed` state.
11. **Schema/dependency integrity:** unsupported state versions fail startup. `cargo audit` is clean after replacing unmaintained `chrono` and selecting patched `time` 0.3.55.

## OWASP coverage

### PASS A01 — Broken access control
The management socket is local and mode `0600`; only one daemon can hold the state lock. Broker access requires a random per-transaction token and closed transactions are rejected. Multi-user authorization is not claimed.

### PASS A02 — Cryptographic failures
UUIDv4 supplies high-entropy proxy credentials. SHA-256 protects workspace and audit integrity. No password hashing, custom encryption, or hardcoded application secret exists. Staged payloads are sensitive plaintext protected by Unix permissions; encryption at rest is future work.

### PASS A03 — Injection
Commands use argument arrays without implicit shell construction. Workspace operations use fixed `cp` arguments and `--`. SQL, templates, LDAP, and HTML rendering do not exist. HTTP header parsing rejects CR/LF injection.

### PASS A04 — Insecure design
Verification and workspace-digest gates prevent skipped or stale approval. Partial external failure is explicit rather than falsely atomic. Request/response sizes, deadlines, and retry skipping are implemented. Rate and concurrency quotas remain operational limitations for the trusted local boundary.

### PASS A05 — Security misconfiguration
Broker binding is loopback-only, HTTPS is denied, non-public targets are denied by default, private targets require explicit opt-in, management files use restrictive permissions, and CI grants read-only repository contents.

### PASS A06 — Vulnerable and outdated components
`cargo audit` completed against 107 locked dependencies with no vulnerability or unmaintained-dependency warning. Rust 1.88 is the minimum because patched `time` releases require it. CI runs RustSec audit-check.

### PASS A07 — Identification and authentication failures
Random transaction tokens are required, invalid/missing credentials fail closed, and tokens are not returned by the API. No interactive account system, session cookie, JWT, or MFA claim exists.

### PASS A08 — Software and data integrity failures
State has a schema version and atomic replacement. Workspace content is digest-checked. Audit records are hash chained and verified at startup. CI uses locked dependencies and automated tests. Third-party actions are version pinned; SHA pinning is a future supply-chain hardening measure.

### PASS A09 — Security logging and monitoring failures
Lifecycle, verification, staging, commit, abort, and dispatch outcomes produce structured hash-chained events. Tokens, URIs, headers, and bodies are excluded from audit detail. Monitoring and retention limitations are documented under `docs/ops/`.

### PASS A10 — Server-side request forgery
Only absolute HTTP URIs are accepted. Exact host allowlists are mandatory. Private, loopback, link-local, shared, benchmarking, documentation, multicast, reserved, and non-global-unicast destinations are denied unless private access is explicitly enabled. Authorized DNS answers are reused for connection. Redirects are not followed and HTTPS tunnels are denied.

## Residual design boundaries — not represented as vulnerabilities in trusted mode

- **Hostile execution:** the direct backend is not a sandbox. Same-user commands can bypass proxy variables, access source/state, spawn processes, and consume resources. Deployment is limited to trusted automation until namespaces, a separate identity, resource controls, and mandatory egress exist.
- **Concurrent writers:** digest calculation does not lock out other same-user writers. It detects changes between operations, not an actively malicious writer during hashing.
- **Distributed atomicity:** idempotency cannot eliminate every duplicate when a crash occurs after remote acceptance but before local recording. Reconciliation remains necessary.
- **Audit authority:** the chain is tamper-evident against naive edits, not tamper-proof against root or complete-log replacement.
- **At-rest secrets:** staged headers and bodies rely on file permissions, not encryption.

The concrete remediation for hostile execution is the 0.2 backend specified in `docs/future-plan.md`: OCI/bubblewrap, separate Unix identity, network namespace with forced egress, seccomp, dropped capabilities, cgroups, and read-only mounts. That is an architectural milestone, not a configuration flag to enable in 0.1.

## Verification evidence

`cargo fmt --check`, `cargo test --all-targets --locked`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo audit` all pass. Tests cover commit gating, post-verification changes, abort, staging, successful dispatch, non-2xx partial failure, credential rejection, HTTPS refusal, audit tampering, state locking, and invalid paths.

## Release decision

Approved as **experimental software for trusted local commands** with these boundaries prominently documented. No hostile-agent, sandbox, HTTPS, globally atomic, or exactly-once claim is approved.
