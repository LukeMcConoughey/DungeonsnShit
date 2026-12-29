//! What heroes come for, how Lords fight, and what it is like to be a minion.

use crate::{
    DT,
    def::{Kind, Manner, Quirk, Room, Trap},
    map::{Ground, middle, square, tile},
    world::{
        Blaze, Doing, Event, Field, Goal, Keep, Mark, Missile, Outcome, Plan, Side, Standard, Unit, vigour,
    },
};
use glam::{IVec2, Vec2};

/// Gold in one hero's sack.
const SACK: u32 = 240;
/// Seconds to set fire to a tile of library.
const KINDLING: f32 = 3.2;
/// Seconds between the favours of a Lord who changed sides.
const SERVICE: f32 = 16.0;

/// Seconds a hero runs after somebody without landing a blow.
const PATIENCE: f32 = 8.0;

/// Mana for each second in somebody else's skin.
pub const POSSESSION: f32 = 3.0;

impl Keep {
    pub(crate) fn hero(&mut self, i: usize) {
        let u = &self.units[i];
        if u.plan == Plan::Flee {
            self.flee(i);
            return;
        }
        if u.think <= 0.0 && !matches!(u.goal, Goal::Fight(Mark::Unit(_)) | Goal::Loot(_) | Goal::Burn(_)) {
            let sight = match u.plan {
                Plan::Hunt => 6.5,
                // Not here for a fight.
                Plan::Loot => 1.6,
                _ => 4.5,
            };
            let prey = self.prey(i, sight);
            let errand = if prey.is_none() { self.errand(i) } else { None };
            self.units[i].goal = match (prey, errand) {
                (Some(p), _) => Goal::Fight(Mark::Unit(p)),
                (None, Some(g)) => g,
                _ => Goal::Fight(Mark::Heart),
            };
            if prey.is_some() {
                self.units[i].way.clear();
            }
        }
        // Nobody runs after an imp for ever.
        let after = matches!(self.units[i].goal, Goal::Fight(Mark::Unit(_)));
        let u = &mut self.units[i];
        if u.chase < 0.0 {
            u.chase = (u.chase + DT).min(0.0);
        } else if after && !matches!(u.doing, Doing::Swing { .. }) {
            u.chase += DT;
            if u.chase > PATIENCE {
                u.chase = -PATIENCE;
                u.goal = Goal::Fight(Mark::Heart);
                u.way.clear();
            }
        } else {
            u.chase = 0.0;
        }
        match self.units[i].goal {
            Goal::Loot(t) => self.loot(i, t),
            Goal::Burn(t) => self.burn(i, t),
            Goal::Fight(at) => {
                if !self.engage(i, at) {
                    self.idle(i);
                    self.units[i].think = 0.6;
                } else if at == Mark::Heart {
                    // The way to the heart changes slowly. Think about it less.
                    let u = &mut self.units[i];
                    if u.think > 0.0 && u.think < DT * 1.5 && !u.way.is_empty() {
                        u.think = 0.0;
                    }
                }
            }
            _ => self.units[i].goal = Goal::Fight(Mark::Heart),
        }
    }

    /// Something other than the heart to go for, with the way there found.
    fn errand(&mut self, i: usize) -> Option<Goal> {
        let (plan, on) = (self.units[i].plan, self.units[i].on());
        let wants = |k: &Self, t: IVec2| {
            let c = k.map.get(t);
            match plan {
                Plan::Loot => c.ground == Ground::Room(Room::Hoard) && c.gold > 0,
                Plan::Burn => c.ground == Ground::Room(Room::Library),
                _ => false,
            }
        };
        if !matches!(plan, Plan::Loot | Plan::Burn) {
            return None;
        }
        let mut to = None;
        let way = crate::path::route(&self.map, on, crate::path::Walker::Invader, |t| {
            let fits = wants(self, t);
            if fits {
                to = Some(t);
            }
            fits
        });
        let (Some(mut way), Some(t)) = (way, to) else {
            // Nothing to steal or burn. The heart it is.
            self.units[i].plan = Plan::Heart;
            return None;
        };
        way.reverse();
        self.units[i].way = way;
        Some(if plan == Plan::Loot { Goal::Loot(t) } else { Goal::Burn(t) })
    }

