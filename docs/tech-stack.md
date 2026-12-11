# Technology

Rust 2024 with a minimum declared Rust version of 1.88. Tokio provides async process, TCP, Unix-socket, and synchronization primitives. Serde provides versioned JSON persistence and wire encoding. Clap provides both CLIs. SHA-2 protects audit-chain integrity against accidental or naive modification; it is not a signature against an administrator who can rewrite the whole log.

GNU `cp --reflink=auto` supplies private filesystem copies with CoW optimization when available. Optional isolated execution uses Bubblewrap namespaces and seccomp plus delegated Linux cgroup v2 controllers; it needs no Docker daemon. No database, kernel module, or web framework is required.

The implementation forbids unsafe Rust. Dependencies are locked in `Cargo.lock`; release verification runs format, tests, Clippy, and `cargo audit`.
