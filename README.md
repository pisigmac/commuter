# Commuter

**Verification-gated transactions for autonomous agents.**

Commuter lets an agent work in a private filesystem workspace, stage HTTP mutations, run deterministic verification, and then explicitly commit or abort. Policy and commit decisions live in a local daemon outside the agent process.

> **Status: 0.1, experimental systems software.** Commuter is not yet a hostile-agent sandbox. The optional Bubblewrap backend now isolates filesystem visibility, identity, privileges, syscalls, and configured resources, but mandatory network isolation, workspace synchronization, and adversarial verification are still incomplete. The default direct backend is trusted-only.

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
- Optional Bubblewrap execution with user/PID/UTS/IPC namespaces, namespace UID/GID 65534, a minimal filesystem, read-only host runtime mounts, seccomp, dropped capabilities, `NoNewPrivs`, delegated cgroup v2 limits, and descendant cleanup.

## Important limitations

- **No HTTPS interception:** `CONNECT` is rejected. Do not claim that encrypted mutations are staged.
- **No mandatory network sandbox:** proxy environment variables are cooperative. Even under Bubblewrap, a process can open sockets directly and reach host network services. A network namespace plus enforced routing is required for a hostile-agent boundary.
- **Direct execution is trusted-only:** the default backend inherits the daemon user's permissions and has no namespace, syscall, resource, or descendant-isolation guarantee. Select it only for commands you would otherwise trust to run as your OS user.
- **Bubblewrap resource enforcement needs a real delegated cgroup:** unit tests exercise namespace controls with simulated cgroup files; this environment did not permit a real kernel cgroup delegation test.
- **Not globally atomic:** local publication and third-party systems cannot participate in one atomic transaction. A crash after a remote system accepts a request but before Commuter records the response may require reconciliation. Idempotency keys reduce, but do not eliminate, duplicate side effects.
- **No transparent arbitrary-protocol support:** the broker accepts bounded HTTP/1.1 requests with `Content-Length`; chunked request bodies are rejected.
- **Single-user Linux only:** the daemon and state directory must be owned by the invoking user.

## Build and run

Requirements: Linux, Rust 1.88 or newer, and GNU `cp`. The isolated backend additionally requires Bubblewrap at `/usr/bin/bwrap`, unprivileged user namespaces, and a delegated cgroup v2 hierarchy with `cpu`, `memory`, and `pids` controllers.

```bash
cargo build --release
# Trusted local commands only:
./target/release/commuterd --execution-backend direct
```

For isolated execution, follow [the cgroup and systemd setup](docs/deploy.md), then start:

```bash
./target/release/commuterd \
  --execution-backend bubblewrap \
  --cgroup-root /absolute/delegated/cgroup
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
cargo test --all-targets --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --release --locked
cargo audit
```

See [pending tasks](docs/pending-tasks.md), [architecture](docs/architecture.md), [security deployment](docs/deploy.md), [limitations and roadmap](docs/future-plan.md), and [operations](docs/ops/monitoring.md).

## License

MIT. See [LICENSE](LICENSE).
