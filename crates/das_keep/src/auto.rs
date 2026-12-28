//! A Keeper who is not very imaginative: plays the game by itself, for tests,
//! balance and screenshots.

use crate::{
    def::{Kind, Room, Spell, What},
    map::{Dungeon, Ground, between, middle, square},
    world::{Command, Keep, Side},
};
use glam::IVec2;

/// What to build, in what order, and how big.
const PLANS: [(Room, i32, i32); 11] = [
    (Room::Lair, 3, 3),
    (Room::Larder, 3, 3),
    (Room::Hoard, 3, 3),
    (Room::Training, 3, 3),
    (Room::Library, 3, 3),
    (Room::Guard, 2, 2),
    (Room::Lair, 3, 4),
    (Room::Training, 3, 3),
    (Room::Graveyard, 3, 3),
    (Room::Torture, 3, 2),
    (Room::Hoard, 3, 3),
];

#[derive(Default)]
pub struct Auto {
    /// Leaves the fighting to the minions.
    pub idle: bool,
    next: f32,
    plan: usize,
    /// Dug, or being dug, for the current plan.
    site: Option<(IVec2, IVec2)>,
    joined: bool,
    seams: f32,
}

impl Auto {
    /// Orders for this moment.
    pub fn think(&mut self, k: &Keep) -> Vec<Command> {
        let mut out = Vec::new();
        if k.time < self.next {
            return out;
        }
        self.next = k.time + 0.5;
        if !self.joined {
            self.joined = true;
            corridor(k, k.map.portal, &mut out);
        }
        self.build(k, &mut out);
        if k.time > self.seams {
            self.seams = k.time + 25.0;
            // One more seam than there are hands is plenty.
            if let Some(t) = Dungeon::tiles()
                .filter(|t| k.map.ground(*t) == Ground::Gold && !k.map.get(*t).marked)
                .min_by_key(|t| (*t - k.map.heart).length_squared())
            {
                for s in square(t, 2).filter(|s| k.map.ground(*s) == Ground::Gold) {
                    out.push(Command::Dig { from: s, to: s, on: true });
                }
                corridor(k, t, &mut out);
            }
        }
        if k.topic.is_none()
            && let Some(w) = k.offer().first()
        {
            out.push(Command::Study(*w));
        }
        self.defend(k, &mut out);
        out
    }

    fn build(&mut self, k: &Keep, out: &mut Vec<Command>) {
        let Some((room, w, h)) = PLANS.get(self.plan).copied() else { return };
        if !k.knows(What::Room(room)) {
            return;
        }
        let Some((a, b)) = self.site else {
            if k.gold() < 300 && self.plan > 0 {
                return;
            }
            if let Some(site) = plot(k, w, h) {
                self.site = Some(site);
                out.push(Command::Dig { from: site.0, to: site.1, on: true });
                corridor(k, (site.0 + site.1) / 2, out);
            }
            return;
        };
        let ready = between(a, b).all(|t| k.map.ground(t).yours());
        if ready && k.gold() >= k.quote(room, a, b).0 {
            out.push(Command::Build { room, from: a, to: b });
            self.site = None;
            self.plan += 1;
        } else {
            // Bracing imps may have got there first.
            out.push(Command::Dig { from: a, to: b, on: true });
        }
    }

    fn defend(&self, k: &Keep, out: &mut Vec<Command>) {
        if k.imps() < 5 + k.wave && k.mana > 130.0 && k.invaders().next().is_none() {
            out.push(Command::Cast {
                spell: Spell::Imp,
                level: 1,
                at: middle(k.map.heart + IVec2::new(0, 2)),
            });
        }
        if self.idle {
            return;
        }
        let near = |t: IVec2| {
            k.map.ground(t).yours() || crate::map::SIDES.iter().any(|d| k.map.ground(t + *d).yours())
        };
        let Some(foe) = k.invaders().find(|u| near(u.on())) else { return };
        let at = foe.pos;
        let crowd = k.within(at, 2.5, Side::Heroes).len();
        let friends = k.within(at, 3.0, Side::Keeper);
        let rich = |s: Spell, level: u8| k.knows(What::Spell(s)) && k.mana >= k.price(s, level);
        if k.banner.is_none() && rich(Spell::Rally, 1) && k.minions().count() > 1 {
            out.push(Command::Cast { spell: Spell::Rally, level: 1, at });
        } else if crowd >= 3 && rich(Spell::Hellmouth, 2) {
            out.push(Command::Cast { spell: Spell::Hellmouth, level: 2, at });
        } else if crowd >= 3 && rich(Spell::CaveIn, 2) {
            out.push(Command::Cast { spell: Spell::CaveIn, level: 2, at });
        } else if crowd >= 3 && rich(Spell::Bolt, 2) {
            out.push(Command::Cast { spell: Spell::Bolt, level: 2, at });
        } else if friends.iter().filter(|i| k.units[**i].health < k.units[**i].max_health * 0.5).count() > 1
            && rich(Spell::Mend, 1)
        {
            out.push(Command::Cast { spell: Spell::Mend, level: 1, at });
        } else if rich(Spell::Bolt, 1) {
            out.push(Command::Cast { spell: Spell::Bolt, level: 1, at });
        }
    }
}

/// Marks a way from the heart to somewhere.
fn corridor(k: &Keep, to: IVec2, out: &mut Vec<Command>) {
    let d = &k.map;
    // The same search heroes use, so crag and lava are gone round.
    let way = crate::path::route(d, d.heart + IVec2::new(0, 2), crate::path::Walker::Invader, |t| t == to);
    for t in way.into_iter().flatten().filter(|t| d.ground(*t).diggable()) {
        out.push(Command::Dig { from: t, to: t, on: true });
    }
}

/// The nearest rectangle to the heart that is only earth, with earth round it.
fn plot(k: &Keep, w: i32, h: i32) -> Option<(IVec2, IVec2)> {
    let size = IVec2::new(w - 1, h - 1);
    Dungeon::tiles()
        .filter(|a| {
            between(*a, *a + size).all(|t| matches!(k.map.ground(t), Ground::Earth | Ground::Wall))
                && between(*a - 1, *a + size + 1).all(|t| {
                    !matches!(
                        k.map.ground(t),
                        Ground::Room(_) | Ground::Heart | Ground::Portal | Ground::Lava | Ground::Water
                    )
                })
        })
        .min_by_key(|a| (*a * 2 + size - k.map.heart * 2).length_squared())
        .map(|a| (a, a + size))
}

/// What a finished game looked like.
#[derive(Debug, Clone)]
pub struct Report {
    pub won: bool,
    pub minutes: f32,
    pub wave: usize,
    pub kills: u32,
    pub minions: usize,
    pub gold: u32,
    pub heart: f32,
    pub learned: usize,
    pub escaped: usize,
}

/// Plays a whole game without anybody watching.
#[must_use]
pub fn play(def: std::sync::Arc<crate::KeepDef>, charter: crate::Charter, limit: f32, idle: bool) -> Report {
    let mut k = Keep::found(def, charter);
    let mut auto = Auto { idle, ..Auto::default() };
    while k.outcome == crate::Outcome::Going && k.time < limit {
        for c in auto.think(&k) {
            k.command(c);
        }
        k.step();
        k.drain_events();
    }
    Report {
        won: k.outcome == crate::Outcome::Won,
        minutes: k.time / 60.0,
        wave: k.wave,
        kills: k.kills,
        minions: k.minions().filter(|u| u.kind != Kind::Imp).count(),
        gold: k.gold(),
        heart: k.heart,
        learned: k.known.len() - k.def.known.len(),
        escaped: k.escaped.len(),
    }
}
