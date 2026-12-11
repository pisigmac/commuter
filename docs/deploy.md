# Deployment

## Supported environment

Linux with Rust 1.88+, GNU coreutils, a filesystem supporting rename and preferably reflinks, and a dedicated per-user state directory. No Docker daemon is required for the direct-process backend.

## Installation

Build with `cargo build --release --locked`. Install both binaries under `/usr/local/bin` or run them from a user-owned directory. Run `commuterd` as the same unprivileged user that owns the workspaces. Do not run it as root.

`COMMUTER_HOME` defaults to `$HOME/.commuter`. Keep it on local storage. The daemon sets the directory to `0700`, state and audit files to `0600`, and the socket to `0600`. Back up the state and audit files together.

## Service

An example user service is in `examples/commuterd.service`. Install under `~/.config/systemd/user/`, adjust paths, run `systemctl --user daemon-reload`, and enable with `systemctl --user enable --now commuterd`.

## Production restrictions

This release is appropriate only for trusted local automation. Do not expose the broker beyond loopback, do not enable `--allow-private` against untrusted targets, and do not process hostile agent commands until namespaces and mandatory egress are implemented.

## Upgrade and rollback

Stop the daemon, back up `$COMMUTER_HOME`, replace binaries, and run `commuter ping`. The current state schema is version 1. Downgrades are unsupported after a schema change. Committed workspace backups are retained for operator recovery and should be removed only after independent validation.
