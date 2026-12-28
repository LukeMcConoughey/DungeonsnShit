//! Tabletop dice: `"2d6+3"` notation and d20 rolls with advantage.

use crate::rng::Pcg32;
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dice {
    pub count: u16,
    pub sides: u16,
    pub bonus: i32,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("invalid dice '{0}', expected something like 2d6+3")]
pub struct DiceParseError(String);

impl Dice {
    pub fn roll(self, rng: &mut Pcg32) -> i32 {
        let dice: i32 = (0..self.count).map(|_| rng.range(1, i32::from(self.sides))).sum();
        dice + self.bonus
    }

    /// A critical hit rolls the dice twice and adds the bonus once.
    pub fn roll_critical(self, rng: &mut Pcg32) -> i32 {
        self.roll(rng) + self.roll(rng) - self.bonus
    }

    #[must_use]
    pub fn average(self) -> f32 {
        f32::from(self.count) * (f32::from(self.sides) + 1.0) * 0.5 + self.bonus as f32
    }
}

impl FromStr for Dice {
    type Err = DiceParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || DiceParseError(s.to_owned());
        let text: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        let Some((count, rest)) = text.split_once('d') else {
            let bonus = text.parse().map_err(|_| err())?;
            return Ok(Self { count: 0, sides: 0, bonus });
        };
        let split = rest.find(['+', '-']).unwrap_or(rest.len());
        let (sides, bonus) = rest.split_at(split);
        let dice = Self {
            count: if count.is_empty() { 1 } else { count.parse().map_err(|_| err())? },
            sides: sides.parse().map_err(|_| err())?,
            bonus: if bonus.is_empty() { 0 } else { bonus.parse().map_err(|_| err())? },
        };
        if dice.sides == 0 || dice.count > 100 { Err(err()) } else { Ok(dice) }
    }
}

impl fmt::Display for Dice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.count, self.bonus) {
            (0, b) => write!(f, "{b}"),
            (c, 0) => write!(f, "{c}d{}", self.sides),
            (c, b) => write!(f, "{c}d{}{b:+}", self.sides),
        }
    }
}

impl Serialize for Dice {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Dice {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// How many d20s to roll and which to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edge {
    Disadvantage,
    #[default]
    Even,
    Advantage,
}

impl Edge {
    /// Any number of advantages and disadvantages cancel to a single step.
    #[must_use]
    pub fn from_flags(advantage: bool, disadvantage: bool) -> Self {
        match (advantage, disadvantage) {
            (true, false) => Self::Advantage,
            (false, true) => Self::Disadvantage,
            _ => Self::Even,
        }
    }
}

pub fn d20(rng: &mut Pcg32, edge: Edge) -> i32 {
    let first = rng.range(1, 20);
    match edge {
        Edge::Even => first,
        Edge::Advantage => first.max(rng.range(1, 20)),
        Edge::Disadvantage => first.min(rng.range(1, 20)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parses_common_forms() {
        assert_eq!("2d6+3".parse(), Ok(Dice { count: 2, sides: 6, bonus: 3 }));
        assert_eq!("d8".parse(), Ok(Dice { count: 1, sides: 8, bonus: 0 }));
        assert_eq!("1d4-1".parse(), Ok(Dice { count: 1, sides: 4, bonus: -1 }));
        assert_eq!("7".parse(), Ok(Dice { count: 0, sides: 0, bonus: 7 }));
        assert!("2d".parse::<Dice>().is_err());
        assert!("2d0".parse::<Dice>().is_err());
        assert!("fireball".parse::<Dice>().is_err());
    }

    #[test]
    fn advantage_raises_the_average() {
        let mut rng = Pcg32::new(7, 7);
        let mut avg = |edge| (0..20_000).map(|_| d20(&mut rng, edge)).sum::<i32>() as f32 / 20_000.0;
        assert!((avg(Edge::Even) - 10.5).abs() < 0.2);
        assert!((avg(Edge::Advantage) - 13.82).abs() < 0.2);
        assert!((avg(Edge::Disadvantage) - 7.18).abs() < 0.2);
    }

    proptest! {
        #[test]
        fn round_trips_and_stays_in_bounds(count in 1u16..20, sides in 1u16..30, bonus in -20i32..20, seed: u64) {
            let dice = Dice { count, sides, bonus };
            prop_assert_eq!(dice.to_string().parse::<Dice>(), Ok(dice));
            let roll = dice.roll(&mut Pcg32::new(seed, 0));
            prop_assert!(roll >= i32::from(count) + bonus);
            prop_assert!(roll <= i32::from(count) * i32::from(sides) + bonus);
        }
    }
}
