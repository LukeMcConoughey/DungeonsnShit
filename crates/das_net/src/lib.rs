//! Client-server play on top of `renet`.
//!
//! The server owns the only real [`das_sim::Simulation`]. Clients send inputs,
//! predict their own hero with the shared motor, and interpolate everything
//! else between snapshots. Single-player uses the same code over an in-memory
//! link, so there is one path to test and it is always exercised.

pub mod client;
pub mod delta;
pub mod predict;
pub mod protocol;
pub mod server;

pub use client::{ClientEvent, GameClient, LinkState};
pub use protocol::{DEFAULT_PORT, Refusal};
pub use server::GameServer;
