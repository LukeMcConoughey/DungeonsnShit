//! Who wears what: which parts of which models make up each hero and monster,
//! how they are recoloured and built, and which animations they move with.

use crate::{
    art::Sculpt,
    library::{Build, Grade},
};
use bevy::prelude::*;
use das_rules::content::Figure;

/// Parts of one source figure, sharing a texture.
#[derive(Debug, Clone, Copy)]
pub struct Layer {
    pub figure: &'static str,
    /// Fragments of part names to leave out.
    pub without: &'static [&'static str],
    pub grade: Grade,
    pub roughness: f32,
}

/// Something in a hand, or worn by a single bone.
#[derive(Debug, Clone, Copy)]
pub struct Held {
    pub prop: &'static str,
    pub right: bool,
    pub at: Vec3,
    pub scale: f32,
    /// Where the business end is, for trails.
    pub tip: f32,
    pub grade: Grade,
}

/// Metal and wood as painted, slightly aged.
const AGED: Grade = Grade { saturation: 0.85, brightness: 0.95, ..Grade::PLAIN };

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
    pub layers: Vec<Layer>,
    pub held: Vec<Held>,
    pub build: Build,
    pub manner: Manner,
    pub scale: f32,
    /// Light in the eyes, where the figure has any.
    pub eyes: LinearRgba,
    pub rim: LinearRgba,
    pub crowned: bool,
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
    stoop: 0.0,
};

const fn layer(
    figure: &'static str,
    without: &'static [&'static str],
    grade: Grade,
    roughness: f32,
) -> Layer {
    Layer { figure, without, grade, roughness }
}

const fn right(prop: &'static str, scale: f32, tip: f32) -> Held {
    Held { prop, right: true, at: Vec3::ZERO, scale, tip, grade: AGED }
}

const fn left(prop: &'static str, scale: f32) -> Held {
    Held { prop, right: false, at: Vec3::new(0.0, 0.0, 0.12), scale, tip: 0.0, grade: AGED }
}

/// How big a figure is in metres, relative to the original models.
const LIFE_SIZE: f32 = 0.86;

pub fn hero(class: u8) -> Outfit {
    let base = Outfit {
        layers: vec![],
        held: vec![],
        build: Build::HERO,
        manner: HERO_MANNER,
        scale: LIFE_SIZE,
        eyes: LinearRgba::BLACK,
        rim: LinearRgba::new(0.55, 0.7, 1.0, 0.55),
        crowned: false,
        bony: false,
    };
    match class {
        0 => Outfit {
            layers: vec![layer(
                "Knight",
                &[],
                Grade {
                    saturation: 0.85,
                    brightness: 0.84,
                    tint: [0.95, 0.96, 1.03],
                    swap: Some((3.0, 22.0, 354.0, 0.95, 0.55)),
                },
                0.36,
            )],
            held: vec![right("axe_1handed", 1.3, 0.95), left("shield_badge_color", 1.12)],
            build: Build {
                arm: (1.12, 1.16),
                torso: (1.12, 1.06),
                leg: (1.08, 1.42),
                head: 0.74,
                hand: 1.05,
            },
            manner: Manner {
                idle: "Idle_Combat",
                attacks: vec![
                    attacks("1H_Melee_Attack_Slice_Diagonal", 0.4, "1H_Melee_Attack_Slice_Horizontal", 0.24),
                    attack("1H_Melee_Attack_Jump_Chop", 0.74),
                    attack("Block_Attack", 0.4),
                    attack("2H_Melee_Attack_Spinning", 0.3),
                ],
                finish: Some(attack("1H_Melee_Attack_Chop", 0.6)),
                ..HERO_MANNER
            },
            ..base
        },
        1 => Outfit {
            layers: vec![layer(
                "Mage",
                &[],
                // The blue robe becomes embers and soot.
                Grade {
                    saturation: 0.82,
                    brightness: 0.8,
                    tint: [1.0, 0.95, 0.92],
                    swap: Some((245.0, 55.0, 4.0, 1.7, 0.5)),
                },
                0.8,
            )],
            // Its stone is green in the original, and the Ashcaller deals in fire.
            held: vec![Held {
                grade: Grade { swap: Some((110.0, 85.0, 18.0, 1.3, 1.1)), ..AGED },
                ..right("staff", 1.1, 1.1)
            }],
            build: Build { arm: (0.95, 1.14), torso: (0.94, 1.1), head: 0.66, ..Build::HERO },
            manner: Manner {
                idle: "2H_Melee_Idle",
                attacks: vec![
                    attack("Spellcast_Shoot", 0.3),
                    attack("2H_Melee_Attack_Chop", 0.82),
                    attack("Throw", 0.75),
                    attack("Spellcast_Raise", 0.3),
                ],
                finish: Some(attack("2H_Melee_Attack_Stab", 0.7)),
                ..HERO_MANNER
            },
            rim: LinearRgba::new(1.0, 0.55, 0.25, 0.5),
            ..base
        },
        _ => Outfit {
            layers: vec![layer(
                "Rogue_Hooded",
                &[],
                Grade {
                    saturation: 0.68,
                    brightness: 0.68,
                    tint: [0.95, 1.0, 0.95],
                    swap: Some((140.0, 45.0, 128.0, 0.72, 0.72)),
                },
                0.75,
            )],
            held: vec![right("crossbow_2handed", 1.05, 0.4)],
            build: Build { arm: (0.94, 1.15), torso: (0.94, 1.06), head: 0.68, ..Build::HERO },
            manner: Manner {
                idle: "2H_Melee_Idle",
                attacks: vec![
                    attack("2H_Ranged_Shoot", 0.1),
                    attack("2H_Ranged_Shoot", 0.1),
                    attack("Dodge_Forward", 0.1),
                    attack("Throw", 0.75),
                ],
                finish: Some(attack("2H_Ranged_Shoot", 0.1)),
                charge: "Dodge_Forward",
                ..HERO_MANNER
            },
            rim: LinearRgba::new(0.45, 1.0, 0.6, 0.45),
            ..base
        },
    }
}

