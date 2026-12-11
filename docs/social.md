# Launch material

## Short post

Agents need more than containers. Commuter gives local agent work a transaction boundary: private edits, staged HTTP mutations, tests before commit, and an explicit abort path. Rust + Linux, MIT licensed. 0.1 is experimental; the trust boundary and roadmap are public.

## Demonstration

Show two terminals. In the first, an agent changes a result and stages a POST. In the second, show the source unchanged and the upstream untouched. Fail verification and abort. Repeat with passing verification, commit, and show both changes becoming visible.

## Discussion questions

- Which external APIs support meaningful idempotency?
- Should verification produce a workspace digest that commit must match?
- What is the safest default network-namespace design for local agents?

Do not use “unhackable,” “exactly once,” “atomic across services,” or “secure sandbox” for this release.
