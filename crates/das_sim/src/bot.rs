//! A scripted player.
//!
//! Bots only see what a real client sees: a snapshot, their sheet and the
//! floor plan. They drive the balance simulator, soak tests and the client's
//! attract mode, so a change that breaks the game for people breaks it for
//! them first.

use crate::{
    ai::threat_radius,
    motor::{Buttons, DREAD_MAX, InputFrame},
    sim::{Command, RunPhase},
    snapshot::{EntityKind, EntitySnap, HeroSheet, HeroView, Pose, Snapshot},
};
use das_rules::{
    ContentDb, Pcg32,
    content::{RITE, SLOTS},
    effects::Shape,
    items::Rarity,
};
use das_worldgen::{Floor, FlowField, RoomRole, map::tile_of};
use glam::{IVec2, Vec2};

/// How good the imagined player is.
#[derive(Debug, Clone, Copy)]
pub struct BotSkill {
    /// Chance per threat to react to it at all.
    pub awareness: f32,
    /// Share of a windup that passes before reacting.
    pub reaction: f32,
    /// Visits every room rather than heading for the stairs.
    pub thorough: bool,
}

impl BotSkill {
    pub const NOVICE: Self = Self { awareness: 0.3, reaction: 0.75, thorough: true };
    pub const AVERAGE: Self = Self { awareness: 0.6, reaction: 0.55, thorough: true };
    pub const EXPERT: Self = Self { awareness: 0.9, reaction: 0.35, thorough: true };
}

pub struct Bot {
    skill: BotSkill,
    rng: Pcg32,
    seq: u32,
    field: FlowField,
    visited: Vec<bool>,
    depth: u32,
    goal: Option<IVec2>,
    /// Threats already judged, so each gets one reaction roll.
    judged: Vec<(u32, bool)>,
    stuck: u32,
    last_pos: Vec2,
    wander: Vec2,
    /// Where the last enemy was seen, and for how long to keep looking.
    trail: Option<(Vec2, u32)>,
}

impl Bot {
    #[must_use]
    pub fn new(skill: BotSkill, seed: u64) -> Self {
        Self {
            skill,
            rng: Pcg32::new(seed, 0xB07),
            seq: 0,
            field: FlowField::default(),
            visited: Vec::new(),
            depth: 0,
            goal: None,
            judged: Vec::new(),
            stuck: 0,
            last_pos: Vec2::ZERO,
            wander: Vec2::ZERO,
            trail: None,
        }
    }

