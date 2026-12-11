# Contributor rules

Run formatting, all tests, strict Clippy, and `cargo audit` before committing. Do not weaken authentication, allowlists, IP checks, permissions, digest checks, or verification gates. DNS authorization must return the addresses used for connection. Never log tokens, authorization headers, URIs, or staged bodies. New states require recovery tests. Do not call 0.1 a sandbox.
