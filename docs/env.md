# Configuration

All execution-backend settings belong to `commuterd`; clients cannot change them per transaction.

| Variable | Default | Purpose |
|---|---|---|
| `COMMUTER_HOME` | `$HOME/.commuter` | State, audit, lock, broker address, and Unix socket directory |
| `COMMUTER_EXECUTION_BACKEND` | `direct` | `direct` (trusted-only) or `bubblewrap` |
| `COMMUTER_CGROUP_ROOT` | none | Existing absolute writable delegated cgroup v2 root; required for Bubblewrap, forbidden for direct mode |
| `COMMUTER_SANDBOX_MEMORY_BYTES` | `536870912` | Per-transaction cgroup `memory.max` |
| `COMMUTER_SANDBOX_CPU_QUOTA_USEC` | `50000` | Per-transaction CPU quota within each period |
| `COMMUTER_SANDBOX_CPU_PERIOD_USEC` | `100000` | Per-transaction CPU period |
| `COMMUTER_SANDBOX_PIDS_MAX` | `128` | Per-transaction cgroup `pids.max`; minimum 2 |
| `RUST_LOG` | `commuterd=info,commuter=info` | Daemon log filtering |

Each setting has an equivalent long daemon option; see `commuterd --help`. Limits must be positive. Bubblewrap startup also requires `cpu`, `memory`, and `pids` in the delegated root's `cgroup.subtree_control` and `/usr/bin/bwrap`.

`begin --allow-host HOST` may be repeated. Matching is exact and case-insensitive, not wildcard-based. `--allow-private` permits loopback/private/link-local targets and is intended only for explicit local testing.

Agent commands start with a cleared environment and receive only `PATH`, `HOME` (the private workspace), `LANG`, `COMMUTER_TRANSACTION_ID`, `HTTP_PROXY`, `http_proxy`, and cleared `NO_PROXY`/`no_proxy`. Existing `HTTPS_PROXY`, `ALL_PROXY`, and lowercase equivalents are removed. These variables are cooperative routing, not a security boundary; the current Bubblewrap backend does not isolate the network namespace.

No `.env` file is loaded automatically. Never store application credentials in shell history or URLs; staged headers and bodies are persisted.
