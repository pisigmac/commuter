# Event model

Audit actions: `transaction_begun`, `execution_finished`, `verification_finished`, `effect_staged`, `workspace_committed`, `effect_committed`, `effect_failed`, `transaction_aborted`, and `transaction_committed`.

Events carry sequence, UTC timestamp, optional transaction UUID, action, structured detail, previous hash, and hash. They are local operational records, not a distributed event bus. Consumers should tolerate new actions and use sequence for ordering. URIs, request bodies, and proxy tokens must not be added to event detail.
