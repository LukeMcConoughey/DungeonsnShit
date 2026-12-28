//! What clients see: compact, quantized and filtered per player.

use crate::{
    components::*,
    motor::{HeroMotor, MotorParams},
    sim::{PlayerId, Run, RunPhase},
};
use bevy_ecs::prelude::*;
use das_rules::{
    content::SLOTS,
    items::{Equipment, Item, Rarity},
    stats::Stats,
};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Entities further away than this are not sent. Saves bandwidth, and means a
/// modified client cannot reveal the far side of the dungeon.
pub const SIGHT: f32 = 24.0;
const POSITION_SCALE: f32 = 256.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityKind {
    Hero { archetype: u8, player: PlayerId },
    Monster(u16),
    Projectile(u16),
    Zone(u16),
    Barrel(u16),
    Trap(u16),
    Chest,
    Altar,
    Stairs,
    Inscription(u16),
    Corpse(u16),
    Item(Rarity),
    Embers,
    HealthOrb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Pose {
    #[default]
    Idle,
    Asleep,
    /// Winding up. For heroes the value is the ability slot plus [`SLOTS`] times the
    /// step of its combo, for monsters the index in their attack list.
    Winding(u8),
    Recovering(u8),
    Raising,
    Charging,
    Dodging,
    Downed,
    /// Zones: telegraph running, or live.
    Arming,
    Live,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntitySnap {
    pub id: u32,
    pub kind: EntityKind,
    pub at: [u16; 2],
    /// 0 to 255 for a full turn.
    pub facing: u8,
    pub health: u8,
    pub pose: Pose,
    /// Progress through the pose, 0 to 255.
    pub progress: u8,
    pub status: u16,
    pub elite: bool,
    /// The elite's power, or 0. See `Monster::title`.
    pub title: u8,
    /// How close it is to staggering, 0 to 255.
    pub strain: u8,
    /// Radius in sixteenths, for zones and projectiles.
    pub size: u8,
}

impl EntitySnap {
    #[must_use]
    pub fn pos(&self) -> Vec2 {
        Vec2::new(f32::from(self.at[0]), f32::from(self.at[1])) / POSITION_SCALE
    }

    #[must_use]
    pub fn direction(&self) -> Vec2 {
        Vec2::from_angle(f32::from(self.facing) / 256.0 * std::f32::consts::TAU)
    }

    #[must_use]
    pub fn radius(&self) -> f32 {
        f32::from(self.size) / 16.0
    }

    #[must_use]
    pub fn has(&self, s: das_rules::effects::Status) -> bool {
        self.status & s.bit() != 0
    }
}

/// Everything the owning client needs to predict and draw its own hero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeroView {
    pub id: u32,
    /// Last input the server has applied.
    pub ack: u32,
    pub motor: HeroMotor,
    pub params: MotorParams,
    pub health: i32,
    pub max_health: i32,
    pub level: u32,
    pub xp: u32,
    pub xp_next: u32,
    pub embers: u32,
    pub flasks: u8,
    pub flask_progress: u8,
    pub status: u16,
    pub downed: Option<f32>,
    pub riposte: f32,
    pub death_save_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub tick: u32,
    pub depth: u32,
    pub phase: RunPhase,
    pub me: Option<HeroView>,
    pub entities: Vec<EntitySnap>,
}

/// Gear, bag and boons. Sent reliably, only when it changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeroSheet {
    pub archetype: u16,
    pub gear: Equipment,
    pub bag: Vec<Item>,
    pub boons: Vec<(u16, u32)>,
    pub offer: Option<[u16; 3]>,
    pub offers_waiting: u8,
    pub stats: Stats,
}

fn quantize(pos: Vec2) -> [u16; 2] {
    let q = (pos * POSITION_SCALE).round().clamp(Vec2::ZERO, Vec2::splat(65535.0));
    [q.x as u16, q.y as u16]
}

fn quantize_facing(dir: Vec2) -> u8 {
    (dir.to_angle() / std::f32::consts::TAU * 256.0).round().rem_euclid(256.0) as u8
}

fn ratio(value: f32, total: f32) -> u8 {
    (value / total.max(1e-3) * 255.0).clamp(0.0, 255.0) as u8
}

