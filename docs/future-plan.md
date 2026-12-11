# Roadmap

## 0.2 — Mandatory execution boundary

- Complete real delegated-cgroup verification for the implemented Bubblewrap backend.
- Network namespaces with all egress forced through the broker.
- Mandatory workspace locking during digest calculation and publication.
- Adversarial fuzzing and fault injection across the mandatory execution boundary.

## 0.3 — Protocol completion

- HTTPS inspection using an explicitly installed per-user CA, certificate pinning policy, and encrypted staged-secret storage.
- Bounded streaming and chunked request decoding with fuzz coverage.
- Structured API error codes and asynchronous command output events.

## 0.4 — Recovery and operations

- Deterministic crash-injection suite around every durable transition.
- External-effect reconciliation and operator-approved manual resolution.
- OpenTelemetry traces and metrics.
- Garbage collection for old workspace backups and closed transactions.

## Research track

Investigate speculative GPU/KV state separately. It is not required for the transaction protocol and should not delay the mandatory security boundary.

## Non-goals

No LLM in the kernel, no semantic evaluation by the daemon, no claim of exactly-once delivery to systems without idempotency support, and no arbitrary rollback of emails, payments, or deployed infrastructure.
