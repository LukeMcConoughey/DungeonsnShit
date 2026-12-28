//! Blows, missiles, specials and dying.

use crate::{
    DT,
    def::{Kind, Quirk, Room, Special, Temper},
    map::{Ground, middle, tile},
    world::{
        Blaze, Body, Doing, Event, FAME, Field, Goal, Keep, Mark, Missile, Plan, Sentence, Shot, Side, Unit,
        vigour,
    },
};
use glam::Vec2;

/// Seconds a Lord gets for dying in.
const CURTAIN: f32 = 4.0;

impl Keep {
    /// Somebody who keeps doing it gets called something for it.
    fn earn_name(&mut self, i: usize) {
        let u = &self.units[i];
        if u.side != Side::Keeper
            || u.named
            || u.kills + u.helped / 2 < FAME
            || u.lord.is_some()
            || u.kind == Kind::Imp
        {
            return;
        }
        let by = self.rng.below(self.def.bynames.len() as u32) as usize;
        let u = &mut self.units[i];
        let was = u.name.to_string();
        u.named = true;
        u.name = format!("{was} {}", self.def.bynames[by]).into();
        u.max_health *= 1.12;
        u.health = u.max_health;
        let (id, pos) = (u.id, u.pos);
        self.events.push(Event::Levelled { id, pos });
        let who = self.called(id);
        self.note(4, format!("{was} earned a name: {who}."), Some(pos));
        self.say_at("named", Some(who), Some(pos));
    }

