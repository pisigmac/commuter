# Positioning

**Let agents try. Do not let their mistakes commit.**

Commuter is a local Linux transaction controller for agent workflows. It separates doing work from making that work permanent: edits happen privately, HTTP mutations wait in an outbox, and verification unlocks an explicit commit.

The honest comparison is not “a better Docker.” Containers isolate execution; Commuter adds transaction intent, staged effects, and recovery state. The initial release targets trusted local automation and demonstrates the protocol that a future mandatory sandbox can enforce.

Proof points: private workspace, verification-gated commit, abort, per-transaction proxy credentials, durable outbox, idempotency keys, and tamper-evident audit history. Always pair these with the published limitations; never market 0.1 as safe for arbitrary hostile agents.
