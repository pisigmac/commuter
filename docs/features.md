# Feature contract

1. **Private workspaces:** commands operate on a transaction copy, not directly on the source.
2. **Verification gate:** only a zero-exit verification unlocks first commit.
3. **Explicit abort:** unpublished changes and staged effects are discarded.
4. **Cooperative read proxy:** allowlisted HTTP reads are forwarded.
5. **Mutation staging:** supported HTTP mutations receive a local `202` and no immediate upstream side effect.
6. **Commit dispatch:** staged effects are sent after workspace publication with stable idempotency keys.
7. **Retry visibility:** recorded successful effects are skipped; partial failures remain visible.
8. **Target controls:** exact host allowlists, non-public address denial, pinned resolved addresses for connection.
9. **Durable state:** schema-versioned JSON, atomic replacement, exclusive daemon lock.
10. **Auditability:** ordered hash-chained lifecycle and effect events.

Not included: hostile workload isolation, HTTPS, arbitrary protocols, exactly-once third-party delivery, multi-user access control, Kubernetes, or model/GPU snapshots.
