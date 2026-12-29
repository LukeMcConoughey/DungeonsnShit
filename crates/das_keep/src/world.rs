//! The state of a dungeon, what the Keeper can order, and one step of time.

use crate::{
    DT,
    def::{KeepDef, Kind, Land, Party, Quirk, Room, Spell, Stat, Temper, Trap, What},
    map::{self, Dungeon, Ground, SIDES, between, middle, tile},
    path::{Walker, route},
};
use das_rules::Pcg32;
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Keeper,
    Heroes,
}

/// What a unit can be seen to be doing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Mark {
    Unit(u32),
    Heart,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
    /// Heroes only: help themselves to the hoard, burn a room, and run.
    Loot(IVec2),
    Burn(IVec2),
    Flee,
}

/// What a hero came for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plan {
    Heart,
    Loot,
    Burn,
    /// Archers and mourners before anybody else.
    Hunt,
    /// Out, by the nearest gate.
    Flee,
}

/// What becomes of whoever is on the rack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sentence {
    Turn,
    Ransom,
    Bleed,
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
            | Self::Loot(t)
            | Self::Burn(t)
            | Self::Rally(t) => Some(t),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub kind: Kind,
    pub name: Arc<str>,
    pub temper: Temper,
    pub side: Side,
    pub kills: u32,
    /// Kills by others of somebody it had a hand in.
    #[serde(default)]
    pub helped: u32,
    /// Whether it has been given a second name.
    #[serde(default)]
    pub named: bool,
    /// Who has hurt it, the last few of them.
    #[serde(default)]
    pub(crate) blame: [u32; 5],
    pub plan: Plan,
    /// How many of a Lord's three acts it is into.
    pub stage: u8,
    /// Which attack it came with.
    pub(crate) wave: usize,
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
    /// The land it used to be Lord of.
    pub lord: Option<usize>,
    /// Until a Lord can do what Lords do again.
    pub(crate) power: f32,
    /// How long it has been after somebody. Below zero it has given up for now.
    pub(crate) chase: f32,
}

/// Kills before a minion is called something for it. Two that it helped with are worth one.
pub(crate) const FAME: u32 = 5;
/// What the family of a Lord sends down for every land.
pub const STIPEND: u32 = 900;
/// How much stronger the heart is for each Lord it was given.
pub const BLOOD: f32 = 0.12;
/// How much of what was read is still of use for another study.
pub const NOTES: f32 = 0.5;

/// Somebody who comes along from one land to the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Follower {
    pub name: String,
    pub kind: Kind,
    pub level: u8,
    pub temper: Temper,
    pub kills: u32,
    /// The land it used to be Lord of.
    pub lord: Option<usize>,
}

impl Follower {
    /// What becomes of a Lord on the rack.
    #[must_use]
    pub fn turned(name: &str, land: usize) -> Self {
        let (kind, temper) = (Kind::Knight, Temper::Sour);
        Self { name: name.to_owned(), kind, level: 5, temper, kills: 0, lord: Some(land) }
    }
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Body {
    pub id: u32,
    /// The unit it was.
    pub was: u32,
    pub kind: Kind,
    pub name: Arc<str>,
    pub sentence: Sentence,
    pub level: u8,
    pub pos: Vec2,
    pub age: f32,
    /// Not dead yet, which can be useful.
    pub breathing: bool,
    pub carried: Option<u32>,
    /// On the rack, and how far through it is.
    pub racked: Option<f32>,
}

impl Body {
    /// Whether it is there for the taking. Nobody takes a Lord.
    pub(crate) fn lies(&self) -> bool {
        self.carried.is_none() && self.racked.is_none() && self.kind != Kind::Lord
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Missile {
    Bolt,
    Curse,
    Fire,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// What is wrong with a patch of ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blaze {
    /// A mouth, and how far it was charged.
    Hell(u8),
    Vent,
    /// What was inside a Bloater.
    Gas,
    /// Lit by somebody with principles.
    Arson,
}

/// Burning ground.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Field {
    pub sort: Blaze,
    pub pos: Vec2,
    pub radius: f32,
    pub left: f32,
    pub total: f32,
    pub(crate) damage: f32,
    pub(crate) pull: f32,
    /// Lit by heroes, so it burns yours.
    pub theirs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Boulder {
    pub id: u32,
    pub pos: Vec2,
    pub dir: Vec2,
    pub(crate) struck: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Banner {
    pub pos: Vec2,
    pub left: f32,
}

/// What a Lord plants to be healed by.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Standard {
    pub pos: Vec2,
    pub left: f32,
}

/// Name, title, words and looks of a Lord.
pub struct Guise<'a> {
    pub name: String,
    pub title: &'a str,
    pub words: &'a [String; 4],
    /// As the Lord of this land.
    pub look: usize,
}

/// A line of the story, for reading at the end.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deed {
    pub at: f32,
    pub text: String,
    pub place: Option<Vec2>,
    /// How much of the story it is.
    pub weight: u8,
}

/// What everything learned and brought along multiplies.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Gifts {
    pub seasoned: u8,
    pub health: f32,
    pub damage: f32,
    pub wage: f32,
    pub appetite: f32,
    pub study: f32,
    pub mana: f32,
    pub charge: f32,
    pub trap: f32,
    pub dig: f32,
    pub resentment: f32,
}

