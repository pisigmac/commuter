# Data retention

State, staged payloads, audit history, and committed workspace backups persist until an operator removes them. No automatic deletion or encryption at rest is implemented. Treat the state directory as sensitive and include it in the user's backup and deletion policy.

Before cleanup, stop the daemon and verify all transactions are closed. Do not delete a backup for a `commit_failed` transaction. Future garbage collection must be policy driven, preserve audit evidence, and securely handle secrets where the filesystem supports it.
