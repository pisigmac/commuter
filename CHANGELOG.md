# Changelog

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

This release is not a hostile-agent sandbox. HTTPS, mandatory network namespaces, syscall isolation, cgroup limits, and cross-service atomicity are not implemented.
