//! Rooms: what they cost, and what they do by themselves.

use crate::{
    DT,
    def::{Kind, Room, Trap, What},
    map::{Dungeon, Ground, between, middle, tile},
    world::{Boulder, Event, Field, Keep, Side},
};
use glam::{IVec2, Vec2};

/// Seconds for a tile of larder to breed another rat.
pub const RAT: f32 = 24.0;
/// Seconds on the rack.
const TURNING: f32 = 28.0;
const BODIES_FOR_A_SOLDIER: u32 = 3;

impl Keep {
    pub(crate) fn build(&mut self, room: Room, from: IVec2, to: IVec2) {
        if !self.knows(What::Room(room)) {
            return;
        }
        let (cost, n) = self.quote(room, from, to);
        if n == 0 {
            return;
        }
        if !self.spend(cost) {
            self.say("no_gold", None);
            return;
        }
        for t in between(from, to) {
            if self.map.ground(t) == Ground::Floor {
                self.map.put(t, Ground::Room(room));
                // The first rats come with the straw.
                if let Some(c) = self.map.cell(t) {
                    c.work = if room == Room::Larder { 0.6 } else { 0.0 };
                }
                self.events.push(Event::Changed(t));
            }
        }
        self.events.push(Event::Built(room, n));
    }

    pub(crate) fn sell(&mut self, from: IVec2, to: IVec2) {
        for t in between(from, to) {
            let c = self.map.get(t);
            let mut back = c.trap.map_or(0, |k| self.def.trap(k).cost / 2);
            if let Ground::Room(r) = c.ground {
                back += self.def.room(r).cost / 2 + c.gold;
            }
            if back == 0 {
                continue;
            }
            self.map.put(t, Ground::Floor);
            for u in &mut self.units {
                if u.lair == Some(t) {
                    u.lair = None;
                }
            }
            self.events.push(Event::Changed(t));
            let mut left = self.bank(None, back);
            for h in Dungeon::tiles() {
                if left == 0 {
                    break;
                }
                if self.map.ground(h) == Ground::Room(Room::Hoard) {
                    left = self.bank(Some(h), left);
                }
            }
        }
    }

    pub(crate) fn works(&mut self) {
        for t in Dungeon::tiles() {
            let Some(c) = self.map.cell(t) else { continue };
            c.rest = (c.rest - DT).max(0.0);
            if c.ground == Ground::Room(Room::Larder) && c.work < 1.0 {
                c.work += DT / RAT;
                if c.work >= 1.0 {
                    self.events.push(Event::Changed(t));
                }
            }
        }
        self.pay();
        self.traps();
        self.rack();
        let ready = self.def.research.get(self.learned).filter(|r| self.study >= r.study);
        if let Some(what) = ready.map(|r| r.what) {
            self.study = 0.0;
            self.learned += 1;
            self.known.push(what);
            let name = self.def.name(what).to_owned();
            self.events.push(Event::Learned(what));
            self.say("learned", Some(name));
        }
    }

    fn pay(&mut self) {
        self.payday -= DT;
        if self.payday > 0.0 {
            return;
        }
        self.payday = self.def.payday;
        let owed: Vec<(u32, u32)> = self
            .minions()
            .map(|u| (u.id, self.def.creature(u.kind).wage * (2 + u32::from(u.level)) / 3))
            .filter(|w| w.1 > 0)
            .collect();
        if owed.is_empty() {
            return;
        }
        let mut all = true;
        for (id, wage) in owed {
            let paid = self.spend(wage);
            all &= paid;
            if let Some(u) = self.unit_mut(id) {
                u.gripe = (u.gripe + if paid { -0.3 } else { 0.45 }).max(0.0);
            }
        }
        self.say(if all { "payday" } else { "unpaid" }, None);
    }

    fn traps(&mut self) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.side != Side::Heroes || !u.alive() {
                continue;
            }
            let (t, came) = (u.on(), u.dir);
            let c = self.map.get(t);
            let Some(trap) = c.trap.filter(|_| c.rest <= 0.0) else { continue };
            let (damage, rest) = (self.def.trap(trap).damage, self.def.trap(trap).rest);
            self.events.push(Event::Sprung { trap, at: t });
            match trap {
                Trap::Spikes => {
                    for j in 0..self.units.len() {
                        if self.units[j].side == Side::Heroes && self.units[j].on() == t {
                            self.hurt(j, damage, 0, Vec2::Y, true);
                        }
                    }
                }
                Trap::Vent => self.fields.push(Field {
                    pos: middle(t),
                    radius: 1.4,
                    left: 2.0,
                    total: 2.0,
                    damage,
                    pull: 0.0,
                }),
                Trap::Boulder => {
                    // Straight back at whoever set it off.
                    let d = if came.x.abs() > came.y.abs() {
                        Vec2::new(-came.x.signum(), 0.0)
                    } else {
                        Vec2::new(0.0, -came.y.signum())
                    };
                    let id = self.issue();
                    self.boulders.push(Boulder { id, pos: middle(t), dir: d, struck: Vec::new() });
                    if let Some(c) = self.map.cell(t) {
                        c.trap = None;
                    }
                    self.events.push(Event::Changed(t));
                }
            }
            if let Some(c) = self.map.cell(t) {
                c.rest = rest;
            }
        }
        let damage = self.def.trap(Trap::Boulder).damage;
        for mut b in std::mem::take(&mut self.boulders) {
            b.pos += b.dir * 6.5 * DT;
            for j in 0..self.units.len() {
                let u = &self.units[j];
                if u.pos.distance(b.pos) < 0.75 && !b.struck.contains(&u.id) && u.alive() && !u.held() {
                    b.struck.push(u.id);
                    // It does not know whose side it is on, but yours know to jump.
                    let share = if u.side == Side::Heroes { 1.0 } else { 0.2 };
                    self.hurt(j, damage * share, 0, b.dir, true);
                }
            }
            if self.map.open(tile(b.pos + b.dir * 0.5)) {
                self.boulders.push(b);
            } else {
                self.events.push(Event::Slammed { pos: b.pos, radius: 1.0 });
            }
        }
    }

    fn rack(&mut self) {
        let mut turned = Vec::new();
        for b in &mut self.bodies {
            if let Some(t) = &mut b.racked {
                *t += DT / TURNING;
                if *t >= 1.0 {
                    turned.push((b.id, b.kind, b.level, b.pos));
                }
            }
        }
        for (id, kind, level, pos) in turned {
            self.bodies.retain(|b| b.id != id);
            let id = self.spawn(kind, Side::Keeper, pos, level);
            self.events.push(Event::Rose { id, pos });
            self.say("turned", None);
        }
    }

    pub(crate) fn interred(&mut self, at: IVec2) {
        self.buried += 1;
        if self.buried >= BODIES_FOR_A_SOLDIER {
            self.buried = 0;
            if self.minions().count() < self.def.max_minions {
                let level = 1 + (self.wave / 3) as u8;
                let id = self.spawn(Kind::Skeleton, Side::Keeper, middle(at), level);
                self.events.push(Event::Rose { id, pos: middle(at) });
                self.say("risen", None);
            }
        }
    }
}
