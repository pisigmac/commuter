# Architecture

## Components

`commuterd` owns persistent state, the audit log, transaction transitions, command execution, workspace publication, and the HTTP effect broker. `commuter` is a thin CLI that sends one versioned JSON request per connection over a Unix socket.

The broker listens on an ephemeral loopback address. Every transaction receives an independent random token used as proxy basic-auth username. The token is stored in the private state file and redacted from API responses.

## Execution backends

The daemon selects one backend at startup; agent requests cannot override it.

### Direct — trusted-only

The default `direct` backend starts the requested argument array as the daemon user with a cleared, minimal environment and the private workspace as its current directory. It provides no filesystem, privilege, network, syscall, resource, or descendant isolation. Startup logs an explicit trusted-only warning. This mode exists for trusted local automation and compatibility, not as a sandbox.

### Bubblewrap — isolated execution, incomplete hostile-agent boundary

The `bubblewrap` backend fails closed if `/usr/bin/bwrap`, an absolute writable cgroup v2 delegation, or any required controller is unavailable. Transactions under `/usr`, `/lib`, `/lib64`, or `/etc` are rejected because those paths are occupied by runtime mounts.

A fixed `/bin/sh` launcher writes its PID to the transaction cgroup and then executes Bubblewrap. Agent-controlled strings are passed only as positional arguments and are never interpolated into shell source. Limits are written before the launcher joins the cgroup.

The command runs with:

- User, PID, UTS, and IPC namespaces; namespace UID and GID 65534. This is a distinct namespace identity, not a newly provisioned host account.
- A fresh root tmpfs, read-only `/usr` and available runtime libraries, a minimal `/dev`, private `/tmp` and `/proc`, and only the private transaction workspace bind-mounted writable from the host.
- Read-only dynamic-loader and DNS/NSS configuration where present. The original source, sibling backup, daemon state, broker address file, management socket, home directory, and unrelated host paths are not mounted.
- All capabilities dropped, a new session, `NoNewPrivs`, parent-death notification, and `kill_on_drop` on the immediate child.
- A native-endian seccomp BPF denylist with an architecture check. It blocks privileged module/mount/key/kernel operations, ptrace and cross-process memory interfaces, namespace escalation, BPF, perf, and io_uring. `clone` remains available for ordinary processes and threads but namespace flags are rejected; `clone3` returns `ENOSYS` so runtimes can fall back to inspected `clone`.
- Per-transaction `memory.max`, `cpu.max`, and `pids.max` values. Defaults are 512 MiB, 50,000 µs CPU per 100,000 µs period, and 128 PIDs.

Dropping or killing the immediate child kills Bubblewrap; PID namespace teardown prevents its descendants from surviving. Normal completion removes the transaction cgroup. The direct backend does not inherit this descendant guarantee.

Network namespaces are deliberately not claimed. The command shares the host network namespace and can bypass proxy variables or access host loopback services. This is the next mandatory security boundary.

## Transaction lifecycle

```text
open -> running -> open -> committing -> committed
  |                   |          |
  |                   |          +-> commit_failed (external dispatch failed)
  |                   +-> verification failed: open, verified=false
  +-> aborted
```

A successful verification sets `verified=true`. Any subsequent verification resets this flag before running. Successful verification records a deterministic digest of paths, file types, permissions, symlink targets, and file contents. Commit recomputes this digest and refuses publication after any change. This detects post-verification modification but does not isolate a concurrent same-user writer during hashing; workspace synchronization remains necessary for hostile workloads.

## Local publication

A transaction creates a sibling directory with `cp -a --reflink=auto`. This produces a private copy, using CoW extents on supporting filesystems without hard-linking files. Publication renames the source to a backup and the private workspace to the source. Failure of the second rename triggers source restoration.

This is atomic only in the limited sense of two same-filesystem renames with a recovery journal. It is not a lock against other processes accessing the source directory. Production deployments must quiesce other writers and run on a dedicated workspace parent.

## External effects

Mutations contain method, absolute HTTP URI, sanitized headers, bounded body, creation time, status, and idempotency key. During commit, effects transition through `dispatching` to `committed` or `failed`. Successfully recorded effects are skipped during retry.

Local publication precedes external dispatch. If dispatch fails, local changes remain published and the transaction enters `commit_failed`. This is deliberate and visible; Commuter does not pretend to roll back a third party.

## Recovery

The daemon holds an exclusive state lock. State updates use a temporary file, `sync_all`, and rename. At startup, interrupted `running` transactions return to `open`; interrupted `committing` transactions become `commit_failed`. An unpublished missing source is restored from its backup when available.

## Trust boundaries

Trusted: the daemon, its OS user, local root, persisted state, deployment configuration, cgroup delegation, and verification policy. Bubblewrap commands are isolated from ordinary host filesystem access and privilege escalation, but are not yet treated as fully hostile because raw network access and concurrent external writers remain outside the boundary. Direct commands are fully trusted.
