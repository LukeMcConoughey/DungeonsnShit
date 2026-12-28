//! The state of a dungeon, what the Keeper can order, and one step of time.

use crate::{
    DT,
    def::{KeepDef, Kind, Room, Spell, Trap, What},
    map::{self, Dungeon, Ground, SIDES, between, middle, tile},
    path::{Walker, route},
};
use das_rules::Pcg32;
use glam::{IVec2, Vec2};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Keeper,
    Heroes,
}

/// What a unit can be seen to be doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Doing {
    Idle,
    Walk,
    /// Digging, claiming, bricking up, training: anything with a tool in it.
    Work,
    Swing {
        left: f32,
        total: f32,
        at: Mark,
    },
    Rest {
        left: f32,
        total: f32,
    },
    Sleep,
    Eat,
    Study,
    /// Between the Keeper's fingers.
    Held,
    /// Knocked about, slapped or just dropped.
    Reel {
        left: f32,
    },
}

/// What a blow is meant for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Unit(u32),
    Heart,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    None,
    Dig(IVec2),
    Claim(IVec2),
    Brace(IVec2),
    Haul(IVec2),
    /// Fetch a body, then take it somewhere.
    Fetch(u32),
    Bury(IVec2),
    Wander(IVec2),
    Eat(IVec2),
    Sleep(IVec2),
    Train(IVec2),
    Study(IVec2),
    Guard(IVec2),
    Rally(IVec2),
    Fight(Mark),
    Leave,
}

