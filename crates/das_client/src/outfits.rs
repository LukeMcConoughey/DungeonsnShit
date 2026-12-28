//! Who is who: the sculpted figure for each hero and monster, what they carry,
//! and which animations they move with.

use bevy::prelude::*;
use das_rules::content::Figure;

/// Something in a hand.
#[derive(Debug, Clone, Copy)]
pub struct Held {
    pub prop: &'static str,
    pub right: bool,
    pub at: Vec3,
    pub scale: f32,
    /// Where the business end is, for trails.
    pub tip: f32,
}

/// The clips a figure moves with.
#[derive(Debug, Clone)]
pub struct Manner {
    pub idle: &'static str,
    pub walk: &'static str,
    pub run: &'static str,
    /// Metres covered by one second of the running clip at full scale.
    pub stride: f32,
    pub asleep: &'static str,
    pub death: &'static str,
    /// By ability slot, or by place in a monster's attack list.
    pub attacks: Vec<Attack>,
    /// How a hero ends a combo.
    pub finish: Option<Attack>,
    /// While a channelled or charging pose lasts.
    pub channel: &'static str,
    pub charge: &'static str,
    /// Leans the whole figure forward. Radians.
    pub stoop: f32,
    /// How badly it twitches. 0 for anybody still using their own muscles.
    pub unrest: f32,
}

