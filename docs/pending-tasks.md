# Pending tasks

Last reviewed: 2026-12-12  
Verified 0.1 baseline: `63956a6058678ad9b579bf747687ee5f4a73a80d`

This is the actionable work register for Commuter. `future-plan.md` describes release themes; this file defines the remaining work and its completion evidence. Priority order is normative: do not postpone the mandatory execution boundary to work on convenience features.

Commuter 0.1 remains approved only for **experimental, single-user Linux deployments running trusted local commands**. Completing documentation alone must never promote it to a hostile-agent sandbox.

## Status rules

- `[ ]` means not complete.
- Mark a task complete only with linked code, tests, and verification evidence.
- A configuration flag does not replace a mandatory security boundary.
- Any claim of sandboxing, HTTPS support, global atomicity, or exactly-once delivery requires an explicit security-review update.
- Every release candidate must pass formatting, all tests, strict Clippy, the locked release build, and `cargo audit` from a fresh checkout.

## P0 — Required before any hostile-agent security claim

### 1. Mandatory execution isolation — implemented, real-cgroup verification pending

- [x] Add an OCI or bubblewrap execution backend using a distinct, unprivileged Unix identity.
- [x] Mount only the intended private workspace writable; make required host resources read-only and hide transaction state and unrelated source paths.
- [ ] Add seccomp filtering, drop capabilities, disable privilege escalation, and apply cgroup CPU, memory, and PID limits. The controls and simulated-cgroup tests are implemented; actual delegated-kernel enforcement remains unverified in the build environment.
- [x] Define process-group termination so daemon shutdown or cancellation cannot leave descendant processes running.
- [x] Keep the direct-process backend explicitly labeled trusted-only; do not silently present it as isolated.

Implementation evidence: `src/sandbox.rs`, daemon-only backend options in `src/bin/commuterd.rs`, adversarial namespace/cancellation tests, and the exact systemd configuration in `examples/commuterd.service` and `docs/deploy.md`.

**Done when:** a hostile test command cannot read the source, daemon state, or unrelated user files; cannot exceed configured resource limits; and cannot retain descendants after cancellation. Include negative tests and the exact backend configuration. Filesystem/privilege/cancellation checks pass; the real CPU, memory, and PID checks in the deployment preflight must still be run and recorded.

### 2. Mandatory network isolation

- [ ] Run untrusted commands in a network namespace with no direct external route.
- [ ] Force all supported egress through the authenticated broker rather than relying on proxy environment variables.
- [ ] Prevent access to host loopback services, link-local metadata endpoints, Unix sockets, and unintended interfaces.
- [ ] Add DNS-rebinding tests with changing answers and confirm that only the authorized addresses are contacted.

**Done when:** raw sockets and alternate proxy bypass attempts fail closed, allowed HTTP policy still works, and tests cover IPv4, IPv6, redirects, DNS changes, and private-address policy.

### 3. Workspace synchronization

- [ ] Add an enforceable workspace/publication lock covering verification digest calculation through source replacement.
- [ ] Prevent unrelated writers from changing the source or private workspace during approval and publication.
- [ ] Test concurrent modification during hashing, source replacement, abort, and restart recovery.

**Done when:** concurrent-writer tests cannot create a digest/publication race and failure recovery restores a documented consistent state.

### 4. Adversarial verification

- [ ] Fuzz HTTP request parsing, response-status parsing, URI handling, and Unix-socket RPC.
- [ ] Add oversized, malformed, slow, truncated, and conflicting-header tests.
- [ ] Add fault injection around every durable state transition, rename, audit append, and external dispatch.
- [ ] Perform a new OWASP/security review against the mandatory backend and publish its threat model.

**Done when:** fuzz and fault-injection campaigns have reproducible seeds/cases, no unresolved high- or medium-severity findings remain in the claimed boundary, and recovery behavior is proven at each injected failure point.

## P1 — Protocol and correctness completion

### 5. HTTPS support without weakening policy

- [ ] Design and implement explicit per-user CA installation and certificate generation for HTTPS interception.
- [ ] Add certificate-pinning policy, host verification, bounded TLS timeouts, and clear operator consent.
- [ ] Re-authorize targets at dispatch and apply the same DNS pinning and non-public-address rules as HTTP.
- [ ] Add integration tests proving denied hosts and invalid certificates fail closed.

**Done when:** supported HTTPS reads and staged mutations preserve the same authorization guarantees as HTTP, with documented CA trust and private-key handling.

### 6. Secret protection at rest

