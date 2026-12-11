# Code map

- `src/model.rs`: transaction state, staged effects, and wire types.
- `src/store.rs`: exclusive daemon lock, schema validation, durable JSON state.
- `src/audit.rs`: append-only SHA-256-chained events and startup verification.
- `src/workspace.rs`: private CoW copies, publication, abort cleanup, recovery.
- `src/broker.rs`: authenticated HTTP/1.1 proxy, target authorization, staging, dispatch.
- `src/sandbox.rs`: trusted-direct and Bubblewrap execution, seccomp BPF, cgroup lifecycle, and isolation tests.
- `src/daemon.rs`: lifecycle transitions, command execution, verification, commit orchestration, Unix RPC.
- `src/bin/commuter.rs`: user CLI.
- `src/bin/commuterd.rs`: service entry point and logging.
- `tests/transaction_flow.rs`: real end-to-end local and HTTP flows.
- `tests/security_controls.rs`: audit, locking, path, and broker negative tests.
- `docs/`: architecture, API, operations, and product decisions.

State transitions belong in `daemon.rs`; durable changes must call `save` and emit an audit event. Network code must not resolve and connect through separate DNS answers.
