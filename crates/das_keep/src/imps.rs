//! What an imp does all day.

use crate::{
    DT,
    def::{Kind, Room},
    map::{Ground, SIDES, middle, toughness},
    world::{Doing, Event, Goal, Keep, Side, beside_heart},
};
use glam::IVec2;

const CLAIMING: f32 = 0.9;
const BRACING: f32 = 2.2;

impl Keep {
    pub(crate) fn imp(&mut self, i: usize) {
        let u = &self.units[i];
        let (id, pos, on) = (u.id, u.pos, u.on());
        // Imps are not brave.
        let danger = self
            .units
            .iter()
            .filter(|e| e.side == Side::Heroes && e.alive() && e.pos.distance(pos) < 2.2)
            .map(|e| e.pos)
            .next();
        if let Some(from) = danger
            && self.units[i].think <= 0.0
        {
            self.units[i].think = 1.2;
            let away = self.send(i, |_, t| middle(t).distance(from) > 6.0);
            self.units[i].goal = if away { Goal::Wander(on) } else { Goal::None };
            let body = self.units[i].body.take();
            self.release(body);
        }
        if !self.walk(i) {
            return;
        }
        let speed = if self.units[i].hasted > 0.0 { 1.7 } else { 1.0 } * DT;
        let picks = speed * self.gifts.dig;
        match self.units[i].goal {
            Goal::Dig(t) => {
                let c = self.map.get(t);
                if !c.marked || !c.ground.diggable() || !near(on, t) {
                    self.idle(i);
                    return;
                }
                self.toil(i, t);
                if c.ground == Ground::Gold && self.units[i].load >= self.def.imp_load {
                    self.idle(i);
                    return;
                }
                self.dig(i, t, picks);
            }
            Goal::Claim(t) => {
                if on != t || self.map.ground(t) != Ground::Path {
                    self.idle(i);
                    return;
                }
                self.units[i].doing = Doing::Work;
                if self.progress(t, speed / CLAIMING) {
                    self.map.put(t, Ground::Floor);
                    self.events.push(Event::Claimed(t));
                    self.events.push(Event::Changed(t));
                    self.idle(i);
                }
            }
            Goal::Brace(t) => {
                if !near(on, t) || self.map.ground(t) != Ground::Earth || self.map.get(t).marked {
                    self.idle(i);
                    return;
                }
                self.toil(i, t);
                if let Some(c) = self.map.cell(t) {
                    // Counts up past what digging it would take.
                    c.work += speed / BRACING;
                    if c.work >= toughness(Ground::Earth) + 1.0 {
                        self.map.put(t, Ground::Wall);
                        self.events.push(Event::Changed(t));
                        self.idle(i);
                    }
                }
            }
            Goal::Haul(t) => {
                let load = self.units[i].load;
                let at = (self.map.ground(t) == Ground::Room(Room::Hoard)).then_some(t);
                self.units[i].load = self.bank(at, load);
                self.idle(i);
            }
            Goal::Fetch(b) => {
                let found = self.bodies.iter_mut().find(|x| {
                    x.id == b && x.carried.is_none() && x.racked.is_none() && x.pos.distance(pos) < 1.2
                });
                let Some(body) = found else {
                    self.idle(i);
                    return;
                };
                body.carried = Some(id);
                let room = if body.breathing { Room::Torture } else { Room::Graveyard };
                let map = &self.map;
                let mut to = None;
                let way = crate::path::route(map, on, crate::path::Walker::Minion, |t| {
                    let fits = map.ground(t) == Ground::Room(room);
                    if fits {
                        to = Some(t);
                    }
                    fits
                });
                match (way, to) {
                    (Some(mut way), Some(t)) => {
                        way.reverse();
                        let u = &mut self.units[i];
                        (u.way, u.goal, u.body) = (way, Goal::Bury(t), Some(b));
                    }
                    _ => {
                        self.release(Some(b));
                        self.idle(i);
                    }
                }
            }
            Goal::Bury(t) => {
                let body = self.units[i].body.take();
                if let Some(at) = body.and_then(|b| self.bodies.iter().position(|x| x.id == b)) {
                    match self.map.ground(t) {
                        Ground::Room(Room::Torture) if self.bodies[at].breathing => {
                            let b = &mut self.bodies[at];
                            (b.carried, b.racked, b.pos) = (None, Some(0.0), middle(t));
                            let (kind, name) = (b.kind, b.name.clone());
                            let who = crate::world::title(&self.def, kind, &name);
                            self.say_at("captive", Some(who), Some(middle(t)));
                        }
                        Ground::Room(Room::Graveyard) => {
                            self.bodies.remove(at);
                            self.interred(t);
                        }
                        _ => self.release(body),
                    }
                }
                self.idle(i);
            }
            _ => {
                if self.units[i].think <= 0.0 {
                    self.find_work(i);
                } else {
                    self.units[i].doing = Doing::Idle;
                }
            }
        }
        // Whatever is being dragged comes along.
        let u = &self.units[i];
        let (behind, body) = (u.pos - u.dir * 0.55, u.body);
        if let Some(b) = body.and_then(|b| self.bodies.iter_mut().find(|x| x.id == b)) {
            b.pos = behind;
        }
    }

    pub(crate) fn idle(&mut self, i: usize) {
        let u = &mut self.units[i];
        u.goal = Goal::None;
        u.doing = Doing::Idle;
        u.think = 0.0;
        u.way.clear();
    }

    fn toil(&mut self, i: usize, t: IVec2) {
        let u = &mut self.units[i];
        u.doing = Doing::Work;
        u.dir = (middle(t) - u.pos).normalize_or(u.dir);
    }