    /// Everyone on one side within a circle, nearest first.
    pub(crate) fn within(&self, pos: Vec2, radius: f32, side: Side) -> Vec<usize> {
        let mut all: Vec<(f32, usize)> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.side == side && u.alive() && !u.held())
            .map(|(i, u)| (u.pos.distance(pos), i))
            .filter(|(d, _)| *d <= radius)
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|a| a.1).collect()
    }

    /// `by` is the id of whoever did it, or 0 for the dungeon.
    pub(crate) fn hurt(&mut self, i: usize, damage: f32, by: u32, dir: Vec2, heavy: bool) {
        // A shield in front of somebody takes the worst of it.
        let covered = !heavy && self.sheltered(i);
        let u = &mut self.units[i];
        if !u.alive() || u.held() {
            return;
        }
        if covered {
            self.events.push(Event::Shielded { pos: u.pos });
        }
        let damage = damage * if covered { 0.55 } else { 1.0 };
        let damage = damage * if u.hardened > 0.0 { 0.5 } else { 1.0 };
        if by != 0 && !u.blame.contains(&by) {
            u.blame.rotate_right(1);
            u.blame[0] = by;
        }
        u.health -= damage;
        if matches!(u.doing, Doing::Sleep | Doing::Study | Doing::Eat) {
            u.doing = Doing::Idle;
            u.think = 0.0;
        }
        // Being hit is a good reason to stop digging and look up.
        if by != 0
            && !matches!(u.goal, Goal::Fight(Mark::Unit(_)))
            && u.kind != Kind::Imp
            && u.plan != Plan::Flee
        {
            u.goal = Goal::Fight(Mark::Unit(by));
            u.way.clear();
        }
        let (id, pos, dead) = (u.id, u.pos, u.health <= 0.0);
        if dead {
            // Falls the way it was hit.
            u.dir = -dir;
        }
        self.events.push(Event::Struck { id, by, pos, dir, damage, heavy });
        if dead && self.units[i].side == Side::Heroes {
            let lord = self.units[i].kind == Kind::Lord;
            for who in self.units[i].blame {
                if let Some(k) = self.units.iter().position(|k| k.id == who && who != by && k.alive()) {
                    // Everybody who was there when a Lord went down will be telling people.
                    self.units[k].helped += if lord { 4 } else { 1 };
                    self.earn_name(k);
                }
            }
        }
        if dead && let Some(k) = self.units.iter().position(|k| k.id == by) {
            self.units[k].kills += 1;
            let (killer, killed) = (self.called(by), self.called(id));
            if self.units[i].kind == Kind::Lord {
                self.units[k].helped += 2 * FAME;
            }
            self.earn_name(k);
            let known = self.units[i].level >= 3 || self.units[k].kills >= 3 || self.units[i].kills > 0;
            let imp = self.units[i].kind == Kind::Imp || self.units[k].kind == Kind::Imp;
            // The more either of them has done, the more there is to tell.
            let fame = self.units[k].kills.max(self.units[i].kills);
            let weight = 1 + u8::from(fame >= 5) + u8::from(self.units[i].kind == Kind::Lord) * 5;
            if known && !imp {
                self.note(
                    weight,
                    if self.units[i].kind == Kind::Lord {
                        format!("{killer} brought down {killed}.")
                    } else {
                        format!("{killer} killed {killed}.")
                    },
                    Some(pos),
                );
            }
            if self.units[k].side == Side::Keeper && !imp {
                self.learn(k, 8.0);
            }
        }
    }

    pub(crate) fn hurt_heart(&mut self, damage: f32) {
        self.heart -= damage;
        self.alarm = 6.0;
        self.events.push(Event::HeartStruck { damage });
        self.say("heart", None);
    }

    /// A swing comes to its end.
    pub(crate) fn connect(&mut self, i: usize, at: Mark) {
        let u = &self.units[i];
        let def = self.def.creature(u.kind);
        let recover = def.recover / if u.hasted > 0.0 { 1.5 } else { 1.0 };
        let mut damage = def.damage * vigour(u.level) * self.rng.range_f32(0.8, 1.2);
        if u.side == Side::Keeper {
            damage *= self.gifts.damage;
        }
        if u.kind != Kind::Lord {
            damage *= match u.temper {
                Temper::Vicious => 1.15,
                Temper::Sour => 1.2,
                _ => 1.0,
            };
        }
        // It hits like it means it with you inside.
        if self.ridden == Some(u.id) {
            damage *= 1.8;
        }
        let (id, pos, dir, side, level, kind) = (u.id, u.pos, u.dir, u.side, u.level, u.kind);
        let (reach, special) = (def.reach, def.special);
        let ready = u.cool <= 0.0;
        self.units[i].doing = Doing::Rest { left: recover, total: recover };
        let there = match at {
            Mark::Unit(t) => self.unit(t).filter(|t| t.alive() && !t.held()).map(|t| t.pos),
            Mark::Heart => Some(pos + dir),
        };
        let Some(there) = there else { return };
        if reach > 2.0 {
            let missile = match kind {
                Kind::Necromancer => Missile::Curse,
                Kind::Ashcaller => Missile::Fire,
                _ => Missile::Bolt,
            };
            let burst = if special == Some(Special::Fireball) { 1.3 } else { 0.0 };
            let mut marks = vec![at];
            if special == Some(Special::Volley) && level >= 3 {
                let foe = if side == Side::Keeper { Side::Heroes } else { Side::Keeper };
                let more = self.within(pos, reach + 0.5, foe);
                marks.extend(
                    more.into_iter().map(|j| Mark::Unit(self.units[j].id)).filter(|m| *m != at).take(2),
                );
            }
            for aim in marks {
                let id_ = self.issue();
                self.shots.push(Shot { id: id_, kind: missile, pos, dir, aim, by: id, side, damage, burst });
                self.events.push(Event::Loosed { id: id_, kind: missile, pos });
            }
            return;
        }
        if special == Some(Special::Slam) && ready && level >= 2 && at != Mark::Heart {
            self.units[i].cool = if self.units[i].stage == 2 { 3.5 } else { 6.0 };
            let radius = if kind == Kind::Lord { 2.4 } else { 1.7 };
            let foe = if side == Side::Keeper { Side::Heroes } else { Side::Keeper };
            self.events.push(Event::Slammed { pos: pos + dir * 0.7, radius });
            for j in self.within(pos + dir * 0.7, radius, foe) {
                let away = (self.units[j].pos - pos).normalize_or(dir);
                self.hurt(j, damage * 0.9, id, away, true);
                self.shove(j, away, 0.5);
                self.units[j].doing = Doing::Reel { left: 0.7 };
            }
            return;
        }
        match at {
            Mark::Heart => self.hurt_heart(damage),
            Mark::Unit(t) => {
                if pos.distance(there) > reach + 0.7 {
                    return;
                }
                let Some(j) = self.units.iter().position(|x| x.id == t) else { return };
                self.hurt(j, damage, id, dir, damage > 28.0);
                if special == Some(Special::Rampage) {
                    let u = &mut self.units[i];
                    if u.health < u.max_health * 0.4 {
                        u.hasted = u.hasted.max(3.0);
                    }
                }
            }
        }
    }

    pub(crate) fn missiles(&mut self) {
        for mut s in std::mem::take(&mut self.shots) {
            let to = match s.aim {
                Mark::Unit(id) => self.unit(id).filter(|u| u.alive() && !u.held()).map(|u| u.pos),
                Mark::Heart => Some(middle(self.map.heart)),
            };
            let Some(to) = to else { continue };
            let gap = to - s.pos;
            let step = if s.kind == Missile::Bolt { 11.0 } else { 7.5 } * DT;
            let hit = match s.aim {
                Mark::Unit(_) => gap.length() <= step + 0.25,
                Mark::Heart => (gap.abs() - 1.5).max_element() <= 0.1,
            };
            s.dir = gap.normalize_or(s.dir);
            if !hit {
                s.pos += s.dir * step;
                self.shots.push(s);
                continue;
            }
            self.events.push(Event::Burst { kind: s.kind, pos: s.pos, radius: s.burst });
            match s.aim {
                Mark::Heart => self.hurt_heart(s.damage),
                Mark::Unit(id) => {
                    if let Some(j) = self.units.iter().position(|u| u.id == id) {
                        self.hurt(j, s.damage, s.by, s.dir, false);
                    }
                    if s.burst > 0.0 {
                        let foe = if s.side == Side::Keeper { Side::Heroes } else { Side::Keeper };
                        for j in self.within(to, s.burst, foe) {
                            if self.units[j].id != id {
                                self.hurt(j, s.damage * 0.5, s.by, s.dir, false);
                            }
                        }
                    }
                }
            }
        }
        // Fire burns in beats, so that the numbers can be read.
        for mut f in std::mem::take(&mut self.fields) {
            let beat = (f.left / 0.5).floor() > ((f.left - DT) / 0.5).floor();
            f.left -= DT;
            for j in self.within(f.pos, f.radius, if f.theirs { Side::Keeper } else { Side::Heroes }) {
                if f.pull > 0.0 {
                    let to = (f.pos - self.units[j].pos).clamp_length_max(f.pull * DT);
                    let next = self.units[j].pos + to;
                    if self.map.open(tile(next)) {
                        self.units[j].pos = next;
                    }
                }
                if beat {
                    self.hurt(j, f.damage, 0, Vec2::Y, false);
                }
            }
            if f.left > 0.0 {
                self.fields.push(f);
            }
        }
        if let Some(b) = &mut self.banner {
            b.left -= DT;
            if b.left <= 0.0 {
                self.banner = None;
            }
        }
        self.raise_near();
    }

    /// Mourners put the freshly fallen back on their feet.
    fn raise_near(&mut self) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            let able = u.side == Side::Keeper
                && u.cool <= 0.0
                && u.level >= 2
                && !u.held()
                && self.def.creature(u.kind).special == Some(Special::RaiseDead);
            if !able {
                continue;
            }
            let (pos, level) = (u.pos, u.level);
            let near = self.bodies.iter().position(|b| {
                b.lies() && !b.breathing && b.pos.distance(pos) < 4.0 && self.map.sees(pos, b.pos)
            });
            // Only when there is somebody to send it at.
            if let Some(b) = near.filter(|_| self.invaders().any(|e| e.pos.distance(pos) < 7.0)) {
                let b = self.bodies.remove(b);
                self.units[i].cool = 14.0;
                let id = self.spawn(Kind::Skeleton, Side::Keeper, b.pos, level.saturating_sub(1).max(1));
                if let Some(s) = self.unit_mut(id) {
                    s.name = b.name;
                    s.expires = Some(40.0);
                }
                self.events.push(Event::Rose { id, pos: b.pos });
            }
        }
    }

    pub(crate) fn fell(&mut self, u: Unit) {
        let special = self.def.creature(u.kind).special;
        // Somebody whose time ran out, or who walked out, leaves nothing behind.
        let faded = u.expires.is_some_and(|e| e <= 0.0);
        self.events.push(Event::Died { id: u.id, kind: u.kind, pos: u.pos, dir: -u.dir });
        if faded {
            return;
        }
        // Under some villages nobody lies down the first time.
        let restless = u.side == Side::Heroes
            && !matches!(u.kind, Kind::Lord)
            && self.land().quirk == Quirk::Restless
            && self.rng.chance(0.35);
        if (special == Some(Special::Rise) || restless) && !u.risen && u.expires.is_none() {
            let id = self.spawn(u.kind, u.side, u.pos, u.level);
            // Whoever led the others still does.
            if let Some(l) = self.leaders.iter_mut().find(|l| **l == u.id) {
                *l = id;
            }
            if let Some(s) = self.unit_mut(id) {
                s.risen = true;
                (s.wave, s.plan, s.load, s.named, s.helped) = (u.wave, u.plan, u.load, u.named, u.helped);
                (s.name, s.temper, s.kills) = (u.name.clone(), u.temper, u.kills);
                s.health = s.max_health * 0.5;
                s.xp = u.xp;
                s.doing = Doing::Reel { left: 1.2 };
            }
            self.events.push(Event::Rose { id, pos: u.pos });
            return;
        }
        if special == Some(Special::Burst) {
            self.fields.push(Field {
                sort: Blaze::Gas,
                pos: u.pos,
                radius: 1.9,
                left: 2.5,
                total: 2.5,
                damage: 14.0 * vigour(u.level),
                pull: 0.0,
                theirs: u.side == Side::Heroes,
            });
            self.events.push(Event::Burst { kind: Missile::Curse, pos: u.pos, radius: 1.9 });
        }
        if u.side == Side::Heroes {
            self.kills += 1;
            // Their purses are theirs no longer.
            let purse = 30 + 25 * u32::from(u.level) + u.load;
            let purse = purse * if self.land().quirk == Quirk::Rich { 2 } else { 1 };
            self.earn(purse);
            self.lost_leader(&u);
            if self.invaders().next().is_none() && self.until_wave().is_some() {
                self.say("wave_done", None);
            }
            if u.kind == Kind::Lord {
                // Unless somebody has already taken the credit.
                let told = self
                    .chronicle
                    .last()
                    .is_some_and(|d| d.weight >= 4 && d.text.ends_with(&format!("brought down {}.", u.name)));
                if !told {
                    self.note(6, format!("{} fell.", u.name), Some(u.pos));
                }
                self.events.push(Event::Spoke { id: u.id, act: 3, pos: u.pos });
                if self.until_wave().is_none() {
                    self.finale = Some(CURTAIN);
                }
                self.racked |= self.tiles_of(Room::Torture) >= 6;
                // He is left where he fell, for everybody to look at.
                self.lay_out(u, false);
                return;
            }
        } else if u.kind != Kind::Imp && u.expires.is_none() && (u.level >= 3 || u.kills >= 3) {
            let who = crate::world::title(&self.def, u.kind, &u.name);
            self.say_at("fallen", Some(who), Some(u.pos));
        }
        if u.kind == Kind::Imp {
            return;
        }
        let breathing = u.side == Side::Heroes
            && self.tiles_of(Room::Torture) >= 2
            && self.map.ground(u.on()) != Ground::Lava
            && self.rng.chance(0.6);
        self.lay_out(u, breathing);
    }

    fn lay_out(&mut self, u: Unit, breathing: bool) {
        let id = self.issue();
        self.bodies.push(Body {
            id,
            was: u.id,
            kind: u.kind,
            name: u.name,
            sentence: Sentence::Turn,
            level: u.level,
            pos: u.pos,
            age: 0.0,
            breathing,
            carried: None,
            racked: None,
        });
    }
}
