//! What there is to dig, build, cast and be killed by. Read from `keep.ron`.

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

static EMBEDDED: &str = include_str!("../../../assets/content/keep.ron");

#[derive(Debug, thiserror::Error)]
pub enum KeepError {
    #[error("could not read keep.ron: {0}")]
    Read(#[from] std::io::Error),
    #[error("keep.ron: {0}")]
    Parse(#[from] Box<ron::error::SpannedError>),
    #[error("keep.ron: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Imp,
    Ghoul,
    Skeleton,
    Archer,
    Bloater,
    Necromancer,
    Knight,
    Pilgrim,
    Warden,
    Ashcaller,
    Gravestalker,
    Lord,
}

impl Kind {
    pub const ALL: [Self; 12] = [
        Self::Imp,
        Self::Ghoul,
        Self::Skeleton,
        Self::Archer,
        Self::Bloater,
        Self::Necromancer,
        Self::Knight,
        Self::Pilgrim,
        Self::Warden,
        Self::Ashcaller,
        Self::Gravestalker,
        Self::Lord,
    ];

    /// Whether it was somebody respectable before it was yours.
    #[must_use]
    pub fn hero(self) -> bool {
        matches!(self, Self::Pilgrim | Self::Warden | Self::Ashcaller | Self::Gravestalker | Self::Lord)
    }

    /// Sits still long enough to read.
    #[must_use]
    pub fn reads(self) -> bool {
        matches!(self, Self::Necromancer | Self::Ashcaller | Self::Pilgrim | Self::Ghoul | Self::Archer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Room {
    Hoard,
    Lair,
    Larder,
    Training,
    Library,
    Graveyard,
    Torture,
    Guard,
}

impl Room {
    pub const ALL: [Self; 8] = [
        Self::Hoard,
        Self::Lair,
        Self::Larder,
        Self::Training,
        Self::Library,
        Self::Graveyard,
        Self::Torture,
        Self::Guard,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Trap {
    Spikes,
    Vent,
    Boulder,
    /// Shut to heroes until they break it.
    Door,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Spell {
    Imp,
    Bolt,
    Mend,
    Frenzy,
    Rally,
    CaveIn,
    Raise,
    Hellmouth,
}

/// What a creature does that nobody else does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Special {
    Rampage,
    Rise,
    Volley,
    Burst,
    RaiseDead,
    Slam,
    Fireball,
}

/// Something the library can work out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum What {
    Room(Room),
    Spell(Spell),
    Trap(Trap),
    /// By its place in the list of crafts.
    Craft(u8),
}

/// What a boon or a craft makes better, and by how much.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stat {
    /// Added at the start.
    Gold,
    Imps,
    /// Levels a newcomer already has.
    Seasoned,
    /// Multiplied.
    Heart,
    Health,
    Damage,
    Wage,
    Appetite,
    Study,
    Mana,
    Charge,
    Trap,
    Dig,
    Resentment,
}

/// Something learned about the trade, on top of rooms, spells and traps.
#[derive(Debug, Clone, Deserialize)]
pub struct CraftDef {
    pub name: String,
    pub text: String,
    pub gives: Vec<(Stat, f32)>,
}

/// What a Keeper takes along from one land to the next.
#[derive(Debug, Clone, Deserialize)]
pub struct BoonDef {
    pub name: String,
    pub text: String,
    pub gives: Vec<(Stat, f32)>,
}

/// What somebody is like, whatever they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Temper {
    Vicious,
    Stout,
    Quick,
    Idle,
    Greedy,
    Gluttonous,
    Bookish,
    Loyal,
    Sour,
}

impl Temper {
    pub const ALL: [Self; 9] = [
        Self::Vicious,
        Self::Stout,
        Self::Quick,
        Self::Idle,
        Self::Greedy,
        Self::Gluttonous,
        Self::Bookish,
        Self::Loyal,
        Self::Sour,
    ];
}

#[derive(Debug, Clone, Deserialize)]
pub struct TemperDef {
    pub kind: Temper,
    pub name: String,
    pub text: String,
}

/// How a Lord fights once it is going badly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Manner {
    /// Plants a standard that heals everyone near it.
    Herald,
    /// Gets the fallen up again.
    Saint,
    /// Sets fire to the ground your minions stand on.
    Regent,
    /// Has friends who arrive without being seen.
    Huntsman,
    /// All of it, in turn.
    King,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LordDef {
    pub name: String,
    pub title: String,
    pub manner: Manner,
    pub level: u8,
    /// On arriving, at two thirds, at one third, and never again.
    pub words: [String; 4],
    /// Said on the rack, to being turned, sold and bled.
    #[serde(default)]
    pub fates: [String; 3],
    /// Said while doing for you what it used to do to you.
    #[serde(default)]
    pub serves: String,
    /// What a Lord who already works for you says about this one.
    #[serde(default)]
    pub gossip: String,
    /// What is said when this one is carried to the rack.
    #[serde(default)]
    pub racked: String,
    /// What became of them in the end: turned, sold, bled, or none of it.
    #[serde(default)]
    pub after: [String; 4],
}

/// One of those who come after there are no more Lords.
#[derive(Debug, Clone, Deserialize)]
pub struct Pretender {
    pub title: String,
    pub words: [String; 4],
}

/// What is different about living under a land.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quirk {
    #[default]
    None,
    /// Dead heroes get up once.
    Restless,
    /// Fire burns longer, whoever lit it.
    Kindling,
    /// Nobody sees as far, and the map only shows heroes on ground that is yours.
    Dark,
    /// Heroes carry twice as much, and minions have heard.
    Rich,
}

/// What a land is made of, in handfuls.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Terrain {
    pub crag: u32,
    pub water: u32,
    pub lava: u32,
    pub seams: u32,
    pub gates: u32,
}

/// Somewhere to be the Keeper of.
#[derive(Debug, Clone, Deserialize)]
pub struct Land {
    pub name: String,
    pub text: String,
    pub terrain: Terrain,
    pub start_gold: u32,
    pub lord: LordDef,
    pub waves: Vec<Wave>,
    /// The first thing that is said there, and what is said when its Lord comes.
    #[serde(default)]
    pub welcome: String,
    #[serde(default)]
    pub entrance: String,
    #[serde(default)]
    pub quirk: Quirk,
    /// The same in words, for whoever is choosing.
    #[serde(default)]
    pub custom: String,
    /// The heroes never stop coming.
    #[serde(default)]
    pub endless: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreatureDef {
    pub kind: Kind,
    pub name: String,
    pub text: String,
    pub health: f32,
    pub damage: f32,
    pub reach: f32,
    pub windup: f32,
    pub recover: f32,
    pub speed: f32,
    pub wage: u32,
    #[serde(default)]
    pub undead: bool,
    /// Rooms, and how many tiles of each, before it will come through the portal.
    #[serde(default)]
    pub needs: Vec<(Room, u32)>,
    #[serde(default)]
    pub special: Option<Special>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomDef {
    pub kind: Room,
    pub name: String,
    pub cost: u32,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrapDef {
    pub kind: Trap,
    pub name: String,
    pub cost: u32,
    pub damage: f32,
    pub rest: f32,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpellDef {
    pub kind: Spell,
    pub name: String,
    pub cost: f32,
    pub text: String,
    /// What the second and third charge add.
    pub charged: [String; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct Study {
    pub what: What,
    pub study: f32,
    /// What has to be known first.
    #[serde(default)]
    pub after: Option<What>,
    /// Knowing one rules out the other.
    #[serde(default)]
    pub against: Option<What>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Wave {
    pub at: f32,
    /// One of these comes.
    pub parties: Vec<Party>,
}

/// Who comes together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Party {
    /// As in "a choir comes".
    pub name: String,
    /// Who, how many, and of what level.
    pub who: Vec<(Kind, u32, u8)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KeepDef {
    pub start_mana: f32,
    pub start_imps: u32,
    pub max_minions: usize,
    pub heart_health: f32,
    pub heart_gold: u32,
    pub hoard_per_tile: u32,
    pub seam_gold: u32,
    pub imp_load: u32,
    pub payday: f32,
    /// Seconds from fed to starving, and from rested to asleep on its feet.
    pub hunger: f32,
    pub tiredness: f32,
    pub arrival: f32,
    pub mana_base: f32,
    pub mana_per_tile: f32,
    pub mana_cap: f32,
    pub charge_cost: [f32; 3],
    pub charge_time: [f32; 3],
    pub creatures: Vec<CreatureDef>,
    pub rooms: Vec<RoomDef>,
    pub traps: Vec<TrapDef>,
    pub spells: Vec<SpellDef>,
    pub known: Vec<What>,
    pub research: Vec<Study>,
    pub crafts: Vec<CraftDef>,
    pub boons: Vec<BoonDef>,
    pub tempers: Vec<TemperDef>,
    pub lands: Vec<Land>,
    /// What minions call each other, and what heroes had themselves called.
    pub minion_names: Vec<String>,
    /// What a minion is called on top of its name once it has earned it.
    pub bynames: Vec<String>,
    pub hero_names: Vec<String>,
    #[serde(default)]
    pub pretenders: Vec<Pretender>,
    pub voice: HashMap<String, Vec<String>>,
}

impl KeepDef {
    pub fn embedded() -> Result<Self, KeepError> {
        Self::parse(EMBEDDED)
    }

    /// The file in a content folder, or the one built in.
    pub fn load(dir: &Path) -> Result<Self, KeepError> {
        let path = dir.join("keep.ron");
        if path.exists() { Self::parse(&std::fs::read_to_string(path)?) } else { Self::embedded() }
    }

    fn parse(text: &str) -> Result<Self, KeepError> {
        let options =
            ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let def: Self = options.from_str(text).map_err(Box::new)?;
        def.validate()?;
        Ok(def)
    }

    /// Everything the rules index by kind has to be there, in order.
    fn validate(&self) -> Result<(), KeepError> {
        let complain = |s: &str| Err(KeepError::Invalid(s.to_owned()));
        if self.creatures.iter().map(|c| c.kind).ne(Kind::ALL) {
            return complain("creatures must list every kind once, in the order of `Kind`");
        }
        if self.rooms.iter().map(|c| c.kind).ne(Room::ALL) {
            return complain("rooms must list every kind once, in the order of `Room`");
        }
        let traps = [Trap::Spikes, Trap::Vent, Trap::Boulder, Trap::Door];
        if self.traps.iter().map(|c| c.kind).ne(traps) {
            return complain("traps must list every kind once, in the order of `Trap`");
        }
        if self.spells.iter().enumerate().any(|(i, s)| s.kind as usize != i) || self.spells.len() != 8 {
            return complain("spells must list every kind once, in the order of `Spell`");
        }
        if self.tempers.iter().map(|c| c.kind).ne(Temper::ALL) {
            return complain("tempers must list every kind once, in the order of `Temper`");
        }
        if self.lands.is_empty() || self.minion_names.is_empty() || self.hero_names.is_empty() {
            return complain("there must be lands, and names for whoever lives there");
        }
        for l in &self.lands {
            let ordered = l.waves.is_sorted_by(|a, b| a.at < b.at);
            let peopled = l.waves.iter().all(|w| {
                !w.parties.is_empty() && w.parties.iter().all(|p| p.who.iter().any(|(_, n, _)| *n > 0))
            });
            if l.waves.is_empty() || !ordered || !peopled {
                return complain(&format!(
                    "{}: waves must come in order of time, with somebody in them",
                    l.name
                ));
            }
            if !(1..=3).contains(&l.terrain.gates) {
                return complain(&format!("{}: there can be one, two or three gates", l.name));
            }
        }
        let known = |w: &What| match w {
            What::Craft(c) => usize::from(*c) < self.crafts.len(),
            _ => true,
        };
        if !self.research.iter().all(|r| known(&r.what)) {
            return complain("research names a craft that is not in the list");
        }
        Ok(())
    }

    #[must_use]
    pub fn creature(&self, k: Kind) -> &CreatureDef {
        &self.creatures[k as usize]
    }

    #[must_use]
    pub fn room(&self, r: Room) -> &RoomDef {
        &self.rooms[r as usize]
    }

    #[must_use]
    pub fn trap(&self, t: Trap) -> &TrapDef {
        &self.traps[t as usize]
    }

    #[must_use]
    pub fn spell(&self, s: Spell) -> &SpellDef {
        &self.spells[s as usize]
    }

    #[must_use]
    pub fn name(&self, w: What) -> &str {
        match w {
            What::Room(r) => &self.room(r).name,
            What::Spell(s) => &self.spell(s).name,
            What::Trap(t) => &self.trap(t).name,
            What::Craft(c) => &self.crafts[usize::from(c)].name,
        }
    }

    #[must_use]
    pub fn temper(&self, t: Temper) -> &TemperDef {
        &self.tempers[t as usize]
    }
}