    fn loot(&mut self, i: usize, t: IVec2) {
        if !self.walk(i) {
            return;
        }
        if self.units[i].on() != t {
            self.idle(i);
            return;
        }
        let (id, pos) = (self.units[i].id, self.units[i].pos);
        self.units[i].doing = Doing::Work;
        if self.units[i].think > 0.0 {
            return;
        }
        self.units[i].think = 0.5;
        if self.units[i].load == 0 {
            let who = self.units[i].name.to_string();
            self.say_at("thief", Some(who), Some(pos));
        }
        let got = self.map.cell(t).filter(|c| c.ground == Ground::Room(Room::Hoard)).map_or(0, |c| {
            let n = c.gold.min(40);
            c.gold -= n;
            n
        });
        self.units[i].load += got;
        self.events.push(Event::Changed(t));
        if got > 0 {
            self.events.push(Event::Robbed { pos, gold: got });
        }
        if self.units[i].load >= SACK {
            let who = self.called(id);
            self.note(3, format!("{who} filled a sack in the hoard."), Some(pos));
            self.units[i].plan = Plan::Flee;
            self.idle(i);
        } else if got == 0 {
            self.idle(i);
        }
    }

    fn burn(&mut self, i: usize, t: IVec2) {
        if !self.walk(i) {
            return;
        }
        if self.units[i].on() != t || self.map.ground(t) != Ground::Room(Room::Library) {
            self.idle(i);
            return;
        }
        let pos = self.units[i].pos;
        let who = self.units[i].name.to_string();
        self.say_at("burning", Some(who), Some(pos));
        self.units[i].doing = Doing::Work;
        let Some(c) = self.map.cell(t) else { return };
        c.work += DT / KINDLING;
        if c.work >= 1.0 {
            self.map.put(t, Ground::Floor);
            self.events.push(Event::Ruined(t));
            self.events.push(Event::Changed(t));
            self.light(middle(t), 0.9, 4.0, 5.0, true);
            self.idle(i);
            // Two shelves make the point.
            if self.rng.chance(0.4) {
                self.units[i].plan = Plan::Heart;
            }
        }
    }

    /// Fire that is not on your side.
    /// How much longer fires last here.
    pub(crate) fn kindling(&self) -> f32 {
        if self.land().quirk == Quirk::Kindling { 1.5 } else { 1.0 }
    }

    fn light(&mut self, pos: Vec2, radius: f32, seconds: f32, damage: f32, theirs: bool) {
        let seconds = seconds * self.kindling();
        self.fields.push(Field {
            sort: Blaze::Arson,
            pos,
            radius,
            left: seconds,
            total: seconds,
            damage,
            pull: 0.0,
            theirs,
        });
    }

    fn flee(&mut self, i: usize) {
        let on = self.units[i].on();
        if self.map.ground(on) == Ground::Gate {
            let u = &mut self.units[i];
            let (id, pos, load, kind, level, name) = (u.id, u.pos, u.load, u.kind, u.level, u.name.clone());
            // Gone, not dead.
            u.health = 0.0;
            u.expires = Some(0.0);
            self.events.push(Event::Escaped { id, pos });
            if load > 0 {
                self.say_at("robbed", Some(name.to_string()), Some(pos));
            }
            let who = self.called(id);
            let with = if load > 0 { format!(", with {load} gold") } else { String::new() };
            self.note(3, format!("{who} got away{with}."), Some(pos));
            if self.escaped.len() < 4 {
                self.escaped.push((kind, level, name));
            }
            return;
        }
        if self.units[i].way.is_empty() || self.units[i].think <= 0.0 {
            self.units[i].think = 1.5;
            if !self.homeward(i) {
                // Cornered.
                self.units[i].plan = Plan::Heart;
                return;
            }
        }
        self.walk(i);
    }

