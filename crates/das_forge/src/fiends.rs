//! What lives down there, if that is the word.
//!
//! References: transi effigies with the skin drawn tight, the hanged, the
//! drowned, mourners in full veils, bone churches, tomb lids that got up.

use crate::{
    Bind, Model,
    form::{Form, all as join, ball, block, chain, drum, egg, hoop, limb, noise, rough, v},
    heroes::{
        ARM_L, CLOAK, Drape, FAIR, FINE, FOOT_L, LEG_L, NECK, ROBE, TRUNK, arm, bare, boot, claw, fist,
        head_at, hood, jaw, leg, links, sag, skull, trunk,
    },
    on,
    paint::{BLOOD, BONE, BRASS, CORPSE, GORE, IRON, LEATHER, LINEN, Paint, SLIME, STEEL, cloth, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub fn all() -> Vec<Model> {
    vec![soldier(), hanged(), ghoul(), mourner(), bloater(), tomb_knight(), king()]
}

/// The cage of the chest, open at the front below the breastbone.
pub fn ribs(wide: f32) -> Form {
    let mut all = Vec::new();
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let r = (0.070 + 0.062 * (t * 1.35).min(1.0).powf(0.6) - 0.016 * t * t) * wide;
        let y = 1.565 - t * 0.285;
        let gap = 0.10 + (t - 0.45).max(0.0) * 1.9;
        let ring = hoop(Vec3::ZERO, r, Vec2::new(0.0085, 0.0095)).stretched(v(1.0, 1.0, 0.86));
        // Lower ribs never meet in front.
        let ring = Form::new(ring.lo, ring.hi, move |p| {
            let a = p.x.abs().atan2(p.z);
            ring.at(p).max((gap - a) * r * 0.9)
        });
        all.push(ring.rx(0.36).moved(v(0.0, y, -0.004)));
    }
    let breast = block(v(0.0, 1.475, 0.108 * wide), v(0.016, 0.075, 0.007), 0.006).rx(0.0);
    let collar = chain(
        &[(v(0.010, 1.555, 0.080), 0.009), (v(0.085, 1.578, 0.058), 0.008), (v(0.178, 1.562, 0.0), 0.011)],
        0.0,
    )
    .both();
    let blade = egg(v(0.095, 1.475, -0.115), v(0.050, 0.078, 0.010)).rz(0.0).both();
    all.extend([breast, collar, blade]);
    join(all, 0.010)
}

pub fn backbone() -> Form {
    join(
        (0..19).map(|i| {
            let y = 0.985 + i as f32 * 0.0365;
            let z = -0.085 + ((y - 1.15) * 5.0).sin() * 0.018;
            egg(v(0.0, y, z), v(0.021, 0.0165, 0.020))
                .and(&limb(v(0.0, y, z), v(0.0, y - 0.012, z - 0.040), 0.008, 0.004), 0.008)
                .and(&limb(v(0.0, y, z), v(0.032, y, z - 0.016), 0.007, 0.004).both(), 0.006)
        }),
        0.008,
    )
}

pub fn pelvis() -> Form {
    egg(v(0.072, 1.045, -0.020), v(0.066, 0.075, 0.052))
        .cut(&egg(v(0.060, 1.075, 0.022), v(0.058, 0.070, 0.050)), 0.012)
        .and(&limb(v(0.092, 1.020, 0.0), v(0.010, 0.965, 0.040), 0.016, 0.012), 0.02)
        .both()
        .and(&egg(v(0.0, 1.035, -0.062), v(0.034, 0.055, 0.020)), 0.02)
}

/// A long bone with knuckled ends.
pub fn bone(a: Vec3, b: Vec3, r: f32) -> Form {
    let side = (b - a).normalize().any_orthonormal_vector() * r * 0.8;
    limb(a, b, r * 0.72, r * 0.62)
        .and(&ball(a + side, r * 1.15), r * 1.2)
        .and(&ball(a - side, r * 1.15), r * 1.2)
        .and(&ball(b + side, r), r * 1.2)
        .and(&ball(b - side, r), r * 1.2)
}

fn bone_leg() -> (Form, Form) {
    let thigh = bone(v(0.10, 1.02, 0.0), v(0.10, 0.60, 0.006), 0.022);
    let shin = bone(v(0.096, 0.56, 0.008), v(0.098, 0.15, -0.020), 0.019)
        .and(&limb(v(0.122, 0.54, -0.008), v(0.120, 0.15, -0.026), 0.008, 0.007), 0.004)
        .and(&egg(v(0.10, 0.578, 0.034), v(0.020, 0.023, 0.012)), 0.01);
    (thigh, shin)
}

fn bone_foot() -> Form {
    let mut all = vec![
        egg(v(0.10, 0.075, -0.035), v(0.026, 0.034, 0.042)),
        egg(v(0.10, 0.075, 0.015), v(0.028, 0.022, 0.035)),
    ];
    for i in 0..5 {
        let x = 0.068 + i as f32 * 0.0165;
        all.push(chain(
            &[
                (v(0.09 + (x - 0.1) * 0.5, 0.068, 0.03), 0.0085),
                (v(x, 0.036, 0.092), 0.0075),
                (v(x, 0.012, 0.150), 0.0045),
            ],
            0.003,
        ));
    }
    join(all, 0.010)
}

fn bone_arm() -> (Form, Form) {
    let upper = bone(v(0.20, 1.545, 0.0), v(0.47, 1.545, -0.004), 0.019);
    let fore = bone(v(0.495, 1.553, -0.002), v(0.755, 1.553, 0.002), 0.013)
        .and(&bone(v(0.495, 1.533, -0.004), v(0.755, 1.533, 0.002), 0.012), 0.003);
    (upper, fore)
}

/// Strips of skin that have not let go yet.
fn sinew(over: &Form, amount: f32, seed: u32) -> Form {
    let f = over.clone();
    Form::new(over.lo - 0.02, over.hi + 0.02, move |p| {
        let d = f.at(p) - 0.005 - noise(p * 34.0, seed) * 0.003;
        let strip = rough(v(p.x * 9.0, p.y * 5.0, p.z * 9.0), seed + 1);
        d.max((amount - strip) * 0.045) * 0.75
    })
}

const DROWNED: Paint = Paint { stain: SLIME, stained: 0.46, ..BONE };
const WET_CLOTH: Paint = cloth([0.155, 0.185, 0.165]);

/// Flesh, bone and rags common to the walking dead.
fn dead(name: &str) -> Model {
    let (thigh, shin) = bone_leg();
    let (upper, fore) = bone_arm();
    Model::figure(name)
        .pair(&thigh, DROWNED, &["upperleg.l"], FINE, 380)
        .pair(&shin, DROWNED, &["lowerleg.l"], FINE, 460)
        .pair(&bone_foot(), DROWNED, &FOOT_L, FINE, 520)
        .pair(&upper, DROWNED, &["upperarm.l"], FINE, 320)
        .pair(&fore, DROWNED, &["lowerarm.l"], FINE, 460)
}

/// The Drowned Soldier: went into the water in full mail and walked out along the bottom.
fn soldier() -> Model {
    let mail = Drape {
        top: (1.60, 0.150),
        foot: (0.72, 0.205),
        flat: 0.78,
        folds: 6.0,
        deep: 0.012,
        rags: 0.36,
        wrap: PI,
        back: 0.0,
        thick: 0.013,
        seed: 33,
    }
    .hang()
    // Rows of rings.
    .worn(0.004, |p| {
        let a = p.x.atan2(p.z) * 46.0;
        let row = (p.y * 330.0).sin();
        (a + row.signum() * 1.57).sin() * row.abs() * 0.0022
    });
    // A kettle hat, brim up at one side where something bit it.
    let kettle = egg(v(0.0, 0.170, -0.012), v(0.098, 0.098, 0.112))
        .cut(&block(v(0.0, 0.06, 0.0), v(0.3, 0.105, 0.3), 0.0), 0.002)
        .and(&drum(v(0.0, 0.168, -0.012), 0.013, 0.168, 0.105, 0.004).stretched(v(1.0, 1.0, 1.08)), 0.018)
        .cut(&egg(v(-0.15, 0.17, 0.08), v(0.055, 0.05, 0.05)), 0.008)
        .worn(0.012, |p| (1.0 - p.x.abs() * 60.0).max(0.0) * 0.008 + rough(p * 20.0, 7) * 0.004)
        .cut(&egg(v(0.0, 0.15, -0.01), v(0.085, 0.09, 0.10)), 0.0);
    let pauldron = join(
        (0..3).map(|i| {
            let k = i as f32;
            egg(v(0.215 + k * 0.042, 1.570 - k * 0.02, 0.0), v(0.078, 0.080 - k * 0.006, 0.100 - k * 0.006))
                .cut(&egg(v(0.205 + k * 0.04, 1.535 - k * 0.02, 0.0), v(0.080, 0.074, 0.096)), 0.003)
        }),
        0.003,
    )
    .lumpy(0.03, 0.006, 19);
    let tabard = Drape {
        top: (1.12, 0.165),
        foot: (0.40, 0.235),
        folds: 5.0,
        rags: 0.46,
        seed: 90,
        deep: 0.022,
        ..Drape::SKIRT
    };
    let eyes = ball(v(0.029, 0.110, 0.060), 0.0115).both();
    let (thigh, shin) = bone_leg();
    let rusted = Paint { stain: [0.30, 0.13, 0.055], stained: 0.62, ..IRON };
    dead("Soldier")
        .add(join([ribs(1.0), backbone(), pelvis()], 0.0), DROWNED, on(&TRUNK), FINE, 2400)
        .pair(&sinew(&thigh.and(&shin, 0.0).swell(0.012), -0.02, 5), CORPSE, &LEG_L, FAIR, 700)
        .add(
            mail,
            rusted,
            on(&["hips", "spine", "chest", "skirt.f", "skirt.b", "upperleg.l", "upperleg.r"]),
            0.0085,
            5200,
        )
        .add(tabard.hang(), WET_CLOTH, on(&ROBE), FAIR, 2400)
        .add(pauldron, rusted, on(&["upperarm.l", "chest"]), FAIR, 1000)
        .pair(&fist(0.98), DROWNED, &["hand.l", "wrist.l"], FINE, 900)
        .add(
            hoop(v(0.0, 1.10, 0.0), 0.172, Vec2::new(0.010, 0.022)).stretched(v(1.0, 1.0, 0.8)),
            LEATHER,
            on(&["hips", "spine"]),
            FAIR,
            400,
        )
        .add(head_at(&skull(), 1.03), DROWNED, on(&["head"]), 0.0048, 1700)
        .add(
            head_at(&jaw().rx(0.22).moved(v(0.0, -0.018, 0.018)), 1.03),
            DROWNED,
            on(&["jaw", "head"]),
            0.0048,
            600,
        )
        .add(head_at(&eyes, 1.03), ember([0.30, 0.85, 1.0]), on(&["head"]), 0.004, 120)
        .add(head_at(&kettle, 1.05), rusted, on(&["head"]), FINE, 1900)
}

/// The Hanged: archers who were caught deserting. The sack stayed on.
fn hanged() -> Model {
    let sack = egg(v(0.0, 0.120, 0.006), v(0.098, 0.138, 0.108))
        .and(&limb(v(0.0, 0.0, 0.0), v(0.0, -0.05, 0.0), 0.060, 0.085), 0.05)
        .and(&limb(v(-0.02, 0.22, -0.03), v(-0.105, 0.225, -0.085), 0.040, 0.010), 0.06)
        .worn(0.014, |p| {
            let a = p.x.atan2(p.z);
            let pull = (1.0 - (p.y + 0.01).abs() * 9.0).max(0.0);
            (a * 15.0 + noise(p * 9.0, 3) * 2.0).cos() * (0.003 + pull * 0.007) + rough(p * 14.0, 6) * 0.007
        })
        .cut(&egg(v(0.034, 0.128, 0.108), v(0.017, 0.013, 0.03)), 0.004)
        .cut(&egg(v(-0.036, 0.120, 0.106), v(0.013, 0.017, 0.03)), 0.004);
    let grin = join(
        (0..9).map(|i| {
            let x = (i as f32 - 4.0) * 0.0135;
            let y = 0.062 + x * x * 7.0;
            let z = 0.108 - x * x * 5.5;
            limb(v(x - 0.003, y - 0.013, z), v(x + 0.003, y + 0.013, z), 0.0026, 0.0026)
        }),
        0.0,
    );
    let rope = |c: Vec3, r: f32| {
        hoop(Vec3::ZERO, r, Vec2::splat(0.0125))
            .worn(0.003, |p| ((p.x.atan2(p.z) * 22.0) + p.y * 260.0).cos() * 0.0022)
            .rx(0.2)
            .moved(c)
    };
    let noose = join(
        [
            rope(NECK + v(0.0, -0.005, 0.0), 0.076),
            rope(NECK + v(0.0, 0.016, 0.0), 0.073),
            chain(
                &[
                    (NECK + v(0.055, 0.01, -0.06), 0.012),
                    (v(0.085, 1.46, -0.155), 0.011),
                    (v(0.070, 1.20, -0.150), 0.011),
                    (v(0.090, 0.98, -0.175), 0.011),
                ],
                0.01,
            )
            .worn(0.003, |p| (p.y * 210.0 + p.x * 160.0).cos() * 0.002),
            ball(v(0.09, 0.97, -0.175), 0.021),
        ],
        0.003,
    );
    let shirt = Drape {
        top: (1.60, 0.130),
        foot: (0.66, 0.200),
        flat: 0.78,
        folds: 7.0,
        deep: 0.018,
        rags: 0.44,
        wrap: PI,
        back: 0.0,
        thick: 0.012,
        seed: 44,
    };
    let starved = join([trunk(0.80), ribs(0.95).swell(0.004)], 0.012);
    let burlap = Paint::new(Matter::Cloth, [0.33, 0.265, 0.175], [0.24, 0.19, 0.13], 0.97)
        .edge([0.44, 0.36, 0.25], 0.5)
        .deep([0.05, 0.035, 0.025])
        .stain(BLOOD, 0.36);
    let hemp =
        Paint::new(Matter::Cloth, [0.36, 0.29, 0.19], [0.27, 0.21, 0.14], 0.95).deep([0.07, 0.05, 0.03]);
    let quiver = drum(v(0.0, 0.0, 0.0), 0.21, 0.044, 0.058, 0.008).and(
        &join(
            (0..6).map(|i| {
                let a = i as f32 * 1.05;
                limb(
                    v(a.sin() * 0.03, 0.18, a.cos() * 0.03),
                    v(a.sin() * 0.042, 0.33, a.cos() * 0.042),
                    0.0045,
                    0.0045,
                )
            }),
            0.0,
        ),
        0.0,
    );
    let livid = Paint { base: [0.30, 0.295, 0.29], alt: [0.22, 0.20, 0.235], ..CORPSE };
    Model::figure("Hanged")
        .pair(&leg(0.054, 0.040), livid, &LEG_L, FAIR, 800)
        .pair(&bare(0.86), livid, &FOOT_L, FAIR, 500)
        .add(starved, livid, on(&TRUNK), FINE, 2600)
        .add(
            shirt.hang(),
            cloth([0.20, 0.175, 0.15]),
            on(&["hips", "spine", "chest", "skirt.f", "skirt.b", "upperleg.l", "upperleg.r"]),
            FAIR,
            3600,
        )
        .pair(&arm(0.040, 0.034), livid, &ARM_L, FAIR, 800)
        .pair(&fist(1.0), livid, &["hand.l", "wrist.l"], FINE, 1000)
        .add(quiver.rz(0.38).moved(v(-0.05, 1.40, -0.175)), LEATHER, on(&["chest"]), FINE, 1000)
        .add(head_at(&sack.rz(0.20), 1.0), burlap, on(&["head", "chest"]), FINE, 2600)
        .add(head_at(&grin.rz(0.20), 1.0), LEATHER, on(&["head"]), 0.0035, 500)
        .add(
            head_at(
                &ball(v(0.034, 0.126, 0.090), 0.0085)
                    .and(&ball(v(-0.036, 0.118, 0.090), 0.0085), 0.0)
                    .rz(0.20),
                1.0,
            ),
            ember([1.0, 0.55, 0.18]),
            on(&["head"]),
            0.0035,
            120,
        )
        .add(noose, hemp, on(&["head", "chest", "cloak.a", "cloak.b"]), 0.0055, 2000)
}

/// The Ghoul: all reach and mouth. It has no use for eyes.
fn ghoul() -> Model {
    let body =
        join([trunk(0.86), ribs(1.08).swell(0.006), pelvis().swell(0.008)], 0.016).lumpy(0.05, 0.004, 3);
    let ridge = join(
        (0..13).map(|i| {
            let y = 1.02 + i as f32 * 0.048;
            let z = -0.095 - ((y - 1.02) * 4.6).sin() * 0.030;
            let l = 0.045 + ((i as f32 / 12.0) * PI).sin() * 0.075;
            limb(v(0.0, y, z), v(0.0, y + l * 0.45, z - l), 0.0135, 0.002)
        }),
        0.0,
    );
    let head = join(
        [
            egg(v(0.0, 0.135, -0.040), v(0.072, 0.070, 0.115)),
            egg(v(0.0, 0.110, 0.055), v(0.058, 0.046, 0.075)),
            limb(v(0.0, -0.01, -0.02), v(0.0, 0.10, -0.03), 0.058, 0.052),
        ],
        0.035,
    )
    .cut(&egg(v(0.034, 0.140, 0.078), v(0.017, 0.011, 0.022)).both(), 0.012)
    .cut(&egg(v(0.0, 0.066, 0.085), v(0.047, 0.026, 0.080)), 0.006)
    .worn(0.005, |p| {
        let veins = 1.0 - (noise(p * 24.0, 9).abs() * 9.0).min(1.0);
        veins * 0.0028 + rough(p * 28.0, 3) * 0.003
    });
    let mandible = join(
        [
            chain(
                &[
                    (v(0.050, 0.085, -0.010), 0.014),
                    (v(0.044, 0.005, 0.040), 0.013),
                    (v(0.0, -0.028, 0.125), 0.014),
                ],
                0.012,
            )
            .both(),
            egg(v(0.0, -0.012, 0.070), v(0.036, 0.009, 0.050)),
        ],
        0.014,
    );
    let fangs = |up: bool, long: f32| {
        join(
            (0..13).map(|i| {
                let a = (i as f32 - 6.0) * 0.215;
                let (x, z) = (a.sin() * 0.043, 0.050 + a.cos() * 0.080);
                let l = long * (0.6 + noise(v(i as f32 * 1.7, 0.0, 0.0), 6).abs() * 0.8);
                if up {
                    limb(v(x, 0.088, z), v(x * 0.9, 0.088 - l, z - 0.004), 0.0062, 0.001)
                } else {
                    limb(
                        v(x * 0.95, -0.018 + (1.0 - a.cos()) * 0.02, z - 0.006),
                        v(x * 0.9, -0.018 + l, z - 0.004),
                        0.0062,
                        0.001,
                    )
                }
            }),
            0.0,
        )
    };
    let (hand, nails) = claw(1.42, 0.085);
    let pallid = Paint::new(Matter::Flesh, [0.42, 0.385, 0.33], [0.33, 0.30, 0.285], 0.36)
        .deep([0.20, 0.06, 0.055])
        .edge([0.52, 0.46, 0.39], 0.4)
        .stain([0.25, 0.075, 0.065], 0.42);
    let talon =
        Paint::new(Matter::Bone, [0.13, 0.10, 0.08], [0.09, 0.07, 0.06], 0.35).edge([0.42, 0.35, 0.27], 0.8);
    Model::figure("Ghoul")
        .pair(&leg(0.062, 0.044).lumpy(0.045, 0.006, 5), pallid, &LEG_L, FAIR, 1100)
        .pair(&bare(0.92), pallid, &FOOT_L, FAIR, 700)
        .add(body, pallid, on(&TRUNK), FINE, 4200)
        .add(ridge, talon, on(&TRUNK), FINE, 1000)
        .pair(&arm(0.046, 0.042).lumpy(0.04, 0.007, 8), pallid, &ARM_L, FAIR, 1100)
        .pair(&hand, pallid, &["hand.l", "wrist.l"], FINE, 1200)
        .pair(&nails, talon, &["hand.l"], 0.0045, 500)
        .add(head_at(&head, 1.12), pallid, on(&["head", "chest"]), FINE, 2800)
        .add(
            head_at(&egg(v(0.0, 0.062, 0.050), v(0.044, 0.034, 0.066)), 1.12),
            GORE,
            on(&["head"]),
            FINE,
            300,
        )
        .add(head_at(&mandible, 1.12), pallid, on(&["jaw"]), FINE, 1000)
        .add(head_at(&fangs(true, 0.040), 1.12), BONE, on(&["head"]), 0.004, 900)
        .add(head_at(&fangs(false, 0.046), 1.12), BONE, on(&["jaw"]), 0.004, 900)
        .add(
            Drape {
                top: (1.04, 0.150),
                foot: (0.60, 0.185),
                folds: 5.0,
                rags: 0.40,
                seed: 12,
                ..Drape::SKIRT
            }
            .hang(),
            Paint { stain: BLOOD, stained: 0.5, ..LINEN },
            on(&["hips", "skirt.f", "skirt.b", "upperleg.l", "upperleg.r"]),
            FAIR,
            1500,
        )
}

/// The Mourner: walks behind every coffin. Nobody remembers hiring it.
fn mourner() -> Model {
    let robe = Drape {
        top: (1.60, 0.130),
        foot: (0.0, 0.42),
        flat: 0.86,
        folds: 13.0,
        deep: 0.036,
        rags: 0.18,
        wrap: PI,
        back: 0.06,
        thick: 0.016,
        seed: 17,
    };
    let veil = Drape {
        top: (1.80, 0.118),
        foot: (0.94, 0.300),
        flat: 0.90,
        folds: 9.0,
        deep: 0.022,
        rags: 0.34,
        wrap: PI - 0.42,
        back: 0.05,
        thick: 0.011,
        seed: 81,
    };
    // Finger bones and thorn, set round the head like a saint's light.
    let halo = {
        let c = v(0.0, 0.180, -0.135);
        let mut rays = vec![hoop(Vec3::ZERO, 0.185, Vec2::splat(0.0085)).rx(PI * 0.5).moved(c)];
        for i in 0..17 {
            let a = (i as f32 / 16.0 - 0.5) * 4.7;
            let dir = v(a.sin(), a.cos(), 0.0);
            let l = if i % 2 == 0 { 0.185 } else { 0.115 };
            rays.push(bone(c + dir * 0.180, c + dir * (0.180 + l * 0.55), 0.0095));
            rays.push(limb(c + dir * (0.185 + l * 0.55), c + dir * (0.185 + l), 0.0085, 0.002));
        }
        join(rays, 0.004)
    };
    let face = egg(v(0.0, 0.105, 0.030), v(0.075, 0.115, 0.085));
    let tears = join(
        [
            egg(v(0.030, 0.128, 0.106), v(0.0155, 0.0075, 0.010)).both(),
            limb(v(0.031, 0.120, 0.112), v(0.034, 0.035, 0.108), 0.0032, 0.0015).both(),
        ],
        0.002,
    );
    let sleeve = Form::new(v(0.15, 1.02, -0.18), v(0.80, 1.68, 0.18), |p| {
        let t = ((p.x - 0.18) / 0.58).clamp(0.0, 1.0);
        let drop = t.powf(1.6) * 0.40;
        let c = v(p.x, 1.545 - drop * 0.5, 0.0);
        let q = p - c;
        let r = Vec2::new(0.066 + drop * 0.55, 0.066 + t * 0.03);
        let e = (Vec2::new(q.y, q.z) / r).length();
        let wave = (q.z * 55.0 + p.x * 11.0).cos() * 0.005;
        let d = ((e - 1.0) * r.min_element() + wave).abs() - 0.007;
        let end = p.x - 0.76 + noise(v(p.y * 22.0, 0.0, p.z * 8.0), 15).abs() * 0.10;
        d.max(end).max(0.17 - p.x) * 0.6
    });
    let (hand, nails) = claw(1.25, 0.055);
    let black = cloth([0.115, 0.120, 0.150]);
    let wax = Paint::new(Matter::Flesh, [0.50, 0.48, 0.43], [0.40, 0.38, 0.35], 0.4).deep([0.14, 0.10, 0.10]);
    let beads = links(&sag(v(-0.10, 1.52, 0.16), v(0.10, 1.52, 0.16), 0.16, 12), 0.018)
        .and(&block(v(0.0, 1.13, 0.185), v(0.008, 0.050, 0.006), 0.002), 0.0)
        .and(&block(v(0.0, 1.110, 0.185), v(0.028, 0.008, 0.006), 0.002), 0.0);
    Model::figure("Mourner")
        .add(
            robe.hang(),
            black,
            on(&["chest", "spine", "hips", "skirt.f", "skirt.b", "lowerleg.l", "lowerleg.r"]),
            FAIR,
            7000,
        )
        .add(trunk(0.85), black, on(&TRUNK), 0.014, 700)
        .pair(&sleeve, black, &ARM_L, FAIR, 2000)
        .pair(&hand, wax, &["hand.l", "wrist.l"], FINE, 1000)
        .pair(&nails, IRON, &["hand.l"], 0.0045, 400)
        .add(
            head_at(&hood(1.06, 0.03), 1.0),
            cloth([0.175, 0.180, 0.205]),
            on(&["head", "chest", "hood"]),
            0.008,
            3200,
        )
        .add(
            head_at(&face, 1.0),
            Paint::new(Matter::Cloth, [0.012; 3], [0.008; 3], 1.0),
            on(&["head"]),
            0.010,
            200,
        )
        .add(head_at(&tears, 1.0), ember([0.25, 1.0, 0.62]), on(&["head"]), 0.0035, 500)
        .add(
            veil.hang(),
            cloth([0.200, 0.205, 0.235]),
            on(&["head", "chest", "cloak.a", "cloak.b"]),
            FAIR,
            4200,
        )
        .add(head_at(&halo, 1.0), BONE, on(&["head"]), 0.0055, 3600)
        .add(beads, BRASS, on(&["chest", "spine"]), 0.005, 1500)
}

/// The Bloater: a grave that filled up and kept filling.
fn bloater() -> Model {
    let belly = join(
        [
            egg(v(0.0, 1.16, 0.075), v(0.310, 0.290, 0.300)),
            egg(v(0.075, 1.36, -0.06), v(0.215, 0.185, 0.200)),
            egg(v(-0.115, 1.03, -0.05), v(0.205, 0.180, 0.205)),
        ],
        0.12,
    );
    let split = egg(v(0.02, 1.17, 0.38), v(0.060, 0.205, 0.115)).rz(0.0);
    let boils: Vec<(Vec3, f32)> = (0..34)
        .map(|i| {
            let k = i as f32;
            let a = ((k * 78.233).sin() * 137.31).fract() * PI;
            let y = 0.92 + ((k * 12.9898).sin() * 437.58).fract().abs() * 0.56;
            let dir = v(a.sin(), 0.0, a.cos());
            // Walk in from outside until the skin.
            let mut p = v(0.0, y, 0.02) + dir * 0.5;
            for _ in 0..24 {
                p -= dir * belly.at(p).max(0.0) * 0.8;
            }
            (p, 0.018 + (k * 0.37).fract() * 0.038)
        })
        .filter(|(p, _)| split.at(*p) > 0.05)
        .collect();
    let lumps = join(boils.iter().map(|(p, r)| ball(*p, *r)), 0.0);
    let skin = belly.and(&lumps, 0.03).cut(&split, 0.02).worn(0.010, |p| {
        let veins = 1.0 - (noise(p * 11.0, 9).abs() * 8.0).min(1.0);
        veins * 0.006 + rough(p * 16.0, 3) * 0.006
    });
    let heads = join(
        boils.iter().map(|(p, r)| ball(*p + (*p - v(0.0, p.y, 0.02)).normalize() * r * 0.62, r * 0.52)),
        0.0,
    );
    let gut = join(
        (0..5).map(|i| {
            let y = 1.02 + i as f32 * 0.065;
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            chain(
                &[
                    (v(-0.050 * s, y, 0.325), 0.030),
                    (v(0.030 * s, y + 0.02, 0.372 - (y - 1.15).abs() * 0.2), 0.034),
                    (v(0.055 * s, y + 0.055, 0.325), 0.030),
                ],
                0.01,
            )
        }),
        0.012,
    );
    let teeth = join(
        (0..12).map(|i| {
            let t = (i / 2) as f32 / 5.0 - 0.5;
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            let y = 1.17 + t * 0.33;
            let x = 0.02 + s * 0.058 * (1.0 - t * t * 3.0).max(0.1).sqrt();
            limb(
                v(x + s * 0.018, y, 0.335 - t.abs() * 0.05),
                v(x - s * 0.030, y - 0.008, 0.395 - t.abs() * 0.05),
                0.013,
                0.002,
            )
        }),
        0.0,
    );
    let head = egg(v(0.0, 0.095, 0.03), v(0.070, 0.082, 0.082))
        .and(&egg(v(0.0, 0.01, 0.0), v(0.115, 0.065, 0.105)), 0.06)
        .cut(&egg(v(0.027, 0.108, 0.105), v(0.013, 0.008, 0.03)).both(), 0.006)
        .cut(&egg(v(0.004, 0.050, 0.110), v(0.027, 0.020, 0.040)), 0.008)
        .lumpy(0.03, 0.008, 9);
    let rot = Paint::new(Matter::Flesh, [0.34, 0.345, 0.235], [0.33, 0.255, 0.215], 0.26)
        .deep([0.145, 0.055, 0.050])
        .edge([0.46, 0.45, 0.31], 0.35)
        .stain([0.20, 0.085, 0.085], 0.46);
    let ropes = join(
        [1.30f32, 1.00].map(|y| {
            let f = belly.clone();
            Form::new(v(-0.40, y - 0.08, -0.40), v(0.40, y + 0.08, 0.40), move |p| {
                let off = (p.y - y + p.x * 0.12 - p.z * 0.06) * 1.0;
                Vec2::new(f.at(p) + 0.004, off).length() - 0.013
            })
        }),
        0.0,
    );
    Model::figure("Bloater")
        .pair(&leg(0.125, 0.092).lumpy(0.07, 0.015, 5), rot, &LEG_L, FAIR, 1200)
        .pair(&bare(1.25), rot, &FOOT_L, FAIR, 600)
        .add(skin, rot, on(&TRUNK), 0.010, 7000)
        .add(heads, ember([0.50, 0.62, 0.10]), on(&TRUNK), 0.007, 1700)
        .add(gut, GORE, on(&TRUNK), 0.007, 1200)
        .add(teeth, BONE, on(&TRUNK), 0.006, 900)
        .add(ropes, LEATHER, on(&TRUNK), 0.008, 1800)
        .pair(&arm(0.090, 0.082).lumpy(0.06, 0.014, 6), rot, &ARM_L, FAIR, 1300)
        .pair(&fist(1.35), rot, &["hand.l", "wrist.l"], 0.008, 900)
        .add(head_at(&head, 1.05), rot, on(&["head", "chest"]), FINE, 1700)
        .add(
            Drape {
                top: (1.02, 0.245),
                foot: (0.42, 0.285),
                folds: 6.0,
                rags: 0.42,
                seed: 28,
                ..Drape::SKIRT
            }
            .hang(),
            Paint { stain: BLOOD, stained: 0.5, ..LINEN },
            on(&["hips", "skirt.f", "skirt.b", "upperleg.l", "upperleg.r"]),
            FAIR,
            1700,
        )
}

const SOOTED: Paint =
    Paint { base: [0.120, 0.112, 0.115], alt: [0.075, 0.066, 0.068], edge: [0.44, 0.40, 0.38], ..IRON };

fn overlap(from: Vec3, to: Vec3, r: (f32, f32), count: usize, flare: f32) -> Form {
    let axis = (to - from).normalize();
    let turn = glam::Quat::from_rotation_arc(Vec3::Y, axis);
    let long = from.distance(to) / count as f32;
    join(
        (0..count).map(|i| {
            let t = (i as f32 + 0.5) / count as f32;
            let k = r.0 + (r.1 - r.0) * t;
            drum(Vec3::ZERO, long * 0.62, k, k + flare, 0.004).turned(turn).moved(from.lerp(to, t))
        }),
        0.002,
    )
}

/// The Tomb Knight: the lid of a sarcophagus, risen in the armour it was carved in.
fn tomb_knight() -> Model {
    let breast = trunk(1.25)
        .swell(0.014)
        .and(&egg(v(0.0, 1.44, 0.045), v(0.170, 0.150, 0.120)), 0.05)
        .and(&limb(v(0.0, 1.30, 0.13), v(0.0, 1.50, 0.185), 0.02, 0.02), 0.09)
        .within(&block(v(0.0, 1.36, 0.0), v(0.4, 0.25, 0.35), 0.0))
        .worn(0.012, |p| {
            // Something has raked its nails down it.
            let s = p.x * 0.9 + p.y * 0.5;
            let claws = ((s * 105.0).sin() - 0.86).max(0.0)
                * f32::from(u8::from((p.x - 0.05).abs() < 0.07 && p.z > 0.0));
            rough(p * 13.0, 4) * 0.006 - claws * 0.06
        });
    let ribs = join(
        (0..5).map(|i| {
            let y = 1.40 - i as f32 * 0.055;
            hoop(v(0.0, y, 0.0), 0.196 - i as f32 * 0.011, Vec2::new(0.012, 0.014))
                .stretched(v(1.0, 1.0, 0.84))
        }),
        0.0,
    );
    let shoulder = join(
        (0..4).map(|i| {
            let k = i as f32;
            egg(v(0.225 + k * 0.046, 1.600 - k * 0.028, 0.0), v(0.115, 0.108 - k * 0.006, 0.150 - k * 0.010))
                .cut(&egg(v(0.205 + k * 0.040, 1.548 - k * 0.032, 0.0), v(0.115, 0.098, 0.142)), 0.004)
        }),
        0.003,
    )
    .lumpy(0.05, 0.006, 41);
    let horns = join(
        (0..5).map(|i| {
            let z = (i as f32 - 2.0) * 0.052;
            let l = 0.17 - (i as f32 - 2.0).abs() * 0.035;
            chain(
                &[
                    (v(0.235, 1.690, z), 0.020),
                    (v(0.285, 1.690 + l * 0.6, z * 1.3), 0.013),
                    (v(0.275, 1.690 + l * 1.25, z * 1.5), 0.002),
                ],
                0.008,
            )
        }),
        0.0,
    );
    // A hounskull: a muzzle of iron, with ram's horns that were never iron.
    let muzzle = join(
        [
            egg(v(0.0, 0.135, -0.010), v(0.106, 0.135, 0.122)),
            limb(v(0.0, 0.105, 0.040), v(0.0, 0.070, 0.190), 0.085, 0.018),
            limb(v(0.0, -0.02, 0.0), v(0.0, -0.045, 0.0), 0.100, 0.125),
        ],
        0.05,
    )
    .cut(&block(v(0.0, 0.158, 0.13), v(0.068, 0.0075, 0.06), 0.002).rx(0.12), 0.003)
    .cut(
        &join(
            (0..10).map(|i| {
                let (row, col) = (i / 5, i % 5);
                let z = 0.085 + col as f32 * 0.019;
                limb(
                    v(0.015, 0.095 - row as f32 * 0.024, z),
                    v(0.10, 0.100 - row as f32 * 0.026, z + 0.02),
                    0.0042,
                    0.0042,
                )
            }),
            0.0,
        )
        .both(),
        0.0,
    )
    .cut(&egg(v(0.0, 0.12, 0.0), v(0.085, 0.11, 0.09)), 0.0)
    .worn(0.007, |p| rough(p * 17.0, 8) * 0.004 + (1.0 - p.x.abs() * 60.0).max(0.0) * 0.006);
    let ram = chain(
        &[
            (v(0.080, 0.205, -0.030), 0.034),
            (v(0.160, 0.255, -0.075), 0.031),
            (v(0.235, 0.215, -0.115), 0.027),
            (v(0.262, 0.120, -0.080), 0.022),
            (v(0.232, 0.045, -0.005), 0.016),
            (v(0.190, 0.055, 0.065), 0.010),
            (v(0.182, 0.105, 0.105), 0.003),
        ],
        0.022,
    )
    .worn(0.006, |p| ((p.x * 1.2 + p.y - p.z) * 190.0).cos() * 0.0035)
    .both();
    let skirt = Drape {
        top: (1.06, 0.185),
        foot: (0.16, 0.310),
        folds: 9.0,
        rags: 0.44,
        seed: 61,
        deep: 0.03,
        ..Drape::SKIRT
    };
    let greave = overlap(v(0.10, 0.54, 0.0), v(0.10, 0.13, -0.02), (0.088, 0.066), 3, 0.010)
        .and(&egg(v(0.10, 0.585, 0.028), v(0.080, 0.088, 0.088)), 0.006)
        .and(&limb(v(0.10, 0.59, 0.09), v(0.10, 0.665, 0.165), 0.026, 0.002), 0.02);
    let cuisse = overlap(v(0.10, 0.96, 0.004), v(0.10, 0.65, 0.006), (0.116, 0.092), 3, 0.009);
    let vambrace = overlap(v(0.52, 1.545, 0.0), v(0.78, 1.545, 0.0), (0.066, 0.054), 3, 0.012)
        .and(&egg(v(0.485, 1.545, -0.01), v(0.066, 0.070, 0.072)), 0.006)
        .and(&limb(v(0.485, 1.55, -0.05), v(0.475, 1.60, -0.170), 0.026, 0.002), 0.014);
    let cape = Drape {
        top: (1.62, 0.215),
        foot: (0.05, 0.45),
        flat: 0.82,
        folds: 8.0,
        deep: 0.036,
        rags: 0.62,
        wrap: 1.42,
        back: 0.12,
        thick: 0.015,
        seed: 77,
    };
    let chains = links(&sag(v(-0.17, 1.52, 0.17), v(0.19, 1.24, 0.15), 0.02, 9), 0.030)
        .and(&links(&sag(v(0.17, 1.52, 0.17), v(-0.19, 1.24, 0.15), 0.02, 9), 0.030), 0.0);
    Model::figure("TombKnight")
        .pair(&leg(0.090, 0.060), LEATHER, &LEG_L, FAIR, 300)
        .pair(&cuisse, SOOTED, &["upperleg.l"], FAIR, 900)
        .pair(&greave, SOOTED, &["lowerleg.l"], FAIR, 1200)
        .pair(&boot(1.25), SOOTED, &FOOT_L, FAIR, 800)
        .add(skirt.hang(), cloth([0.230, 0.065, 0.055]), on(&ROBE), FAIR, 4200)
        .add(breast, SOOTED, on(&TRUNK), FAIR, 2800)
        .add(ribs, Paint { stain: BLOOD, ..BONE }, on(&TRUNK), FAIR, 1600)
        .pair(&arm(0.066, 0.052), LEATHER, &ARM_L, FAIR, 300)
        .pair(
            &overlap(v(0.31, 1.545, 0.0), v(0.46, 1.545, 0.0), (0.082, 0.068), 2, 0.010),
            SOOTED,
            &["upperarm.l"],
            FAIR,
            500,
        )
        .pair(&vambrace, SOOTED, &["lowerarm.l"], FAIR, 1000)
        .pair(&fist(1.32), SOOTED, &["hand.l", "wrist.l"], FINE, 1200)
        .pair(&shoulder, SOOTED, &["upperarm.l", "chest"], FAIR, 1700)
        .pair(&horns, Paint { stain: BLOOD, ..BONE }, &["upperarm.l", "chest"], FINE, 700)
        .add(head_at(&muzzle, 1.10), SOOTED, on(&["head"]), FINE, 3200)
        .add(
            head_at(&ram, 1.10),
            Paint { base: [0.27, 0.215, 0.16], alt: [0.17, 0.13, 0.10], ..BONE },
            on(&["head"]),
            FINE,
            2600,
        )
        .add(
            head_at(&egg(v(0.0, 0.162, 0.075), v(0.060, 0.010, 0.024)), 1.10),
            ember([1.0, 0.16, 0.05]),
            on(&["head"]),
            FINE,
            90,
        )
        .add(chains, IRON, on(&TRUNK), 0.007, 2600)
        .add(cape.hang(), cloth([0.150, 0.052, 0.050]), on(&CLOAK), 0.012, 4200)
}

/// The Ossuary King: buried with an army, and with his heart still lit.
/// The body of a transi, the robe of an effigy, and a crown that grew.
fn king() -> Model {
    let cage = ribs(1.22).swell(0.003);
    let starved = join(
        [
            egg(v(0.0, 1.13, -0.035), v(0.100, 0.13, 0.055)),
            limb(v(-0.17, 1.550, -0.010), v(0.17, 1.550, -0.010), 0.042, 0.042),
            limb(v(0.0, 1.55, -0.02), v(0.0, 1.68, 0.0), 0.040, 0.036),
        ],
        0.05,
    );
    let hide = sinew(&cage.swell(0.006), 0.10, 14);
    let heart = egg(v(0.018, 1.445, 0.018), v(0.052, 0.064, 0.046)).lumpy(0.02, 0.012, 2);
    let (thigh, shin) = bone_leg();
    let (upper, fore) = bone_arm();
    let (hand, nails) = claw(1.55, 0.070);
    // Royal robes, worn for four hundred years in the wet.
    let robe = Drape {
        top: (1.09, 0.150),
        foot: (0.0, 0.47),
        flat: 0.90,
        folds: 12.0,
        deep: 0.044,
        rags: 0.34,
        wrap: PI - 0.30,
        back: 0.05,
        thick: 0.017,
        seed: 19,
    };
    let mantle = Drape {
        top: (1.63, 0.175),
        foot: (-0.02, 0.62),
        flat: 0.84,
        folds: 10.0,
        deep: 0.050,
        rags: 0.34,
        wrap: 1.72,
        back: 0.20,
        thick: 0.020,
        seed: 29,
    };
    // A collar of skulls: the first of his guard.
    let collar = join(
        (0..9).map(|i| {
            let a = (i as f32 / 8.0 - 0.5) * 4.5 + PI;
            skull().sized(0.62).rx(0.35).ry(a).moved(v(
                a.sin() * 0.215,
                1.545 - (a.cos() * 0.5 + 0.5) * 0.06,
                a.cos() * 0.155,
            ))
        }),
        0.0,
    );
    let fur = Form::new(v(-0.36, 1.42, -0.32), v(0.36, 1.70, 0.24), |p| {
        let a = p.x.atan2(p.z);
        let r = Vec2::new(p.x, p.z * 1.28).length();
        let y = 1.585 - (a.cos() * 0.5 + 0.5) * 0.07;
        let tuft = noise(v(a * 26.0, p.y * 40.0, r * 40.0), 4) * 0.020 + noise(p * 22.0, 5) * 0.014;
        let d = Vec2::new(r - 0.225, (p.y - y) * 1.25).length() - 0.056 - tuft;
        d.max(p.z - 0.12) * 0.6
    });
    // The crown: gold at the root, and above that whatever gold turns into.
    let band = hoop(v(0.0, 0.190, -0.012), 0.092, Vec2::new(0.012, 0.024))
        .stretched(v(1.0, 1.0, 1.14))
        .lumpy(0.02, 0.004, 3);
    let spires = join(
        (0..11).map(|i| {
            let a = i as f32 / 11.0 * TAU;
            let tall = 0.12 + [0.20, 0.06, 0.13, 0.04, 0.17, 0.08, 0.08, 0.17, 0.04, 0.13, 0.06][i];
            let at = v(a.sin() * 0.092, 0.200, a.cos() * 0.105 - 0.012);
            let out = v(a.sin(), 0.0, a.cos());
            chain(
                &[
                    (at, 0.014),
                    (at + out * 0.035 + Vec3::Y * tall * 0.45, 0.012),
                    (at + out * 0.050 + Vec3::Y * tall * 0.8, 0.008),
                    (at + out * 0.035 + Vec3::Y * tall, 0.002),
                ],
                0.01,
            )
        }),
        0.006,
    )
    .lumpy(0.02, 0.004, 5);
    let gems = join(
        (0..8).map(|i| {
            let a = i as f32 / 8.0 * TAU;
            ball(v(a.sin() * 0.105, 0.190, a.cos() * 0.120 - 0.012), 0.0095)
        }),
        0.0,
    );
    let beard = join(
        (0..9).map(|i| {
            let x = (i as f32 - 4.0) * 0.0115;
            let l = 0.20 - (i as f32 - 4.0).abs() * 0.024;
            chain(
                &[
                    (v(x, 0.006, 0.062 - x.abs() * 0.4), 0.0085),
                    (v(x * 1.6 + 0.008, -l * 0.5, 0.082), 0.0065),
                    (v(x * 1.3 - 0.006, -l, 0.070), 0.002),
                ],
                0.004,
            )
        }),
        0.004,
    );
    let regal = Paint {
        base: [0.60, 0.42, 0.16],
        alt: [0.34, 0.26, 0.13],
        edge: [0.95, 0.76, 0.38],
        rough: 0.32,
        ..BRASS
    };
    let dark = Paint { base: [0.40, 0.345, 0.27], alt: [0.27, 0.215, 0.16], ..BONE };
    let eyes = ball(v(0.029, 0.110, 0.060), 0.0125).both();
    Model::figure("King")
        .pair(&thigh, dark, &["upperleg.l"], FINE, 500)
        .pair(&shin, dark, &["lowerleg.l"], FINE, 600)
        .pair(&bone_foot(), dark, &FOOT_L, FINE, 700)
        .add(join([cage, backbone(), pelvis()], 0.0), dark, on(&TRUNK), FINE, 4600)
        .add(starved, CORPSE, on(&TRUNK), FAIR, 1000)
        .add(hide, CORPSE, on(&TRUNK), FINE, 3200)
        .add(heart, ember([0.22, 0.75, 1.0]), on(&["chest"]), 0.007, 700)
        .pair(&upper, dark, &["upperarm.l"], FINE, 400)
        .pair(&fore, dark, &["lowerarm.l"], FINE, 600)
        .pair(&sinew(&arm(0.036, 0.030), -0.06, 23), CORPSE, &ARM_L, 0.008, 1000)
        .pair(&hand, dark, &["hand.l", "wrist.l"], FINE, 1600)
        .pair(&nails, IRON, &["hand.l"], 0.0045, 500)
        .pair(
            &overlap(v(0.56, 1.545, 0.0), v(0.74, 1.545, 0.0), (0.046, 0.044), 2, 0.010),
            regal,
            &["lowerarm.l"],
            FINE,
            800,
        )
        .add(robe.hang(), cloth([0.310, 0.070, 0.075]), on(&ROBE), FAIR, 8000)
        .add(
            hoop(v(0.0, 1.085, 0.0), 0.160, Vec2::new(0.014, 0.030))
                .stretched(v(1.0, 1.0, 0.82))
                .lumpy(0.02, 0.004, 9),
            regal,
            on(&["hips", "spine"]),
            FINE,
            900,
        )
        .add(mantle.hang(), cloth([0.255, 0.060, 0.070]), on(&CLOAK), 0.012, 8000)
        .add(
            fur,
            Paint { stained: 0.5, ..cloth([0.36, 0.33, 0.29]) },
            on(&["chest", "upperarm.l", "upperarm.r", "cloak.a"]),
            0.009,
            4200,
        )
        .add(collar, BONE, on(&["chest", "upperarm.l", "upperarm.r"]), 0.0062, 6000)
        .add(head_at(&skull(), 1.16), dark, on(&["head"]), 0.0048, 2600)
        .add(
            head_at(&jaw().rx(0.30).moved(v(0.0, -0.022, 0.026)), 1.16),
            dark,
            on(&["jaw", "head"]),
            0.0048,
            900,
        )
        .add(head_at(&beard, 1.16), LINEN, on(&["jaw", "head"]), 0.0045, 1200)
        .add(head_at(&eyes, 1.16), ember([0.30, 0.85, 1.0]), on(&["head"]), 0.004, 200)
        .add(head_at(&band, 1.16), regal, on(&["head"]), FINE, 1100)
        .add(head_at(&spires, 1.16), regal, on(&["head"]), FINE, 2200)
        .add(head_at(&gems, 1.16), ember([0.75, 0.06, 0.05]), on(&["head"]), 0.004, 400)
        .add(
            links(&sag(v(-0.13, 1.50, 0.17), v(0.13, 1.50, 0.17), 0.11, 12), 0.026),
            regal,
            on(&["chest", "spine"]),
            0.006,
            1800,
        )
        .add(
            Form::new(v(-0.01, -0.01, -0.01), v(0.01, 0.01, 0.01), |p| p.length() - 0.004),
            STEEL,
            Bind::To(vec![0]),
            0.004,
            20,
        )
}
