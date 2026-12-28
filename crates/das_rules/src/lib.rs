//! Pure game rules: dice, stats, items, status reactions and content definitions.
//!
//! Nothing here knows about ECS, networking or rendering. Everything is plain
//! data plus functions, so rules are cheap to test and safe to run on either
//! side of the network.

pub mod content;
pub mod dice;
pub mod effects;
pub mod items;
pub mod resolve;
pub mod rng;
pub mod stats;

pub use content::{ContentDb, ContentError};
pub use rng::Pcg32;

/// Simulation rate. Shared by server, client prediction and tools.
pub const TICK_HZ: u32 = 60;
/// Seconds per simulation tick.
pub const TICK_DT: f32 = 1.0 / TICK_HZ as f32;
