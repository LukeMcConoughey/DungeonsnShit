//! ECS components and resources private to the simulation.

use crate::{
    motor::{HeroMotor, InputFrame, MotorParams},
    sim::PlayerId,
    snapshot::EntityKind,
};
use bevy_ecs::prelude::*;
use das_rules::{
    ContentDb, Pcg32,
    effects::{DamageKind, Effect, Status},
    items::{Equipment, Item},
    stats::Stats,
};
use das_worldgen::{Floor, FlowField};
use glam::Vec2;
use std::{collections::VecDeque, sync::Arc};

/// Identity shared with clients. Never reused within a run.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetId(pub u32);

/// What clients should draw.
#[derive(Component, Debug, Clone, Copy)]
pub struct Looks(pub EntityKind);

#[derive(Component, Debug, Clone, Copy)]
pub struct Body {
    pub pos: Vec2,
    pub facing: Vec2,
    pub radius: f32,
    pub push: Vec2,
}

impl Body {
    #[must_use]
    pub fn new(pos: Vec2, radius: f32) -> Self {
        Self { pos, facing: Vec2::Y, radius, push: Vec2::ZERO }
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Team {
    Heroes,
    Monsters,
    /// Barrels and traps. Hurts, and is hurt by, everyone.
    Neutral,
}

impl Team {
    #[must_use]
    pub fn harms(self, other: Self, friendly_fire: bool) -> bool {
        self != other || self == Self::Neutral || (friendly_fire && self == Self::Heroes)
    }
}

/// How something died, kept until the end of the tick.
#[derive(Debug, Clone)]
pub struct Demise {
    pub by: Arc<Fighter>,
    pub kind: DamageKind,
    pub dir: Vec2,
    pub frozen: bool,
}

#[derive(Component, Debug, Clone)]
pub struct Life {
    pub now: i32,
    pub max: i32,
    pub demise: Option<Demise>,
}

impl Life {
    #[must_use]
    pub fn full(max: i32) -> Self {
        Self { now: max, max, demise: None }
    }

    #[must_use]
    pub fn alive(&self) -> bool {
        self.now > 0
    }

    #[must_use]
    pub fn fraction(&self) -> f32 {
        self.now.max(0) as f32 / self.max.max(1) as f32
    }

    pub fn heal(&mut self, amount: i32) {
        if self.alive() {
            self.now = (self.now + amount).min(self.max);
        }
    }
}

#[derive(Component, Debug, Clone, Default)]
pub struct Afflictions {
    pub left: [f32; Status::COUNT],
    /// Multiplies damage over time by the strength of whoever applied it.
    pub potency: [f32; Status::COUNT],
    pub culprit: Option<Arc<Fighter>>,
    /// Fractional damage carried between ticks.
    pub residue: f32,
}

impl Afflictions {
    #[must_use]
    pub fn has(&self, s: Status) -> bool {
        self.left[s as usize] > 0.0
    }

    pub fn clear(&mut self, s: Status) {
        self.left[s as usize] = 0.0;
    }

    #[must_use]
    pub fn mask(&self) -> u16 {
        Status::ALL.iter().filter(|s| self.has(**s)).fold(0, |m, s| m | s.bit())
    }

    #[must_use]
    pub fn speed(&self, db: &ContentDb) -> f32 {
        Status::ALL.iter().filter(|s| self.has(**s)).map(|s| db.status(*s).speed).fold(1.0, f32::min)
    }

    #[must_use]
    pub fn any(&self, db: &ContentDb, test: impl Fn(&das_rules::effects::StatusDef) -> bool) -> bool {
        Status::ALL.iter().any(|s| self.has(*s) && test(db.status(*s)))
    }
}

/// Offensive profile. Shared by reference with every projectile and zone the
/// owner creates, so they keep working after the owner dies.
#[derive(Debug, Clone)]
pub struct Fighter {
    pub entity: Option<Entity>,
    pub net_id: u32,
    pub player: Option<PlayerId>,
    pub team: Team,
    pub stats: Stats,
    /// Difficulty and floor scaling.
    pub might: f32,
    pub effects: Vec<Effect>,
}

/// The current profile of an entity, rebuilt when gear or level changes.
#[derive(Component, Debug, Clone)]
pub struct Fights(pub Arc<Fighter>);

#[derive(Debug, Clone, Default)]
pub struct HeroTally {
    pub kills: u32,
    pub damage: u64,
    pub best_hit: i32,
    pub items: u32,
}

#[derive(Component, Debug)]
pub struct Hero {
    pub player: PlayerId,
    pub archetype: u16,
    pub motor: HeroMotor,
    pub params: MotorParams,
    pub inputs: VecDeque<InputFrame>,
    pub budget: f32,
    pub last_seq: u32,
    pub last_buttons: u8,
    /// Ticks since an input arrived.
    pub silence: u32,
    pub connected: bool,
    pub level: u32,
    pub xp: u32,
    pub gear: Equipment,
    pub bag: Vec<Item>,
    pub boons: Vec<(u16, u32)>,
    /// Pending level-up choices, oldest first.
    pub offers: VecDeque<[u16; 3]>,
    pub embers: u32,
    pub flasks: u8,
    pub flask_progress: u8,
    pub healing: f32,
    pub regen: f32,
    pub saved_this_floor: bool,
    /// Seconds left to be rescued.
    pub downed: Option<f32>,
    pub rescue: f32,
    /// Seconds left in which the next blow is a certain critical.
    pub riposte: f32,
    pub grace: f32,
    pub tally: HeroTally,
    /// Bumped whenever the character sheet changes.
    pub sheet_version: u32,
    /// The profile must be rebuilt before it is used again.
    pub stale: bool,
}

impl Hero {
    #[must_use]
    pub fn standing(&self) -> bool {
        self.downed.is_none()
    }

    pub fn touch(&mut self) {
        self.sheet_version += 1;
        self.stale = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mood {
    Asleep,
    Hunting,
    /// Committed to `attack` until `left` runs out.
    Winding {
        attack: u8,
        left: f32,
        total: f32,
    },
    /// Raising the dead.
    Raising {
        left: f32,
    },
    Recovering {
        left: f32,
    },
    Fleeing {
        left: f32,
    },
}

#[derive(Component, Debug)]
pub struct Monster {
    pub kind: u16,
    pub mood: Mood,
    pub cooldowns: Vec<f32>,
    pub pack: u16,
    pub elite: bool,
    /// Its power: one more than an index into the elite list. 0 is none.
    pub title: u8,
    /// Seconds to the next pulse of that power.
    pub pulse: f32,
    /// Punishment taken. At the limit it staggers.
    pub poise: f32,
    /// Seconds before it can be worn down again.
    pub steady: f32,
    /// Raised or summoned: grants nothing when killed again.
    pub hollow: bool,
    pub target: Option<Entity>,
    pub aim: Vec2,
    /// Which side a swarmer tries to come round.
    pub flank: f32,
    /// Hits taken from out of reach. Enough of them provoke a sprint.
    pub harried: u8,
    pub sprint: f32,
    pub raised: u8,
    pub stage: u8,
}

/// A charge in progress. Damages each target once.
#[derive(Component, Debug)]
pub struct Charging {
    pub ability: u16,
    pub width: f32,
    pub dir: Vec2,
    pub left: f32,
    pub struck: Vec<Entity>,
}

#[derive(Component, Debug)]
pub struct Projectile {
    pub ability: u16,
    pub by: Arc<Fighter>,
    pub velocity: Vec2,
    pub left: f32,
    pub pierce: u8,
    pub blast: f32,
    pub depth: u8,
    pub struck: Vec<Entity>,
}

#[derive(Component, Debug)]
pub struct Zone {
    pub ability: u16,
    pub by: Arc<Fighter>,
    pub radius: f32,
    pub delay: f32,
    pub delay_total: f32,
    pub left: f32,
    pub every: f32,
    pub next: f32,
    pub depth: u8,
    pub flammable: bool,
}

/// Something breakable that goes off when it dies.
#[derive(Component, Debug)]
pub struct Volatile {
    pub ability: u16,
}

#[derive(Component, Debug)]
pub struct Trap {
    pub ability: u16,
    pub rearm: f32,
}

#[derive(Component, Debug)]
pub struct Corpse {
    pub kind: u16,
    pub left: f32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interactable {
    Chest { luck: u8 },
    Altar,
    Stairs,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Loot {
    Item(Item),
    Embers(u32),
    Health,
}

/// Loot belongs to one player. Nobody can take or even see another's.
#[derive(Component, Debug)]
pub struct Pickup {
    pub owner: PlayerId,
    pub loot: Loot,
    pub age: f32,
}

#[derive(Resource, Clone)]
pub struct Db(pub Arc<ContentDb>);

impl std::ops::Deref for Db {
    type Target = ContentDb;
    fn deref(&self) -> &ContentDb {
        &self.0
    }
}

#[derive(Resource)]
pub struct Dungeon {
    pub floor: Floor,
    pub broken: Vec<glam::IVec2>,
}

#[derive(Resource)]
pub struct SimRng(pub Pcg32);

#[derive(Resource, Default)]
pub struct Ids(u32);

impl Ids {
    pub fn issue(&mut self) -> NetId {
        self.0 += 1;
        NetId(self.0)
    }
}

/// One flow field per hero, refreshed when they change tile.
#[derive(Resource, Default)]
pub struct Trails(pub Vec<(Entity, FlowField)>);

/// An ability about to take effect.
#[derive(Debug, Clone)]
pub struct Cast {
    pub by: Arc<Fighter>,
    pub ability: u16,
    pub pos: Vec2,
    pub dir: Vec2,
    /// World position aimed at.
    pub aim: Vec2,
    /// 0 for a deliberate action, more for procs and reactions.
    pub depth: u8,
}

#[derive(Resource, Default)]
pub struct CastQueue(pub Vec<Cast>);

/// Casts that happen again in a moment: the delay, then the cast.
#[derive(Resource, Default)]
pub struct Echoes(pub Vec<(f32, Cast)>);

#[derive(Debug, Clone)]
pub struct Hit {
    pub by: Arc<Fighter>,
    pub target: Entity,
    pub ability: u16,
    pub dir: Vec2,
    pub depth: u8,
}

#[derive(Resource, Default)]
pub struct HitQueue(pub Vec<Hit>);

/// Healing, focus and dread owed to heroes.
#[derive(Resource, Default)]
pub struct Gains(pub Vec<Gain>);

#[derive(Debug, Clone, Copy)]
pub struct Gain {
    pub who: Entity,
    pub health: i32,
    pub focus: i32,
    pub dread: i32,
}

impl Gains {
    /// Heroes only. Nobody else has anything to gain.
    pub fn owe(&mut self, who: Option<Entity>, health: i32, focus: i32, dread: i32) {
        self.0.extend(who.map(|who| Gain { who, health, focus, dread }));
    }
}

/// Loud things wake whatever is near them.
#[derive(Resource, Default)]
pub struct Noise(pub Vec<(Vec2, f32)>);
