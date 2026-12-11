# Commuter

**Verification-gated transactions for autonomous agents.**

Commuter lets an agent work in a private filesystem workspace, stage HTTP mutations, run deterministic verification, and then explicitly commit or abort. Policy and commit decisions live in a local daemon outside the agent process.

> **Status: 0.1, experimental systems software.** Commuter is not yet a hostile-agent sandbox. The current command runner does not isolate system calls, devices, resources, or raw network access. Use it only with commands you would otherwise trust to run as your OS user.

## What works

- Private per-transaction workspace copies using filesystem reflinks when supported.
- Source remains unchanged during execution and verification.
- Commits require a successful verification command and an unchanged workspace digest.
- Authenticated per-transaction HTTP proxy credentials.
- Exact host allowlists and non-public IP denial by default.
- `POST`, `PUT`, `PATCH`, and `DELETE` requests are stored, not sent.
- Approved reads (`GET`, `HEAD`, and `OPTIONS`) are proxied over explicit HTTP.
- Commit publishes the workspace and dispatches staged effects with idempotency keys.
- Failed external dispatch produces `commit_failed`; committed effects are not repeated on retry.
- Atomic state-file replacement, single-daemon locking, recovery after interrupted execution, and a SHA-256-chained audit log.
- Local JSON protocol over a mode-`0600` Unix socket; proxy tokens are redacted from status responses.

## Important limitations

- **No HTTPS interception:** `CONNECT` is rejected. Do not claim that encrypted mutations are staged.
- **No mandatory network sandbox:** proxy environment variables are cooperative. A process can open sockets directly. A network namespace plus enforced routing is required for a hostile-agent boundary.
- **No syscall/container sandbox yet:** commands inherit the daemon user's permissions. The source directory and state remain accessible to that user.
- **Not globally atomic:** local publication and third-party systems cannot participate in one atomic transaction. A crash after a remote system accepts a request but before Commuter records the response may require reconciliation. Idempotency keys reduce, but do not eliminate, duplicate side effects.
- **No transparent arbitrary-protocol support:** the broker accepts bounded HTTP/1.1 requests with `Content-Length`; chunked request bodies are rejected.
- **Single-user Linux only:** the daemon and state directory must be owned by the invoking user.

## Build and run

Requirements: Linux, Rust 1.88 or newer, and GNU `cp`.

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
# Copy the returned id.
export TX=<transaction-id>

$COMMUTER run "$TX" -- sh -c "printf 'changed\n' > result.txt"
$COMMUTER verify "$TX" -- sh -c "grep -qx changed result.txt"
$COMMUTER commit "$TX"
```

The source file now contains `changed`. If verification fails or you run `commuter abort "$TX"`, the source remains untouched.

## HTTP effect staging

Begin with an explicit host allowlist. `--allow-private` is intended for local tests only:

```bash
$COMMUTER begin \
  --name api-change \
  --workspace /tmp/commuter-demo \
  --allow-host api.example.com

$COMMUTER run "$TX" -- sh -c \
  'curl -sS -X POST http://api.example.com/jobs -d "task=build"'
# HTTP 202 means staged, not executed.

$COMMUTER verify "$TX" -- sh -c 'test -f result.txt'
$COMMUTER commit "$TX"
```

Do not place secrets in URLs. Staged headers and bodies are persisted locally so they can survive daemon restarts.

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

## Development

```bash
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo audit
```

See [pending tasks](docs/pending-tasks.md), [architecture](docs/architecture.md), [security deployment](docs/deploy.md), [limitations and roadmap](docs/future-plan.md), and [operations](docs/ops/monitoring.md).

## License

MIT. See [LICENSE](LICENSE).