/// A clip and the moment in it, in seconds, when the blow lands.
#[derive(Debug, Clone, Copy)]
pub struct Attack {
    pub clip: &'static str,
    pub lands: f32,
    /// Used on every other swing, so nobody looks like a metronome.
    pub alternate: Option<(&'static str, f32)>,
}

const fn attack(clip: &'static str, lands: f32) -> Attack {
    Attack { clip, lands, alternate: None }
}

const fn attacks(clip: &'static str, lands: f32, other: &'static str, then: f32) -> Attack {
    Attack { clip, lands, alternate: Some((other, then)) }
}

pub struct Outfit {
    pub figure: &'static str,
    pub held: Vec<Held>,
    pub manner: Manner,
    pub scale: f32,
    /// How brightly its eyes and embers burn.
    pub glow: f32,
    pub rim: LinearRgba,
    /// Falls apart rather than falling over.
    pub bony: bool,
}

const HERO_MANNER: Manner = Manner {
    idle: "Idle",
    walk: "Walking_A",
    run: "Running_A",
    stride: 4.6,
    asleep: "Lie_Idle",
    death: "Death_A",
    attacks: Vec::new(),
    finish: None,
    channel: "Spellcasting",
    charge: "Block_Attack",
    stoop: 0.0,
    unrest: 0.0,
};

const BONE_MANNER: Manner = Manner {
    idle: "Idle_Combat",
    walk: "Walking_A",
    run: "Running_C",
    asleep: "Skeletons_Inactive_Floor_Pose",
    death: "Death_C_Skeletons",
    stride: 4.6,
    attacks: Vec::new(),
    finish: None,
    channel: "Spellcasting",
    charge: "Block_Attack",
    stoop: 0.06,
    unrest: 1.0,
};

const fn right(prop: &'static str, scale: f32, tip: f32) -> Held {
    Held { prop, right: true, at: Vec3::ZERO, scale, tip }
}

const fn left(prop: &'static str, scale: f32) -> Held {
    Held { prop, right: false, at: Vec3::new(0.0, 0.0, 0.10), scale, tip: 0.0 }
}

pub fn hero(class: u8) -> Outfit {
    match class {
        0 => Outfit {
            figure: "Warden",
            held: vec![right("Headsman", 1.0, 1.1), left("CoffinLid", 1.0)],
            manner: Manner {
                attacks: vec![
                    attacks("1H_Melee_Attack_Slice_Diagonal", 0.4, "1H_Melee_Attack_Slice_Horizontal", 0.24),
                    attack("1H_Melee_Attack_Jump_Chop", 0.74),
                    attack("Block_Attack", 0.4),
                    attack("2H_Melee_Attack_Spinning", 0.3),
                    attack("2H_Melee_Attack_Chop", 0.82),
                ],
                finish: Some(attack("1H_Melee_Attack_Chop", 0.6)),
                ..HERO_MANNER
            },
            scale: 1.0,
            glow: 5.0,
            rim: LinearRgba::new(0.55, 0.7, 1.0, 0.22),
            bony: false,
        },
        1 => Outfit {
            figure: "Ashcaller",
            held: vec![right("Censer", 1.0, 1.3)],
            manner: Manner {
                idle: "2H_Melee_Idle",
                attacks: vec![
                    attack("Spellcast_Shoot", 0.3),
                    attack("2H_Melee_Attack_Chop", 0.82),
                    attack("Throw", 0.75),
                    attack("Spellcast_Raise", 0.3),
                    attack("Spellcast_Raise", 0.3),
                ],
                finish: Some(attack("2H_Melee_Attack_Stab", 0.7)),
                ..HERO_MANNER
            },
            scale: 0.98,
            glow: 7.0,
            rim: LinearRgba::new(1.0, 0.5, 0.22, 0.24),
            bony: false,
        },
        _ => Outfit {
            figure: "Gravestalker",
            held: vec![right("Arbalest", 1.0, 0.4)],
            manner: Manner {
                idle: "2H_Melee_Idle",
                attacks: vec![
                    attack("2H_Ranged_Shoot", 0.1),
                    attack("2H_Ranged_Shoot", 0.1),
                    attack("Dodge_Forward", 0.1),
                    attack("Throw", 0.75),
                    attack("Spellcast_Raise", 0.3),
                ],
                finish: Some(attack("2H_Ranged_Shoot", 0.1)),
                charge: "Dodge_Forward",
                ..HERO_MANNER
            },
            scale: 0.98,
            glow: 2.6,
            rim: LinearRgba::new(0.5, 0.9, 0.7, 0.22),
            bony: false,
        },
    }
}

pub fn monster(figure: Figure) -> Outfit {
    let base = Outfit {
        figure: "Soldier",
        held: vec![],
        manner: BONE_MANNER,
        scale: 0.96,
        glow: 6.0,
        rim: LinearRgba::new(0.45, 0.6, 1.0, 0.16),
        bony: true,
    };
    match figure {
        Figure::Skeleton => Outfit {
            held: vec![right("Falchion", 1.0, 0.95), left("RoundShield", 0.9)],
            manner: Manner {
                attacks: vec![attacks("1H_Melee_Attack_Slice_Diagonal", 0.4, "1H_Melee_Attack_Chop", 0.6)],
                ..BONE_MANNER
            },
            ..base
        },
        Figure::Archer => Outfit {
            figure: "Hanged",
            held: vec![right("GallowsBow", 0.95, 0.3)],
            manner: Manner { attacks: vec![attack("1H_Ranged_Shoot", 0.1)], stoop: 0.0, ..BONE_MANNER },
            scale: 1.02,
            ..base
        },
        Figure::Ghoul => Outfit {
            figure: "Ghoul",
            manner: Manner {
                idle: "Unarmed_Idle",
                walk: "Walking_C",
                attacks: vec![
                    attack("1H_Melee_Attack_Jump_Chop", 0.74),
                    attacks("Unarmed_Melee_Attack_Punch_A", 0.5, "Unarmed_Melee_Attack_Punch_B", 0.5),
                ],
                charge: "Jump_Idle",
                stoop: 0.55,
                unrest: 1.8,
                ..BONE_MANNER
            },
            scale: 1.0,
            bony: false,
            ..base
        },
        Figure::Necromancer => Outfit {
            figure: "Mourner",
            held: vec![right("FuneralStaff", 1.0, 1.3)],
            manner: Manner {
                attacks: vec![attack("Spellcast_Shoot", 0.3)],
                channel: "Spellcast_Raise",
                idle: "Idle",
                unrest: 0.35,
                stoop: 0.0,
                ..BONE_MANNER
            },
            scale: 1.12,
            rim: LinearRgba::new(0.3, 1.0, 0.7, 0.22),
            ..base
        },
        Figure::Bloater => Outfit {
            figure: "Bloater",
            manner: Manner {
                idle: "Unarmed_Idle",
                walk: "Walking_C",
                run: "Walking_C",
                stride: 2.0,
                asleep: "Lie_Idle",
                death: "Death_A",
                attacks: vec![attack("Unarmed_Melee_Attack_Kick", 0.3)],
                stoop: 0.05,
                unrest: 0.7,
                ..HERO_MANNER
            },
            glow: 2.4,
            rim: LinearRgba::new(0.6, 0.9, 0.3, 0.16),
            bony: false,
            ..base
        },
        Figure::Knight => Outfit {
            figure: "TombKnight",
            held: vec![right("TombSword", 0.95, 1.8)],
            manner: Manner {
                idle: "2H_Melee_Idle",
                run: "Running_B",
                asleep: "Sit_Chair_Idle",
                death: "Death_B",
                attacks: vec![
                    attack("2H_Melee_Attack_Chop", 0.82),
                    attacks("2H_Melee_Attack_Slice", 0.4, "2H_Melee_Attack_Stab", 0.7),
                ],
                unrest: 0.2,
                ..BONE_MANNER
            },
            scale: 1.05,
            glow: 9.0,
            rim: LinearRgba::new(0.75, 0.4, 0.3, 0.26),
            bony: false,
        },
        Figure::King => Outfit {
            figure: "King",
            held: vec![right("KingAxe", 1.15, 1.45)],
            manner: Manner {
                idle: "2H_Melee_Idle",
                run: "Running_B",
                asleep: "Sit_Chair_Idle",
                attacks: vec![
                    attacks("2H_Melee_Attack_Slice", 0.4, "2H_Melee_Attack_Spin", 1.0),
                    attack("2H_Melee_Attack_Stab", 0.7),
                    attack("Spellcast_Raise", 0.3),
                    attack("Spellcast_Shoot", 0.3),
                    attack("2H_Melee_Attack_Chop", 0.82),
                    attack("Spellcast_Raise", 0.3),
                ],
                charge: "2H_Melee_Attack_Spinning",
                unrest: 0.35,
                ..BONE_MANNER
            },
            glow: 8.0,
            rim: LinearRgba::new(0.9, 0.7, 0.4, 0.28),
            ..base
        },
    }
}

/// Everybody in the Keeper's dungeon. Drawn a little larger than life, since
/// they are looked at from the ceiling.
pub fn kept(kind: das_keep::Kind) -> Outfit {
    use das_keep::Kind;
    const LARGER: f32 = 1.18;
    let one = |o: Outfit, attack: Attack| Outfit {
        scale: o.scale * LARGER,
        manner: Manner { attacks: vec![attack], ..o.manner },
        ..o
    };
    let same = |o: Outfit| Outfit { scale: o.scale * LARGER, ..o };
    match kind {
        Kind::Imp => Outfit {
            figure: "Imp",
            held: vec![right("Pickaxe", 1.15, 0.5)],
            manner: Manner {
                idle: "Unarmed_Idle",
                walk: "Walking_C",
                run: "Running_C",
                stride: 3.6,
                attacks: vec![attack("2H_Melee_Attack_Chop", 0.82)],
                stoop: 0.30,
                unrest: 1.3,
                ..HERO_MANNER
            },
            scale: 0.80,
            glow: 5.0,
            rim: LinearRgba::new(1.0, 0.45, 0.25, 0.30),
            bony: false,
        },
        Kind::Ghoul => one(
            monster(Figure::Ghoul),
            attacks("Unarmed_Melee_Attack_Punch_A", 0.5, "Unarmed_Melee_Attack_Punch_B", 0.5),
        ),
        Kind::Skeleton => same(monster(Figure::Skeleton)),
        Kind::Archer => same(monster(Figure::Archer)),
        Kind::Bloater => same(monster(Figure::Bloater)),
        Kind::Necromancer => same(monster(Figure::Necromancer)),
        Kind::Knight => same(monster(Figure::Knight)),
        // Whoever would come. The relic is a club.
        Kind::Pilgrim => Outfit {
            figure: "Pilgrim",
            held: vec![right("FuneralStaff", 0.9, 1.0)],
            rim: LinearRgba::new(0.55, 0.7, 1.0, 0.22),
            scale: 0.92 * LARGER,
            glow: 1.0,
            ..one(hero(1), attacks("1H_Melee_Attack_Chop", 0.6, "1H_Melee_Attack_Slice_Diagonal", 0.4))
        },
        Kind::Warden => Outfit { figure: "Watchman", ..same(hero(0)) },
        Kind::Ashcaller => same(hero(1)),
        Kind::Gravestalker => same(hero(2)),
        Kind::Lord => Outfit { scale: 1.45 * LARGER, ..same(monster(Figure::King)) },
    }
}

/// A Lord looks like whatever his land is afraid of, and is a head taller.
pub fn lord(land: usize) -> Outfit {
    let of = match land {
        0 => hero(0),
        1 => monster(Figure::Necromancer),
        2 => hero(1),
        3 => hero(2),
        5 => monster(Figure::Knight),
        _ => monster(Figure::King),
    };
    let size = if matches!(land, 1 | 4 | 5) { 1.42 } else { 1.55 };
    // They all swing something heavy, whatever they do for a living.
    let blow = attacks("2H_Melee_Attack_Chop", 0.82, "2H_Melee_Attack_Spinning", 0.3);
    let held = match land {
        1 => vec![right("FuneralStaff", 1.1, 1.2)],
        2 => vec![right("FuneralStaff", 1.1, 1.2)],
        3 => vec![right("Headsman", 1.0, 1.1)],
        _ => of.held.clone(),
    };
    let figure = ["Vane", "Saint", "Regent", "Huntsman"].get(land).copied().unwrap_or(of.figure);
    Outfit {
        figure,
        scale: size * 1.18,
        glow: of.glow.max(3.0),
        held,
        manner: Manner { attacks: vec![blow], ..of.manner },
        ..of
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_art::Pack;

    #[test]
    fn every_outfit_can_be_made() {
        let pack = Pack::decode(include_bytes!("../../../assets/art.pack")).expect("a readable pack");
        let monsters = [
            Figure::Skeleton,
            Figure::Archer,
            Figure::Ghoul,
            Figure::Necromancer,
            Figure::Bloater,
            Figure::Knight,
            Figure::King,
        ];
        for o in (0..3)
            .map(hero)
            .chain(monsters.map(monster))
            .chain(das_keep::Kind::ALL.map(kept))
            .chain((0..6).map(lord))
        {
            assert!(pack.figure(o.figure).is_some(), "no figure {}", o.figure);
            for h in &o.held {
                assert!(pack.prop(h.prop).is_some(), "no prop {}", h.prop);
            }
            let m = o.manner;
            for clip in [m.idle, m.walk, m.run, m.asleep, m.death, m.channel, m.charge] {
                assert!(pack.clip(clip).is_some(), "no clip {clip}");
            }
            for a in m.attacks.iter().chain(&m.finish) {
                for (clip, lands) in [Some((a.clip, a.lands)), a.alternate].into_iter().flatten() {
                    let i = pack.clip(clip).unwrap_or_else(|| panic!("no clip {clip}"));
                    assert!(lands < pack.clips[i].seconds, "{clip} is over before it lands");
                }
            }
        }
    }
}
