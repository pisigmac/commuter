//! Commuter provides verification-gated execution transactions for AI agents.
//! It deliberately keeps policy and commit decisions outside the agent process.

pub mod audit;
pub mod broker;
pub mod daemon;
pub mod error;
pub mod model;
pub mod sandbox;
pub mod store;
pub mod workspace;

pub const PROTOCOL_VERSION: u8 = 1;
pub const MAX_RPC_BYTES: usize = 1024 * 1024;
