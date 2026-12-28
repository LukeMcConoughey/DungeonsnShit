//! Character statistics as a flat array indexed by [`Stat`].

use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};

macro_rules! stats {
    ($($name:ident => $label:literal, $suffix:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Stat { $($name),* }

        impl Stat {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            #[must_use]
            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label),* }
            }

            #[must_use]
            pub fn suffix(self) -> &'static str {
                match self { $(Self::$name => $suffix),* }
            }
        }
    };
}

stats! {
    MaxHealth => "Maximum Health", "";
    Regen => "Health per second", "";
    Defence => "Defence", "";
    Accuracy => "Accuracy", "";
    Power => "Damage", "%";
    PhysicalPower => "Physical Damage", "%";
    FirePower => "Fire Damage", "%";
    ColdPower => "Cold Damage", "%";
    StormPower => "Storm Damage", "%";
    VenomPower => "Venom Damage", "%";
    CritRange => "Critical Range", "";
    CritPower => "Critical Damage", "%";
    MoveSpeed => "Movement Speed", "%";
    Haste => "Attack Speed", "%";
    Recovery => "Cooldown Recovery", "%";
    LifeOnHit => "Life on Hit", "";
    Affliction => "Status Duration", "%";
    FocusGain => "Focus Gain", "%";
    Thorns => "Thorns Damage", "";
}

const COUNT: usize = Stat::ALL.len();

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stats([i32; COUNT]);

impl Stats {
    /// `100` plus the stat, as a multiplier. Never below 10%.
    #[must_use]
    pub fn factor(&self, stat: Stat) -> f32 {
        (1.0 + self[stat] as f32 / 100.0).max(0.1)
    }
}

impl Index<Stat> for Stats {
    type Output = i32;
    fn index(&self, s: Stat) -> &i32 {
        &self.0[s as usize]
    }
}

impl IndexMut<Stat> for Stats {
    fn index_mut(&mut self, s: Stat) -> &mut i32 {
        &mut self.0[s as usize]
    }
}
