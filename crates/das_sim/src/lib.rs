//! The authoritative game simulation.
//!
//! A [`Simulation`] owns a private ECS world and advances in fixed ticks. It
//! has no idea whether it runs inside a dedicated server, a single-player
//! client or a balance tool, and it never touches wall-clock time, files,
//! sockets or graphics. Inputs go in, snapshots and events come out.

pub mod ai;
pub mod bot;
pub mod combat;
pub mod components;
pub mod events;
pub mod heroes;
pub mod motor;
#[cfg(test)]
mod scenarios;
pub mod sim;
pub mod snapshot;
pub mod spatial;

pub use events::{Notice, SimEvent};
pub use motor::{Buttons, HeroMotor, InputFrame, MotorParams};
pub use sim::{Command, PlayerId, RunConfig, RunPhase, RunSummary, Simulation};
pub use snapshot::{EntityKind, EntitySnap, HeroSheet, HeroView, Pose, Snapshot};
