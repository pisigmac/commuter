# Performance budget

Target on a local ext4 filesystem: ping below 10 ms at idle, transaction creation excluding data copy below 50 ms, and broker staging below 100 ms for an 8 MiB body. Workspace creation is data-size and reflink dependent and therefore has no fixed latency target.

Memory must remain bounded by request limits plus queued connections; response forwarding buffers complete upstream responses but rejects responses above 16 MiB. State rewrites are O(total transaction history), so retention and compaction are required for long-running fleets. Measure p50/p95/p99 locally before publishing stronger targets.
