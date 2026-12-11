# Local API

The management API is newline-delimited JSON over `$COMMUTER_HOME/commuterd.sock`, not HTTP. One connection carries one request and one response. Maximum request size is 1 MiB. Protocol version is currently `1`.

## Request envelope

Requests use an internally tagged `command` field. Transaction IDs are UUIDs.

```json
{"command":"begin","name":"demo","workspace":"/absolute/path","allow_hosts":["api.example.com"],"allow_private":false}
```

Commands: `begin`, `run`, `verify`, `commit`, `abort`, `status`, `list`, and `ping`. `run` and `verify` take `id` and an `args` array. Others take only their documented ID or no arguments.

## Response envelope

```json
{"ok":true,"protocol":1,"data":{},"error":null}
```

Failures have `ok:false`, `data:null`, and a human-readable `error`. Errors are intentionally not stable machine-readable codes in 0.1; use transaction `state` for subsequent decisions.

## State visibility

`status` and `list` return complete transaction metadata, staged headers and bodies, but an empty `proxy_token`. Treat responses as sensitive because staged payloads may contain application secrets.

## Compatibility

The daemon refuses unknown state-format versions. During 0.x, request fields and error strings may change. Newer clients must check `protocol` before relying on responses.
