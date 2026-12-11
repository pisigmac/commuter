# Commuter

**Verification-gated transactions for autonomous agents.**

Commuter lets an agent work in a private filesystem workspace, stage HTTP mutations, run deterministic verification, and explicitly commit or abort. Policy and commit decisions live in a local daemon outside the agent process.

> **Status: experimental 0.1.** This is not yet a hostile-agent sandbox. Commands run as the daemon user without syscall, resource, or mandatory network isolation. Use only commands you would otherwise trust as that user.

## Features

- Private transaction workspaces using filesystem reflinks where supported.
- Verification-gated commits with deterministic workspace digest checks.
- Authenticated per-transaction HTTP proxy tokens and exact host allowlists.
- Non-public IP denial and DNS answers pinned for connection.
- `POST`, `PUT`, `PATCH`, and `DELETE` staging; only `GET`, `HEAD`, and `OPTIONS` reads.
- Transaction-unique idempotency keys and committed-effect retry skipping.
- Explicit `commit_failed` state for partial external failures.
- Durable state, exclusive daemon locking, startup recovery, and hash-chained audit events.
- Local JSON protocol over a mode-`0600` Unix socket.

## Limitations

- HTTPS `CONNECT` is rejected; encrypted methods are not inspected.
- Proxy environment variables are cooperative, not a network sandbox.
- Local and third-party effects are not globally atomic. Reconciliation may be needed after a crash.
- Staged payloads are unencrypted at rest. Do not put secrets in URLs.
- Only bounded HTTP/1.1 requests with `Content-Length` are supported.

## Build

Requires Linux, Rust 1.88+, and GNU `cp`.

```bash
cargo build --release
./target/release/commuterd
```

In another terminal:

```bash
export COMMUTER="$PWD/target/release/commuter"
mkdir -p /tmp/commuter-demo
printf 'original\n' > /tmp/commuter-demo/result.txt
$COMMUTER begin --name demo --workspace /tmp/commuter-demo
export TX=<returned-transaction-id>
$COMMUTER run "$TX" -- sh -c "printf 'changed\n' > result.txt"
$COMMUTER verify "$TX" -- sh -c "grep -qx changed result.txt"
$COMMUTER commit "$TX"
```

Abort with `commuter abort "$TX"` before publication to discard changes.

## HTTP staging

```bash
$COMMUTER begin --name api-change --workspace /tmp/commuter-demo --allow-host api.example.com
$COMMUTER run "$TX" -- sh -c 'curl -sS -X POST http://api.example.com/jobs -d "task=build"'
# HTTP 202 means staged, not executed.
$COMMUTER verify "$TX" -- sh -c 'test -f result.txt'
$COMMUTER commit "$TX"
```

`--allow-private` enables loopback/private targets and is intended for local tests only.

## Commands

```text
commuter begin --name NAME --workspace ABSOLUTE_DIRECTORY [--allow-host HOST] [--allow-private]
commuter run TRANSACTION_ID -- COMMAND [ARG...]
commuter verify TRANSACTION_ID -- COMMAND [ARG...]
commuter commit TRANSACTION_ID
commuter abort TRANSACTION_ID
commuter status TRANSACTION_ID
commuter list
commuter ping
```

## Verification

```bash
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo audit
```

See `docs/architecture.md`, `docs/deploy.md`, `docs/future-plan.md`, and `docs/security-review.md`.

## License

MIT.
