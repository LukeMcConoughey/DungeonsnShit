//! What there is to dig, build, cast and be killed by. Read from `keep.ron`.

use serde::Deserialize;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Trap {
    Spikes,
    Vent,
    Boulder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum What {
    Room(Room),
    Spell(Spell),
    Trap(Trap),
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
}

#[derive(Debug, Clone, Deserialize)]
pub struct Wave {
    pub at: f32,
    /// Who, how many, and of what level.
    pub party: Vec<(Kind, u32, u8)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KeepDef {
    pub start_gold: u32,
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
    pub waves: Vec<Wave>,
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
        let traps = [Trap::Spikes, Trap::Vent, Trap::Boulder];
        if self.traps.iter().map(|c| c.kind).ne(traps) {
            return complain("traps must list every kind once, in the order of `Trap`");
        }
        if self.spells.iter().enumerate().any(|(i, s)| s.kind as usize != i) || self.spells.len() != 8 {
            return complain("spells must list every kind once, in the order of `Spell`");
        }
        if self.waves.is_empty() || !self.waves.is_sorted_by(|a, b| a.at < b.at) {
            return complain("waves must come in order of time, and there must be some");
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
        }
    }

    /// Mana for a spell held this long.
    #[must_use]
    pub fn price(&self, s: Spell, level: u8) -> f32 {
        self.spell(s).cost * self.charge_cost[usize::from(level.clamp(1, 3)) - 1]
    }
}