    /// Adds to a job on a tile. True when it is done.
    fn progress(&mut self, t: IVec2, by: f32) -> bool {
        self.map.cell(t).is_some_and(|c| {
            c.work += by;
            c.work >= 1.0
        })
    }

    pub(crate) fn dig(&mut self, i: usize, t: IVec2, by: f32) {
        let Some(c) = self.map.cell(t) else { return };
        let before = c.work;
        c.work -= by;
        let whole = toughness(c.ground);
        // A chip off it every half second or so.
        let chipped = (before / 0.55).floor() > (c.work / 0.55).floor();
        if c.ground == Ground::Gold {
            // The seam gives up its gold evenly as it goes.
            let should = (self.def.seam_gold as f32 * (c.work / whole).max(0.0)) as u32;
            let got = c.gold.saturating_sub(should);
            c.gold -= got;
            self.units[i].load += got;
        }
        let ground = c.ground;
        if c.work <= 0.0 {
            self.map.put(t, Ground::Path);
            self.events.push(Event::Opened(t, ground));
            self.events.push(Event::Changed(t));
            self.idle(i);
        } else if chipped {
            self.events.push(Event::Chipped(t));
        }
    }

    /// Heroes digging their own way in.
    pub(crate) fn breach(&mut self, i: usize, t: IVec2) {
        self.toil(i, t);
        let load = self.units[i].load;
        self.dig(i, t, DT * 0.9);
        // It is not the seam they came for.
        self.units[i].load = load;
        // Digging does not make them forget where they were going.
        if self.map.open(t) {
            self.units[i].think = 0.0;
        }
    }

    fn find_work(&mut self, i: usize) {
        self.units[i].think = 0.35 + self.rng.unit() * 0.3;
        let u = &self.units[i];
        let (id, load) = (u.id, u.load);
        let full = load >= self.def.imp_load;
        let cap = self.def.hoard_per_tile;
        // Full arms go home first.
        if full || (load > 0 && self.rng.chance(0.3)) {
            let room = self.heart_gold < self.def.heart_gold;
            let map = &self.map;
            let mut to = None;
            let fits = |t: IVec2| {
                let c = map.get(t);
                (c.ground == Ground::Room(Room::Hoard) && c.gold < cap) || (room && beside_heart(map, t))
            };
            let way = crate::path::route(map, u.on(), crate::path::Walker::Minion, |t| {
                let ok = fits(t);
                if ok {
                    to = Some(t);
                }
                ok
            });
            if let (Some(mut way), Some(t)) = (way, to) {
                way.reverse();
                let u = &mut self.units[i];
                (u.way, u.goal) = (way, Goal::Haul(t));
                return;
            }
            if full {
                self.say("gold_full", None);
            }
        }
        // Then bodies, while they keep.
        let (graves, racks) = (self.tiles_of(Room::Graveyard) > 0, self.free_rack());
        let body = self
            .bodies
            .iter()
            .filter(|b| b.carried.is_none() && b.racked.is_none() && b.kind != Kind::Imp)
            .filter(|b| if b.breathing { racks } else { graves })
            .filter(|b| !self.units.iter().any(|u| u.goal == Goal::Fetch(b.id)))
            .map(|b| (b.id, b.pos.floor().as_ivec2()))
            .next();
        if let Some((b, at)) = body
            && self.send(i, |_, t| t == at)
        {
            self.units[i].goal = Goal::Fetch(b);
            return;
        }
        // Some would rather dig, some would rather tidy up.
        let tidy = id.is_multiple_of(3);
        let mut found = None;
        for round in 0..2 {
            let digging = (round == 0) != tidy;
            let keep = &*self;
            let way = crate::path::route(&keep.map, keep.units[i].on(), crate::path::Walker::Minion, |t| {
                if digging {
                    for d in SIDES {
                        let c = keep.map.get(t + d);
                        if c.marked && !(full && c.ground == Ground::Gold) && keep.taken(t + d, id) < 3 {
                            found = Some(Goal::Dig(t + d));
                            return true;
                        }
                    }
                } else {
                    if keep.map.ground(t) == Ground::Path && keep.beside_yours(t) && keep.taken(t, id) == 0 {
                        found = Some(Goal::Claim(t));
                        return true;
                    }
                    if matches!(keep.map.ground(t), Ground::Floor | Ground::Room(_)) {
                        for d in SIDES {
                            let c = keep.map.get(t + d);
                            if c.ground == Ground::Earth && !c.marked && keep.taken(t + d, id) == 0 {
                                found = Some(Goal::Brace(t + d));
                                return true;
                            }
                        }
                    }
                }
                false
            });
            if let (Some(mut way), Some(goal)) = (way, found) {
                way.reverse();
                let u = &mut self.units[i];
                (u.way, u.goal) = (way, goal);
                return;
            }
        }
        self.wander(i);
    }

    pub(crate) fn free_rack(&self) -> bool {
        let on = self.bodies.iter().filter(|b| b.racked.is_some()).count() as u32;
        self.tiles_of(Room::Torture) > on * 2
    }

    pub(crate) fn wander(&mut self, i: usize) {
        self.units[i].think = 1.5 + self.rng.unit() * 2.5;
        self.units[i].doing = Doing::Idle;
        let on = self.units[i].on();
        let to = on + IVec2::new(self.rng.below(7) as i32 - 3, self.rng.below(7) as i32 - 3);
        let quiet = matches!(self.map.ground(to), Ground::Floor | Ground::Room(_));
        if quiet && self.send(i, |_, t| t == to) {
            // Not all the way across the dungeon to get round a wall.
            if self.units[i].way.len() > 9 {
                self.units[i].way.clear();
            } else {
                self.units[i].goal = Goal::Wander(to);
            }
        }
    }
}

fn near(a: IVec2, b: IVec2) -> bool {
    (a - b).abs().element_sum() <= 1
}