pub fn monster(figure: Figure) -> Outfit {
    let base = Outfit {
        layers: vec![],
        held: vec![],
        build: Build { head: 0.76, ..Build::HERO },
        manner: BONE_MANNER,
        scale: LIFE_SIZE * 0.97,
        eyes: LinearRgba::rgb(0.3, 4.5, 6.0),
        rim: LinearRgba::new(0.5, 0.65, 1.0, 0.35),
        crowned: false,
        bony: true,
    };
    match figure {
        Figure::Skeleton => Outfit {
            layers: vec![layer("Skeleton_Warrior", &[], DROWNED, 0.65)],
            held: vec![right("Skeleton_Blade", 1.15, 1.0), left("Skeleton_Shield_Large_A", 1.0)],
            manner: Manner {
                attacks: vec![attacks("1H_Melee_Attack_Slice_Diagonal", 0.4, "1H_Melee_Attack_Chop", 0.6)],
                ..BONE_MANNER
            },
            ..base
        },
        Figure::Archer => Outfit {
            layers: vec![layer("Skeleton_Rogue", &[], DROWNED, 0.75)],
            held: vec![right("Skeleton_Crossbow", 1.1, 0.3)],
            build: Build { arm: (0.95, 1.2), torso: (0.92, 1.1), ..base.build },
            manner: Manner { attacks: vec![attack("1H_Ranged_Shoot", 0.1)], ..BONE_MANNER },
            ..base
        },
        Figure::Ghoul => Outfit {
            layers: vec![layer(
                "Skeleton_Minion",
                &["Cloak"],
                Grade { saturation: 1.0, brightness: 0.62, tint: [0.72, 0.95, 0.66], swap: None },
                0.5,
            )],
            build: Build { leg: (0.95, 1.3), arm: (1.05, 1.5), torso: (1.02, 1.0), head: 0.8, hand: 1.35 },
            manner: Manner {
                idle: "Unarmed_Idle",
                walk: "Walking_C",
                attacks: vec![
                    attack("1H_Melee_Attack_Jump_Chop", 0.74),
                    attacks("Unarmed_Melee_Attack_Punch_A", 0.5, "Unarmed_Melee_Attack_Punch_B", 0.5),
                ],
                charge: "Jump_Idle",
                stoop: 0.32,
                ..BONE_MANNER
            },
            eyes: LinearRgba::rgb(6.0, 1.1, 0.1),
            ..base
        },
        Figure::Necromancer => Outfit {
            layers: vec![layer(
                "Skeleton_Mage",
                &[],
                Grade {
                    saturation: 1.0,
                    brightness: 0.85,
                    tint: [0.86, 0.95, 1.1],
                    swap: Some((345.0, 50.0, 205.0, 1.0, 0.7)),
                },
                0.8,
            )],
            held: vec![right("Skeleton_Staff", 1.15, 1.1)],
            build: Build { leg: (1.0, 1.62), torso: (0.95, 1.2), head: 0.72, ..Build::HERO },
            manner: Manner {
                attacks: vec![attack("Spellcast_Shoot", 0.3)],
                channel: "Spellcast_Raise",
                ..BONE_MANNER
            },
            eyes: LinearRgba::rgb(0.4, 6.0, 2.6),
            rim: LinearRgba::new(0.3, 1.0, 0.7, 0.5),
            ..base
        },
        Figure::Bloater => Outfit {
            layers: vec![layer(
                "Barbarian",
                &["Hat", "Cape"],
                Grade { saturation: 0.8, brightness: 0.78, tint: [0.78, 1.0, 0.5], swap: None },
                0.35,
            )],
            build: Build { leg: (1.5, 1.05), arm: (1.55, 1.12), torso: (2.05, 1.18), head: 0.8, hand: 1.4 },
            manner: Manner {
                idle: "Unarmed_Idle",
                walk: "Walking_C",
                run: "Walking_C",
                stride: 2.0,
                asleep: "Lie_Idle",
                death: "Death_A",
                attacks: vec![attack("Unarmed_Melee_Attack_Kick", 0.3)],
                ..HERO_MANNER
            },
            rim: LinearRgba::new(0.6, 1.0, 0.2, 0.5),
            bony: false,
            ..base
        },
        Figure::Knight => Outfit {
            layers: vec![
                layer("Knight", &["Head"], BLACK_IRON, 0.3),
                layer("Skeleton_Warrior", &["Helmet", "Arm", "Body", "Cloak", "Leg"], DROWNED, 0.6),
            ],
            held: vec![right("sword_2handed", 1.25, 1.5)],
            build: Build { leg: (1.15, 1.35), arm: (1.25, 1.2), torso: (1.25, 1.1), head: 0.76, hand: 1.15 },
            manner: Manner {
                idle: "2H_Melee_Idle",
                run: "Running_B",
                asleep: "Sit_Chair_Idle",
                death: "Death_B",
                attacks: vec![
                    attack("2H_Melee_Attack_Chop", 0.82),
                    attacks("2H_Melee_Attack_Slice", 0.4, "2H_Melee_Attack_Stab", 0.7),
                ],
                ..BONE_MANNER
            },
            eyes: LinearRgba::rgb(9.0, 1.0, 0.1),
            rim: LinearRgba::new(0.75, 0.4, 0.3, 0.6),
            bony: false,
            ..base
        },
        Figure::King => Outfit {
            layers: vec![
                layer(
                    "Skeleton_Warrior",
                    &["Helmet", "Cloak"],
                    Grade { saturation: 1.1, brightness: 0.95, tint: [1.05, 0.95, 0.8], swap: None },
                    0.45,
                ),
                layer(
                    "Knight",
                    &["Head", "Helmet", "Arm", "Body", "Leg"],
                    Grade { saturation: 1.1, brightness: 0.8, tint: [1.0, 0.85, 0.85], swap: None },
                    0.85,
                ),
            ],
            held: vec![right("Skeleton_Axe", 1.65, 1.35)],
            build: Build { leg: (1.2, 1.5), arm: (1.25, 1.35), torso: (1.2, 1.15), head: 0.82, hand: 1.25 },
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
                ..BONE_MANNER
            },
            eyes: LinearRgba::rgb(1.2, 6.0, 9.0),
            rim: LinearRgba::new(0.9, 0.7, 0.4, 0.7),
            crowned: true,
            ..base
        },
    }
}

