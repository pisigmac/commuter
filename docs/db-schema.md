# Persistent schema

State is a single versioned JSON document at `$COMMUTER_HOME/state.json`, serialized by `State` in `src/model.rs`. Version 1 contains a UUID-keyed transaction map.

Each transaction stores identity, name, lifecycle state, absolute source/workspace/backup paths, timestamps, verification flag, workspace-publication flag, random proxy token, host policy, private-address policy, last exit code, and staged effects.

Each staged effect stores a UUID, HTTP method and absolute URI, sanitized headers, base64 body, timestamp, lifecycle status, optional upstream status, and optional error. Bodies may be sensitive; file permissions are mandatory, encryption is not yet provided.

`audit.jsonl` is separate append-only operational evidence. There is no SQL database, query planner, migration framework, or cross-document transaction. Atomic state replacement and startup recovery provide the current consistency model.