- [ ] Encrypt staged headers and bodies with a documented key-management design.
- [ ] Avoid plaintext secrets in status responses, logs, crash reports, backups, and temporary state files.
- [ ] Document rotation, recovery, deletion, and backup behavior.

**Done when:** state-directory disclosure does not directly reveal staged application secrets and rotation/recovery tests pass.

### 7. Bounded streaming protocol

- [ ] Support bounded streaming and chunked request decoding instead of requiring complete buffered requests.
- [ ] Stream upstream responses where practical while retaining strict size limits and deadlines.
- [ ] Reject ambiguous framing, conflicting lengths, unsupported transfer codings, and trailer abuse.

**Done when:** large-body tests remain within explicit memory budgets and parser fuzzing covers chunked framing and truncation.

### 8. Stable API and command observability

- [ ] Introduce versioned, machine-readable error codes while retaining human-readable diagnostics.
- [ ] Add bounded asynchronous stdout/stderr events with redaction and backpressure.
- [ ] Define client/daemon compatibility rules and migration tests before freezing protocol version 2.

**Done when:** clients can handle failures programmatically, command output cannot exhaust memory or leak proxy credentials, and old/new compatibility cases are tested.

### 9. External-effect reconciliation

- [ ] Represent uncertain outcomes when a crash or timeout occurs after possible upstream acceptance.
- [ ] Add operator-approved resolution and downstream idempotency/reconciliation guidance.
- [ ] Never automatically retry an uncertain non-idempotent effect.

**Done when:** crash-after-acceptance tests produce an explicit recoverable state and documented reconciliation does not silently duplicate side effects.

## P1 — Operational safety

### 10. Rate, concurrency, and outbox limits

- [ ] Add per-transaction command concurrency limits and broker connection caps.
- [ ] Add per-host request budgets, dispatch deadlines, and a bounded outbox count/byte size.
- [ ] Return explicit backpressure errors and test overload behavior.

### 11. Shutdown and cancellation

- [ ] Define daemon shutdown behavior for running commands, active broker requests, and dispatching effects.
- [ ] Persist interrupted transitions and terminate process groups where supported.
- [ ] Add restart tests proving no unmanaged children or ambiguous transaction states remain.

### 12. Retention and garbage collection

- [ ] Add policy-driven cleanup for closed transactions and committed workspace backups.
- [ ] Preserve evidence for `commit_failed`, uncertain effects, and active investigations.
- [ ] Handle encrypted secrets and deletion guarantees according to filesystem capabilities.

**Done when:** retention tests preserve required recovery evidence while bounding long-running state and disk growth.

### 13. Monitoring and performance evidence

- [ ] Export optional OpenTelemetry metrics and traces without URIs, tokens, authorization headers, or bodies.
- [ ] Measure p50/p95/p99 ping, transaction creation, verification, staging, dispatch, and recovery.
- [ ] Replace aspirational performance targets with measured supported-environment results and regression budgets.

## P2 — Repository and release engineering

### 14. Publish and enforce CI

- [ ] Publish `.github/workflows/ci.yml` using a GitHub connection authorized for workflow changes; the integration used for 0.1 lacked that scope.
- [ ] Run formatting, locked tests, strict Clippy, locked release build, and RustSec audit on every pull request and main-branch push.
- [ ] Include a Rust 1.88 MSRV job and a current-stable Linux job.
- [ ] Pin third-party Actions by full commit SHA and keep repository permissions read-only unless a job requires otherwise.
- [ ] Require the workflow for merges after its behavior is verified.

**Done when:** the workflow exists on GitHub, passes from the published repository, and branch protection requires it.

### 15. Release and recovery rehearsal

- [ ] Automate a clean-machine installation rehearsal using the documented Rust and GNU coreutils requirements.
- [ ] Exercise source-to-backup restoration, daemon restart, audit verification, dispatch failure, and operator recovery.
- [ ] Produce a signed or otherwise integrity-anchored release artifact and publish its verification instructions.

### 16. Repository administration

- [ ] Remove the accidental empty `pisigmac/invalid-do-not-use` repository through an authorized GitHub administration path; it is unrelated to Commuter code.
- [ ] Keep Commuter's README, changelog, roadmap, this register, and security review synchronized at each release.

## Explicit non-goals

Do not convert these pending tasks into scope creep: no LLM in the kernel, no semantic agent evaluation inside the daemon, no arbitrary rollback of third-party systems, and no exactly-once promise where downstream idempotency and reconciliation cannot support it.
