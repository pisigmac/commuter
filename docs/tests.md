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

Run `cargo test --all-targets`. Tests use temporary directories and loopback listeners; no external network access is required.

## Required release checks

`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, all tests, `cargo audit`, and a manual source-to-backup recovery test are required before a release.

## Not yet covered

Kernel namespace isolation, fault injection at each publication/dispatch step, fuzzing of HTTP parsing and RPC, large-body stress, DNS-rebinding regression with changing answers, and multi-daemon distributed filesystems. These are release blockers for a hostile-agent security claim.
