//! Procedural floors, collision and pathfinding.
//!
//! Generation uses integer arithmetic only, so client and server build the
//! same floor from the same seed on any CPU. The seed is sent, not the map.

pub mod generate;
pub mod map;
pub mod path;

pub use generate::{Floor, Placement, Room, RoomRole, generate};
pub use map::{Tile, TileMap};
pub use path::FlowField;