/// Old bone, pond water and faded wine.
const DROWNED: Grade = Grade {
    saturation: 0.85,
    brightness: 0.82,
    tint: [0.92, 0.98, 0.95],
    swap: Some((345.0, 35.0, 190.0, 0.7, 0.6)),
};

const BLACK_IRON: Grade = Grade {
    saturation: 0.7,
    brightness: 0.36,
    tint: [1.0, 0.95, 1.05],
    swap: Some((355.0, 25.0, 0.0, 1.5, 1.5)),
};

/// The one thing no public pack had: a crown for a dead king.
pub fn crown() -> Sculpt {
    let gold = Color::srgb(1.0, 0.72, 0.24);
    let mut s = Sculpt::default().add(
        Cylinder::new(0.53, 0.2).mesh().resolution(14).without_caps(),
        Transform::from_xyz(0.0, 0.0, 0.0),
        gold,
    );
    for i in 0..7 {
        let turn = Quat::from_rotation_y(i as f32 / 7.0 * std::f32::consts::TAU);
        let tall = if i == 0 { 0.44 } else { 0.32 };
        s = s
            .add(
                Cone { radius: 0.17, height: tall }.mesh().resolution(4),
                Transform::from_translation(turn * Vec3::new(0.0, 0.05 + tall * 0.5, 0.5))
                    .with_rotation(turn),
                gold,
            )
            .add(
                Sphere::new(0.05).mesh().ico(1).unwrap_or_else(|_| Sphere::new(0.05).into()),
                Transform::from_translation(turn * Vec3::new(0.0, 0.0, 0.54)),
                Color::srgb(0.75, 0.05, 0.08),
            );
    }
    s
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
        for o in (0..3).map(hero).chain(monsters.map(monster)) {
            for l in &o.layers {
                let f = pack.figure(l.figure).unwrap_or_else(|| panic!("no figure {}", l.figure));
                assert!(f.parts.iter().any(|p| !l.without.iter().any(|w| p.name.contains(w))));
            }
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
