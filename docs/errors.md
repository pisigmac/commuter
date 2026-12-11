# Errors and recovery

- `verification is required before commit`: run a successful `verify`; a nonzero verification leaves the transaction open and unverified.
- `transaction must be open`: inspect status. Running, committed, aborted, and committing states reject new execution.
- `another commuterd holds the state lock`: do not remove the lock while a daemon runs. Check the existing process.
- `audit chain verification failed`: stop the daemon and preserve evidence. Do not delete or regenerate the log as a silent fix.
- `host ... is not allowlisted`: add the exact host at transaction creation or create a new transaction.
- `HTTPS CONNECT is disabled`: use explicit HTTP for testing or wait for the HTTPS broker. Do not bypass policy with direct networking.
- `commit_failed`: local publication may already have happened. Inspect each staged effect. Retry only when downstream idempotency behavior is understood.
- Workspace publication errors: the daemon attempts source restoration. Verify source and backup before restarting or retrying.

Error strings are operational diagnostics, not stable machine codes. CLI errors return a nonzero process exit status.
