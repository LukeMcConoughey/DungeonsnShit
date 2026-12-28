//! Itemization: bases, affixes, legendaries, sets, rolling and crafting.

use crate::{content::ContentDb, effects::Effect, rng::Pcg32, stats::Stat};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Slot {
    Weapon,
    Helm,
    Armour,
    Boots,
    Ring,
    Amulet,
}

impl Slot {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] =
        [Self::Weapon, Self::Helm, Self::Armour, Self::Boots, Self::Ring, Self::Amulet];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rarity {
    Common,
    Magic,
    Rare,
    Set,
    Legendary,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemBase {
    pub id: String,
    pub name: String,
    pub slot: Slot,
    #[serde(default = "ten")]
    pub weight: u32,
    pub implicit: Vec<(Stat, i32)>,
}

fn ten() -> u32 {
    10
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffixDef {
    pub id: String,
    pub name: String,
    pub prefix: bool,
    pub stat: Stat,
    /// Value range at item level 1.
    pub range: (i32, i32),
    /// Percentage added to the range per item level.
    #[serde(default)]
    pub growth: i32,
    /// Slots it can appear on. Empty means any.
    #[serde(default)]
    pub slots: Vec<Slot>,
    #[serde(default = "ten")]
    pub weight: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LegendaryDef {
    pub id: String,
    pub name: String,
    pub base: String,
    pub text: String,
    pub flavour: String,
    pub effects: Vec<Effect>,
    #[serde(skip)]
    pub base_id: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetDef {
    pub id: String,
    pub name: String,
    pub pieces: Vec<String>,
    pub bonuses: Vec<(u8, Vec<Effect>)>,
    pub texts: Vec<String>,
    #[serde(skip)]
    pub piece_ids: Vec<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Affix {
    pub def: u16,
    pub value: i16,
}

/// A rolled item. Definitions are referenced by index to stay small on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub uid: u32,
    pub base: u16,
    pub level: u8,
    pub rarity: Rarity,
    pub affixes: Vec<Affix>,
    pub legendary: Option<u16>,
    pub set: Option<u16>,
}

impl Item {
    #[must_use]
    pub fn slot(&self, db: &ContentDb) -> Slot {
        db.bases[self.base as usize].slot
    }

    #[must_use]
    pub fn name(&self, db: &ContentDb) -> String {
        let base = &db.bases[self.base as usize].name;
        if let Some(l) = self.legendary {
            return db.legendaries[l as usize].name.clone();
        }
        if let Some(s) = self.set {
            return format!("{} {base}", db.sets[s as usize].name);
        }
        let affix = |prefix| {
            self.affixes
                .iter()
                .map(|a| &db.affixes[a.def as usize])
                .find(|d| d.prefix == prefix)
                .map(|d| d.name.as_str())
        };
        match (affix(true), affix(false)) {
            (Some(p), Some(s)) => format!("{p} {base} {s}"),
            (Some(p), None) => format!("{p} {base}"),
            (None, Some(s)) => format!("{base} {s}"),
            (None, None) => base.clone(),
        }
    }

    /// All flat stats on the item, implicit first.
    pub fn stats<'a>(&'a self, db: &'a ContentDb) -> impl Iterator<Item = (Stat, i32)> + 'a {
        db.bases[self.base as usize]
            .implicit
            .iter()
            .map(|(s, v)| (*s, scale(*v, 6, self.level)))
            .chain(self.affixes.iter().map(|a| (db.affixes[a.def as usize].stat, i32::from(a.value))))
    }

    /// Embers gained by breaking the item down.
    #[must_use]
    pub fn salvage_value(&self) -> u32 {
        match self.rarity {
            Rarity::Common => 1,
            Rarity::Magic => 3,
            Rarity::Rare => 8,
            Rarity::Set => 15,
            Rarity::Legendary => 25,
        }
    }

    /// Rough worth, used by bots and by the "better" arrow in the UI.
    #[must_use]
    pub fn score(&self, db: &ContentDb) -> i32 {
        let stats: i32 = self
            .stats(db)
            .map(|(s, v)| match s {
                Stat::MaxHealth => v,
                Stat::Defence | Stat::Accuracy | Stat::LifeOnHit | Stat::Regen => v * 9,
                Stat::CritRange => v * 14,
                Stat::Power | Stat::Haste => v * 3,
                Stat::Recovery | Stat::MoveSpeed => v * 2,
                _ => v,
            })
            .sum();
        stats + if self.legendary.is_some() { 60 } else { 0 } + if self.set.is_some() { 25 } else { 0 }
    }
}

fn scale(value: i32, growth: i32, level: u8) -> i32 {
    value + value * growth * (i32::from(level) - 1) / 100
}

/// Chooses a rarity. `luck` shifts weight from common towards the top.
pub fn roll_rarity(rng: &mut Pcg32, luck: u32) -> Rarity {
    let weights = [60u32.saturating_sub(luck * 2), 28 + luck, 9 + luck, 2 + luck / 5, 2 + luck / 5];
    match rng.weighted(weights.into_iter()) {
        Some(1) => Rarity::Magic,
        Some(2) => Rarity::Rare,
        Some(3) => Rarity::Set,
        Some(4) => Rarity::Legendary,
        _ => Rarity::Common,
    }
}

pub fn roll_item(db: &ContentDb, rng: &mut Pcg32, uid: u32, level: u8, rarity: Rarity) -> Item {
    let mut item = Item { uid, base: 0, level, rarity, affixes: Vec::new(), legendary: None, set: None };
    match rarity {
        Rarity::Legendary if !db.legendaries.is_empty() => {
            let l = rng.below(db.legendaries.len() as u32);
            item.legendary = Some(l as u16);
            item.base = db.legendaries[l as usize].base_id;
        }
        Rarity::Set if !db.sets.is_empty() => {
            let s = rng.below(db.sets.len() as u32);
            item.set = Some(s as u16);
            item.base = rng.pick(&db.sets[s as usize].piece_ids).copied().unwrap_or(0);
        }
        _ => item.base = rng.weighted(db.bases.iter().map(|b| b.weight)).unwrap_or(0) as u16,
    }
    reroll_affixes(db, rng, &mut item);
    item
}

/// Crafting: keeps the base, legendary power and set, rerolls everything else.
pub fn reroll_affixes(db: &ContentDb, rng: &mut Pcg32, item: &mut Item) {
    let count = match item.rarity {
        Rarity::Common => 0,
        Rarity::Magic => rng.range(1, 2),
        Rarity::Rare => rng.range(3, 4),
        Rarity::Set | Rarity::Legendary => 2,
    };
    let slot = item.slot(db);
    item.affixes.clear();
    for _ in 0..count {
        let taken = &item.affixes;
        // One affix per stat, and at most two of each kind so names stay readable.
        let weights = db.affixes.iter().map(|d| {
            let fits = d.slots.is_empty() || d.slots.contains(&slot);
            let kin = taken.iter().filter(|a| db.affixes[a.def as usize].prefix == d.prefix).count();
            let duplicate = taken.iter().any(|a| db.affixes[a.def as usize].stat == d.stat);
            if fits && kin < 2 && !duplicate { d.weight } else { 0 }
        });
        let Some(i) = rng.weighted(weights) else { break };
        let def = &db.affixes[i];
        let value = scale(rng.range(def.range.0, def.range.1), def.growth, item.level).max(1);
        item.affixes.push(Affix { def: i as u16, value: value as i16 });
    }
}

/// The gear a hero is wearing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Equipment(pub [Option<Item>; Slot::COUNT]);

impl Equipment {
    pub fn slot_mut(&mut self, slot: Slot) -> &mut Option<Item> {
        &mut self.0[slot as usize]
    }

    #[must_use]
    pub fn get(&self, slot: Slot) -> Option<&Item> {
        self.0[slot as usize].as_ref()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.0.iter().flatten()
    }

    #[must_use]
    pub fn set_count(&self, set: u16) -> u8 {
        self.iter().filter(|i| i.set == Some(set)).count() as u8
    }

    /// Special effects from legendaries and completed set bonuses.
    pub fn effects<'a>(&'a self, db: &'a ContentDb) -> impl Iterator<Item = &'a Effect> {
        let legendary =
            self.iter().filter_map(|i| i.legendary).flat_map(|l| db.legendaries[l as usize].effects.iter());
        let sets = db.sets.iter().enumerate().flat_map(|(i, s)| {
            let worn = self.set_count(i as u16);
            s.bonuses.iter().filter(move |(need, _)| worn >= *need).flat_map(|(_, e)| e.iter())
        });
        legendary.chain(sets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::sync::LazyLock;

    static DB: LazyLock<ContentDb> =
        LazyLock::new(|| ContentDb::embedded().unwrap_or_else(|e| panic!("{e}")));

    proptest! {
        #[test]
        fn rolled_items_are_well_formed(seed: u64, level in 1u8..30, luck in 0u32..40) {
            let mut rng = Pcg32::new(seed, 9);
            let rarity = roll_rarity(&mut rng, luck);
            let item = roll_item(&DB, &mut rng, 1, level, rarity);
            let slot = item.slot(&DB);
            let mut stats = Vec::new();
            for a in &item.affixes {
                let def = &DB.affixes[a.def as usize];
                prop_assert!(def.slots.is_empty() || def.slots.contains(&slot));
                prop_assert!(!stats.contains(&def.stat), "duplicate stat");
                prop_assert!(a.value > 0);
                stats.push(def.stat);
            }
            prop_assert_eq!(item.legendary.is_some(), rarity == Rarity::Legendary);
            prop_assert_eq!(item.set.is_some(), rarity == Rarity::Set);
            prop_assert!(!item.name(&DB).is_empty());
        }
    }

    #[test]
    fn set_bonuses_need_enough_pieces() {
        let piece = |base, uid| Item {
            uid,
            base,
            level: 1,
            rarity: Rarity::Set,
            affixes: vec![],
            legendary: None,
            set: Some(0),
        };
        let set = &DB.sets[0];
        let mut gear = Equipment::default();
        let first = piece(set.piece_ids[0], 1);
        let slot = first.slot(&DB);
        *gear.slot_mut(slot) = Some(first);
        assert_eq!(gear.effects(&DB).count(), 0);
        let second = piece(set.piece_ids[1], 2);
        let slot = second.slot(&DB);
        *gear.slot_mut(slot) = Some(second);
        assert!(gear.effects(&DB).count() > 0);
    }
}
