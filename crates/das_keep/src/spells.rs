//! What the Keeper can do in person. Each spell has three strengths, for
//! holding it once, twice or three times as long.

use crate::{
    def::{Kind, Spell, What},
    map::{Ground, middle, square, tile},
    world::{Banner, Blaze, Doing, Event, Field, Goal, Keep, Side},
};
use glam::Vec2;

impl Keep {
    /// How wide a spell reaches at a strength. Whoever draws the cursor asks too.
    #[must_use]
    pub fn width(spell: Spell, level: u8) -> f32 {
        let i = usize::from(level.clamp(1, 3)) - 1;
        match spell {
            Spell::Imp | Spell::Rally => 0.6,
            Spell::Bolt => [0.9, 1.0, 3.6][i],
            Spell::Mend => [1.6, 2.8, 4.0][i],
            Spell::Frenzy => [1.8, 3.2, 5.0][i],
            Spell::CaveIn => [1.4, 2.0, 2.8][i],
            Spell::Raise => [2.4, 3.2, 4.2][i],
            Spell::Hellmouth => [1.5, 2.2, 3.0][i],
        }
    }

    /// Whether a spell can be put there.
    #[must_use]
    pub fn reaches(&self, spell: Spell, at: Vec2) -> bool {
        let g = self.map.ground(tile(at));
        match spell {
            Spell::Imp => matches!(g, Ground::Floor | Ground::Room(_)),
            // The roof needs somewhere to fall, and the banner somewhere to stand.
            Spell::CaveIn | Spell::Rally => g.open() || g == Ground::Lava,
            // The rest work around the heart too, which is where they are needed most.
            _ => g.open() || matches!(g, Ground::Lava | Ground::Heart),
        }
    }

