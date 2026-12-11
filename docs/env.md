# Configuration

| Variable | Default | Purpose |
|---|---|---|
| `COMMUTER_HOME` | `$HOME/.commuter` | State, audit, lock, broker address, and Unix socket directory |
| `RUST_LOG` | `commuterd=info,commuter=info` | Daemon log filtering |

`begin --allow-host HOST` may be repeated. Matching is exact and case-insensitive, not wildcard-based. `--allow-private` permits loopback/private/link-local targets and is intended only for explicit local testing.

Agent commands start with a cleared environment and receive only `PATH`, `HOME` (the private workspace), `LANG`, `COMMUTER_TRANSACTION_ID`, `HTTP_PROXY`, and `http_proxy`. Existing `HTTPS_PROXY`, `ALL_PROXY`, and lowercase equivalents are removed. `NO_PROXY` is cleared. These variables are cooperative routing, not a security boundary.

No `.env` file is loaded automatically. Never store application credentials in shell history or URLs; staged headers and bodies are persisted.
