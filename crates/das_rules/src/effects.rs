//! Building blocks shared by abilities, items, boons, sets and hazards.
//!
//! Every source of power in the game is a list of [`Effect`]s. That keeps
//! build diversity in content files: a new legendary, boon or set bonus is a
//! new combination of the same small vocabulary.

use crate::{dice::Dice, stats::Stat};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageKind {
    Physical,
    Fire,
    Cold,
    Storm,
    Venom,
}

impl DamageKind {
    #[must_use]
    pub fn power_stat(self) -> Stat {
        match self {
            Self::Physical => Stat::PhysicalPower,
            Self::Fire => Stat::FirePower,
            Self::Cold => Stat::ColdPower,
            Self::Storm => Stat::StormPower,
            Self::Venom => Stat::VenomPower,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Status {
    Burning,
    Chilled,
    Frozen,
    Soaked,
    Oiled,
    Shocked,
    Bleeding,
    Poisoned,
    Stunned,
    /// Poise broken: helpless, and open to an execution.
    Staggered,
}

impl Status {
    pub const COUNT: usize = 10;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Burning,
        Self::Chilled,
        Self::Frozen,
        Self::Soaked,
        Self::Oiled,
        Self::Shocked,
        Self::Bleeding,
        Self::Poisoned,
        Self::Stunned,
        Self::Staggered,
    ];

    #[must_use]
    pub fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// Reference to an ability by name, resolved to an index when content loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbilityRef {
    pub name: String,
    pub id: u16,
}

impl<'de> Deserialize<'de> for AbilityRef {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self { name: String::deserialize(d)?, id: u16::MAX })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Trigger {
    Hit,
    Crit,
    Kill,
    Dodge,
    Hurt,
    /// A dodge that slipped a blow at the last moment.
    Perfect,
    /// A finisher landed on a staggered enemy.
    Execute,
    /// Every few seconds while a monster fights.
    Pulse,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum ProcAction {
    /// Fires an ability for free, centred on the hero or on the target.
    CastOnSelf(AbilityRef),
    CastOnTarget(AbilityRef),
    Heal(i32),
    Focus(i32),
    Dread(i32),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Effect {
    Stat(Stat, i32),
    Proc {
        on: Trigger,
        chance: f32,
        action: ProcAction,
    },
    /// Adds projectiles to every projectile ability.
    ExtraProjectiles(u8),
    /// Projectiles pass through this many more targets.
    Pierce(u8),
    /// Widens arcs, novas, zones and explosions by a percentage.
    Area(i32),
    /// Turns all physical ability damage into another kind.
    Convert(DamageKind),
    /// More damage, as a percentage, against targets with a status.
    Versus(Status, i32),
    /// Replaces one of the hero's four abilities with another.
    Swap(AbilityRef, AbilityRef),
    /// Chance for abilities to strike a second time a moment later.
    Echo(f32),
    /// Staggers enemies faster, as a percentage.
    Force(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub enum Shape {
    /// Melee sweep in front of the caster.
    Arc { range: f32, degrees: f32 },
    Projectile {
        speed: f32,
        radius: f32,
        range: f32,
        #[serde(default = "one")]
        count: u8,
        #[serde(default)]
        spread: f32,
        #[serde(default)]
        pierce: u8,
        /// Explodes for full damage in this radius on impact when above zero.
        #[serde(default)]
        blast: f32,
    },
    /// Burst centred on the caster (or proc target).
    Nova { radius: f32 },
    /// Charge forward, striking everything on the way.
    Dash { distance: f32, width: f32 },
    /// Area at the aim point. Shows a telegraph for `delay`, then hits every
    /// `every` seconds for `duration`. A zero duration hits once.
    Zone {
        range: f32,
        radius: f32,
        delay: f32,
        #[serde(default)]
        duration: f32,
        #[serde(default = "half")]
        every: f32,
    },
    /// Eruptions marching away from the caster, one after another, along one
    /// or more lines spread over `fan` degrees.
    Fissure {
        count: u8,
        step: f32,
        radius: f32,
        delay: f32,
        /// Seconds between one eruption and the next along a line.
        gap: f32,
        #[serde(default = "one")]
        lanes: u8,
        #[serde(default = "circle")]
        fan: f32,
        /// How long each spot stays dangerous. Zero hits once.
        #[serde(default)]
        duration: f32,
    },
}

fn one() -> u8 {
    1
}
fn circle() -> f32 {
    360.0
}
fn half() -> f32 {
    0.5
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Inflict {
    pub status: Status,
    #[serde(default = "always")]
    pub chance: f32,
}

fn always() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Damage {
    pub dice: Dice,
    pub kind: DamageKind,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AbilityDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub cooldown: f32,
    /// Seconds before the ability lands. This is the telegraph for monsters.
    #[serde(default)]
    pub windup: f32,
    /// Seconds of follow-through after it lands.
    #[serde(default)]
    pub recover: f32,
    /// Focus spent (positive) or gained on hit (negative).
    #[serde(default)]
    pub cost: i32,
    /// Movement speed while acting, 0 to 1.
    #[serde(default)]
    pub mobility: f32,
    pub shape: Shape,
    #[serde(default)]
    pub damage: Option<Damage>,
    #[serde(default)]
    pub inflicts: Vec<Inflict>,
    #[serde(default)]
    pub knockback: f32,
    /// How hard it is on an enemy's poise.
    #[serde(default = "nudge")]
    pub force: f32,
    /// What pressing the same button again soon after does instead.
    #[serde(default)]
    pub chain: Option<AbilityRef>,
    /// Executes staggered enemies.
    #[serde(default)]
    pub finisher: bool,
}

fn nudge() -> f32 {
    10.0
}

/// What happens when a target with `status` is hit by `hit_by`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Reaction {
    pub name: String,
    pub status: Status,
    pub hit_by: DamageKind,
    #[serde(default = "yes")]
    pub consumes: bool,
    pub outcome: Outcome,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Outcome {
    /// Multiplies the triggering hit.
    Amplify(f32),
    /// Replaces the status with another.
    Become(Status),
    /// Sets off an ability at the target, credited to the attacker.
    Cast(AbilityRef),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatusDef {
    pub status: Status,
    pub duration: f32,
    /// Damage per second.
    #[serde(default)]
    pub dps: f32,
    #[serde(default = "always")]
    pub speed: f32,
    /// Cannot move or act.
    #[serde(default)]
    pub disables: bool,
    /// Attackers roll with advantage.
    #[serde(default)]
    pub exposes: bool,
    /// The sufferer attacks with disadvantage.
    #[serde(default)]
    pub hinders: bool,
}
