# Changelog

## Unreleased

### Added

- Optional daemon-selected Bubblewrap execution backend with namespace UID/GID 65534 and user, PID, UTS, and IPC namespaces.
- Minimal filesystem with only the private workspace host-writable, read-only runtime mounts, hidden source/state paths, dropped capabilities, `NoNewPrivs`, and architecture-checked seccomp filtering.
- Mandatory delegated cgroup v2 configuration and per-transaction memory, CPU, and PID limits.
- Parent-death, cancellation, and PID-namespace descendant cleanup with an adversarial delayed-write test.
- Explicit trusted-only labeling for the default direct backend and daemon startup validation for isolated mode.
- systemd 254+ delegation example, deployment preflight, and isolation/security documentation.

### Security boundaries

Bubblewrap execution still shares the host network namespace, and real delegated-cgroup enforcement has not been observed in the build environment. Commuter remains experimental and is not yet approved for hostile-agent execution.

## 0.1.0 — 2026-12-12

### Added

- Rust `commuter` CLI and `commuterd` Unix-socket daemon.
- Private copy-on-write workspaces and digest-checked, verification-gated publication.
- Transaction begin, run, verify, commit, abort, status, list, and ping commands.
- Authenticated loopback HTTP broker with host allowlists and private-address denial.
- Durable staging and commit dispatch for HTTP mutations with idempotency keys.
- Explicit partial-commit failure state and committed-effect retry skipping.
- Atomic state persistence, exclusive daemon lock, startup recovery, and SHA-256 audit chain.
- End-to-end and security-control integration tests.
- Initial architecture, deployment, operations, and security documentation.

### Known limitations

This release is not a hostile-agent sandbox. HTTPS, mandatory network namespaces, and cross-service atomicity are not implemented. The initial direct runner has no syscall or cgroup isolation; the isolated backend is introduced under Unreleased above.