impl Default for Gifts {
    fn default() -> Self {
        Self {
            seasoned: 0,
            health: 1.0,
            damage: 1.0,
            wage: 1.0,
            appetite: 1.0,
            study: 1.0,
            mana: 1.0,
            charge: 1.0,
            trap: 1.0,
            dig: 1.0,
            resentment: 1.0,
        }
    }
}

/// Which dungeon, for whom, and with what in the bags.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Charter {
    pub land: usize,
    pub seed: u64,
    /// 0 is forgiving, 1 is as intended, 2 is cruel.
    pub rigor: u8,
    /// By their place in the list.
    pub boons: Vec<usize>,
    /// Who came along.
    pub retinue: Vec<Follower>,
    /// Lords whose families still pay for them.
    #[serde(default)]
    pub ransomed: u8,
    /// Lords who were given to the heart.
    #[serde(default)]
    pub bled: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Lets go of everybody at once.
    Empty(Vec2),
    Slap(u32),
    /// What the Library works on next.
    Study(What),
    /// What to do with a body on the rack.
    Judge(u32, Sentence),
    /// Do not wait for the next attack: bring it on, for a price they pay.
    Hasten,
    /// See through somebody's eyes, or stop.
    Possess(Option<u32>),
    /// Walk and strike as them.
    Drive {
        dir: Vec2,
        strike: bool,
    },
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
    /// A line for the voice, what to put in its gap, and where it happened.
    Say(&'static str, Option<String>, Option<Vec2>),
    /// A Lord opens his mouth. 0 on arriving, then once for each act.
    Spoke {
        id: u32,
        act: u8,
        pos: Vec2,
    },
    /// Struck a shield that was not the one aimed at.
    Shielded {
        pos: Vec2,
    },
    Robbed {
        pos: Vec2,
        gold: u32,
    },
    /// A room tile burned, or a door gave way.
    Ruined(IVec2),
    Disarmed(IVec2),
    /// Got out alive.
    Escaped {
        id: u32,
        pos: Vec2,
    },
    /// Somebody on the rack has reached the end of it.
    Judged {
        sentence: Sentence,
        pos: Vec2,
    },
    Possessed(Option<u32>),
    Ended(Outcome),
}

pub const HAND: usize = 8;
const NEVER: f32 = f32::MAX;

#[derive(Serialize, Deserialize)]
pub struct Keep {
    #[serde(skip, default = "blank")]
    pub def: Arc<KeepDef>,
    pub charter: Charter,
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
    pub standard: Option<Standard>,
    pub heart: f32,
    /// What the heart has when nothing is wrong with it.
    pub heart_full: f32,
    pub heart_gold: u32,
    pub mana: f32,
    /// Units in the Keeper's hand, the last picked up last.
    pub hand: Vec<u32>,
    pub known: Vec<What>,
    pub gifts: Gifts,
    /// What the Library is on, and how far along it is.
    pub topic: Option<What>,
    pub study: f32,
    pub payday: f32,
    pub(crate) arrival: f32,
    /// The next wave.
    pub wave: usize,
    /// Who that will be.
    pub coming: Party,
    /// Seconds that attacks were brought forward by.
    pub(crate) skipped: f32,
    pub(crate) warned: bool,
    /// Who each attack looks up to.
    pub(crate) leaders: Vec<u32>,
    /// Things that will be said in a while.
    #[serde(default)]
    pub(crate) later: Vec<(f32, String)>,
    /// Heroes who got away: what they were, how good, and what they are called.
    pub(crate) escaped: Vec<(Kind, u8, Arc<str>)>,
    /// Bodies buried since the last soldier rose.
    pub(crate) buried: u32,
    /// How long the heart will go on screaming.
    pub alarm: f32,
    pub outcome: Outcome,
    /// Seconds until the curtain, once the last Lord is down.
    pub finale: Option<f32>,
    /// The Lord is on your rack instead of in your graveyard.
    pub racked: bool,
    pub kills: u32,
    pub chronicle: Vec<Deed>,
    /// Whoever the Keeper is being at the moment.
    pub ridden: Option<u32>,
    pub(crate) reins: (Vec2, bool),
    #[serde(skip)]
    pub(crate) events: Vec<Event>,
    next: u32,
    #[serde(skip)]
    said: std::collections::HashMap<&'static str, f32>,
}

