# Test strategy

## Automated coverage

- Full begin/run/verify/stage/commit flow with a real loopback upstream.
- Source immutability before commit and private-change publication after verification.
- Rejection of unverified commit.
- Abort preserving the source and rejection of post-verification workspace modification.
- Staged-effect status, upstream status recording, and idempotency-key propagation.
- Proxy credential redaction from API responses.
- Audit-chain tamper detection.
- Exclusive daemon state locking.
- Relative workspace rejection.
- Missing and invalid proxy credentials and HTTPS CONNECT refusal.
- Seccomp program structure, direct-backend compatibility, and fail-closed missing-cgroup configuration.
- Actual Bubblewrap execution with namespace UID/GID 65534, zero effective capabilities, `NoNewPrivs`, hidden source/state paths, hidden `/etc/passwd`, read-only `/usr`, and a writable private workspace.
- Rejection of nested user-namespace creation through `unshare`.
- Simulated cgroup membership and exact memory, CPU, and PID settings, plus normal cgroup cleanup.
- Cancellation of Bubblewrap with a live background descendant and verification that delayed output never appears.

Run `cargo test --all-targets --locked`. Tests use temporary directories and loopback listeners; no external network access is required. Bubblewrap execution tests report a skip if `/usr/bin/bwrap` is absent. Isolation test environments must install Bubblewrap and permit unprivileged user namespaces so a skip cannot be mistaken for a security pass.

## Required release checks

`cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, all locked tests on stable and Rust 1.88, `cargo build --release --locked`, `cargo audit`, and a manual source-to-backup recovery test are required before a release.

Bubblewrap releases additionally require the real delegated-cgroup preflight in `docs/deploy.md`, including observed memory, CPU, and PID enforcement. Simulated cgroup files verify daemon writes and launcher membership only; they do not prove kernel resource enforcement.

## Not yet covered

Real delegated cgroup enforcement in the current build environment, mandatory network isolation, workspace synchronization against concurrent external writers, fault injection at each publication/dispatch step, fuzzing of HTTP parsing and RPC, large-body stress, DNS-rebinding regression with changing answers, and multi-daemon distributed filesystems. These remain release blockers for a hostile-agent security claim.
