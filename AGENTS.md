# Agent contributor instructions

Run `cargo fmt --all`, `cargo test --all-targets`, and `cargo clippy --all-targets -- -D warnings` after changes. Run `cargo audit` before committing.

Do not weaken proxy authentication, host allowlists, non-public IP checks, state permissions, verification gates, namespace/seccomp rules, cgroup requirements, or capability dropping to make a test pass. DNS authorization must return the exact resolved addresses used for connection. Never log proxy tokens, authorization headers, or staged bodies. Direct mode must remain explicitly trusted-only; isolated mode must fail closed when Bubblewrap or cgroup delegation is unavailable.

Every persisted state transition requires a durable save and an audit event. New transaction states require recovery and compatibility tests. Do not describe Commuter as a sandbox until mandatory namespaces, resource limits, and egress controls exist.