impl Goal {
    #[must_use]
    pub fn place(self) -> Option<IVec2> {
        match self {
            Self::Dig(t)
            | Self::Claim(t)
            | Self::Brace(t)
            | Self::Haul(t)
            | Self::Bury(t)
            | Self::Wander(t)
            | Self::Eat(t)
            | Self::Sleep(t)
            | Self::Train(t)
            | Self::Study(t)
            | Self::Guard(t)
            | Self::Rally(t) => Some(t),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub id: u32,
    pub kind: Kind,
    pub side: Side,
    pub pos: Vec2,
    pub dir: Vec2,
    pub health: f32,
    pub max_health: f32,
    pub level: u8,
    pub xp: f32,
    pub doing: Doing,
    pub goal: Goal,
    /// Tiles still to cross, the next one last.
    pub(crate) way: Vec<IVec2>,
    /// Until it has another thought.
    pub(crate) think: f32,
    /// Until its special can be used again.
    pub(crate) cool: f32,
    pub hasted: f32,
    pub hardened: f32,
    /// 0 to 1, and past 1 it does something about it.
    pub hunger: f32,
    pub tired: f32,
    /// How close it is to walking out.
    pub gripe: f32,
    pub lair: Option<IVec2>,
    /// Gold in its arms.
    pub load: u32,
    /// The body it is dragging.
    pub body: Option<u32>,
    pub(crate) risen: bool,
    /// Falls apart when this runs out.
    pub expires: Option<f32>,
}

impl Unit {
    #[must_use]
    pub fn alive(&self) -> bool {
        self.health > 0.0
    }

    #[must_use]
    pub fn held(&self) -> bool {
        self.doing == Doing::Held
    }

    #[must_use]
    pub fn on(&self) -> IVec2 {
        tile(self.pos)
    }
}

/// Somebody who has fallen.
#[derive(Debug, Clone)]
pub struct Body {
    pub id: u32,
    /// The unit it was.
    pub was: u32,
    pub kind: Kind,
    pub level: u8,
    pub pos: Vec2,
    pub age: f32,
    /// Not dead yet, which can be useful.
    pub breathing: bool,
    pub carried: Option<u32>,
    /// On the rack, and how far through it is.
    pub racked: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missile {
    Bolt,
    Curse,
    Fire,
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub id: u32,
    pub kind: Missile,
    pub pos: Vec2,
    pub dir: Vec2,
    pub(crate) aim: Mark,
    pub(crate) by: u32,
    pub(crate) side: Side,
    pub(crate) damage: f32,
    /// Bursts this wide.
    pub(crate) burst: f32,
}

/// Burning ground.
#[derive(Debug, Clone)]
pub struct Field {
    pub pos: Vec2,
    pub radius: f32,
    pub left: f32,
    pub total: f32,
    pub(crate) damage: f32,
    pub(crate) pull: f32,
}

#[derive(Debug, Clone)]
pub struct Boulder {
    pub id: u32,
    pub pos: Vec2,
    pub dir: Vec2,
    pub(crate) struck: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct Banner {
    pub pos: Vec2,
    pub left: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Going,
    Won,
    Lost,
}

/// What the Keeper can order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Mark a rectangle for digging, or change your mind.
    Dig {
        from: IVec2,
        to: IVec2,
        on: bool,
    },
    Build {
        room: Room,
        from: IVec2,
        to: IVec2,
    },
    /// Turns rooms and traps back into floor, for half the price.
    Sell {
        from: IVec2,
        to: IVec2,
    },
    Lay {
        trap: Trap,
        at: IVec2,
    },
    /// `level` is 1 to 3: how long the spell was held.
    Cast {
        spell: Spell,
        level: u8,
        at: Vec2,
    },
    Grab(u32),
    Drop(Vec2),
    Slap(u32),
}

/// Something for whoever is watching to show.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// These tiles look different now.
    Changed(IVec2),
    Chipped(IVec2),
    Opened(IVec2, Ground),
    Claimed(IVec2),
    Built(Room, u32),
    Struck {
        id: u32,
        by: u32,
        pos: Vec2,
        dir: Vec2,
        damage: f32,
        heavy: bool,
    },
    HeartStruck {
        damage: f32,
    },
    Loosed {
        id: u32,
        kind: Missile,
        pos: Vec2,
    },
    Burst {
        kind: Missile,
        pos: Vec2,
        radius: f32,
    },
    Died {
        id: u32,
        kind: Kind,
        pos: Vec2,
        dir: Vec2,
    },
    Slammed {
        pos: Vec2,
        radius: f32,
    },
    /// A spell, how far it was charged, where, and where else it struck.
    Cast {
        spell: Spell,
        level: u8,
        pos: Vec2,
        also: Vec<Vec2>,
    },
    Sprung {
        trap: Trap,
        at: IVec2,
    },
    Rose {
        id: u32,
        pos: Vec2,
    },
    Arrived {
        id: u32,
        pos: Vec2,
    },
    Grabbed(u32),
    Dropped {
        id: u32,
        pos: Vec2,
    },
    Slapped {
        id: u32,
        pos: Vec2,
    },
    Levelled {
        id: u32,
        pos: Vec2,
    },
    Banked {
        pos: Vec2,
        gold: u32,
    },
    Learned(What),
    /// A line for the voice, and what to put in its gap.
    Say(&'static str, Option<String>),
    Ended(Outcome),
}

pub const HAND: usize = 8;
const NEVER: f32 = f32::MAX;

pub struct Keep {
    pub def: Arc<KeepDef>,
    pub(crate) rng: Pcg32,
    /// Seconds since the start.
    pub time: f32,
    pub map: Dungeon,
    pub units: Vec<Unit>,
    pub bodies: Vec<Body>,
    pub shots: Vec<Shot>,
    pub fields: Vec<Field>,
    pub boulders: Vec<Boulder>,
    pub banner: Option<Banner>,
    pub heart: f32,
    pub heart_gold: u32,
    pub mana: f32,
    /// Units in the Keeper's hand, the last picked up last.
    pub hand: Vec<u32>,
    pub known: Vec<What>,
    /// How many things the library has worked out, and how far the next is.
    pub learned: usize,
    pub study: f32,
    pub payday: f32,
    pub(crate) arrival: f32,
    /// The next wave.
    pub wave: usize,
    pub(crate) warned: bool,
    /// Bodies buried since the last soldier rose.
    pub(crate) buried: u32,
    /// How long the heart will go on screaming.
    pub alarm: f32,
    pub outcome: Outcome,
    pub kills: u32,
    pub(crate) events: Vec<Event>,
    next: u32,
    said: std::collections::HashMap<&'static str, f32>,
}

impl Keep {
    #[must_use]
    pub fn new(def: Arc<KeepDef>, seed: u64) -> Self {
        let map = Dungeon::generate(seed, def.seam_gold);
        let mut k = Self {
            rng: Pcg32::new(seed, 97),
            time: 0.0,
            units: Vec::new(),
            bodies: Vec::new(),
            shots: Vec::new(),
            fields: Vec::new(),
            boulders: Vec::new(),
            banner: None,
            heart: def.heart_health,
            heart_gold: def.start_gold,
            mana: def.start_mana,
            hand: Vec::new(),
            known: def.known.clone(),
            learned: 0,
            study: 0.0,
            payday: def.payday,
            arrival: def.arrival,
            wave: 0,
            warned: false,
            buried: 0,
            alarm: 0.0,
            outcome: Outcome::Going,
            kills: 0,
            events: Vec::new(),
            next: 1,
            said: std::collections::HashMap::new(),
            map,
            def,
        };
        for i in 0..k.def.start_imps {
            let at = middle(k.map.heart) + Vec2::from_angle(i as f32 * 1.6 + 0.8) * 2.4;
            k.spawn(Kind::Imp, Side::Keeper, at, 1);
        }
        k.say("welcome", None);
        k
    }

    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn issue(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    /// The voice does not repeat itself for a while.
    pub(crate) fn say(&mut self, line: &'static str, gap: Option<String>) {
        let quiet = match line {
            "hungry" | "no_lair" | "gold_full" => 60.0,
            "heart" => 25.0,
            "slap" => 40.0,
            "no_gold" | "no_mana" => 4.0,
            "arrived" => 30.0,
            _ => 0.0,
        };
        if self.said.get(line).is_some_and(|t| self.time - t < quiet) {
            return;
        }
        self.said.insert(line, self.time);
        self.events.push(Event::Say(line, gap));
    }

    pub fn spawn(&mut self, kind: Kind, side: Side, pos: Vec2, level: u8) -> u32 {
        let id = self.issue();
        let health = self.def.creature(kind).health * vigour(level);
        self.units.push(Unit {
            id,
            kind,
            side,
            pos,
            dir: Vec2::Y,
            health,
            max_health: health,
            level,
            xp: 0.0,
            doing: Doing::Idle,
            goal: Goal::None,
            way: Vec::new(),
            think: 0.0,
            cool: 0.0,
            hasted: 0.0,
            hardened: 0.0,
            hunger: 0.0,
            tired: 0.0,
            gripe: 0.0,
            lair: None,
            load: 0,
            body: None,
            risen: false,
            expires: None,
        });
        id
    }

    #[must_use]
    pub fn unit(&self, id: u32) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id)
    }

    pub(crate) fn unit_mut(&mut self, id: u32) -> Option<&mut Unit> {
        self.units.iter_mut().find(|u| u.id == id)
    }

    /// Minions, not counting imps or anything raised for the moment.
    pub fn minions(&self) -> impl Iterator<Item = &Unit> {
        self.units
            .iter()
            .filter(|u| u.side == Side::Keeper && u.kind != Kind::Imp && u.expires.is_none() && u.alive())
    }

    #[must_use]
    pub fn imps(&self) -> usize {
        self.units.iter().filter(|u| u.kind == Kind::Imp && u.alive()).count()
    }

    pub fn invaders(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|u| u.side == Side::Heroes && u.alive())
    }

    #[must_use]
    pub fn knows(&self, w: What) -> bool {
        self.known.contains(&w)
    }

    #[must_use]
    pub fn tiles_of(&self, r: Room) -> u32 {
        self.map.count(Ground::Room(r))
    }

    #[must_use]
    pub fn gold(&self) -> u32 {
        self.heart_gold
            + Dungeon::tiles()
                .map(|t| self.map.get(t))
                .filter(|c| c.ground == Ground::Room(Room::Hoard))
                .map(|c| c.gold)
                .sum::<u32>()
    }

    /// Takes gold from wherever it is, or nothing if there is not enough.
    pub(crate) fn spend(&mut self, mut n: u32) -> bool {
        if self.gold() < n {
            return false;
        }
        // The hoard first: what lies in the heart is safe.
        for t in Dungeon::tiles() {
            if n == 0 {
                break;
            }
            if self.map.ground(t) != Ground::Room(Room::Hoard) {
                continue;
            }
            if let Some(c) = self.map.cell(t)
                && c.gold > 0
            {
                let take = c.gold.min(n);
                c.gold -= take;
                n -= take;
                self.events.push(Event::Changed(t));
            }
        }
        self.heart_gold -= n;
        true
    }

    /// Puts gold on a tile of the hoard, or by the heart. Answers with what did not fit.
    pub(crate) fn bank(&mut self, at: Option<IVec2>, n: u32) -> u32 {
        let cap = self.def.hoard_per_tile;
        let (left, pos) = if let Some(t) = at {
            let Some(c) = self.map.cell(t) else { return n };
            let fits = n.min(cap - c.gold.min(cap));
            c.gold += fits;
            self.events.push(Event::Changed(t));
            (n - fits, middle(t))
        } else {
            let fits = n.min(self.def.heart_gold - self.heart_gold.min(self.def.heart_gold));
            self.heart_gold += fits;
            (n - fits, middle(self.map.heart))
        };
        if left < n {
            self.events.push(Event::Banked { pos, gold: n - left });
        }
        left
    }

    /// Mana gained each second.
    #[must_use]
    pub fn income(&self) -> f32 {
        self.def.mana_base + self.def.mana_per_tile * self.map.claimed() as f32
    }

    /// What building a room there would cost, and on how many tiles.
    #[must_use]
    pub fn quote(&self, room: Room, from: IVec2, to: IVec2) -> (u32, u32) {
        let n = between(from, to).filter(|t| self.map.ground(*t) == Ground::Floor).count() as u32;
        (n * self.def.room(room).cost, n)
    }

    pub fn command(&mut self, c: Command) {
        if self.outcome != Outcome::Going {
            return;
        }
        match c {
            Command::Dig { from, to, on } => {
                for t in between(from, to) {
                    if let Some(c) = self.map.cell(t)
                        && c.ground.diggable()
                        && c.marked != on
                    {
                        c.marked = on;
                        self.events.push(Event::Changed(t));
                    }
                }
            }
            Command::Build { room, from, to } => self.build(room, from, to),
            Command::Sell { from, to } => self.sell(from, to),
            Command::Lay { trap, at } => {
                let cost = self.def.trap(trap).cost;
                let free = self.map.get(at).ground == Ground::Floor && self.map.get(at).trap.is_none();
                if !self.knows(What::Trap(trap)) || !free {
                    return;
                }
                if !self.spend(cost) {
                    self.say("no_gold", None);
                } else if let Some(c) = self.map.cell(at) {
                    c.trap = Some(trap);
                    c.rest = 0.0;
                    self.events.push(Event::Changed(at));
                }
            }
            Command::Cast { spell, level, at } => self.cast(spell, level.clamp(1, 3), at),
            Command::Grab(id) => {
                if self.hand.len() >= HAND {
                    return;
                }
                if let Some(u) = self.unit_mut(id)
                    && u.side == Side::Keeper
                    && u.alive()
                    && !u.held()
                {
                    u.doing = Doing::Held;
                    u.goal = Goal::None;
                    u.way.clear();
                    let body = u.body.take();
                    self.release(body);
                    self.hand.push(id);
                    self.events.push(Event::Grabbed(id));
                }
            }
            Command::Drop(at) => self.drop_at(at),
            Command::Slap(id) => {
                let Some(u) = self.unit_mut(id) else { return };
                if u.side != Side::Keeper || !u.alive() || u.held() {
                    return;
                }
                u.hasted = u.hasted.max(12.0);
                u.gripe += if u.kind == Kind::Imp { 0.0 } else { 0.10 };
                u.doing = Doing::Reel { left: 0.35 };
                // It never quite kills them. That would be wasteful.
                u.health = (u.health - u.max_health * 0.08).max(1.0);
                let pos = u.pos;
                self.events.push(Event::Slapped { id, pos });
                self.say("slap", None);
            }
        }
    }

    fn drop_at(&mut self, at: Vec2) {
        let t = tile(at);
        // Only onto ground that is yours.
        if !matches!(self.map.ground(t), Ground::Floor | Ground::Room(_)) {
            return;
        }
        let Some(id) = self.hand.pop() else { return };
        let room = self.map.ground(t);
        let Some(u) = self.unit_mut(id) else { return };
        u.pos = at;
        u.doing = Doing::Reel { left: 0.45 };
        u.think = 0.0;
        u.way.clear();
        // It takes the hint.
        u.goal = match room {
            Ground::Room(Room::Larder) => Goal::Eat(t),
            Ground::Room(Room::Lair) => Goal::Sleep(t),
            Ground::Room(Room::Training) => Goal::Train(t),
            Ground::Room(Room::Library) => Goal::Study(t),
            Ground::Room(Room::Guard) => Goal::Guard(t),
            _ => Goal::None,
        };
        if u.kind == Kind::Imp {
            u.goal = Goal::None;
        } else if room == Ground::Room(Room::Larder) {
            u.hunger = u.hunger.max(0.6);
        } else if room == Ground::Room(Room::Lair) {
            u.tired = u.tired.max(0.6);
        }
        self.events.push(Event::Dropped { id, pos: at });
    }

    pub(crate) fn release(&mut self, body: Option<u32>) {
        if let Some(b) = body.and_then(|id| self.bodies.iter_mut().find(|b| b.id == id)) {
            b.carried = None;
        }
    }

    /// Walks along the way it has. True once there is none left.
    pub(crate) fn walk(&mut self, i: usize) -> bool {
        let u = &self.units[i];
        let Some(next) = u.way.last().copied() else { return true };
        let ground = self.map.ground(next);
        if !ground.open() {
            // Heroes make their own way. Anyone else has to think again.
            if u.side == Side::Heroes && ground.diggable() {
                self.breach(i, next);
            } else {
                self.units[i].way.clear();
                self.units[i].think = 0.0;
            }
            return false;
        }
        // A little to one side, or crowds walk in single file.
        let lane = ((u.id % 5) as f32 - 2.0) * 0.11;
        let goal = middle(next) + Vec2::new(lane, -lane);
        let to = goal - u.pos;
        let slow = if self.map.ground(u.on()) == Ground::Water { 0.6 } else { 1.0 };
        let burden = if u.body.is_some() { 0.6 } else { 1.0 };
        let haste = if u.hasted > 0.0 { 1.5 } else { 1.0 };
        let step = self.def.creature(u.kind).speed * slow * burden * haste * DT;
        let u = &mut self.units[i];
        u.doing = Doing::Walk;
        if to.length() <= step.max(0.06) {
            u.pos = goal;
            u.way.pop();
        } else {
            u.dir = to.normalize();
            u.pos += u.dir * step;
        }
        u.way.is_empty()
    }

    /// Sends a unit to the nearest tile that will do. False if there is no way.
    pub(crate) fn send(&mut self, i: usize, want: impl FnMut(IVec2) -> bool) -> bool {
        let u = &self.units[i];
        let who = if u.side == Side::Heroes { Walker::Invader } else { Walker::Minion };
        match route(&self.map, u.on(), who, want) {
            Some(mut way) => {
                way.reverse();
                self.units[i].way = way;
                true
            }
            None => false,
        }
    }

    /// How many units mean to use a tile.
    pub(crate) fn taken(&self, t: IVec2, not: u32) -> usize {
        self.units.iter().filter(|u| u.id != not && u.alive() && u.goal.place() == Some(t)).count()
    }

    fn separate(&mut self) {
        for i in 0..self.units.len() {
            for j in i + 1..self.units.len() {
                let (a, b) = (&self.units[i], &self.units[j]);
                let gap = a.pos - b.pos;
                if gap.length_squared() > 0.11 || a.held() || b.held() || !a.alive() || !b.alive() {
                    continue;
                }
                let still = |u: &Unit| matches!(u.doing, Doing::Sleep | Doing::Work | Doing::Study);
                let away = if gap == Vec2::ZERO { Vec2::from_angle(a.id as f32) } else { gap.normalize() };
                let push = away * (0.332 - gap.length()) * 0.35;
                let (ap, bp) = (a.pos + push, b.pos - push);
                if !still(a) && self.map.open(tile(ap)) {
                    self.units[i].pos = ap;
                }
                if !still(&self.units[j]) && self.map.open(tile(bp)) {
                    self.units[j].pos = bp;
                }
            }
        }
    }

    pub fn step(&mut self) {
        if self.outcome != Outcome::Going {
            return;
        }
        self.time += DT;
        self.mana = (self.mana + self.income() * DT).min(self.def.mana_cap);
        self.alarm = (self.alarm - DT).max(0.0);
        self.works();
        for i in 0..self.units.len() {
            let u = &mut self.units[i];
            for t in [&mut u.hasted, &mut u.hardened, &mut u.cool, &mut u.think] {
                *t = (*t - DT).max(0.0);
            }
            if let Some(left) = &mut u.expires {
                *left -= DT;
                if *left <= 0.0 {
                    u.health = 0.0;
                }
            }
            if !u.alive() || u.held() {
                continue;
            }
            match &mut u.doing {
                Doing::Reel { left } => {
                    *left -= DT;
                    if *left <= 0.0 {
                        u.doing = Doing::Idle;
                    }
                }
                Doing::Rest { left, .. } => {
                    *left -= DT;
                    if *left <= 0.0 {
                        u.doing = Doing::Idle;
                    }
                }
                Doing::Swing { left, at, .. } => {
                    *left -= DT;
                    let at = *at;
                    if *left <= 0.0 {
                        self.land(i, at);
                    }
                }
                _ => match (u.side, u.kind) {
                    (Side::Keeper, Kind::Imp) => self.imp(i),
                    (Side::Keeper, _) => self.minion(i),
                    (Side::Heroes, _) => self.hero(i),
                },
            }
        }
        self.missiles();
        self.separate();
        self.bury();
        self.arrivals();
        self.waves();
        if self.heart <= 0.0 {
            self.end(Outcome::Lost);
        }
    }

    pub(crate) fn end(&mut self, o: Outcome) {
        if self.outcome == Outcome::Going {
            self.outcome = o;
            self.say(if o == Outcome::Won { "won" } else { "lost" }, None);
            self.events.push(Event::Ended(o));
        }
    }

    /// Clears away the dead.
    fn bury(&mut self) {
        let dead: Vec<Unit> = {
            let (live, dead) = std::mem::take(&mut self.units).into_iter().partition(Unit::alive);
            self.units = live;
            dead
        };
        for u in dead {
            self.hand.retain(|h| *h != u.id);
            self.release(u.body);
            self.fell(u);
        }
        for b in &mut self.bodies {
            b.age += DT;
        }
        let lasts = |b: &Body| if b.breathing { 45.0 } else { 70.0 };
        let gone: Vec<u32> = self
            .bodies
            .iter()
            .filter(|b| b.age > lasts(b) && b.carried.is_none() && b.racked.is_none())
            .map(|b| b.id)
            .collect();
        self.bodies.retain(|b| !gone.contains(&b.id));
    }

    fn arrivals(&mut self) {
        self.arrival -= DT;
        if self.arrival > 0.0 {
            return;
        }
        self.arrival = self.def.arrival;
        if !self.map.portal_open() {
            return;
        }
        self.say_once("portal");
        if self.minions().count() >= self.def.max_minions {
            return;
        }
        let beds = self.tiles_of(Room::Lair) as usize;
        let sleepers = self.minions().filter(|u| !self.def.creature(u.kind).undead).count();
        let ready: Vec<Kind> = self
            .def
            .creatures
            .iter()
            .filter(|c| !c.needs.is_empty() && !c.undead && beds > sleepers)
            .filter(|c| c.needs.iter().all(|(r, n)| self.tiles_of(*r) >= *n))
            .map(|c| c.kind)
            .collect();
        // Whoever there is fewest of is likeliest to hear of the vacancy.
        let mut best = None;
        for k in ready {
            let score = self.minions().filter(|u| u.kind == k).count() as f32 + self.rng.unit() * 2.0;
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, k));
            }
        }
        if let Some((_, kind)) = best {
            let pos = middle(self.map.portal);
            let id = self.spawn(kind, Side::Keeper, pos, 1);
            self.events.push(Event::Arrived { id, pos });
            self.say("arrived", None);
        }
    }

    pub(crate) fn say_once(&mut self, line: &'static str) {
        if !self.said.contains_key(line) {
            self.say(line, None);
        }
    }

    /// Seconds until heroes come, if any more are coming.
    #[must_use]
    pub fn until_wave(&self) -> Option<f32> {
        self.def.waves.get(self.wave).map(|w| (w.at - self.time).max(0.0))
    }

    fn waves(&mut self) {
        let Some(w) = self.def.waves.get(self.wave) else {
            if self.invaders().next().is_none() {
                self.end(Outcome::Won);
            }
            return;
        };
        let (left, party) = (w.at - self.time, w.party.clone());
        if left < 25.0 && !self.warned {
            self.warned = true;
            self.say("warning", None);
        }
        if left > 0.0 {
            return;
        }
        self.warned = false;
        let gate = self.map.gates[self.wave % self.map.gates.len()];
        self.wave += 1;
        let mut n = 0;
        for (kind, count, level) in party {
            for _ in 0..count {
                let at = middle(gate) + Vec2::from_angle(n as f32 * 2.4) * (0.3 + (n % 3) as f32 * 0.35);
                self.spawn(kind, Side::Heroes, at, level);
                n += 1;
            }
        }
        self.say(if self.wave == self.def.waves.len() { "lord" } else { "wave" }, None);
    }

    /// Whether a tile touches ground that is yours, or water. An imp that has
    /// waded across may carry on claiming on the far side.
    pub(crate) fn beside_yours(&self, t: IVec2) -> bool {
        SIDES.iter().map(|d| self.map.ground(t + *d)).any(|g| g.yours() || g == Ground::Water)
    }

    #[must_use]
    pub fn first_unlearned(&self) -> Option<(What, f32)> {
        self.def.research.get(self.learned).map(|r| (r.what, (self.study / r.study).min(1.0)))
    }
}

/// How much more of everything a level brings.
#[must_use]
pub fn vigour(level: u8) -> f32 {
    1.0 + 0.20 * f32::from(level.max(1) - 1)
}

/// Experience needed to leave a level.
#[must_use]
pub fn lesson(level: u8) -> f32 {
    if level >= 10 { NEVER } else { 22.0 + 14.0 * f32::from(level) }
}

pub(crate) fn beside_heart(d: &Dungeon, t: IVec2) -> bool {
    let gap = (t - d.heart).abs();
    gap.max_element() == 2 && map::SIDES.iter().any(|s| d.ground(t + *s) == Ground::Heart)
}
