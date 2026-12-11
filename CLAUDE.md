# Project guidance

Commuter is systems software, not an LLM application. Keep model semantics outside the daemon. Prefer small, auditable state transitions over broad frameworks.

Read `docs/architecture.md`, `docs/security-review.md`, and `AGENTS.md` before changing execution or network policy. Unsafe Rust is forbidden. All network targets are reauthorized at dispatch, and resolved addresses—not a second DNS lookup—must be used for connection.

Release checks: formatting, all tests, strict Clippy, dependency audit, and security review. Document limitations alongside every security-sensitive feature.
