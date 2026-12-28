//! Things that happened, for presentation and telemetry.

use crate::{sim::PlayerId, snapshot::EntityKind};
use bevy_ecs::prelude::*;
use das_rules::{effects::DamageKind, items::Rarity};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitGrade {
    Graze,
    Solid,
    Critical,
    /// Damage over time.
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    /// "You must gather your party before venturing forth."
    GatherParty,
    BagFull,
    NotEnoughEmbers,
    TooWeakForAltar,
    NoFlasks,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SimEvent {
    Hit {
        target: u32,
        source: u32,
        pos: Vec2,
        dir: Vec2,
        amount: i32,
        grade: HitGrade,
        kind: DamageKind,
        /// Index into the content's reaction list.
        reaction: Option<u8>,
        on_hero: bool,
    },
    Evaded {
        target: u32,
        pos: Vec2,
    },
    /// Dodged at the last moment. The next blow is a certain critical.
    Perfect {
        target: u32,
        pos: Vec2,
    },
    /// An enemy's poise broke.
    Staggered {
        target: u32,
        pos: Vec2,
    },
    /// A finisher landed on a staggered enemy.
    Executed {
        source: u32,
        pos: Vec2,
        dir: Vec2,
    },
    /// An ability took effect.
    Cast {
        source: u32,
        ability: u16,
        pos: Vec2,
        dir: Vec2,
        area: f32,
    },
    Impact {
        ability: u16,
        pos: Vec2,
        blast: f32,
    },
    Died {
        id: u32,
        kind: EntityKind,
        pos: Vec2,
        dir: Vec2,
        by: DamageKind,
        elite: bool,
    },
    Woke {
        pos: Vec2,
        kind: u16,
    },
    Raised {
        pos: Vec2,
    },
    Opened {
        id: u32,
        pos: Vec2,
    },
    WallBroken {
        tile: IVec2,
    },
    Looted {
        player: PlayerId,
        rarity: Rarity,
        item: u32,
    },
    Embers {
        player: PlayerId,
        amount: u32,
    },
    Healed {
        player: PlayerId,
        amount: i32,
    },
    LevelUp {
        player: PlayerId,
        level: u32,
    },
    DeathSave {
        player: PlayerId,
        roll: u8,
        needed: u8,
        saved: bool,
    },
    Downed {
        player: PlayerId,
        by: String,
    },
    Rescued {
        player: PlayerId,
    },
    BossStage {
        stage: u8,
    },
    FloorEntered {
        depth: u32,
    },
    Notice {
        player: PlayerId,
        notice: Notice,
    },
    BoonChosen {
        player: PlayerId,
        boon: u16,
    },
    Equipped {
        player: PlayerId,
        base: u16,
        legendary: Option<u16>,
    },
}

impl SimEvent {
    /// Must arrive. The rest is decoration a newer event will soon replace.
    #[must_use]
    pub fn reliable(&self) -> bool {
        !matches!(
            self,
            Self::Hit { .. }
                | Self::Evaded { .. }
                | Self::Perfect { .. }
                | Self::Staggered { .. }
                | Self::Executed { .. }
                | Self::Cast { .. }
                | Self::Impact { .. }
                | Self::Died { .. }
                | Self::Woke { .. }
                | Self::Raised { .. }
        )
    }

    /// Set when only one player should hear about it.
    #[must_use]
    pub fn audience(&self) -> Option<PlayerId> {
        match self {
            Self::Looted { player, .. }
            | Self::Embers { player, .. }
            | Self::Healed { player, .. }
            | Self::Notice { player, .. } => Some(*player),
            _ => None,
        }
    }

    #[must_use]
    pub fn position(&self) -> Option<Vec2> {
        match self {
            Self::Hit { pos, .. }
            | Self::Evaded { pos, .. }
            | Self::Perfect { pos, .. }
            | Self::Staggered { pos, .. }
            | Self::Executed { pos, .. }
            | Self::Cast { pos, .. }
            | Self::Impact { pos, .. }
            | Self::Died { pos, .. }
            | Self::Woke { pos, .. }
            | Self::Raised { pos } => Some(*pos),
            _ => None,
        }
    }
}

#[derive(Resource, Default)]
pub struct EventLog(pub Vec<SimEvent>);
