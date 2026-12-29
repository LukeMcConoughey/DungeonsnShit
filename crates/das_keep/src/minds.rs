//! What minions and heroes want, and in what order.

use crate::{
    DT,
    def::{Kind, Quirk, Room, Temper},
    map::{Ground, middle},
    world::{Doing, Event, Goal, Keep, Mark, Plan, beside_heart, lesson, vigour},
};
use glam::IVec2;

const SIGHT: f32 = 5.5;
const GUARD_SIGHT: f32 = 9.0;
/// Seconds of thought between looking round.
const THOUGHT: f32 = 0.45;
/// Gold for a second of training.
const LESSON_FEE: f32 = 1.6;

impl Keep {
    /// The nearest enemy worth going for.
    pub(crate) fn prey(&self, i: usize, sight: f32) -> Option<u32> {
        let u = &self.units[i];
        if u.chase < 0.0 {
            return None;
        }
        let sight = if self.land().quirk == Quirk::Dark { sight * 0.72 } else { sight };
        self.units
            .iter()
            .filter(|e| e.side != u.side && e.alive() && !e.held())
            .map(|e| {
                // Imps are beneath notice while there is anything else.
                let dull = match (e.kind, u.plan) {
                    (Kind::Imp, _) => 3.0,
                    // Hunters know whose magic it is.
                    (Kind::Necromancer | Kind::Archer, Plan::Hunt) => -3.5,
                    _ => 0.0,
                };
                (e.pos.distance(u.pos) + dull, e)
            })
            .filter(|(d, e)| *d < sight && self.map.sees(u.pos, e.pos))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e.id)
    }

    /// Goes for something, and swings when it can. False if it is gone.
    pub(crate) fn engage(&mut self, i: usize, at: Mark) -> bool {
        let u = &self.units[i];
        let def = self.def.creature(u.kind);
        let (reach, windup) = (def.reach, def.windup);
        let (pos, mine) = (u.pos, u.on());
        let (to, near) = match at {
            Mark::Unit(id) => {
                let Some(e) = self.unit(id).filter(|e| e.alive() && !e.held()) else { return false };
                (e.pos, pos.distance(e.pos) <= reach + 0.25 && self.map.sees(pos, e.pos))
            }
            Mark::Heart => {
                let h = middle(self.map.heart);
                // Its nearest face, not its middle.
                let face = pos.clamp(h - 1.5, h + 1.5);
                (face, pos.distance(face) <= reach.max(0.9) && self.map.sees(pos, face))
            }
        };
        if near {
            let u = &mut self.units[i];
            u.dir = (to - pos).normalize_or(u.dir);
            let total = windup / if u.hasted > 0.0 { 1.5 } else { 1.0 };
            u.doing = Doing::Swing { left: total, total, at };
            u.way.clear();
            return true;
        }
        if self.units[i].think <= 0.0 || self.units[i].way.is_empty() {
            self.units[i].think = THOUGHT;
            let there = to.floor().as_ivec2();
            let found = match at {
                Mark::Unit(_) => self.send(i, |_, t| t == there),
                Mark::Heart => self.send(i, beside_heart),
            };
            if !found {
                return false;
            }
            if self.units[i].way.is_empty() && there == mine {
                // On the same tile but not in reach: step up to it.
                let u = &mut self.units[i];
                u.pos += (to - pos).clamp_length_max(1.5 * DT);
                return true;
            }
        }
        self.walk(i);
        true
    }

    pub(crate) fn minion(&mut self, i: usize) {
        let u = &self.units[i];
        let undead = self.def.creature(u.kind).undead || u.expires.is_some();
        let guarding = matches!(u.goal, Goal::Guard(_));
        if !undead {
            let (hunger, tired) = (self.def.hunger, self.def.tiredness);
            let (appetite, grudge) = (self.gifts.appetite, self.gifts.resentment);
            let u = &mut self.units[i];
            u.hunger += DT / hunger * appetite * if u.temper == Temper::Gluttonous { 1.5 } else { 1.0 };
            u.tired += DT / tired * if u.temper == Temper::Idle { 1.6 } else { 1.0 };
            let grudge = grudge.max(0.5)
                * match u.temper {
                    Temper::Loyal => 0.35,
                    Temper::Idle => 0.6,
                    Temper::Sour => 1.6,
                    _ => 1.0,
                };
            // Nothing makes up for an empty stomach or a cold floor.
            let sour = (u.hunger > 1.35) as u8 + (u.lair.is_none() && u.tired > 1.0) as u8;
            u.gripe = (u.gripe + DT * (f32::from(sour) / 110.0 * grudge - 0.002)).max(0.0);
        }
        let quiet = !matches!(self.units[i].goal, Goal::Fight(_));
        if self.units[i].think <= 0.0 && quiet {
            let sight = if guarding { GUARD_SIGHT } else { SIGHT };
            if let Some(prey) = self.prey(i, sight) {
                self.units[i].goal = Goal::Fight(Mark::Unit(prey));
                self.units[i].way.clear();
            } else if let Some(b) = self.banner.as_ref().map(|b| b.pos.floor().as_ivec2()) {
                self.summon(i, b);
            } else if self.alarm > 0.0 {
                let ring = self.map.heart + IVec2::new(0, 2);
                self.summon(i, ring);
            }
        }
        if let Goal::Fight(at) = self.units[i].goal {
            if !self.engage(i, at) {
                self.idle(i);
                self.units[i].think = 0.4;
            }
            return;
        }
        if !self.walk(i) {
            return;
        }
        let on = self.units[i].on();
        match self.units[i].goal {
            Goal::Eat(t) if on == t => {
                let c = self.map.get(t);
                if c.ground == Ground::Room(Room::Larder) && c.work >= 1.0 {
                    if let Some(c) = self.map.cell(t) {
                        c.work = 0.0;
                    }
                    self.events.push(Event::Changed(t));
                    let u = &mut self.units[i];
                    u.hunger = 0.0;
                    u.gripe = (u.gripe - 0.15).max(0.0);
                    u.health = (u.health + u.max_health * 0.15).min(u.max_health);
                    self.idle(i);
                    self.units[i].doing = Doing::Rest { left: 1.6, total: 1.6 };
                } else {
                    self.idle(i);
                }
            }
            Goal::Sleep(t) if on == t => {
                if self.map.ground(t) != Ground::Room(Room::Lair) {
                    self.idle(i);
                    return;
                }
                if self.units[i].lair.is_none() && !self.bed_taken(t, self.units[i].id) {
                    self.units[i].lair = Some(t);
                }
                let u = &mut self.units[i];
                u.doing = Doing::Sleep;
                u.tired = (u.tired - DT / 14.0).max(0.0);
                u.health = (u.health + u.max_health * DT / 22.0).min(u.max_health);
                if u.tired <= 0.0 && u.health >= u.max_health {
                    self.idle(i);
                }
            }
            Goal::Train(t) if on == t && self.map.ground(t) == Ground::Room(Room::Training) => {
                self.units[i].doing = Doing::Work;
                // Paid by the lesson, so that the purse is not opened every tick.
                if self.units[i].think <= 0.0 {
                    self.units[i].think = 2.0;
                    let level = self.units[i].level;
                    let fee = (LESSON_FEE * 2.0 * f32::from(level)) as u32;
                    if level >= 8
                        || self.gold() < self.wages() + fee
                        || !self.spend(fee)
                        || self.units[i].hunger > 1.0
                        || self.units[i].tired > 1.0
                    {
                        self.idle(i);
                        self.units[i].think = 1.0;
                        return;
                    }
                    self.learn(i, if self.units[i].temper == Temper::Greedy { 2.8 } else { 2.0 });
                }
            }
            Goal::Study(t) if on == t && self.map.ground(t) == Ground::Room(Room::Library) => {
                self.units[i].doing = Doing::Study;
                let u = &self.units[i];
                let bright = match u.kind {
                    Kind::Necromancer | Kind::Ashcaller => 1.0,
                    Kind::Pilgrim => 0.7,
                    _ => 0.4,
                };
                let bright = bright * if u.temper == Temper::Bookish { 1.6 } else { 1.0 };
                let done = u.hunger > 1.0 || u.tired > 1.0;
                self.study += DT * bright * (0.9 + 0.1 * f32::from(u.level)) * self.gifts.study;
                if done || !self.curious() {
                    self.idle(i);
                }
            }
            Goal::Guard(t) if on == t && self.units[i].think <= 0.0 => {
                self.units[i].doing = Doing::Idle;
                self.units[i].think = 0.6;
                let u = &self.units[i];
                if u.hunger > 1.0 || u.tired > 1.0 || self.rng.chance(0.02) {
                    self.idle(i);
                }
            }
            Goal::Guard(_) => self.units[i].doing = Doing::Idle,
            Goal::Leave => {
                let id = self.units[i].id;
                let (who, pos) = (self.called(id), self.units[i].pos);
                self.note(4, format!("{who} walked out."), Some(pos));
                self.say_at("leaving", Some(who), Some(pos));
                // Gone, not dead: nobody gets a body out of it.
                self.units[i].health = 0.0;
                self.units[i].expires = Some(0.0);
                self.hand.retain(|h| *h != id);
            }
            _ => {
                self.units[i].doing = Doing::Idle;
                if self.units[i].think <= 0.0 {
                    self.choose(i, undead);
                }
            }
        }
    }

    fn summon(&mut self, i: usize, to: IVec2) {
        if matches!(self.units[i].goal, Goal::Rally(t) if t == to)
            || (self.units[i].on() - to).abs().max_element() < 2
        {
            return;
        }
        if self.send(i, |_, t| (t - to).abs().max_element() <= 1) {
            self.units[i].goal = Goal::Rally(to);
        }
    }

    fn bed_taken(&self, t: IVec2, id: u32) -> bool {
        self.units.iter().any(|u| u.id != id && u.alive() && u.lair == Some(t))
    }

    /// Finds the nearest free tile of a room, and goes there.
    fn visit(&mut self, i: usize, room: Room, goal: impl Fn(IVec2) -> Goal) -> bool {
        let id = self.units[i].id;
        let mut to = None;
        let keep = &*self;
        let way = crate::path::route(&keep.map, keep.units[i].on(), crate::path::Walker::Minion, |t| {
            let c = keep.map.get(t);
            let fits = c.ground == Ground::Room(room)
                && keep.taken(t, id) == 0
                && match room {
                    Room::Larder => c.work >= 1.0,
                    Room::Lair => !keep.bed_taken(t, id),
                    _ => true,
                };
            if fits {
                to = Some(t);
            }
            fits
        });
        let (Some(mut way), Some(t)) = (way, to) else { return false };
        way.reverse();
        let u = &mut self.units[i];
        (u.way, u.goal) = (way, goal(t));
        true
    }

    fn choose(&mut self, i: usize, undead: bool) {
        self.units[i].think = 0.8 + self.rng.unit();
        let u = &self.units[i];
        let kind = u.kind;
        if !undead {
            let gripe = u.gripe;
            let (hurt, hunger, tired, lair) = (u.health < u.max_health * 0.55, u.hunger, u.tired, u.lair);
            if gripe >= 1.0 {
                let door = self.map.portal;
                if self.send(i, |_, t| t == door) {
                    self.units[i].goal = Goal::Leave;
                    return;
                }
            }
            if hunger > 0.9 {
                if self.visit(i, Room::Larder, Goal::Eat) {
                    return;
                }
                if hunger > 1.2 {
                    self.say("hungry", None);
                }
            }
            if hurt || tired > 0.95 || lair.is_none() {
                let bed = match lair.filter(|t| self.map.ground(*t) == Ground::Room(Room::Lair)) {
                    Some(t) => {
                        let ok = self.send(i, |_, s| s == t);
                        if ok {
                            self.units[i].goal = Goal::Sleep(t);
                        }
                        ok
                    }
                    None => {
                        self.units[i].lair = None;
                        self.visit(i, Room::Lair, Goal::Sleep)
                    }
                };
                if bed {
                    return;
                }
                if lair.is_none() {
                    self.say("no_lair", None);
                }
            }
        }
        let bookish = self.units[i].temper == Temper::Bookish;
        let scholar = bookish || matches!(kind, Kind::Necromancer | Kind::Ashcaller | Kind::Pilgrim);
        let studious = (kind.reads() || bookish) && self.curious() && !undead;
        if studious && (scholar || self.rng.chance(0.4)) && self.visit(i, Room::Library, Goal::Study) {
            return;
        }
        // Keep enough back for payday.
        let flush = self.gold() > self.wages() + 250;
        if self.units[i].level < 8 && flush && self.visit(i, Room::Training, Goal::Train) {
            return;
        }
        if self.visit(i, Room::Guard, Goal::Guard) {
            return;
        }
        if studious && self.visit(i, Room::Library, Goal::Study) {
            return;
        }
        self.wander(i);
    }

    pub(crate) fn learn(&mut self, i: usize, xp: f32) {
        let u = &mut self.units[i];
        u.xp += xp;
        if u.xp < lesson(u.level) {
            return;
        }
        u.xp = 0.0;
        u.level += 1;
        // Whatever else makes them healthier still counts.
        let full = u.max_health * vigour(u.level) / vigour(u.level - 1);
        u.health += full - u.max_health;
        u.max_health = full;
        let (id, pos) = (u.id, u.pos);
        self.events.push(Event::Levelled { id, pos });
    }
}