pub fn capture(world: &mut World, player: PlayerId) -> Snapshot {
    let (tick, depth, phase) = {
        let run = world.resource::<Run>();
        (run.tick, run.depth, run.phase)
    };
    let db = world.resource::<Db>().clone();
    let mut me = None;
    let mut eye = None;
    let mut heroes = world.query::<(&NetId, &Hero, &Life, &Afflictions)>();
    for (id, h, life, ails) in heroes.iter(world) {
        if h.player == player {
            eye = Some(h.motor.pos);
            me = Some(HeroView {
                id: id.0,
                ack: h.last_seq,
                motor: h.motor.clone(),
                params: h.params.clone(),
                health: life.now.max(0),
                max_health: life.max,
                level: h.level,
                xp: h.xp,
                xp_next: crate::heroes::xp_to_next(&db, h.level),
                embers: h.embers,
                flasks: h.flasks,
                flask_progress: h.flask_progress,
                status: ails.mask(),
                downed: h.downed,
                riposte: h.riposte,
                death_save_ready: db.tuning.modules.death_saves && !h.saved_this_floor,
            });
        }
    }
    let mut entities = Vec::new();
    let Some(eye) = eye else { return Snapshot { tick, depth, phase, me, entities } };

    let mut all = world.query::<(
        &NetId,
        &Looks,
        &Body,
        Option<&Life>,
        Option<&Afflictions>,
        Option<&Hero>,
        Option<&Monster>,
        Option<&Zone>,
        Option<&Pickup>,
        Has<Charging>,
    )>();
    for (id, looks, body, life, ails, hero, monster, zone, pickup, charging) in all.iter(world) {
        if pickup.is_some_and(|p| p.owner != player) || hero.is_some_and(|h| !h.connected) {
            continue;
        }
        // Party members are always sent, so the compass can point at them.
        if hero.is_none() && body.pos.distance_squared(eye) > SIGHT * SIGHT {
            continue;
        }
        let (pose, progress) = if let Some(h) = hero {
            hero_pose(h, &db)
        } else if charging {
            (Pose::Charging, 0)
        } else if let Some(m) = monster {
            match m.mood {
                Mood::Asleep => (Pose::Asleep, 0),
                Mood::Winding { attack, left, total } => (Pose::Winding(attack), ratio(total - left, total)),
                Mood::Recovering { .. } => (Pose::Recovering(0), 0),
                Mood::Raising { .. } => (Pose::Raising, 0),
                Mood::Hunting | Mood::Fleeing { .. } => (Pose::Idle, 0),
            }
        } else if let Some(z) = zone {
            if z.delay > 0.0 {
                (Pose::Arming, ratio(z.delay_total - z.delay, z.delay_total))
            } else {
                (Pose::Live, 255)
            }
        } else {
            (Pose::Idle, 0)
        };
        entities.push(EntitySnap {
            id: id.0,
            kind: looks.0,
            at: quantize(body.pos),
            facing: quantize_facing(body.facing),
            health: life.map_or(255, |l| if l.alive() { ratio(l.fraction(), 1.0).max(1) } else { 0 }),
            pose,
            progress,
            status: ails.map_or(0, Afflictions::mask),
            elite: monster.is_some_and(|m| m.elite),
            title: monster.map_or(0, |m| m.title),
            strain: monster.map_or(0, |m| ratio(m.poise, crate::combat::poise_limit(&db, m))),
            size: (zone.map_or(body.radius, |z| z.radius) * 16.0).min(255.0) as u8,
        });
    }
    entities.sort_unstable_by_key(|e| e.id);
    Snapshot { tick, depth, phase, me, entities }
}

fn hero_pose(h: &Hero, db: &das_rules::ContentDb) -> (Pose, u8) {
    motor_pose(&h.motor, h.standing(), db)
}

/// Shared with the client, which poses its own hero from predicted state.
#[must_use]
pub fn motor_pose(m: &HeroMotor, standing: bool, db: &das_rules::ContentDb) -> (Pose, u8) {
    if !standing {
        return (Pose::Downed, 0);
    }
    if m.dodge_left > 0.0 {
        return (Pose::Dodging, 0);
    }
    if m.dash.is_some() {
        return (Pose::Charging, 0);
    }
    match m.action {
        Some(a) => {
            let def = db.ability(a.ability);
            let which = a.slot + SLOTS as u8 * a.step;
            if a.fired {
                (Pose::Recovering(which), ratio(a.elapsed - def.windup, def.recover))
            } else {
                (Pose::Winding(which), ratio(a.elapsed, def.windup))
            }
        }
        None => (Pose::Idle, 0),
    }
}
