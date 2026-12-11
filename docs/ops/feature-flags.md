# Feature flags

No dynamic feature-flag service exists. Security policy is transaction-local and explicit at creation. `--allow-private` is a high-risk policy flag and must never become an implicit default.

New execution backends must be opt-in until they pass the complete security suite. No remote kill switch or configuration channel exists; stopping the local daemon stops new management requests but does not automatically terminate already running child commands. A shutdown-with-children policy is a roadmap requirement.