    fn homeward(&mut self, i: usize) -> bool {
        self.send(i, |d, t| d.ground(t) == Ground::Gate)
    }

    /// The others lose heart when whoever led them dies.
    pub(crate) fn lost_leader(&mut self, dead: &Unit) {
        if self.leaders.get(dead.wave) != Some(&dead.id) || self.outcome != Outcome::Going {
            return;
        }
        let mut ran = 0;
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.side != Side::Heroes || !u.alive() || u.wave != dead.wave {
                continue;
            }
            let hurt = u.health < u.max_health * 0.6;
            let odds = match u.kind {
                Kind::Pilgrim => 0.7,
                Kind::Warden => 0.15,
                _ => 0.35,
            } + if hurt { 0.3 } else { 0.0 };
            if self.rng.chance(odds) {
                self.units[i].plan = Plan::Flee;
                self.units[i].hasted = 4.0;
                if !matches!(self.units[i].doing, Doing::Reel { .. }) {
                    self.idle(i);
                }
                ran += 1;
            }
        }
        if ran > 0 {
            self.say_at("rout", Some(dead.name.to_string()), Some(dead.pos));
        }
    }

    /// Breaking down a door.
    pub(crate) fn batter(&mut self, i: usize, t: IVec2) {
        let u = &mut self.units[i];
        u.doing = Doing::Work;
        u.dir = (middle(t) - u.pos).normalize_or(u.dir);
        let by = self.def.creature(u.kind).damage * crate::world::vigour(u.level) * 0.9 * DT;
        self.say_at("axe", None, Some(middle(t)));
        let Some(c) = self.map.cell(t) else { return };
        let before = c.work;
        c.work -= by;

        if (before / 40.0).floor() > (c.work / 40.0).floor() {
            self.events.push(Event::Chipped(t));
        }
        if self.map.get(t).work <= 0.0 {
            if let Some(c) = self.map.cell(t) {
                c.trap = None;
                c.work = 0.0;
            }
            self.events.push(Event::Ruined(t));
            self.events.push(Event::Changed(t));
            self.say_at("door", None, Some(middle(t)));
        }
    }

    /// Whether somebody with a shield is standing over them.
    pub(crate) fn sheltered(&self, i: usize) -> bool {
        let u = &self.units[i];
        u.side == Side::Heroes
            && u.kind != Kind::Warden
            && u.kind != Kind::Lord
            && self.units.iter().any(|w| {
                w.kind == Kind::Warden
                    && w.side == Side::Heroes
                    && w.alive()
                    && !matches!(w.doing, Doing::Reel { .. })
                    && w.pos.distance(u.pos) < 1.7
            })
    }

    /// A Lord gets the name of his land.
    pub(crate) fn crown(&mut self, id: u32) {
        let lord = &self.def.lands[self.charter.land].lord;
        // In the Long Night they are all somebody else.
        let name = if self.land().endless { None } else { Some(lord.name.clone()) };
        let Some(u) = self.units.iter_mut().find(|u| u.id == id) else { return };
        if let Some(n) = name {
            u.name = n.into();
        }
        let pos = u.pos;
        self.events.push(Event::Spoke { id, act: 0, pos });
        let entrance = self.land().entrance.clone();
        if entrance.is_empty() {
            self.say_at("lord", None, Some(pos));
        } else {
            self.say_at("arrival", Some(entrance), Some(pos));
        }
        // Whoever worked up there has an opinion.
        let gossip = self.land().lord.gossip.clone();
        let old = self
            .minions()
            .filter(|u| u.lord.is_some_and(|l| l != self.charter.land) && u.alive())
            .max_by_key(|u| u.lord);
        if let Some(who) = old.map(|u| u.name.to_string()).filter(|_| !gossip.is_empty()) {
            self.later.push((9.0, format!("{who}: \"{gossip}\"")));
        }
    }

    /// The parts of a Lord's fight that are not swinging a sword.
    pub(crate) fn lordship(&mut self) {
        if let Some(s) = &mut self.standard {
            s.left -= DT;
            let (pos, left) = (s.pos, s.left);
            for j in self.within(pos, 3.2, Side::Heroes) {
                let u = &mut self.units[j];
                let share = if u.kind == Kind::Lord { 0.010 } else { 0.05 };
                u.health = (u.health + u.max_health * share * DT).min(u.max_health);
            }
            // Your own side can pull it down by standing there.
            let beset = self.within(pos, 1.3, Side::Keeper).len() as f32;
            if let Some(s) = &mut self.standard {
                s.left -= beset * 1.5 * DT;
            }
            if left <= 0.0 {
                self.standard = None;
            }
        }
        if let Some(f) = &mut self.finale {
            *f -= DT;
        }
        for (left, _) in &mut self.later {
            *left -= DT;
        }
        if let Some(i) = self.later.iter().position(|l| l.0 <= 0.0) {
            let line = self.later.remove(i).1;
            self.say("quote", Some(line));
        }
        for i in 0..self.units.len() {
            if self.units[i].side == Side::Keeper && self.units[i].lord.is_some() {
                self.serve(i);
            }
        }
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.kind != Kind::Lord || u.side != Side::Heroes || !u.alive() {
                continue;
            }
            let part = u.health / u.max_health;
            let act = if part < 0.34 {
                2
            } else if part < 0.67 {
                1
            } else {
                0
            };
            // One thing at a time, however hard he was hit.
            let act = act.min(u.stage + 1);
            if act > u.stage && !matches!(u.doing, Doing::Reel { .. }) {
                let (id, pos) = (u.id, u.pos);
                let u = &mut self.units[i];
                u.stage = act;
                u.doing = Doing::Reel { left: 0.9 };
                u.hardened = 2.5;
                u.goal = Goal::None;
                self.events.push(Event::Spoke { id, act, pos });
                self.events.push(Event::Slammed { pos, radius: 3.0 });
                // Everyone near him is thrown back, so the act begins with some room.
                for j in self.within(pos, 3.0, Side::Keeper) {
                    let away = (self.units[j].pos - pos).normalize_or(Vec2::X);
                    self.hurt(j, 12.0, id, away, true);
                    self.shove(j, away, 1.4);
                    self.units[j].doing = Doing::Reel { left: 0.9 };
                }
                self.act_up(i, act);
            }
        }
    }

    /// What a Lord who changed sides still does, for you this time.
    fn serve(&mut self, i: usize) {
        let u = &mut self.units[i];
        u.power -= DT;
        if u.power > 0.0 || !u.alive() || u.held() || !matches!(u.goal, Goal::Fight(_)) && u.chase <= 0.0 {
            return;
        }
        let (id, pos, level) = (u.id, u.pos, u.level);
        let Some(land) = u.lord else { return };
        let foes = self.within(pos, 5.5, Side::Heroes);
        if foes.is_empty() {
            return;
        }
        self.units[i].power = SERVICE;
        let manner = self.def.lands[land.min(self.def.lands.len() - 1)].lord.manner;
        let friends = self.within(pos, 5.0, Side::Keeper);
        let said = &self.def.lands[land.min(self.def.lands.len() - 1)].lord.serves;
        if !said.is_empty() {
            let line = format!("{}: \"{said}\"", self.units[i].name);
            self.say_at("serving", Some(line), Some(pos));
        }
        match manner {
            Manner::Herald => {
                for j in friends {
                    let u = &mut self.units[j];
                    u.hasted = u.hasted.max(7.0);
                }
            }
            Manner::Saint => {
                for j in friends {
                    let u = &mut self.units[j];
                    u.health = (u.health + u.max_health * 0.25).min(u.max_health);
                }
            }
            Manner::Regent => {
                for j in foes.into_iter().take(3) {
                    let at = self.units[j].pos;
                    self.light(at, 1.4, 5.0, 10.0 + 2.0 * f32::from(level), false);
                    self.events.push(Event::Burst { kind: Missile::Fire, pos: at, radius: 1.4 });
                }
            }
            Manner::Huntsman => {
                for j in foes.into_iter().take(3) {
                    let to = (self.units[j].pos - pos).normalize_or(Vec2::X);
                    self.hurt(j, 26.0 * vigour(level), id, to, true);
                }
            }
            Manner::King => {
                // They used to kneel. The knees remember.
                for j in foes.into_iter().take(6) {
                    self.units[j].doing = Doing::Reel { left: 2.2 };
                }
            }
        }
        self.events.push(Event::Slammed { pos, radius: 2.6 });
    }

    fn act_up(&mut self, i: usize, act: u8) {
        let (pos, level, wave) = (self.units[i].pos, self.units[i].level, self.units[i].wave);
        let manner = self.land().lord.manner;
        let all = manner == Manner::King;
        if act == 2 {
            // The last act: faster, and nothing but the heart will do.
            self.units[i].hasted = 600.0;
        }
        if all && act == 1 || manner == Manner::Herald {
            self.standard = Some(Standard { pos, left: 26.0 });
        }
        if all && act == 1 || manner == Manner::Regent {
            for j in self.within(pos, 7.0, Side::Keeper).into_iter().take(5) {
                let at = self.units[j].pos;
                self.light(at, 1.5, 7.0, 9.0 + f32::from(level), true);
                self.events.push(Event::Burst { kind: Missile::Fire, pos: at, radius: 1.5 });
            }
        }
        if all && act == 2 || manner == Manner::Huntsman {
            for (n, a) in [0.8f32, 3.9].into_iter().enumerate() {
                let at = pos + Vec2::from_angle(a) * 0.9;
                let at = if self.map.open(tile(at)) { at } else { pos };
                let kind = if act == 2 && n == 0 { Kind::Warden } else { Kind::Gravestalker };
                let id = self.spawn(kind, Side::Heroes, at, level.saturating_sub(1).max(1));
                if let Some(u) = self.unit_mut(id) {
                    (u.wave, u.plan) = (wave, Plan::Hunt);
                    u.doing = Doing::Reel { left: 0.6 };
                }
                self.events.push(Event::Arrived { id, pos: at });
            }
        }
        if all && act == 2 || manner == Manner::Saint {
            let near: Vec<usize> = (0..self.bodies.len())
                .rev()
                .filter(|b| {
                    let b = &self.bodies[*b];
                    b.kind.hero() && b.lies() && b.pos.distance(pos) < 8.0
                })
                .take(6)
                .collect();
            for b in near {
                let b = self.bodies.remove(b);
                let id = self.spawn(b.kind, Side::Heroes, b.pos, b.level.saturating_sub(1).max(1));
                if let Some(u) = self.unit_mut(id) {
                    u.health *= 0.6;
                    u.name = b.name;
                    u.wave = wave;
                    u.doing = Doing::Reel { left: 1.4 };
                    // Nobody is asked twice.
                    u.risen = true;
                }
                self.events.push(Event::Rose { id, pos: b.pos });
            }
        }
    }

    /// Pushes somebody along until something is in the way.
    pub(crate) fn shove(&mut self, i: usize, dir: Vec2, far: f32) {
        let side = self.units[i].side;
        for _ in 0..(far / 0.1) as usize {
            let next = self.units[i].pos + dir * 0.1;
            if !self.stands(side, next + dir * 0.25) {
                break;
            }
            self.units[i].pos = next;
        }
    }

    pub(crate) fn possess(&mut self, who: Option<u32>) {
        let wished = who.is_some() && self.mana <= 25.0;
        let who = who.filter(|id| {
            self.unit(*id).is_some_and(|u| u.side == Side::Keeper && u.alive() && !u.held())
                && self.mana > 25.0
        });
        if self.ridden == who {
            if wished {
                self.say("no_mana", None);
            }
            return;
        }
        self.reins = (Vec2::ZERO, false);
        if let Some(i) = self.ridden.and_then(|r| self.units.iter().position(|u| u.id == r)) {
            self.idle(i);
        }
        self.ridden = who;
        if let Some(i) = who.and_then(|r| self.units.iter().position(|u| u.id == r)) {
            self.idle(i);
            let body = self.units[i].body.take();
            self.release(body);
            self.say("possess", None);
        }
        self.events.push(Event::Possessed(who));
    }

    /// Goes where the Keeper goes.
    pub(crate) fn ride(&mut self, i: usize) {
        self.mana -= POSSESSION * DT;
        if self.mana <= 0.0 {
            self.mana = 0.0;
            self.possess(None);
            return;
        }
        let (dir, strike) = self.reins;
        if strike && dir.length_squared() > 0.01 {
            self.units[i].dir = dir.normalize();
        }
        let u = &self.units[i];
        let def = self.def.creature(u.kind);
        if strike {
            // Whoever is most in front and near enough.
            let reach = def.reach + 0.45;
            let near = self
                .units
                .iter()
                .filter(|e| e.side == Side::Heroes && e.alive())
                .filter(|e| e.pos.distance(u.pos) < reach && self.map.sees(u.pos, e.pos))
                .map(|e| (e.id, (e.pos - u.pos).normalize_or(u.dir).dot(u.dir) - e.pos.distance(u.pos) * 0.1))
                .filter(|(_, d)| *d > 0.2)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let ahead = tile(u.pos + u.dir * 0.8);
            if u.kind == Kind::Imp && near.is_none() && self.map.ground(ahead).diggable() {
                self.units[i].doing = Doing::Work;
                self.dig(i, ahead, DT * 2.2 * self.gifts.dig);
                return;
            }
            let total = def.windup * 0.75 / if u.hasted > 0.0 { 1.5 } else { 1.0 };
            let at = Mark::Unit(near.map_or(0, |n| n.0));
            if let Some(e) = near.and_then(|n| self.unit(n.0)) {
                let to = (e.pos - u.pos).normalize_or(u.dir);
                self.units[i].dir = to;
            }
            self.units[i].doing = Doing::Swing { left: total, total, at };
            return;
        }
        if dir.length_squared() < 0.01 {
            self.units[i].doing = Doing::Idle;
            return;
        }
        let haste = if u.hasted > 0.0 { 1.5 } else { 1.0 };
        // Faster than they would bother to go by themselves.
        let step = dir * def.speed.max(2.0) * 1.3 * haste * DT;
        let mut pos = u.pos;
        for axis in [Vec2::X, Vec2::Y] {
            let by = step * axis;
            let ahead = pos + by + by.normalize_or_zero() * 0.28;
            let clear = [0.2, -0.2].iter().all(|s| self.stands(Side::Keeper, ahead + axis.perp() * *s));
            if clear {
                pos += by;
            }
        }
        let u = &mut self.units[i];
        u.pos = pos;
        u.dir = dir.normalize();
        u.doing = Doing::Walk;
    }

    /// Gravestalkers know a trap when they see one.
    pub(crate) fn sees_through(&mut self, i: usize, t: IVec2) -> bool {
        let u = &self.units[i];
        if u.kind != Kind::Gravestalker || !self.rng.chance(0.6) {
            return false;
        }
        let (name, pos) = (self.units[i].name.to_string(), self.units[i].pos);
        if let Some(c) = self.map.cell(t) {
            c.rest = 18.0;
        }
        self.events.push(Event::Disarmed(t));
        self.say_at("disarmed", Some(name), Some(pos));
        true
    }

    /// Whether there is a door on any tile round here.
    #[must_use]
    pub fn door_near(&self, t: IVec2) -> bool {
        square(t, 1).any(|t| self.map.get(t).trap == Some(Trap::Door))
    }
}
