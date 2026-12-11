# Empty states

`commuter list` returns `[]` when no transactions exist. A new transaction has `staged_effects: []`, `verified: false`, `last_exit_code: null`, and an empty redacted token in API output.

Empty command argument arrays and empty executable names are rejected. An empty host allowlist denies every broker target while still permitting local workspace execution. These behaviors are intentional and testable; no sample transactions or fake output are inserted.
