//! Hybrid resolution: positioning decides *whether* you are hit, a d20 decides
//! *how well*. A failed roll grazes for half damage instead of whiffing, so a
//! swing that connects on screen always does something. See ADR 0004.

use crate::{
    dice::{Dice, Edge, d20},
    rng::Pcg32,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Graze,
    Hit,
    Critical,
}

#[derive(Debug, Clone, Copy)]
pub struct Attack {
    pub accuracy: i32,
    pub defence: i32,
    pub edge: Edge,
    /// Extra faces of the d20 that count as critical. 0 means only a 20.
    pub crit_range: i32,
    /// Critical whatever the roll says.
    pub certain: bool,
    pub crit_power: f32,
    pub multiplier: f32,
    pub allow_graze: bool,
    pub allow_crit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    pub outcome: Outcome,
    pub natural: i32,
    pub damage: i32,
}

pub fn resolve(attack: &Attack, dice: Dice, rng: &mut Pcg32) -> Resolved {
    let natural = d20(rng, attack.edge);
    // Crit range is capped so no build turns every swing into a critical.
    let crit_at = 20 - attack.crit_range.clamp(0, 10);
    let outcome = if attack.certain || attack.allow_crit && natural >= crit_at {
        Outcome::Critical
    } else if (natural != 1 && natural + attack.accuracy >= 10 + attack.defence) || !attack.allow_graze {
        Outcome::Hit
    } else {
        Outcome::Graze
    };
    let rolled = match outcome {
        Outcome::Critical => dice.roll_critical(rng) as f32 * attack.crit_power,
        Outcome::Hit => dice.roll(rng) as f32,
        Outcome::Graze => dice.roll(rng) as f32 * 0.5,
    };
    let damage = (rolled * attack.multiplier).round().max(1.0) as i32;
    Resolved { outcome, natural, damage }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn attack() -> Attack {
        Attack {
            accuracy: 5,
            defence: 3,
            edge: Edge::Even,
            crit_range: 0,
            certain: false,
            crit_power: 1.0,
            multiplier: 1.0,
            allow_graze: true,
            allow_crit: true,
        }
    }

    #[test]
    fn natural_twenty_always_crits_and_one_never_hits_clean() {
        let mut rng = Pcg32::new(3, 3);
        let dice = Dice { count: 1, sides: 6, bonus: 0 };
        let hopeless = Attack { defence: 99, ..attack() };
        let certain = Attack { accuracy: 99, ..attack() };
        for _ in 0..2_000 {
            let r = resolve(&hopeless, dice, &mut rng);
            assert_eq!(r.outcome == Outcome::Critical, r.natural == 20);
            let r = resolve(&certain, dice, &mut rng);
            assert_eq!(r.outcome == Outcome::Graze, r.natural == 1);
        }
    }

    proptest! {
        #[test]
        fn damage_is_always_positive(acc in -10i32..30, def in -10i32..30, mult in 0.0f32..5.0, seed: u64) {
            let a = Attack { accuracy: acc, defence: def, multiplier: mult, ..attack() };
            let r = resolve(&a, Dice { count: 1, sides: 4, bonus: -2 }, &mut Pcg32::new(seed, 1));
            prop_assert!(r.damage >= 1);
        }
    }
}
