# Monitoring

Run `commuter ping` for liveness and inspect `commuter list` for `running`, `committing`, or `commit_failed` states that exceed expected duration. Daemon diagnostics use `RUST_LOG`; no external telemetry is transmitted.

Alert on audit verification failure, unexpected daemon restart, repeated dispatch failure, state-directory permission changes, and low disk space. Metrics export is not implemented; recommended future series are active transactions, outbox depth, command duration, broker denials, dispatch latency, and recovery count.

Preserve state and audit files during incident response. Logs and transaction status may contain sensitive application payloads.
