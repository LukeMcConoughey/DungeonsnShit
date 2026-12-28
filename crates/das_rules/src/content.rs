//! Loads and validates every designer-editable definition.
//!
//! Content lives in RON files under `assets/content`. The shipped files are
//! also embedded in the binary, so the game always starts; a folder on disk
//! overrides them file by file for modding and fast iteration.

use crate::{
    effects::{
        AbilityDef, AbilityRef, DamageKind, Effect, Outcome, ProcAction, Reaction, Shape, Status, StatusDef,
    },
    items::{AffixDef, ItemBase, LegendaryDef, SetDef},
    stats::Stat,
};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    hash::Hasher,
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("could not read {path}: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("{file}: {source}")]
    Parse { file: &'static str, source: Box<ron::error::SpannedError> },
    #[error("{0}")]
    Invalid(String),
}

/// How many abilities a hero has to hand.
pub const SLOTS: usize = 5;
/// The last of them costs dread instead of focus.
pub const RITE: usize = SLOTS - 1;

/// The trait a class is born with.
#[derive(Debug, Clone, Deserialize)]
pub struct Gift {
    pub name: String,
    pub text: String,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArchetypeDef {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub text: String,
    pub color: [f32; 3],
    pub stats: Vec<(Stat, i32)>,
    pub stats_per_level: Vec<(Stat, i32)>,
    /// Primary, secondary, two skills, and the rite that dread pays for.
    pub abilities: [AbilityRef; SLOTS],
    /// What nobody else has.
    pub gift: Gift,
    pub weapon: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub enum Brain {
    /// Runs straight in and tries to surround.
    Swarmer,
    /// Slow and committed. Never flees.
    Bruiser,
    /// Holds a distance band and backs off when pressed.
    Skirmisher { min: f32, max: f32 },
    /// Hides behind allies and raises corpses.
    Summoner { keep: f32, cap: u8 },
    /// Cycles through every ability it has. Enrages below half health.
    Boss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Figure {
    Skeleton,
    Archer,
    Ghoul,
    Necromancer,
    Bloater,
    Knight,
    King,
}

/// A named power that an elite monster carries.
#[derive(Debug, Clone, Deserialize)]
pub struct EliteDef {
    pub id: String,
    /// Goes in front of the monster's own name.
    pub name: String,
    pub color: [f32; 3],
    #[serde(default)]
    pub stats: Vec<(Stat, i32)>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Set off where the elite falls.
    #[serde(default)]
    pub on_death: Option<AbilityRef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MonsterAttack {
    pub ability: AbilityRef,
    /// Used when the target is no further away than this.
    pub reach: f32,
    #[serde(default)]
    pub min_reach: f32,
    /// Bosses only: held back until this many phases have passed.
    #[serde(default)]
    pub stage: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MonsterDef {
    pub id: String,
    pub name: String,
    pub figure: Figure,
    pub color: [f32; 3],
    #[serde(default = "unit")]
    pub scale: f32,
    pub radius: f32,
    pub health: i32,
    pub defence: i32,
    pub accuracy: i32,
    pub speed: f32,
    pub sight: f32,
    pub xp: u32,
    /// Punishment it takes before it staggers.
    #[serde(default = "sturdy")]
    pub poise: f32,
    pub brain: Brain,
    pub attacks: Vec<MonsterAttack>,
    /// Set off where the monster falls.
    #[serde(default)]
    pub on_death: Option<AbilityRef>,
    /// Damage multipliers. Anything missing is 1.
    #[serde(default)]
    pub resist: Vec<(DamageKind, f32)>,
    #[serde(default)]
    pub immune: Vec<Status>,
    /// Leaves a corpse that necromancers can raise.
    #[serde(default)]
    pub corpse: bool,
}

fn sturdy() -> f32 {
    30.0
}

fn unit() -> f32 {
    1.0
}

impl MonsterDef {
    #[must_use]
    pub fn resist(&self, kind: DamageKind) -> f32 {
        self.resist.iter().find(|(k, _)| *k == kind).map_or(1.0, |(_, m)| *m)
    }
}

/// A group that spawns together.
#[derive(Debug, Clone, Deserialize)]
pub struct PackDef {
    pub members: Vec<(String, u8)>,
    pub weight: u32,
    /// Encounter budget the pack uses up.
    pub cost: u32,
    #[serde(default = "first")]
    pub min_floor: u32,
    #[serde(skip)]
    pub resolved: Vec<(u16, u8)>,
}

fn first() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct HazardDef {
    pub id: String,
    pub name: String,
    pub kind: HazardKind,
    pub ability: AbilityRef,
    pub weight: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum HazardKind {
    /// Destructible. Sets off its ability when broken.
    Barrel,
    /// Plate that fires when anything heavy steps on it, monsters included.
    Trap,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Palette {
    pub floor: [f32; 3],
    pub wall: [f32; 3],
    pub accent: [f32; 3],
    pub fog: [f32; 3],
    pub ambient: [f32; 3],
    pub torch: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct BiomeDef {
    pub id: String,
    pub name: String,
    pub intro: Vec<String>,
    pub palette: Palette,
    pub floors: u32,
    pub packs: Vec<PackDef>,
    pub elites: Vec<String>,
    pub boss: String,
    pub hazards: Vec<HazardDef>,
    pub inscriptions: Vec<String>,
    #[serde(skip)]
    pub elite_ids: Vec<u16>,
    #[serde(skip)]
    pub boss_id: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BoonDef {
    pub id: String,
    pub name: String,
    pub text: String,
    pub weight: u32,
    #[serde(default = "first")]
    pub max_ranks: u32,
    /// Only offered to this hero. These change how an ability works.
    #[serde(default)]
    pub class: Option<String>,
    pub effects: Vec<Effect>,
    #[serde(skip)]
    pub class_id: Option<u16>,
}

/// Toggleable tabletop rules. Servers send theirs to every client.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RulesModules {
    pub graze: bool,
    pub advantage: bool,
    /// A lethal blow asks for a d20: 10 or more and you get back up, once per floor.
    pub death_saves: bool,
    pub friendly_fire: bool,
    pub monster_criticals: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DifficultyDef {
    pub name: String,
    pub text: String,
    pub monster_health: f32,
    pub monster_damage: f32,
    pub death_save_dc: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tuning {
    pub modules: RulesModules,
    pub difficulties: Vec<DifficultyDef>,
    pub floor_health_growth: f32,
    pub floor_damage_growth: f32,
    pub party_health_growth: f32,
    pub xp_base: u32,
    pub xp_growth: f32,
    pub flask_heal: f32,
    pub flask_charges: u8,
    pub kills_per_flask: u8,
    pub altar_blood_price: f32,
    pub reforge_cost: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct ItemsFile {
    bases: Vec<ItemBase>,
    affixes: Vec<AffixDef>,
    legendaries: Vec<LegendaryDef>,
    sets: Vec<SetDef>,
}

#[derive(Debug, Clone, Deserialize)]
struct StatusFile {
    statuses: Vec<StatusDef>,
    reactions: Vec<Reaction>,
}

/// Every definition in the game. Immutable once loaded.
#[derive(Debug, Clone)]
pub struct ContentDb {
    pub tuning: Tuning,
    pub abilities: Vec<AbilityDef>,
    pub statuses: Vec<StatusDef>,
    pub reactions: Vec<Reaction>,
    pub archetypes: Vec<ArchetypeDef>,
    pub monsters: Vec<MonsterDef>,
    pub elites: Vec<EliteDef>,
    pub biomes: Vec<BiomeDef>,
    pub boons: Vec<BoonDef>,
    pub bases: Vec<ItemBase>,
    pub affixes: Vec<AffixDef>,
    pub legendaries: Vec<LegendaryDef>,
    pub sets: Vec<SetDef>,
    /// Compared at connect time so mismatched content is refused, not desynced.
    pub fingerprint: u64,
}

macro_rules! embedded {
    ($($name:literal),*) => {
        const FILES: &[(&str, &str)] =
            &[$(($name, include_str!(concat!("../../../assets/content/", $name)))),*];
    };
}
embedded!(
    "tuning.ron",
    "abilities.ron",
    "statuses.ron",
    "archetypes.ron",
    "monsters.ron",
    "elites.ron",
    "biomes.ron",
    "boons.ron",
    "items.ron"
);

struct Sources(Vec<(&'static str, String)>);

impl Sources {
    fn parse<T: DeserializeOwned>(&self, name: &'static str) -> Result<T, ContentError> {
        let text = self.0.iter().find(|(n, _)| *n == name).map_or("", |(_, t)| t.as_str());
        ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(|e| ContentError::Parse { file: name, source: Box::new(e) })
    }
}

impl ContentDb {
    /// The content compiled into the binary.
    pub fn embedded() -> Result<Self, ContentError> {
        Self::build(&Sources(FILES.iter().map(|(n, t)| (*n, (*t).to_owned())).collect()))
    }

    /// Embedded content with any file present in `dir` taking precedence.
    pub fn load(dir: &Path) -> Result<Self, ContentError> {
        let mut sources = Vec::new();
        for (name, embedded) in FILES {
            let path = dir.join(name);
            let text = if path.exists() {
                std::fs::read_to_string(&path).map_err(|source| ContentError::Read { path, source })?
            } else {
                (*embedded).to_owned()
            };
            sources.push((*name, text));
        }
        Self::build(&Sources(sources))
    }

    fn build(src: &Sources) -> Result<Self, ContentError> {
        let items: ItemsFile = src.parse("items.ron")?;
        let status: StatusFile = src.parse("statuses.ron")?;
        // Line endings are stripped so a Windows checkout matches a Linux server.
        let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
        for (_, text) in &src.0 {
            text.lines().for_each(|l| hash.write(l.trim_end().as_bytes()));
        }
        let mut db = Self {
            tuning: src.parse("tuning.ron")?,
            abilities: src.parse("abilities.ron")?,
            statuses: status.statuses,
            reactions: status.reactions,
            archetypes: src.parse("archetypes.ron")?,
            monsters: src.parse("monsters.ron")?,
            elites: src.parse("elites.ron")?,
            biomes: src.parse("biomes.ron")?,
            boons: src.parse("boons.ron")?,
            bases: items.bases,
            affixes: items.affixes,
            legendaries: items.legendaries,
            sets: items.sets,
            fingerprint: hash.finish(),
        };
        db.resolve()?;
        db.validate()?;
        Ok(db)
    }

    /// Turns every name reference into an index, reporting the ones that dangle.
    fn resolve(&mut self) -> Result<(), ContentError> {
        let abilities = index("ability", self.abilities.iter().map(|a| a.id.as_str()))?;
        let monsters = index("monster", self.monsters.iter().map(|m| m.id.as_str()))?;
        let bases = index("item base", self.bases.iter().map(|b| b.id.as_str()))?;
        let link = |r: &mut AbilityRef, owner: &str| -> Result<(), ContentError> {
            r.id = find(&abilities, "ability", &r.name, owner)?;
            Ok(())
        };
        let link_effects = |effects: &mut [Effect], owner: &str| -> Result<(), ContentError> {
            for e in effects {
                match e {
                    Effect::Proc {
                        action: ProcAction::CastOnSelf(r) | ProcAction::CastOnTarget(r), ..
                    } => {
                        link(r, owner)?;
                    }
                    Effect::Swap(from, to) => {
                        link(from, owner)?;
                        link(to, owner)?;
                    }
                    _ => {}
                }
            }
            Ok(())
        };
        for a in &mut self.archetypes {
            for r in &mut a.abilities {
                link(r, &a.id)?;
            }
            link_effects(&mut a.gift.effects, &a.id)?;
            find(&bases, "item base", &a.weapon, &a.id)?;
        }
        for m in &mut self.monsters {
            for attack in &mut m.attacks {
                link(&mut attack.ability, &m.id)?;
            }
            if let Some(r) = &mut m.on_death {
                link(r, &m.id)?;
            }
        }
        for a in &mut self.abilities {
            if let Some(r) = &mut a.chain {
                link(r, &a.id)?;
            }
        }
        for e in &mut self.elites {
            link_effects(&mut e.effects, &e.id)?;
            if let Some(r) = &mut e.on_death {
                link(r, &e.id)?;
            }
        }
        for r in &mut self.reactions {
            if let Outcome::Cast(a) = &mut r.outcome {
                link(a, &r.name)?;
            }
        }
        for b in &mut self.biomes {
            for p in &mut b.packs {
                p.resolved = p
                    .members
                    .iter()
                    .map(|(name, n)| Ok((find(&monsters, "monster", name, &b.id)?, *n)))
                    .collect::<Result<_, ContentError>>()?;
            }
            b.elite_ids =
                b.elites.iter().map(|n| find(&monsters, "monster", n, &b.id)).collect::<Result<_, _>>()?;
            b.boss_id = find(&monsters, "monster", &b.boss, &b.id)?;
            for h in &mut b.hazards {
                link(&mut h.ability, &h.id)?;
            }
        }
        for b in &mut self.boons {
            link_effects(&mut b.effects, &b.id)?;
            if let Some(class) = &b.class {
                let i = self.archetypes.iter().position(|a| a.id == *class);
                let unknown = || ContentError::Invalid(format!("'{}' is for unknown hero '{class}'", b.id));
                b.class_id = Some(i.ok_or_else(unknown)? as u16);
            }
        }
        for l in &mut self.legendaries {
            link_effects(&mut l.effects, &l.id)?;
            l.base_id = find(&bases, "item base", &l.base, &l.id)?;
        }
        for s in &mut self.sets {
            for (_, effects) in &mut s.bonuses {
                link_effects(effects, &s.id)?;
            }
            s.piece_ids =
                s.pieces.iter().map(|n| find(&bases, "item base", n, &s.id)).collect::<Result<_, _>>()?;
        }
        Ok(())
    }

    fn validate(&self) -> Result<(), ContentError> {
        let fail = |msg: String| Err(ContentError::Invalid(msg));
        for a in &self.abilities {
            if a.damage.is_none() && a.inflicts.is_empty() {
                return fail(format!("ability '{}' neither damages nor inflicts anything", a.id));
            }
            if let Shape::Zone { every, .. } = a.shape
                && every < 0.05
            {
                return fail(format!("ability '{}' ticks too often", a.id));
            }
        }
        for a in &self.abilities {
            // Walking a chain must end, or a combo would never finish.
            let mut next = a.chain.as_ref();
            for _ in 0..Self::MAX_COMBO {
                next = next.and_then(|r| self.ability(r.id).chain.as_ref());
            }
            if next.is_some() {
                return fail(format!("the combo starting with '{}' never ends", a.id));
            }
        }
        if self.elites.is_empty() {
            return fail("at least one elite power is needed".into());
        }
        for s in Status::ALL {
            if self.statuses.iter().filter(|d| d.status == s).count() != 1 {
                return fail(format!("status {s:?} needs exactly one definition"));
            }
        }
        for m in &self.monsters {
            if m.attacks.is_empty() || m.health <= 0 || m.speed <= 0.0 {
                return fail(format!("monster '{}' needs attacks, health and speed", m.id));
            }
        }
        for b in &self.biomes {
            if b.floors == 0 || b.packs.is_empty() || b.elite_ids.is_empty() || b.hazards.is_empty() {
                return fail(format!("biome '{}' needs floors, packs, elites and hazards", b.id));
            }
            if !b.packs.iter().any(|p| p.min_floor <= 1 && p.weight > 0) {
                return fail(format!("biome '{}' has no pack for the first floor", b.id));
            }
        }
        if self.boons.len() < 3 {
            return fail("at least three boons are needed for a level-up choice".into());
        }
        if self.archetypes.is_empty() || self.biomes.is_empty() || self.tuning.difficulties.is_empty() {
            return fail("archetypes, biomes and difficulties must not be empty".into());
        }
        Ok(())
    }

    #[must_use]
    pub fn ability(&self, id: u16) -> &AbilityDef {
        &self.abilities[id as usize]
    }

    const MAX_COMBO: usize = 8;

    /// The ability `step` presses into the combo that starts with `first`.
    #[must_use]
    pub fn combo(&self, first: u16, step: u8) -> u16 {
        (0..step).fold(first, |id, _| self.ability(id).chain.as_ref().map_or(id, |r| r.id))
    }

    /// Whether an ability belongs to the dungeon rather than to heroes.
    #[must_use]
    pub fn hostile(&self, ability: u16) -> bool {
        let casts = |effects: &[Effect]| {
            effects.iter().any(|e| {
                matches!(e, Effect::Proc { action: ProcAction::CastOnSelf(r) | ProcAction::CastOnTarget(r), .. }
                    if r.id == ability)
            })
        };
        let is = |r: &Option<AbilityRef>| r.as_ref().is_some_and(|r| r.id == ability);
        self.monsters.iter().any(|m| m.attacks.iter().any(|a| a.ability.id == ability) || is(&m.on_death))
            || self.elites.iter().any(|e| casts(&e.effects) || is(&e.on_death))
            || self.biomes.iter().any(|b| b.hazards.iter().any(|h| h.ability.id == ability))
    }

    /// Indexing is safe: validation guarantees one definition per status.
    #[must_use]
    pub fn status(&self, s: Status) -> &StatusDef {
        self.statuses.iter().find(|d| d.status == s).unwrap_or(&self.statuses[0])
    }

    #[must_use]
    pub fn ability_id(&self, name: &str) -> Option<u16> {
        self.abilities.iter().position(|a| a.id == name).map(|i| i as u16)
    }

    #[must_use]
    pub fn monster_id(&self, name: &str) -> Option<u16> {
        self.monsters.iter().position(|a| a.id == name).map(|i| i as u16)
    }
}

fn index<'a>(what: &str, names: impl Iterator<Item = &'a str>) -> Result<HashMap<String, u16>, ContentError> {
    let mut map = HashMap::new();
    for (i, n) in names.enumerate() {
        if map.insert(n.to_owned(), i as u16).is_some() {
            return Err(ContentError::Invalid(format!("duplicate {what} '{n}'")));
        }
    }
    Ok(map)
}

fn find(map: &HashMap<String, u16>, what: &str, name: &str, owner: &str) -> Result<u16, ContentError> {
    map.get(name)
        .copied()
        .ok_or_else(|| ContentError::Invalid(format!("'{owner}' refers to unknown {what} '{name}'")))
}

/// FNV-1a. Stable across platforms and Rust releases, unlike `DefaultHasher`.
pub struct Fnv(pub u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_content_is_valid() {
        let db = ContentDb::embedded().unwrap_or_else(|e| panic!("{e}"));
        assert!(db.archetypes.len() >= 3);
    }

    #[test]
    fn dangling_reference_names_the_culprit() {
        let mut sources: Vec<_> = FILES.iter().map(|(n, t)| (*n, (*t).to_owned())).collect();
        for (name, text) in &mut sources {
            if *name == "monsters.ron" {
                *text = text.replacen("\"rusty_slash\"", "\"no_such_thing\"", 1);
            }
        }
        let err = ContentDb::build(&Sources(sources)).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(err.contains("no_such_thing"), "{err}");
    }
}