/// Stands in until a saved game gets its content back.
fn blank() -> Arc<KeepDef> {
    static BLANK: std::sync::OnceLock<Arc<KeepDef>> = std::sync::OnceLock::new();
    BLANK.get_or_init(|| Arc::new(KeepDef::embedded().expect("built-in content is tested"))).clone()
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("could not write the dungeon down: {0}")]
    Write(#[from] ron::Error),
    #[error("could not read the dungeon: {0}")]
    Read(#[from] ron::error::SpannedError),
    #[error("that dungeon is in a land that no longer exists")]
    Lost,
}

impl Keep {
    /// The first land, as intended, with nothing brought along.
    #[must_use]
    pub fn new(def: Arc<KeepDef>, seed: u64) -> Self {
        Self::found(def, Charter { seed, rigor: 1, ..Charter::default() })
    }

    #[must_use]
    pub fn found(def: Arc<KeepDef>, mut charter: Charter) -> Self {
        charter.land = charter.land.min(def.lands.len() - 1);
        charter.boons.retain(|b| *b < def.boons.len());
        let seed = charter.seed;
        let land = &def.lands[charter.land];
        let map = Dungeon::generate(seed, def.seam_gold, &land.terrain);
        let mut rng = Pcg32::new(seed, 97);
        let coming = pick_party(land, 0, &mut rng);
        let mut k = Self {
            rng,
            time: 0.0,
            units: Vec::new(),
            bodies: Vec::new(),
            shots: Vec::new(),
            fields: Vec::new(),
            boulders: Vec::new(),
            banner: None,
            standard: None,
            heart: def.heart_health,
            heart_full: def.heart_health,
            heart_gold: land.start_gold,
            mana: def.start_mana,
            hand: Vec::new(),
            known: def.known.clone(),
            gifts: Gifts::default(),
            topic: None,
            study: 0.0,
            payday: def.payday,
            arrival: def.arrival,
            wave: 0,
            coming,
            skipped: 0.0,
            warned: false,
            leaders: Vec::new(),
            later: Vec::new(),
            escaped: Vec::new(),
            buried: 0,
            alarm: 0.0,
            outcome: Outcome::Going,
            finale: None,
            racked: false,
            kills: 0,
            chronicle: Vec::new(),
            ridden: None,
            reins: (Vec2::ZERO, false),
            events: Vec::new(),
            next: 1,
            said: std::collections::HashMap::new(),
            map,
            charter,
            def,
        };
        let mut imps = k.def.start_imps;
        let gives: Vec<(Stat, f32)> =
            k.charter.boons.iter().flat_map(|b| k.def.boons[*b].gives.clone()).collect();
        for (stat, by) in gives {
            match stat {
                Stat::Gold => k.heart_gold += by as u32,
                Stat::Imps => imps += by as u32,
                Stat::Heart => k.heart_full *= by,
                _ => k.give(stat, by),
            }
        }
        k.heart_gold += u32::from(k.charter.ransomed) * STIPEND;
        k.heart_full *= 1.0 + BLOOD * f32::from(k.charter.bled);
        k.heart = k.heart_full;
        for i in 0..imps {
            let at = middle(k.map.heart) + Vec2::from_angle(i as f32 * 1.6 + 0.8) * 2.4;
            k.spawn(Kind::Imp, Side::Keeper, at, 1);
        }
        for (i, f) in k.charter.retinue.clone().into_iter().enumerate() {
            let at = middle(k.map.heart) + Vec2::new(i as f32 - 1.0, 2.3);
            let id = k.spawn(f.kind, Side::Keeper, at, f.level);
            if let Some(u) = k.unit_mut(id) {
                (u.name, u.temper, u.kills, u.lord) = (f.name.into(), f.temper, f.kills, f.lord);
                u.named = f.kills >= FAME;
                if u.lord.is_some() {
                    u.max_health *= 1.4;
                    u.health = u.max_health;
                }
            }
        }
        k.topic = k.offer().first().copied();
        if k.land().welcome.is_empty() {
            k.say("welcome", None);
        } else {
            k.say("quote", Some(k.land().welcome.clone()));
        }
        k
    }

    #[must_use]
    pub fn land(&self) -> &Land {
        &self.def.lands[self.charter.land]
    }

    /// Everything there is to know, to be read back by [`Keep::restore`].
    pub fn save(&self) -> Result<String, SaveError> {
        Ok(ron::to_string(self)?)
    }

    pub fn restore(def: Arc<KeepDef>, text: &str) -> Result<Self, SaveError> {
        let mut k: Self = ron::from_str(text)?;
        if k.charter.land >= def.lands.len() {
            return Err(SaveError::Lost);
        }
        k.def = def;
        // Nobody wakes up in somebody else's skin.
        k.ridden = None;
        Ok(k)
    }

    /// One of the things that make everything else better.
    pub(crate) fn give(&mut self, stat: Stat, by: f32) {
        let g = &mut self.gifts;
        match stat {
            Stat::Gold | Stat::Imps | Stat::Heart => {}
            Stat::Seasoned => g.seasoned += by as u8,
            Stat::Damage => g.damage *= by,
            Stat::Wage => g.wage *= by,
            Stat::Appetite => g.appetite *= by,
            Stat::Study => g.study *= by,
            Stat::Mana => g.mana *= by,
            Stat::Charge => g.charge *= by,
            Stat::Trap => g.trap *= by,
            Stat::Dig => g.dig *= by,
            Stat::Resentment => g.resentment *= by,
            Stat::Health => {
                g.health *= by;
                for u in self.units.iter_mut().filter(|u| u.side == Side::Keeper) {
                    u.health *= by;
                    u.max_health *= by;
                }
            }
        }
    }

    /// Mana for a spell held this long.
    #[must_use]
    pub fn price(&self, s: Spell, level: u8) -> f32 {
        let i = usize::from(level.clamp(1, 3)) - 1;
        let thrift = if i == 0 { 1.0 } else { self.gifts.charge };
        self.def.spell(s).cost * self.def.charge_cost[i] * thrift
    }

    /// What somebody expects on payday.
    #[must_use]
    pub fn wage(&self, u: &Unit) -> u32 {
        let greed = if u.temper == Temper::Greedy { 1.5 } else { 1.0 };
        let base = self.def.creature(u.kind).wage as f32;
        let rich = if self.land().quirk == Quirk::Rich { 1.25 } else { 1.0 };
        (base * (2.0 + f32::from(u.level)) / 3.0 * greed * rich * self.gifts.wage).round() as u32
    }

    /// What payday will come to.
    #[must_use]
    pub fn wages(&self) -> u32 {
        self.minions().map(|u| self.wage(u)).sum()
    }

    /// Whether something else that was learned rules this out.
    #[must_use]
    pub fn forsaken(&self, what: What) -> bool {
        self.def.research.iter().any(|r| r.what == what && r.against.is_some_and(|a| self.knows(a)))
    }

    /// The best of those who live here, for taking along.
    #[must_use]
    pub fn veterans(&self, most: usize) -> Vec<Follower> {
        let mut all: Vec<&Unit> = self
            .minions()
            .filter(|u| u.kind != Kind::Imp && u.expires.is_none() && u.lord.is_none())
            .collect();
        all.sort_by_key(|u| std::cmp::Reverse((u.kills, u.level, u.id)));
        all.into_iter()
            .take(most)
            .map(|u| Follower {
                name: u.name.to_string(),
                kind: u.kind,
                level: u.level.min(5),
                temper: u.temper,
                kills: u.kills,
                lord: None,
            })
            .collect()
    }

    /// The parts of the story worth telling, in the order they happened.
    #[must_use]
    pub fn tale(&self, most: usize) -> Vec<Deed> {
        let mut told: Vec<Deed> = Vec::new();
        for d in &self.chronicle {
            // The same thing happening to a dozen people is one line.
            let end = [" changed sides.", " came back."].into_iter().find(|e| d.text.ends_with(e));
            let first = end.and_then(|e| told.iter_mut().find(|t| t.text.ends_with(e)));
            match (end, first) {
                (Some(e), Some(t)) => {
                    let who = t.text.trim_end_matches(e);
                    let (who, n) = match who.rsplit_once(" and ").map(|(w, n)| (w, n.split(' ').next())) {
                        Some((w, Some(n))) if n.parse::<u32>().is_ok() => {
                            (w, n.parse::<u32>().unwrap_or(1) + 1)
                        }
                        _ => (who, 1),
                    };
                    let others = if n == 1 { "other" } else { "others" };
                    t.text = format!("{who} and {n} {others}{e}");
                }
                _ => told.push(d.clone()),
            }
        }
        let mut best: Vec<(usize, Deed)> = told.into_iter().enumerate().collect();
        best.sort_by_key(|(i, d)| std::cmp::Reverse((d.weight, *i)));
        best.truncate(most);
        best.sort_by_key(|(i, _)| *i);
        best.into_iter().map(|(_, d)| d).collect()
    }

    /// Who a Lord is. In the Long Night there is always another one.
    #[must_use]
    pub fn guise(&self, u: &Unit) -> Guise<'_> {
        let land = self.land();
        let turn = u.wave / 6;
        match self.def.pretenders.get(turn % self.def.pretenders.len().max(1)) {
            Some(p) if land.endless && u.side == Side::Heroes => {
                Guise { name: u.name.to_string(), title: &p.title, words: &p.words, look: turn % 5 }
            }
            _ => Guise {
                name: land.lord.name.clone(),
                title: &land.lord.title,
                words: &land.lord.words,
                look: self.charter.land,
            },
        }
    }

    /// Up to three things the Library could work on.
    #[must_use]
    pub fn offer(&self) -> Vec<What> {
        let mut open: Vec<(u32, What)> = self
            .def
            .research
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                !self.knows(r.what) && r.after.is_none_or(|a| self.knows(a)) && !self.forsaken(r.what)
            })
            // Cheap things first, but no two dungeons have quite the same shelves.
            .map(|(i, r)| (r.study as u32 + Pcg32::new(self.charter.seed, 700 + i as u64).below(90), r.what))
            .collect();
        open.sort_by_key(|o| o.0);
        open.into_iter().take(3).map(|o| o.1).collect()
    }

    /// Writes something into the story.
    pub(crate) fn note(&mut self, weight: u8, text: String, place: Option<Vec2>) {
        self.chronicle.push(Deed { at: self.time, text, place, weight });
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
        self.say_at(line, gap, None);
    }

    pub(crate) fn say_at(&mut self, line: &'static str, gap: Option<String>, at: Option<Vec2>) {
        let quiet = match line {
            "hungry" | "no_lair" | "gold_full" => 60.0,
            "heart" => 25.0,
            "slap" => 40.0,
            "serving" => 90.0,
            "no_gold" | "no_mana" => 4.0,
            "arrived" | "thief" | "burning" | "disarmed" | "robbed" => 30.0,
            _ => 0.0,
        };
        if self.said.get(line).is_some_and(|t| self.time - t < quiet) {
            return;
        }
        self.said.insert(line, self.time);
        self.events.push(Event::Say(line, gap, at));
    }

    pub fn spawn(&mut self, kind: Kind, side: Side, pos: Vec2, level: u8) -> u32 {
        let id = self.issue();
        let temper = Temper::ALL[self.rng.below(Temper::ALL.len() as u32) as usize];
        let names = if side == Side::Heroes { &self.def.hero_names } else { &self.def.minion_names };
        let start = self.rng.below(names.len() as u32) as usize;
        // Somebody not already here, if there is one.
        let name = (0..names.len())
            .map(|i| &names[(start + i) % names.len()])
            .find(|n| !self.units.iter().any(|u| *u.name == ***n))
            .unwrap_or(&names[start])
            .as_str()
            .into();
        let mut health = self.def.creature(kind).health * vigour(level);
        if kind != Kind::Imp && kind != Kind::Lord {
            health *= match temper {
                Temper::Stout => 1.15,
                Temper::Gluttonous => 1.2,
                _ => 1.0,
            };
        }
        if side == Side::Keeper {
            health *= self.gifts.health;
        }
        self.units.push(Unit {
            id,
            kind,
            name,
            temper,
            side,
            kills: 0,
            helped: 0,
            named: false,
            blame: [0; 5],
            plan: Plan::Heart,
            stage: 0,
            wave: 0,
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
            lord: None,
            power: 6.0,
            chase: 0.0,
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

    /// Gold from nowhere in particular: the heart first, then wherever it fits.
    pub(crate) fn earn(&mut self, n: u32) {
        let mut left = self.bank(None, n);
        for h in Dungeon::tiles() {
            if left == 0 {
                return;
            }
            let c = self.map.get(h);
            if c.ground == Ground::Room(Room::Hoard) && c.gold < self.def.hoard_per_tile {
                left = self.bank(Some(h), left);
            }
        }
        if left > 0 {
            self.say("gold_full", None);
        }
    }

    /// Puts gold on a tile of hoard out of nowhere, for tests and pictures.
    pub fn fill(&mut self, t: IVec2, n: u32) {
        let left = self.bank(Some(t), n);
        self.bank(None, left);
    }

    /// Mana gained each second.
    #[must_use]
    pub fn income(&self) -> f32 {
        (self.def.mana_base + self.def.mana_per_tile * self.map.claimed() as f32) * self.gifts.mana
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
                let free = self.map.get(at).ground == Ground::Floor
                    && self.map.get(at).trap.is_none()
                    && (trap != Trap::Door || self.map.doorway(at));
                if !self.knows(What::Trap(trap)) || !free {
                    return;
                }
                let whole =
                    if trap == Trap::Door { self.def.trap(trap).damage * self.gifts.trap } else { 0.0 };
                if !self.spend(cost) {
                    self.say("no_gold", None);
                } else if let Some(c) = self.map.cell(at) {
                    c.trap = Some(trap);
                    c.rest = 0.0;
                    c.work = whole;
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
                    if self.ridden == Some(id) {
                        return;
                    }
                    let Some(u) = self.unit_mut(id) else { return };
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
            Command::Empty(at) => {
                // In a loose ring, so that they do not land on each other.
                // The portal only takes one at a time, in case it was a slip.
                let most = if self.map.ground(tile(at)) == Ground::Portal { 1 } else { self.hand.len() };
                for n in 0..most {
                    let ring = Vec2::from_angle(n as f32 * 2.4) * 0.34 * (n as f32).sqrt();
                    let to = if matches!(self.map.ground(tile(at + ring)), Ground::Floor | Ground::Room(_))
                        && self.map.ground(tile(at)) != Ground::Portal
                    {
                        at + ring
                    } else {
                        at
                    };
                    self.drop_at(to);
                }
            }
            Command::Study(what) => {
                if self.topic != Some(what) && self.offer().contains(&what) {
                    self.topic = Some(what);
                    // Notes on one thing are not much use for another.
                    self.study *= NOTES;
                }
            }
            Command::Judge(body, sentence) => {
                if let Some(b) = self.bodies.iter_mut().find(|b| b.id == body && b.racked.is_some()) {
                    b.sentence = sentence;
                }
            }
            Command::Hasten => self.hasten(),
            Command::Possess(who) => self.possess(who),
            Command::Drive { dir, strike } => {
                self.reins = (dir.clamp_length_max(1.0), strike || self.reins.1);
            }
            Command::Slap(id) => {
                let sting = 0.10 * self.gifts.resentment;
                let Some(u) = self.unit_mut(id) else { return };
                if u.side != Side::Keeper || !u.alive() || u.held() {
                    return;
                }
                u.hasted = u.hasted.max(12.0);
                u.gripe += if u.kind == Kind::Imp { 0.0 } else { sting };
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
        if self.map.ground(t) == Ground::Portal && self.map.portal_open() {
            return self.dismiss(at);
        }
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

    /// Back where it came from, with thanks. Nobody who came along from
    /// another land is thrown out by accident, and neither are Lords.
    fn dismiss(&mut self, at: Vec2) {
        let Some(id) = self.hand.pop() else { return };
        let who = self.called(id);
        let Some(u) = self.unit_mut(id) else { return };
        if u.lord.is_some() {
            self.hand.push(id);
            return;
        }
        u.pos = at;
        u.health = 0.0;
        u.expires = Some(0.0);
        self.events.push(Event::Dropped { id, pos: at });
        self.note(3, format!("{who} was let go."), Some(at));
        self.say_at("dismissed", Some(who), Some(at));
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
        if u.side == Side::Heroes && self.map.get(next).trap == Some(Trap::Door) {
            self.batter(i, next);
            return false;
        }
        // A little to one side, or crowds walk in single file.
        let lane = ((u.id % 5) as f32 - 2.0) * 0.13;
        let goal = middle(next) + Vec2::new(lane, -lane);
        let to = goal - u.pos;
        let slow = if self.map.ground(u.on()) == Ground::Water { 0.6 } else { 1.0 };
        let burden = if u.body.is_some() { 0.6 } else { 1.0 };
        let haste = if u.hasted > 0.0 { 1.5 } else { 1.0 };
        let quick = if u.temper == Temper::Quick { 1.15 } else { 1.0 };
        let step = self.def.creature(u.kind).speed * slow * burden * haste * quick * DT;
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
    pub(crate) fn send(&mut self, i: usize, mut want: impl FnMut(&Dungeon, IVec2) -> bool) -> bool {
        let u = &self.units[i];
        let who = if u.side == Side::Heroes { Walker::Invader } else { Walker::Minion };
        match route(&self.map, u.on(), who, |t| want(&self.map, t)) {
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

    /// Nobody stands inside anybody else, or a fight cannot be read.
    fn separate(&mut self) {
        // Two rounds, so that a push into a neighbour is passed on.
        for _ in 0..2 {
            for i in 0..self.units.len() {
                for j in i + 1..self.units.len() {
                    let (a, b) = (&self.units[i], &self.units[j]);
                    let gap = a.pos - b.pos;
                    if gap.length_squared() > 1.9 || a.held() || b.held() || !a.alive() || !b.alive() {
                        continue;
                    }
                    let strolling = |u: &Unit| u.doing == Doing::Walk || u.kind == Kind::Imp;
                    // Friends squeeze past each other in a corridor.
                    let room = girth(a.kind) + girth(b.kind);
                    // An army marches in open order; everyone else has a corridor to share.
                    let room = match a.side == b.side && (strolling(a) || strolling(b)) {
                        true if a.side == Side::Heroes => room * 1.45,
                        true => room * 0.55,
                        false => room,
                    };
                    let short = room - gap.length();
                    if short <= 0.0 {
                        continue;
                    }
                    let still = |u: &Unit| matches!(u.doing, Doing::Sleep | Doing::Work | Doing::Study);
                    let away =
                        if gap == Vec2::ZERO { Vec2::from_angle(a.id as f32) } else { gap.normalize() };
                    // The heavier one gives less ground.
                    let share = girth(b.kind) / (girth(a.kind) + girth(b.kind));
                    let push = away * short * 0.3;
                    let (ap, bp) = (a.pos + push * share * 2.0, b.pos - push * (1.0 - share) * 2.0);
                    if !still(a) && self.stands(a.side, ap) {
                        self.units[i].pos = ap;
                    }
                    if !still(&self.units[j]) && self.stands(self.units[j].side, bp) {
                        self.units[j].pos = bp;
                    }
                }
            }
        }
    }

    /// Whether somebody of a side can be there.
    pub(crate) fn stands(&self, side: Side, at: Vec2) -> bool {
        let t = tile(at);
        self.map.open(t) && (side == Side::Keeper || self.map.get(t).trap != Some(Trap::Door))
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
                        self.connect(i, at);
                    }
                }
                _ if self.ridden == Some(u.id) => self.ride(i),
                _ => match (u.side, u.kind) {
                    (Side::Keeper, Kind::Imp) => self.imp(i),
                    (Side::Keeper, _) => self.minion(i),
                    (Side::Heroes, _) => self.hero(i),
                },
            }
        }
        self.reins.1 = false;
        self.missiles();
        self.lordship();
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
            if self.ridden == Some(u.id) {
                self.possess(None);
            }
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
            let id = self.spawn(kind, Side::Keeper, pos, 1 + self.gifts.seasoned);
            self.events.push(Event::Arrived { id, pos });
            let who = self.called(id);
            self.say_at("arrived", Some(who), Some(pos));
        }
    }

    pub(crate) fn say_once(&mut self, line: &'static str) {
        if !self.said.contains_key(line) {
            self.say(line, None);
        }
    }

    /// As in "Grask the Ghoul".
    #[must_use]
    pub fn called(&self, id: u32) -> String {
        self.unit(id).map_or_else(String::new, |u| {
            if u.lord.is_some() { u.name.to_string() } else { title(&self.def, u.kind, &u.name) }
        })
    }

    /// When the next attack is due, if there is one.
    fn due(&self) -> Option<f32> {
        let land = self.land();
        let last = land.waves.last().map_or(0.0, |w| w.at);
        let at = match land.waves.get(self.wave) {
            Some(w) => w.at,
            None if land.endless => last + 125.0 * (self.wave + 1 - land.waves.len()) as f32,
            None => return None,
        };
        // Gentler Keepers get a little longer.
        let slack = if self.charter.rigor == 0 { 1.12 } else { 1.0 };
        Some(at * slack - self.skipped)
    }

    /// Seconds until heroes come, if any more are coming.
    #[must_use]
    pub fn until_wave(&self) -> Option<f32> {
        self.due().map(|t| (t - self.time).max(0.0))
    }

    /// Where they will come in.
    #[must_use]
    pub fn next_gate(&self) -> IVec2 {
        self.map.gates[self.wave % self.map.gates.len()]
    }

    /// Whether the next attack has the Lord in it.
    #[must_use]
    pub fn lord_next(&self) -> bool {
        self.coming.who.iter().any(|w| w.0 == Kind::Lord)
    }

    /// Gold for not waiting.
    #[must_use]
    pub fn haste_pays(&self) -> u32 {
        self.until_wave().map_or(0, |t| (t * 1.4) as u32)
    }

    fn hasten(&mut self) {
        let Some(left) = self.until_wave().filter(|t| *t > 6.0) else { return };
        if self.invaders().next().is_some() {
            return;
        }
        let pays = self.haste_pays();
        self.skipped += left - 6.0;
        self.earn(pays);
        self.say("hasten", None);
    }

    fn waves(&mut self) {
        let Some(left) = self.until_wave() else {
            // Let him finish falling.
            if self.invaders().next().is_none() && self.finale.is_none_or(|f| f <= 0.0) {
                self.end(Outcome::Won);
            }
            return;
        };
        let gate = self.next_gate();
        if left < 25.0 && !self.warned {
            self.warned = true;
            self.say_at("warning", None, Some(middle(gate)));
        }
        if left > 0.0 {
            return;
        }
        self.warned = false;
        let party = self.coming.clone();
        let wave = self.wave;
        self.wave += 1;
        let land = self.charter.land;
        self.coming = pick_party(&self.def.lands[land], self.wave, &mut self.rng);
        let rigor = self.charter.rigor;
        let mut lead = (0u8, 0u32);
        let mut n = 0;
        let mut come = |k: &mut Self, kind: Kind, level: u8| {
            let at = middle(gate) + Vec2::from_angle(n as f32 * 2.4) * (0.3 + (n % 4) as f32 * 0.4);
            let at = if k.map.open(tile(at)) { at } else { middle(gate) };
            n += 1;
            let id = k.spawn(kind, Side::Heroes, at, level);
            let bent = k.rng.unit();
            if let Some(u) = k.unit_mut(id) {
                u.wave = wave;
                u.plan = match kind {
                    Kind::Pilgrim if bent < 0.45 => Plan::Loot,
                    Kind::Ashcaller if bent < 0.6 => Plan::Burn,
                    Kind::Gravestalker => Plan::Hunt,
                    _ => Plan::Heart,
                };
            }
            let rank = level + if kind == Kind::Lord { 100 } else { u8::from(kind == Kind::Warden) };
            if rank > lead.0 {
                lead = (rank, id);
            }
            id
        };
        for (kind, count, level) in &party.who {
            // The cruel send one more in four, and better ones.
            let count = if rigor >= 2 && *kind != Kind::Lord { count + count / 4 } else { *count };
            let level = match rigor {
                0 => level.saturating_sub(1).max(1),
                1 => *level,
                _ => level + 1,
            };
            for _ in 0..count {
                let id = come(self, *kind, level);
                if *kind == Kind::Lord {
                    self.crown(id);
                }
            }
        }
        // Whoever got away last time has not forgotten.
        for (kind, level, name) in std::mem::take(&mut self.escaped) {
            let id = come(self, kind, level + 1);
            if let Some(u) = self.unit_mut(id) {
                u.name = name;
                u.plan = Plan::Heart;
            }
            let who = self.called(id);
            self.note(4, format!("{who} came back."), Some(middle(gate)));
            self.say_at("returned", Some(who), Some(middle(gate)));
        }
        self.leaders.push(lead.1);
        self.note(2, format!("{} broke in.", party.name), Some(middle(gate)));
        if !party.who.iter().any(|w| w.0 == Kind::Lord) {
            self.say_at("wave", None, Some(middle(gate)));
        }
    }

    /// Whether a tile touches ground that is yours, or water. An imp that has
    /// waded across may carry on claiming on the far side.
    pub(crate) fn beside_yours(&self, t: IVec2) -> bool {
        SIDES.iter().map(|d| self.map.ground(t + *d)).any(|g| g.yours() || g == Ground::Water)
    }

    /// What the Library is on, and how much of it is done.
    #[must_use]
    pub fn studying(&self) -> Option<(What, f32)> {
        let what = self.topic?;
        let r = self.def.research.iter().find(|r| r.what == what)?;
        Some((what, (self.study / r.study).min(1.0)))
    }

    /// Whether there is anything left to read about.
    pub(crate) fn curious(&self) -> bool {
        self.topic.is_some()
    }
}

/// As in "Sir Odo, a Warden" for heroes, and "Grask the Ghoul" for anybody else.
#[must_use]
pub fn title(def: &KeepDef, kind: Kind, name: &str) -> String {
    match kind {
        Kind::Lord => name.to_owned(),
        _ => format!("{name} the {}", def.creature(kind).name),
    }
}

/// Who comes with an attack.
fn pick_party(land: &Land, wave: usize, rng: &mut Pcg32) -> Party {
    if let Some(w) = land.waves.get(wave) {
        return w.parties[rng.below(w.parties.len() as u32) as usize].clone();
    }
    if !land.endless {
        return Party { name: String::new(), who: Vec::new() };
    }
    // Past the end of the list somebody has to make them up.
    let n = (wave + 1) as u32;
    let level = (1 + n * 4 / 5).min(40) as u8;
    let size = 5 + n;
    let share = |part: u32| (size * part / 10).max(1);
    let (name, mut who) = match rng.below(5) {
        0 => ("A choir", vec![(Kind::Pilgrim, share(14), level), (Kind::Warden, share(2), level)]),
        1 => ("A shield wall", vec![(Kind::Warden, share(7), level), (Kind::Ashcaller, share(2), level)]),
        2 => (
            "Everyone with a bow",
            vec![(Kind::Gravestalker, share(7), level), (Kind::Warden, share(2), level)],
        ),
        3 => ("Book-burners", vec![(Kind::Ashcaller, share(5), level), (Kind::Warden, share(3), level)]),
        _ => (
            "A proper army",
            vec![
                (Kind::Warden, share(4), level),
                (Kind::Ashcaller, share(2), level),
                (Kind::Gravestalker, share(3), level),
                (Kind::Pilgrim, share(2), level),
            ],
        ),
    };
    if n.is_multiple_of(6) {
        who.insert(0, (Kind::Lord, 1, level));
        return Party { name: "Somebody with a crown".into(), who };
    }
    Party { name: name.into(), who }
}

/// How much room somebody takes up, in tiles from the middle.
#[must_use]
pub fn girth(k: Kind) -> f32 {
    match k {
        Kind::Imp => 0.20,
        Kind::Bloater | Kind::Knight | Kind::Warden => 0.38,
        Kind::Lord => 0.52,
        _ => 0.31,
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
    if level >= 12 { NEVER } else { 22.0 + 14.0 * f32::from(level) }
}

pub(crate) fn beside_heart(d: &Dungeon, t: IVec2) -> bool {
    let gap = (t - d.heart).abs();
    gap.max_element() == 2 && map::SIDES.iter().any(|s| d.ground(t + *s) == Ground::Heart)
}
