# Deployment

## Supported environment

Linux with Rust 1.88+, GNU coreutils, a filesystem supporting rename and preferably reflinks, and a dedicated per-user state directory. No Docker daemon is required.

The direct backend is supported only for trusted local commands. The Bubblewrap backend additionally requires:

- Bubblewrap at `/usr/bin/bwrap` (0.8.0 was used for the execution tests).
- Unprivileged user namespaces permitted by the kernel and distribution policy.
- A unified cgroup v2 hierarchy with `cpu`, `memory`, and `pids` available.
- A writable cgroup subtree delegated to the daemon user, with those controllers enabled in its `cgroup.subtree_control`.

Do not run `commuterd` as root. Do not point `--cgroup-root` at `/sys/fs/cgroup` or another systemd-owned subtree that was not explicitly delegated.

## Installation

Build with `cargo build --release --locked`. Install both binaries under `/usr/local/bin` or run them from a user-owned directory. Run `commuterd` as the same unprivileged user that owns the workspaces.

`COMMUTER_HOME` defaults to `$HOME/.commuter`. Keep it on local storage. The daemon sets the directory to `0700`, state and audit files to `0600`, and the socket to `0600`. Back up the state and audit files together.

## Backend selection

Trusted-only direct execution is explicit:

```bash
commuterd --execution-backend direct
```

Isolated execution fails startup if the required cgroup delegation is absent:

```bash
commuterd \
  --execution-backend bubblewrap \
  --cgroup-root /sys/fs/cgroup/system.slice/commuterd.service \
  --memory-bytes 536870912 \
  --cpu-quota-usec 50000 \
  --cpu-period-usec 100000 \
  --pids-max 128
```

`--cgroup-root` is required for Bubblewrap and rejected for direct mode. Execution policy is daemon-only; clients cannot select a weaker backend per transaction.

## systemd service with cgroup delegation

`examples/commuterd.service` is a system-service example for systemd 254 or newer. It uses `Delegate=cpu memory pids` and `DelegateSubgroup=daemon`. The subgroup is essential under cgroup v2: the delegated root cannot both contain the daemon process directly and enable domain controllers for transaction child cgroups. `ExecStartPre` enables the delegated controllers before daemon startup.

Before installation, create a dedicated unprivileged `commuter` account and a workspace parent such as `/srv/commuter/workspaces` owned by that account. Adjust `User=`, `Group=`, binary paths, state paths, and `ReadWritePaths=` for the host. Then:

```bash
sudo install -m 0644 examples/commuterd.service /etc/systemd/system/commuterd.service
sudo systemctl daemon-reload
sudo systemctl enable --now commuterd
systemctl status commuterd
```

The example deliberately sets `NoNewPrivileges=true`; it therefore relies on unprivileged user namespaces rather than a setuid Bubblewrap binary. If the distribution disables unprivileged user namespaces, enable them through its supported administrative policy or do not use this backend. Do not run the daemon as root to work around that restriction.

For older systemd versions, create an equivalent delegated subtree and move the daemon into a child cgroup before enabling `+cpu +memory +pids` in the delegated root. Verify the resulting configuration rather than assuming `Delegate=` alone enabled the controllers.

## Preflight checks

Replace the example path with the actual delegated root:

```bash
test -x /usr/bin/bwrap
test -d /sys/fs/cgroup/system.slice/commuterd.service
cat /sys/fs/cgroup/system.slice/commuterd.service/cgroup.subtree_control
# Must include: cpu memory pids
cat /sys/fs/cgroup/system.slice/commuterd.service/daemon/cgroup.procs
# Must contain the daemon PID, keeping the delegated root free of inner-node processes.
commuter ping
```

A successful startup and `ping` do not prove that limits work. Run a real kernel test with a disposable transaction before relying on the backend:

1. Confirm the transaction process appears in the expected `commuter-UUID/cgroup.procs` while running.
2. Confirm `memory.max`, `cpu.max`, and `pids.max` contain the configured values.
3. Exceed the PID limit and verify process creation fails.
4. Exceed memory with a bounded disposable workload and verify the cgroup OOM event is recorded without affecting the daemon.
5. Exceed CPU with parallel workers and inspect `cpu.stat` for throttling.
6. Cancel a command with a background descendant and verify neither the descendant nor transaction cgroup remains.

These real-resource checks were not possible in the build environment used for this change; the automated tests simulate cgroup files while exercising actual Bubblewrap namespace and seccomp behavior.

## Production restrictions

Do not expose the broker beyond loopback, do not enable `--allow-private` against untrusted targets, and do not process hostile agent commands yet. Bubblewrap does not currently create a network namespace: raw sockets and host loopback remain reachable. External same-user writers must also be quiesced during verification and publication.

Stopping the daemon kills Bubblewrap through parent-death notification; cancellation drops the immediate child with `kill_on_drop`, and PID namespace teardown removes descendants. Direct mode has no equivalent isolation guarantee.

## Upgrade and rollback

Stop the daemon, back up `$COMMUTER_HOME`, replace binaries, and run `commuter ping`. The current state schema is version 1. Downgrades are unsupported after a schema change. Committed workspace backups are retained for operator recovery and should be removed only after independent validation.
