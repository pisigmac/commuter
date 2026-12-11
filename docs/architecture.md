# Architecture

## Components

`commuterd` owns persistent state, the audit log, transaction transitions, command execution, workspace publication, and the HTTP effect broker. `commuter` is a thin CLI that sends one versioned JSON request per connection over a Unix socket.

The broker listens on an ephemeral loopback address. Every transaction receives an independent random token used as proxy basic-auth username. The token is stored in the private state file and redacted from API responses.

## Transaction lifecycle

```text
open -> running -> open -> committing -> committed
  |                   |          |
  |                   |          +-> commit_failed (external dispatch failed)
  |                   +-> verification failed: open, verified=false
  +-> aborted
```

A successful verification sets `verified=true`. Any subsequent verification resets this flag before running. Successful verification records a deterministic digest of paths, file types, permissions, symlink targets, and file contents. Commit recomputes this digest and refuses publication after any change. This detects post-verification modification but does not isolate a concurrent same-user writer during hashing; a mandatory sandbox remains necessary for hostile workloads.

## Local publication

A transaction creates a sibling directory with `cp -a --reflink=auto`. This produces a private copy, using CoW extents on supporting filesystems without hard-linking files. Publication renames the source to a backup and the private workspace to the source. Failure of the second rename triggers source restoration.

This is atomic only in the limited sense of two same-filesystem renames with a recovery journal. It is not a lock against other processes accessing the source directory. Production deployments must quiesce other writers and run on a dedicated workspace parent.

## External effects

Mutations contain method, absolute HTTP URI, sanitized headers, bounded body, creation time, status, and idempotency key. During commit, effects transition through `dispatching` to `committed` or `failed`. Successfully recorded effects are skipped during retry.

Local publication precedes external dispatch. If dispatch fails, local changes remain published and the transaction enters `commit_failed`. This is deliberate and visible; Commuter does not pretend to roll back a third party.

## Recovery

The daemon holds an exclusive state lock. State updates use a temporary file, `sync_all`, and rename. At startup, interrupted `running` transactions return to `open`; interrupted `committing` transactions become `commit_failed`. An unpublished missing source is restored from its backup when available.

## Trust boundaries

Trusted: the daemon, its OS user, local root, persisted state, and verification commands. Untrusted only in a limited cooperative sense: agent-supplied commands and HTTP requests. Same-user processes can bypass every current userspace control. A hostile-agent deployment requires separate Unix identities, namespaces, mandatory egress routing, resource controls, and read-only broker configuration.
