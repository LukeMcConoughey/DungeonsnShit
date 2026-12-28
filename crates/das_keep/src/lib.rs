//! The Keeper's game: a dungeon, its imps and minions, and the heroes who come
//! to spoil it.
//!
//! Like `das_sim` this knows nothing of screens, clocks or files. Commands go
//! in, [`Keep::step`] advances a twentieth of a second, and whoever is watching
//! reads the state and the events. The same seed and commands always play out
//! the same way, so it can be put behind a server later without changes.

pub mod auto;
pub mod def;
mod fight;
mod imps;
pub mod map;
mod minds;
mod path;
mod plans;
mod spells;
mod works;
pub mod world;

pub use def::{KeepDef, Kind, Room, Spell, Temper, Trap, What};
pub use map::{Cell, Dungeon, Ground, SIZE};
pub use plans::POSSESSION;
pub use works::{blood, ransom};
pub use world::{
    Body, Charter, Command, Doing, Event, Follower, Keep, Outcome, Plan, Sentence, Shot, Side, Unit,
};

/// Steps in a second.
pub const TICKS: u32 = 20;
pub const DT: f32 = 1.0 / TICKS as f32;