    pub(crate) fn cast(&mut self, spell: Spell, level: u8, at: Vec2) {
        if !self.knows(What::Spell(spell)) || !self.reaches(spell, at) {
            return;
        }
        let price = self.price(spell, level);
        if self.mana < price {
            self.say("no_mana", None);
            return;
        }
        self.mana -= price;
        let radius = Self::width(spell, level);
        let i = usize::from(level) - 1;
        let mut also = Vec::new();
        match spell {
            Spell::Imp => {
                for n in 0..level {
                    let off = if n == 0 { Vec2::ZERO } else { Vec2::from_angle(f32::from(n) * 2.6) * 0.35 };
                    let id = self.spawn(Kind::Imp, Side::Keeper, at + off, 1);
                    if level == 3
                        && let Some(u) = self.unit_mut(id)
                    {
                        u.hasted = 90.0;
                    }
                }
            }
            Spell::Bolt => {
                let mut struck = Vec::new();
                match level {
                    3 => {
                        // Half of them find somebody. The rest are for show.
                        for n in 0..12 {
                            let near = self.within(at, radius, Side::Heroes);
                            let p = if n % 2 == 0 && !near.is_empty() {
                                self.units[near[self.rng.below(near.len() as u32) as usize]].pos
                            } else {
                                let a = self.rng.range_f32(0.0, std::f32::consts::TAU);
                                at + Vec2::from_angle(a) * radius * self.rng.unit().sqrt()
                            };
                            also.push(p);
                            struck.extend(self.within(p, 0.8, Side::Heroes).into_iter().map(|j| (j, 48.0)));
                        }
                    }
                    _ => {
                        let mut from = at;
                        for _ in 0..if level == 2 { 5 } else { 1 } {
                            let reach = if from == at { radius } else { 3.2 };
                            let next = self
                                .within(from, reach, Side::Heroes)
                                .into_iter()
                                .find(|j| struck.iter().all(|(s, _)| s != j));
                            let Some(j) = next else { break };
                            struck.push((j, 62.0));
                            from = self.units[j].pos;
                            also.push(from);
                        }
                    }
                }
                for (j, damage) in struck {
                    self.hurt(j, damage, 0, Vec2::Y, true);
                    self.units[j].doing = Doing::Reel { left: 0.35 };
                }
            }
            Spell::Mend => {
                for j in self.within(at, radius, Side::Keeper) {
                    let u = &mut self.units[j];
                    u.health = (u.health + u.max_health * [0.45, 0.6, 1.0][i]).min(u.max_health);
                    if level == 3 {
                        u.hardened = 15.0;
                    }
                    also.push(u.pos);
                }
            }
            Spell::Frenzy => {
                let who = if level == 3 { 200.0 } else { radius };
                for j in self.within(at, who, Side::Keeper) {
                    let u = &mut self.units[j];
                    u.hasted = u.hasted.max([12.0, 18.0, 22.0][i]);
                    also.push(u.pos);
                }
            }
            Spell::Rally => {
                self.banner = Some(Banner { pos: at, left: 22.0 });
                for u in &mut self.units {
                    let able = u.side == Side::Keeper && u.kind != Kind::Imp && u.alive() && !u.held();
                    if !able {
                        continue;
                    }
                    u.think = 0.0;
                    if !matches!(u.goal, Goal::Fight(_)) {
                        u.goal = Goal::None;
                        u.way.clear();
                        if !matches!(u.doing, Doing::Reel { .. }) {
                            u.doing = Doing::Idle;
                        }
                    }
                    if level >= 2 {
                        u.hasted = u.hasted.max(12.0);
                    }
                    if level == 3 {
                        also.push(u.pos);
                        u.pos = at + Vec2::from_angle(u.id as f32 * 2.4) * 0.45;
                        u.doing = Doing::Reel { left: 0.4 };
                    }
                }
            }
            Spell::CaveIn => {
                for j in self.within(at, radius, Side::Heroes) {
                    self.hurt(j, [70.0, 105.0, 160.0][i], 0, Vec2::Y, true);
                    self.units[j].doing = Doing::Reel { left: [1.2, 1.8, 2.5][i] };
                }
                if level == 3 {
                    let c = tile(at);
                    for t in square(c, 1) {
                        // Not on anybody's head: they were only just hit with it.
                        let clear = !self.units.iter().any(|u| u.on() == t && u.alive() && !u.held())
                            && !self.bodies.iter().any(|b| tile(b.pos) == t);
                        if clear && matches!(self.map.ground(t), Ground::Path | Ground::Floor | Ground::Water)
                        {
                            self.map.put(t, Ground::Earth);
                            self.events.push(Event::Changed(t));
                        }
                    }
                }
            }
            Spell::Raise => {
                let near: Vec<usize> = (0..self.bodies.len())
                    .rev()
                    .filter(|b| {
                        self.bodies[*b].pos.distance(at) <= radius
                            && self.bodies[*b].racked.is_none()
                            && self.bodies[*b].kind != Kind::Lord
                    })
                    .collect();
                for b in near {
                    let b = self.bodies.remove(b);
                    let strong = b.level.max(1) + [0, 1, 2][i];
                    let full = self.minions().count() >= self.def.max_minions;
                    let id = self.spawn(Kind::Skeleton, Side::Keeper, b.pos, strong);
                    if let Some(u) = self.unit_mut(id) {
                        u.name = b.name;
                        u.expires = if i == 2 && !full { None } else { Some([60.0, 100.0, 180.0][i]) };
                    }
                    also.push(b.pos);
                    self.events.push(Event::Rose { id, pos: b.pos });
                }
            }
            Spell::Hellmouth => {
                let lasts = [5.0, 6.0, 7.5][i] * self.kindling();
                self.fields.push(Field {
                    sort: Blaze::Hell(level),
                    pos: middle(tile(at)),
                    radius,
                    left: lasts,
                    total: lasts,
                    damage: [16.0, 20.0, 26.0][i],
                    pull: if level == 3 { 1.7 } else { 0.0 },
                    theirs: false,
                });
            }
        }
        self.events.push(Event::Cast { spell, level, pos: at, also });
    }
}