    /// Next input. Sequence numbers are the bot's own unless overwritten.
    pub fn think(&mut self, db: &ContentDb, floor: &Floor, snap: &Snapshot) -> InputFrame {
        self.seq += 1;
        let Some(me) = &snap.me else { return InputFrame { seq: self.seq, ..Default::default() } };
        if self.depth != floor.depth || self.visited.len() != floor.rooms.len() {
            self.depth = floor.depth;
            self.visited = floor.rooms.iter().map(|r| r.role == RoomRole::Secret).collect();
            self.goal = None;
            self.judged.clear();
        }
        let pos = me.motor.pos;
        if let Some(r) = floor.room_at(pos) {
            self.visited[r] = true;
        }
        let mut buttons = 0;
        // Taps, not holds: the server looks for fresh presses.
        let tap = self.seq.is_multiple_of(12);
        if me.health * 100 < me.max_health * 50 && me.flasks > 0 && tap {
            buttons |= Buttons::FLASK;
        }

        let foe = snap
            .entities
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::Monster(_)))
            .filter(|e| e.pos().distance(pos) < 13.0 && floor.map.sees(pos, e.pos()))
            .min_by(|a, b| a.pos().distance_squared(pos).total_cmp(&b.pos().distance_squared(pos)));

        let mut movement;
        let mut aim = me.motor.facing * 3.0;
        if let Some(foe) = foe {
            (movement, aim) = self.fight(db, floor, snap, me, foe, &mut buttons);
            self.trail = Some((foe.pos(), 150));
        } else if self.trail.take_if(|(last, left)| last.distance(pos) < 1.0 || *left == 0).is_some() {
            // The trail is cold. Back to exploring next tick.
            movement = Vec2::ZERO;
        } else if let Some((last, left)) = &mut self.trail {
            *left -= 1;
            let last = *last;
            movement = self.towards(floor, pos, last);
        } else {
            movement = self.travel(floor, snap, pos, tap, &mut buttons);
        }
        if let Some(escape) = self.escape(db, floor, snap, pos) {
            movement = escape;
            if me.motor.dodge_cooldown <= 0.0 {
                buttons |= Buttons::DODGE;
            }
        }

        // Shake loose from anything the plan did not foresee.
        if self.seq.is_multiple_of(60) {
            self.stuck = if foe.is_none() && pos.distance(self.last_pos) < 0.6 { self.stuck + 1 } else { 0 };
            self.last_pos = pos;
            if self.stuck > 1 {
                self.goal = None;
                self.wander = Vec2::from_angle(self.rng.range_f32(0.0, std::f32::consts::TAU));
            } else {
                self.wander = Vec2::ZERO;
            }
        }
        if self.wander != Vec2::ZERO {
            movement = self.wander;
        }
        InputFrame::new(self.seq, movement, aim, buttons)
    }

    fn fight(
        &mut self,
        db: &ContentDb,
        floor: &Floor,
        snap: &Snapshot,
        me: &HeroView,
        foe: &EntitySnap,
        buttons: &mut u8,
    ) -> (Vec2, Vec2) {
        let pos = me.motor.pos;
        let to = foe.pos() - pos;
        let gap = to.length();
        let primary = db.ability(me.params.abilities[0]);
        let melee = matches!(primary.shape, Shape::Arc { .. });
        let reach = threat_radius(primary.shape);
        let near = |r: f32, at: Vec2| {
            snap.entities
                .iter()
                .filter(|e| matches!(e.kind, EntityKind::Monster(_)) && e.pos().distance(at) < r)
                .count()
        };
        for slot in (1..SLOTS).rev() {
            let a = db.ability(me.params.abilities[slot]);
            if me.motor.cooldowns[slot] > 0.0 || me.motor.focus < a.cost as f32 {
                continue;
            }
            if slot == RITE {
                // Saved for a crowd or somebody important.
                let (reach, crowd) = match a.shape {
                    Shape::Zone { range, radius, .. } => (range, near(radius, foe.pos())),
                    s => {
                        let r = threat_radius(s).clamp(4.0, 6.5);
                        (r, near(r, pos))
                    }
                };
                if me.motor.dread >= DREAD_MAX && gap < reach && (crowd >= 3 || foe.elite) {
                    *buttons |= Buttons::RITE;
                    break;
                }
                continue;
            }
            let worth = match a.shape {
                Shape::Nova { radius } => near(radius * 0.85, pos) >= 2,
                Shape::Zone { range, radius, .. } => {
                    gap < range && (near(radius, foe.pos()) >= 2 || foe.elite || foe.health > 150)
                }
                Shape::Dash { distance, .. } => gap < distance && (melee || gap < 2.5),
                Shape::Arc { range, .. } => gap < range,
                Shape::Projectile { range, .. } => gap < range * 0.8,
                Shape::Fissure { .. } => gap < threat_radius(a.shape) * 0.8,
            };
            if worth {
                *buttons |= Buttons::SLOTS[slot];
                break;
            }
        }
        if gap < if melee { reach + 0.3 } else { reach * 0.85 } {
            *buttons |= Buttons::PRIMARY;
        }
        let dir = to.normalize_or(Vec2::X);
        let movement = if melee {
            if gap > reach * 0.7 { self.towards(floor, pos, foe.pos()) } else { Vec2::ZERO }
        } else if gap < 4.0 {
            // Give ground sideways as well as back.
            let side = if (self.seq / 90).is_multiple_of(2) { 1.0 } else { -1.0 };
            [-dir + dir.perp() * 0.6 * side, dir.perp() * side, -dir.perp() * side]
                .into_iter()
                .find(|d| !floor.map.blocked(pos + d.normalize_or_zero() * 1.2, 0.4))
                .unwrap_or(-dir)
        } else if gap > 8.0 {
            self.towards(floor, pos, foe.pos())
        } else {
            dir.perp() * if (self.seq / 70).is_multiple_of(2) { 0.6 } else { -0.6 }
        };
        (movement, to)
    }

    fn escape(&mut self, db: &ContentDb, floor: &Floor, snap: &Snapshot, pos: Vec2) -> Option<Vec2> {
        let mut flee = Vec2::ZERO;
        for e in &snap.entities {
            let away = (pos - e.pos()).normalize_or(Vec2::X);
            let gap = e.pos().distance(pos);
            let danger = match (e.kind, e.pose) {
                (EntityKind::Monster(kind), Pose::Winding(attack)) => {
                    let def = &db.monsters[kind as usize];
                    let Some(a) = def.attacks.get(attack as usize) else { continue };
                    let shape = db.ability(a.ability.id).shape;
                    let facing_me = e.direction().dot(-away) < -0.3 || matches!(shape, Shape::Nova { .. });
                    let ranged = matches!(
                        shape,
                        Shape::Projectile { .. } | Shape::Zone { .. } | Shape::Fissure { .. }
                    );
                    (!ranged
                        && facing_me
                        && gap < threat_radius(shape) + 0.6
                        && f32::from(e.progress) > self.skill.reaction * 255.0)
                        .then_some(away + away.perp() * 0.5)
                }
                (EntityKind::Projectile(a), _) if gap < 3.2 => {
                    (db.hostile(a) && e.direction().dot(away) > 0.85).then_some(e.direction().perp())
                }
                (EntityKind::Zone(a), _) => (db.hostile(a) && gap < e.radius() + 0.4).then_some(away),
                _ => None,
            };
            let Some(dir) = danger else { continue };
            let reacts = match self.judged.iter().find(|(id, _)| *id == e.id) {
                Some((_, r)) => *r,
                None => {
                    let r = self.rng.chance(self.skill.awareness);
                    self.judged.push((e.id, r));
                    r
                }
            };
            if reacts {
                flee += dir;
            }
        }
        // Forget now and then, so a monster's next swing is judged afresh.
        if self.seq.is_multiple_of(75) {
            self.judged.clear();
        }
        if flee == Vec2::ZERO {
            return None;
        }
        let dir = flee.normalize_or(Vec2::X);
        [0.0f32, 0.8, -0.8, 1.6, -1.6]
            .iter()
            .map(|a| Vec2::from_angle(*a).rotate(dir))
            .find(|d| !floor.map.blocked(pos + *d * 1.5, 0.4))
    }

    fn travel(&mut self, floor: &Floor, snap: &Snapshot, pos: Vec2, tap: bool, buttons: &mut u8) -> Vec2 {
        let me = snap.me.as_ref();
        let healthy = me.is_none_or(|m| m.health * 100 > m.max_health * 70);
        // Catch your breath between fights.
        let want = snap
            .entities
            .iter()
            .filter(|e| match e.kind {
                EntityKind::Item(_) | EntityKind::Embers | EntityKind::Chest => true,
                EntityKind::HealthOrb => !healthy,
                EntityKind::Altar => healthy,
                _ => false,
            })
            .filter(|e| floor.map.sees(pos, e.pos()))
            .min_by(|a, b| a.pos().distance_squared(pos).total_cmp(&b.pos().distance_squared(pos)));
        if let Some(w) = want
            && self.stuck < 2
        {
            let gap = w.pos().distance(pos);
            if gap < 1.5 && matches!(w.kind, EntityKind::Chest | EntityKind::Altar) && tap {
                *buttons |= Buttons::INTERACT;
            }
            return if gap > 0.3 { self.towards(floor, pos, w.pos()) } else { Vec2::ZERO };
        }
        let next = floor
            .rooms
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                !self.visited[*i] && self.skill.thorough && !matches!(r.role, RoomRole::Exit | RoomRole::Boss)
            })
            .min_by_key(|(_, r)| (r.centre() - tile_of(pos)).length_squared())
            .map_or(tile_of(floor.exit), |(_, r)| r.centre());
        if self.goal.is_none() || self.goal.is_some_and(|g| (g - tile_of(pos)).length_squared() < 4) {
            self.goal = Some(next);
        }
        let goal = self.goal.unwrap_or(next);
        if floor.exit.distance(pos) < 1.6 && next == tile_of(floor.exit) && tap {
            *buttons |= Buttons::INTERACT;
        }
        self.towards(floor, pos, das_worldgen::map::centre_of(goal))
    }

    fn towards(&mut self, floor: &Floor, pos: Vec2, target: Vec2) -> Vec2 {
        let straight = (target - pos).normalize_or_zero();
        let side = straight.perp() * 0.4;
        if pos.distance(target) < 10.0
            && floor.map.sees(pos + side, target)
            && floor.map.sees(pos - side, target)
        {
            return straight;
        }
        let goal = tile_of(target);
        // Recomputed once a second in case a wall came down.
        if self.field.goal() != Some(goal) || self.seq.is_multiple_of(60) {
            self.field.compute(&floor.map, goal, u16::MAX - 1);
        }
        self.field.direction(&floor.map, pos).unwrap_or(straight)
    }

    /// Menu decisions: equip upgrades, take a boon, salvage the rest.
    pub fn manage(&mut self, db: &ContentDb, snap: &Snapshot, sheet: &HeroSheet) -> Option<Command> {
        if snap.phase != RunPhase::Delving {
            return None;
        }
        if sheet.offer.is_some() {
            return Some(Command::ChooseBoon(self.rng.below(3) as u8));
        }
        for item in &sheet.bag {
            let worn = sheet.gear.get(item.slot(db)).map_or(-1, |w| w.score(db));
            if item.score(db) > worn {
                return Some(Command::Equip(item.uid));
            }
        }
        (sheet.bag.len() > 6).then_some(Command::SalvageUpTo(Rarity::Legendary))
    }
}
