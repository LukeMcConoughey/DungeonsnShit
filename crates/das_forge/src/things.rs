//! Furniture, graves, remains and loot, in metres, standing on the origin.

use crate::{
    Model,
    fiends::{backbone, bone, pelvis, ribs},
    form::{Form, all as join, ball, block, chain, drum, egg, hoop, limb, noise, plate, poly, rough, v},
    heroes::{Drape, claw, hood, jaw, links, skull},
    paint::{BLOOD, BONE, BRASS, IRON, LEATHER, LINEN, Paint, SLIME, STEEL, TIMBER, cloth, ember},
    rooms::{CARVED, DIRT, FLAG},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const RUSTED: Paint = Paint { stain: [0.27, 0.115, 0.05], stained: 0.6, ..IRON };
const WAX: Paint = Paint::new(Matter::Flesh, [0.46, 0.41, 0.31], [0.38, 0.33, 0.24], 0.45)
    .deep([0.12, 0.08, 0.05])
    .edge([0.6, 0.54, 0.42], 0.5);
const OLD_GOLD: Paint =
    Paint { base: [0.50, 0.35, 0.13], alt: [0.29, 0.22, 0.11], edge: [0.90, 0.70, 0.34], ..BRASS };

pub fn all() -> Vec<Model> {
    let mut all = vec![
        effigy(),
        plundered(),
        headstone(),
        leaning_cross(),
        angel(),
        altar(),
        candles(
            "candles_a",
            &[(0.0, 0.0, 0.30), (0.10, 0.05, 0.18), (-0.08, 0.07, 0.22), (0.03, -0.10, 0.12)],
            false,
        ),
        candles("candles_b", &[(0.0, 0.0, 0.22), (0.13, -0.03, 0.10)], true),
        candelabrum(),
        remains("skull", |v3| vec![skull().and(&jaw(), 0.0).moved(v3 + v(0.0, 0.01, 0.0))]),
        heap(),
        remains("bone_a", |o| vec![bone(o + v(-0.20, 0.0, 0.0), o + v(0.20, 0.0, 0.0), 0.028)]),
        remains("bone_b", |o| {
            vec![
                bone(o + v(-0.12, 0.0, 0.0), o + v(0.12, 0.02, 0.0), 0.019),
                bone(o + v(-0.12, 0.0, 0.035), o + v(0.12, 0.01, 0.03), 0.015),
            ]
        }),
        remains("ribcage", |o| vec![ribs(1.0).moved(v(0.0, -1.44, 0.0) + o)]),
        remains("pelvis", |o| vec![pelvis().moved(v(0.0, -1.03, 0.0) + o)]),
        fallen(),
        barrel("barrel", TIMBER, false),
        barrel("keg", Paint { stain: SLIME, stained: 0.6, ..TIMBER }, true),
        crate_("crate", 0.36, 3),
        stack(),
        coffin(),
        coffin_up(),
        table(),
        rack(),
        gibbet(),
        stocks(),
        brazier(),
        chest(),
        chest_lid(),
        archway(),
        sconce(),
        hanging("banner_a", [0.27, 0.062, 0.055], 11),
        hanging("banner_b", [0.115, 0.120, 0.150], 12),
        trap(),
        spikes(),
        loot(0),
        loot(1),
        loot(2),
        coins("coins_a", 34, 0.17, 3),
        coins("coins_b", 90, 0.30, 4),
        rubble_heap(),
        webs(),
    ];
    all.push(
        Model::prop("lid").with(
            plate(Vec2::new(-0.42, -0.85), Vec2::new(0.42, 0.85), 0.0, 0.07, 0.02, |p| {
                (p.x.abs() - 0.40).max(p.y.abs() - 0.83)
            })
            .rx(PI * 0.5)
            .lumpy(0.10, 0.020, 3),
            CARVED,
            0.024,
            700,
        ),
    );
    all
}

fn hash(i: usize, k: u32, seed: u32) -> f32 {
    noise(v(i as f32 * 7.31 + 0.37, k as f32 * 5.17 + 0.71, seed as f32 * 3.3), seed) * 0.5 + 0.5
}

fn stone(c: Vec3, half: Vec3) -> Form {
    block(c, half, 0.018).lumpy(0.10, 0.018, 4).worn(0.008, |p| rough(p * 21.0, 9) * 0.006)
}

/// A panelled stone chest for the dead, 1.7 m long.
fn tomb_box() -> Form {
    let body = stone(v(0.0, 0.32, 0.0), v(0.37, 0.30, 0.80));
    let panels = join(
        (0..4).flat_map(|i| {
            let z = -0.60 + i as f32 * 0.40;
            [-1.0f32, 1.0].map(|s| {
                Form::new(v(s * 0.37 - 0.05, 0.10, z - 0.16), v(s * 0.37 + 0.05, 0.56, z + 0.16), move |p| {
                    let q = Vec2::new((p.z - z).abs(), p.y);
                    let a =
                        if q.y < 0.38 { q.x - 0.135 } else { (q - Vec2::new(-0.07, 0.38)).length() - 0.205 };
                    a.max(0.14 - q.y).max((p.x - s * 0.37).abs() - 0.035)
                })
            })
        }),
        0.0,
    );
    let foot = stone(v(0.0, 0.05, 0.0), v(0.46, 0.05, 0.90));
    let rim = stone(v(0.0, 0.60, 0.0), v(0.42, 0.045, 0.86));
    body.cut(&panels, 0.012).and(&foot, 0.012).and(&rim, 0.012)
}

fn effigy() -> Model {
    // A dead knight in stone on top of a dead knight.
    let lying = join(
        [
            egg(v(0.0, 0.02, -0.08), v(0.17, 0.085, 0.30)),
            Drape {
                top: (0.30, 0.16),
                foot: (-0.62, 0.20),
                flat: 0.42,
                folds: 8.0,
                deep: 0.03,
                rags: 0.0,
                wrap: PI,
                back: 0.0,
                thick: 0.05,
                seed: 3,
            }
            .hang()
            .rx(-PI * 0.5)
            .moved(v(0.0, 0.03, 0.10)),
            skull().sized(1.1).rx(-PI * 0.5).moved(v(0.0, 0.05, -0.44)),
            block(v(0.0, 0.02, -0.55), v(0.17, 0.045, 0.12), 0.04),
            limb(v(0.055, 0.05, 0.62), v(0.06, 0.13, 0.66), 0.04, 0.03).both(),
            limb(v(0.17, 0.04, -0.25), v(0.18, 0.04, 0.0), 0.05, 0.045).both(),
            limb(v(0.18, 0.05, 0.0), v(0.02, 0.12, -0.10), 0.045, 0.035).both(),
            plate(Vec2::new(-0.035, -0.45), Vec2::new(0.035, 0.40), 0.0, 0.016, 0.004, |p| {
                (p.x.abs() - 0.028).max(p.y - 0.4).max(-0.42 - p.y)
            })
            .rx(PI * 0.5)
            .moved(v(0.0, 0.125, 0.25)),
            block(v(0.0, 0.125, -0.13), v(0.12, 0.018, 0.018), 0.006),
        ],
        0.018,
    )
    .lumpy(0.10, 0.012, 5);
    let spots = [v(0.30, 0.65, 0.66), v(-0.31, 0.65, 0.60), v(0.32, 0.65, -0.70)];
    Model::prop("tomb_effigy")
        .with(tomb_box(), CARVED, 0.020, 4200)
        .with(lying.moved(v(0.0, 0.66, 0.02)), CARVED, 0.015, 3800)
        .with(drips(&spots), WAX, 0.010, 1100)
        .with(flames(wicks(&spots)), FLAME, 0.0065, 300)
}

fn plundered() -> Model {
    let hollow = tomb_box().cut(&block(v(0.0, 0.5, 0.0), v(0.29, 0.42, 0.72), 0.02), 0.006);
    let lid = stone(v(0.0, 0.0, 0.0), v(0.41, 0.055, 0.84)).rz(-0.62).ry(0.16).moved(v(0.52, 0.42, 0.04));
    let dead = join([ribs(1.0), backbone(), pelvis(), skull().moved(v(0.0, 1.66, 0.0))], 0.0)
        .rx(-PI * 0.5 + 0.22)
        .moved(v(0.0, -0.08, 1.02));
    let (hand, _) = claw(1.0, 0.03);
    let reach = bone(v(-0.18, 0.40, -0.25), v(-0.30, 0.66, -0.12), 0.018)
        .and(&hand.moved(v(-0.78, -1.545, 0.0)).rz(1.1).moved(v(-0.31, 0.68, -0.11)), 0.0);
    Model::prop("tomb_open")
        .with(hollow, CARVED, 0.020, 4200)
        .with(lid, CARVED, 0.022, 900)
        .with(dead, BONE, 0.0115, 3400)
        .with(reach, BONE, 0.009, 900)
}

fn headstone() -> Model {
    let slab = plate(Vec2::new(-0.32, 0.0), Vec2::new(0.32, 1.05), 0.0, 0.075, 0.018, |p| {
        let a = if p.y < 0.68 {
            p.x.abs() - 0.27
        } else {
            (Vec2::new(p.x.abs() + 0.10, p.y - 0.68)).length() - 0.37
        };
        a.max(-p.y)
    })
    .worn(0.03, |p| {
        let row = (p.y * 15.0).fract();
        let words = p.z > 0.0 && p.y > 0.18 && p.y < 0.50 && p.x.abs() < 0.19;
        let ink = words
            && row > 0.25
            && row < 0.72
            && noise(v((p.x * 46.0).round(), (p.y * 15.0).floor(), 2.0), 3) > -0.15;
        rough(p * 6.0, 4) * 0.018 + rough(p * 20.0, 5) * 0.007 - if ink { 0.012 } else { 0.0 }
    })
    .cut(&block(v(0.33, 1.0, 0.0), v(0.16, 0.13, 0.2), 0.0).rz(0.0), 0.02);
    let face = skull().sized(1.3).stretched(v(1.0, 1.0, 0.6)).moved(v(0.0, 0.60, 0.045));
    let wings = join(
        (0..6).map(|i| {
            let a = 0.15 + i as f32 * 0.22;
            limb(
                v(0.07, 0.70, 0.07),
                v(0.07 + a.cos() * 0.14, 0.70 + a.sin() * 0.12 - 0.03, 0.065),
                0.022,
                0.010,
            )
        }),
        0.0,
    )
    .both();
    let mound = egg(v(0.0, -0.03, 0.42), v(0.36, 0.13, 0.52))
        .within(&block(v(0.0, 0.3, 0.42), v(1.0, 0.32, 0.50), 0.0))
        .lumpy(0.12, 0.05, 7);
    let (hand, nails) = claw(1.05, 0.03);
    let up = |f: &Form| f.moved(v(-0.78, -1.545, 0.0)).rz(1.35).moved(v(0.10, 0.16, 0.45));
    Model::prop("headstone")
        .with(slab.rx(-0.07).rz(0.05), CARVED, 0.016, 2200)
        .with(face.and(&wings, 0.01).rx(-0.07).rz(0.05), CARVED, 0.010, 1800)
        .with(mound, DIRT, 0.024, 900)
        .with(
            up(&hand).and(&limb(v(0.09, 0.0, 0.45), v(0.10, 0.14, 0.45), 0.026, 0.024), 0.02),
            crate::paint::CORPSE,
            0.0085,
            900,
        )
        .with(up(&nails), IRON, 0.006, 300)
}

fn leaning_cross() -> Model {
    let cross = join(
        [
            limb(v(0.0, 0.0, 0.0), v(0.0, 1.12, 0.0), 0.040, 0.034),
            limb(v(-0.29, 0.80, 0.0), v(0.30, 0.84, 0.0), 0.034, 0.030),
        ],
        0.01,
    )
    .worn(0.012, |p| noise(v(p.x * 40.0, p.y * 7.0, p.z * 40.0), 3) * 0.008 + rough(p * 14.0, 4) * 0.007)
    .rz(-0.16)
    .rx(-0.10);
    let cord = join(
        (0..4).map(|i| {
            hoop(v(0.012 * i as f32, 0.78 + i as f32 * 0.024, 0.0), 0.052, Vec2::splat(0.009)).rz(0.5)
        }),
        0.0,
    )
    .rz(-0.16)
    .rx(-0.10)
    .moved(v(0.02, 0.0, 0.0));
    let shroud = Drape {
        top: (0.86, 0.05),
        foot: (0.30, 0.13),
        flat: 0.7,
        folds: 5.0,
        deep: 0.02,
        rags: 0.5,
        wrap: PI,
        back: 0.0,
        thick: 0.014,
        seed: 9,
    }
    .hang()
    .moved(v(0.36, -0.02, -0.08));
    let mound = egg(v(0.0, -0.03, 0.34), v(0.33, 0.14, 0.50))
        .within(&block(v(0.0, 0.3, 0.34), v(1.0, 0.32, 0.48), 0.0))
        .lumpy(0.12, 0.05, 8);
    Model::prop("grave_cross")
        .with(cross, TIMBER, 0.012, 1100)
        .with(cord, LEATHER, 0.007, 700)
        .with(shroud, LINEN, 0.012, 900)
        .with(skull().rx(0.5).rz(-0.3).moved(v(-0.17, 0.72, 0.09)), BONE, 0.0085, 900)
        .with(mound, DIRT, 0.024, 900)
}

/// She has been weeping for longer than there has been anybody to weep for.
fn angel() -> Model {
    let robe = Drape {
        top: (1.02, 0.125),
        foot: (0.0, 0.30),
        flat: 0.86,
        folds: 11.0,
        deep: 0.036,
        rags: 0.0,
        wrap: PI,
        back: 0.0,
        thick: 0.05,
        seed: 5,
    }
    .hang()
    .and(&limb(v(0.0, 0.05, 0.0), v(0.0, 0.95, 0.0), 0.20, 0.10), 0.05);
    let (hand, _) = claw(1.0, 0.01);
    let hands = hand.moved(v(-0.78, -1.545, 0.0)).rz(1.35).rx(-0.15).moved(v(0.050, 1.06, 0.13)).both();
    let arms = chain(
        &[(v(0.145, 0.94, 0.0), 0.062), (v(0.20, 0.80, 0.12), 0.058), (v(0.055, 1.03, 0.14), 0.036)],
        0.04,
    )
    .both();
    let wing = Form::new(v(0.02, 0.10, -0.40), v(0.62, 1.75, -0.04), |p| {
        // Long flight feathers fanned from the shoulder.
        let q = Vec2::new(p.x - 0.08, p.y - 1.05);
        let a = q.x.atan2(-q.y);
        let r = q.length();
        let k = (a / 0.17).round();
        let off = (a - k * 0.17) * r;
        let long = 0.88 - (k * 0.17 - 0.55).abs() * 0.24;
        let broken = if k as i32 == 6 || k as i32 == 9 { 0.45 } else { 1.0 };
        let half = 0.052 * (1.0 - (r / (long * broken)).powi(6)).max(0.0);
        let z = -0.13 - r * 0.20 - (k as i32 % 2) as f32 * 0.02;
        let d = (off.abs() - half)
            .max(r - long * broken)
            .max((p.z - z).abs() - 0.022 - (0.4 - off.abs() * 6.0).max(0.0) * 0.02);
        let arm = (r - 0.22).max((p.z + 0.15).abs() - 0.05);
        d.min(arm).max(-a - 0.05).max(a - 2.35) * 0.55
    })
    .both();
    let base = stone(v(0.0, 0.11, 0.0), v(0.36, 0.11, 0.36))
        .and(&stone(v(0.0, 0.25, 0.0), v(0.29, 0.04, 0.29)), 0.01);
    let body = join(
        [
            robe,
            arms,
            hands,
            hood(1.0, 0.09).rx(0.42).moved(v(0.0, 1.00, 0.0)),
            egg(v(0.0, 1.10, 0.03), v(0.075, 0.10, 0.075)),
        ],
        0.02,
    )
    .lumpy(0.12, 0.010, 8);
    let tears = Paint { stain: [0.045, 0.040, 0.034], stained: 0.52, ..CARVED };
    Model::prop("angel")
        .with(base, CARVED, 0.020, 900)
        .with(body.sized(1.12).moved(v(0.0, 0.27, 0.0)), tears, 0.013, 6000)
        .with(wing.sized(1.05).moved(v(0.0, 0.32, 0.0)), tears, 0.013, 5200)
}

fn drips(at: &[Vec3]) -> Form {
    join(
        at.iter().enumerate().map(|(i, c)| {
            let tall = 0.07 + hash(i, 1, 5) * 0.12;
            drum(*c + Vec3::Y * tall * 0.5, tall * 0.5, 0.036, 0.028, 0.008)
                .and(&egg(*c, v(0.075, 0.016, 0.070)), 0.02)
                .and(&limb(*c + v(0.028, tall * 0.8, 0.010), *c + v(0.038, 0.0, 0.014), 0.011, 0.014), 0.01)
                .and(&limb(*c + v(-0.022, tall * 0.7, 0.020), *c + v(-0.034, 0.0, 0.026), 0.009, 0.013), 0.01)
        }),
        0.012,
    )
}

/// Small flames, standing on the given points.
fn flames(at: impl IntoIterator<Item = Vec3>) -> Form {
    join(
        at.into_iter().map(|c| {
            egg(c + Vec3::Y * 0.030, v(0.0125, 0.034, 0.0125))
                .and(&egg(c + Vec3::Y * 0.018, v(0.016, 0.018, 0.016)), 0.01)
        }),
        0.0,
    )
}

/// Where [`drips`] of the same places leave their wicks.
fn wicks(at: &[Vec3]) -> Vec<Vec3> {
    at.iter().enumerate().map(|(i, c)| *c + Vec3::Y * (0.07 + hash(i, 1, 5) * 0.12)).collect()
}

const FLAME: Paint = ember([1.0, 0.50, 0.13]);

/// Built for something that prefers its worship warm.
fn altar() -> Model {
    let top = stone(v(0.0, 0.86, 0.0), v(0.82, 0.075, 0.46))
        .cut(&egg(v(0.0, 0.97, 0.0), v(0.48, 0.09, 0.26)), 0.02);
    let runnel = limb(v(0.0, 0.94, 0.2), v(0.0, 0.925, 0.6), 0.03, 0.03);
    let body = stone(v(0.0, 0.42, -0.04), v(0.56, 0.36, 0.30));
    let foot = stone(v(0.0, 0.06, 0.0), v(0.88, 0.06, 0.58));
    // Figures that hold it up, and have been trying to put it down.
    let bearers = join(
        [-0.60f32, 0.0, 0.60].map(|x| {
            join(
                [
                    skull().sized(1.35).rx(0.30).moved(v(x, 0.55, 0.33)),
                    egg(v(x, 0.36, 0.30), v(0.12, 0.20, 0.10)),
                    chain(
                        &[
                            (v(x + 0.10, 0.52, 0.30), 0.040),
                            (v(x + 0.18, 0.62, 0.34), 0.034),
                            (v(x + 0.13, 0.78, 0.34), 0.030),
                        ],
                        0.02,
                    ),
                    chain(
                        &[
                            (v(x - 0.10, 0.52, 0.30), 0.040),
                            (v(x - 0.18, 0.62, 0.34), 0.034),
                            (v(x - 0.13, 0.78, 0.34), 0.030),
                        ],
                        0.02,
                    ),
                    chain(
                        &[
                            (v(x + 0.06, 0.24, 0.32), 0.052),
                            (v(x + 0.12, 0.26, 0.48), 0.042),
                            (v(x + 0.09, 0.12, 0.42), 0.036),
                        ],
                        0.02,
                    ),
                    chain(
                        &[
                            (v(x - 0.06, 0.24, 0.32), 0.052),
                            (v(x - 0.12, 0.26, 0.48), 0.042),
                            (v(x - 0.09, 0.12, 0.42), 0.036),
                        ],
                        0.02,
                    ),
                ],
                0.025,
            )
        }),
        0.0,
    );
    let blood = egg(v(0.0, 0.915, 0.0), v(0.47, 0.022, 0.25))
        .and(&limb(v(0.0, 0.925, 0.24), v(0.01, 0.905, 0.475), 0.022, 0.020), 0.01)
        .and(&limb(v(0.01, 0.905, 0.475), v(0.02, 0.45, 0.475), 0.018, 0.009), 0.01);
    let wet = Paint::new(Matter::Flesh, [0.20, 0.010, 0.010], [0.13, 0.006, 0.006], 0.06);
    let spots = [
        v(-0.70, 0.93, 0.28),
        v(-0.62, 0.93, -0.30),
        v(-0.74, 0.93, 0.02),
        v(0.70, 0.93, 0.26),
        v(0.66, 0.93, -0.28),
        v(0.52, 0.93, -0.36),
        v(-0.44, 0.93, -0.36),
    ];
    Model::prop("altar")
        .with(
            join([top.cut(&runnel, 0.01), body, foot], 0.0),
            Paint { stain: BLOOD, stained: 0.42, ..CARVED },
            0.018,
            4600,
        )
        .with(bearers.lumpy(0.1, 0.010, 4), CARVED, 0.013, 5200)
        .with(blood, wet, 0.011, 900)
        .with(drips(&spots), WAX, 0.010, 2400)
        .with(flames(wicks(&spots)), FLAME, 0.0065, 700)
        .with(skull().sized(1.1).ry(0.5).moved(v(0.50, 0.93, 0.05)), BONE, 0.008, 1100)
        .with(limb(v(0.15, 0.93, 0.30), v(0.36, 0.95, 0.34), 0.013, 0.013), LEATHER, 0.006, 200)
        .with(
            plate(Vec2::new(-0.03, 0.0), Vec2::new(0.03, 0.3), 0.0, 0.008, 0.002, |p| {
                (p.x.abs() - 0.022 + (p.y - 0.2).max(0.0) * 0.22).max(-p.y).max(p.y - 0.3)
            })
            .rx(PI * 0.5)
            .ry(-1.72)
            .moved(v(0.15, 0.935, 0.30)),
            STEEL,
            0.005,
            300,
        )
}

/// Candles melted into the floor, `(x, z, height)`.
fn candles(name: &str, at: &[(f32, f32, f32)], on_skull: bool) -> Model {
    let lift = if on_skull { 0.215 } else { 0.0 };
    let wax = join(
        at.iter().enumerate().map(|(i, (x, z, h))| {
            let up = if on_skull && i > 0 { 0.0 } else { lift };
            let c = v(*x, up, *z);
            drum(c + Vec3::Y * h * 0.5, h * 0.5, 0.042, 0.033, 0.010)
                .cut(&egg(c + Vec3::Y * (h + 0.006), v(0.022, 0.014, 0.022)), 0.008)
                .and(&egg(c, v(0.085, 0.020, 0.080)), 0.025)
                .and(
                    &chain(
                        &[
                            (c + v(0.034, h * 0.92, 0.0), 0.011),
                            (c + v(0.044, h * 0.45, 0.012), 0.014),
                            (c + v(0.052, 0.0, 0.016), 0.018),
                        ],
                        0.01,
                    ),
                    0.012,
                )
                .and(
                    &chain(
                        &[
                            (c + v(-0.020, h * 0.88, 0.028), 0.010),
                            (c + v(-0.028, h * 0.35, 0.036), 0.013),
                            (c + v(-0.034, 0.0, 0.046), 0.018),
                        ],
                        0.01,
                    ),
                    0.012,
                )
        }),
        0.02,
    )
    .lumpy(0.05, 0.005, 3);
    let wicks = join(
        at.iter().enumerate().map(|(i, (x, z, h))| {
            let up = if on_skull && i > 0 { 0.0 } else { lift };
            limb(v(*x, up + h - 0.01, *z), v(*x + 0.004, up + h + 0.028, *z), 0.005, 0.004)
        }),
        0.0,
    );
    let fires = flames(at.iter().enumerate().map(|(i, (x, z, h))| {
        let up = if on_skull && i > 0 { 0.0 } else { lift };
        v(*x, up + h + 0.004, *z)
    }));
    let mut m = Model::prop(name).with(fires, FLAME, 0.0065, 500).with(wax, WAX, 0.0095, 2200).with(
        wicks,
        Paint::new(Matter::Cloth, [0.02; 3], [0.02; 3], 1.0),
        0.005,
        120,
    );
    if on_skull {
        m = m.with(
            skull().sized(1.12).and(&jaw().sized(1.12), 0.0).moved(v(0.0, 0.005, 0.0)),
            BONE,
            0.0075,
            1900,
        );
    }
    m
}

fn candelabrum() -> Model {
    let stem = join(
        [
            limb(v(0.0, 0.10, 0.0), v(0.0, 1.12, 0.0), 0.018, 0.015)
                .worn(0.004, |p| (p.y * 60.0 + p.x.atan2(p.z) * 2.0).cos() * 0.003),
            egg(v(0.0, 0.40, 0.0), v(0.038, 0.028, 0.038)),
            egg(v(0.0, 0.85, 0.0), v(0.034, 0.026, 0.034)),
        ],
        0.01,
    );
    let feet = join(
        (0..3).map(|i| {
            chain(
                &[(v(0.0, 0.13, 0.0), 0.017), (v(0.0, 0.10, 0.11), 0.015), (v(0.0, 0.015, 0.20), 0.018)],
                0.02,
            )
            .ry(i as f32 * TAU / 3.0)
        }),
        0.01,
    );
    let arms: Vec<(f32, f32)> = vec![(-0.22, 1.12), (-0.11, 1.18), (0.0, 1.22), (0.11, 1.18), (0.22, 1.12)];
    let branch = join(
        arms.iter().map(|(x, y)| {
            chain(
                &[(v(0.0, 0.92, 0.0), 0.012), (v(x * 0.95, 0.97, 0.0), 0.011), (v(*x, y - 0.05, 0.0), 0.010)],
                0.02,
            )
            .and(&drum(v(*x, y - 0.04, 0.0), 0.007, 0.022, 0.036, 0.003), 0.004)
        }),
        0.008,
    );
    let wax = join(
        arms.iter().map(|(x, y)| {
            limb(v(*x, y - 0.03, 0.0), v(*x, y + 0.07, 0.0), 0.017, 0.014)
                .and(&limb(v(x + 0.013, y + 0.04, 0.008), v(x + 0.020, y - 0.13, 0.012), 0.008, 0.003), 0.01)
        }),
        0.0,
    );
    Model::prop("candelabrum")
        .with(join([stem, feet, branch], 0.006), RUSTED, 0.0085, 2600)
        .with(wax, WAX, 0.0075, 1100)
        .with(flames(arms.iter().map(|(x, y)| v(*x, y + 0.07, 0.0))), FLAME, 0.0065, 500)
}

fn remains(name: &str, make: impl Fn(Vec3) -> Vec<Form>) -> Model {
    Model::prop(name).with(join(make(Vec3::ZERO), 0.0), BONE, 0.0085, 1100)
}

/// What is left when nobody tidies.
fn heap() -> Model {
    let heads = join(
        (0..11).map(|i| {
            let h = |k| hash(i, k, 21);
            let a = i as f32 * 2.4;
            let r = 0.05 + (i as f32 / 11.0).sqrt() * 0.27;
            skull().sized(1.05).rx((h(1) - 0.5) * 1.6).rz((h(2) - 0.5) * 1.6).ry(h(3) * TAU).moved(v(
                a.sin() * r,
                0.02 + (0.30 - r).max(0.0) * 0.95,
                a.cos() * r,
            ))
        }),
        0.0,
    );
    let long = join(
        (0..15).map(|i| {
            let h = |k| hash(i, k, 22);
            let c = v((h(1) - 0.5) * 0.55, 0.03 + h(2) * 0.13, (h(3) - 0.5) * 0.55);
            let d = v(h(4) - 0.5, (h(5) - 0.5) * 0.35, h(6) - 0.5).normalize() * 0.19;
            bone(c - d, c + d, 0.022)
        }),
        0.0,
    );
    let old = Paint { base: [0.42, 0.35, 0.25], alt: [0.28, 0.215, 0.145], ..BONE };
    Model::prop("bone_heap").with(heads, old, 0.0105, 5200).with(long, old, 0.0115, 2600).with(
        egg(v(0.0, -0.02, 0.0), v(0.42, 0.09, 0.42))
            .within(&block(v(0.0, 0.5, 0.0), v(1.0, 0.5, 1.0), 0.0))
            .lumpy(0.1, 0.04, 3),
        DIRT,
        0.024,
        400,
    )
}

/// Somebody who got this far.
fn fallen() -> Model {
    let torso = join([ribs(1.0), backbone(), pelvis()], 0.0).rx(-PI * 0.5 + 0.12).moved(v(0.0, 0.10, 1.28));
    let limbs = join(
        [
            bone(v(0.18, 0.08, -0.22), v(0.42, 0.04, -0.36), 0.019),
            bone(v(0.43, 0.04, -0.37), v(0.54, 0.04, -0.60), 0.014),
            bone(v(-0.18, 0.08, -0.20), v(-0.36, 0.04, 0.02), 0.019),
            bone(v(-0.36, 0.04, 0.03), v(-0.25, 0.05, 0.26), 0.014),
            bone(v(0.09, 0.08, 0.28), v(0.24, 0.05, 0.66), 0.023),
            bone(v(0.24, 0.05, 0.68), v(0.14, 0.04, 1.02), 0.019),
            bone(v(-0.09, 0.08, 0.28), v(-0.13, 0.13, 0.69), 0.023),
            bone(v(-0.13, 0.13, 0.70), v(-0.22, 0.04, 1.06), 0.019),
        ],
        0.0,
    );
    let rags = egg(v(0.0, 0.02, 0.10), v(0.42, 0.055, 0.62))
        .within(&block(v(0.0, 0.5, 0.0), v(1.0, 0.5, 1.0), 0.0))
        .worn(0.05, |p| rough(p * 7.0, 3) * 0.05 + noise(p * 21.0, 4) * 0.012);
    let pool = egg(v(0.05, 0.0, -0.1), v(0.62, 0.014, 0.58)).worn(0.09, |p| rough(p * 3.6, 9) * 0.16);
    Model::prop("fallen")
        .with(torso, BONE, 0.0105, 3000)
        .with(limbs, BONE, 0.0105, 1700)
        .with(skull().rx(-0.9).rz(0.7).ry(0.4).moved(v(0.10, 0.07, -0.42)), BONE, 0.0075, 1200)
        .with(rags, cloth([0.17, 0.13, 0.105]), 0.018, 1100)
        .with(pool, Paint::new(Matter::Flesh, [0.095, 0.012, 0.010], [0.060, 0.010, 0.009], 0.22), 0.016, 500)
}

/// Staves, hoops, and in the bad ones something that has started to leak.
fn barrel(name: &str, wood: Paint, foul: bool) -> Model {
    let body = Form::new(v(-0.42, 0.0, -0.42), v(0.42, 1.0, 0.42), |p| {
        let y = (p.y - 0.48) / 0.48;
        let r = Vec2::new(p.x, p.z).length();
        let a = p.x.atan2(p.z) / TAU * 16.0;
        let stave = (a.fract().abs() - 0.5).abs() * 2.0;
        let k = a.floor();
        let gap = (stave - 0.86).max(0.0) * 0.075;
        let wide = 0.375 - y * y * 0.075 - gap
            + noise(v(k * 3.1, 0.0, 0.0), 4) * 0.008
            + noise(v(p.x * 26.0, p.y * 4.0, p.z * 26.0), 5) * 0.004;
        let top = 0.955 + noise(v(k * 2.3, 1.0, 0.0), 6) * 0.018;
        let lid = if r < 0.27 { 0.90 + rough(p * 9.0, 3) * 0.006 } else { top };
        (r - wide).max(p.y - lid).max(-p.y) * 0.8
    });
    let hoops = join(
        [0.12f32, 0.32, 0.64, 0.84].map(|y| {
            let k = (y - 0.48) / 0.48;
            hoop(v(0.0, y, 0.0), 0.383 - k * k * 0.075, Vec2::new(0.010, 0.027))
        }),
        0.0,
    )
    .lumpy(0.06, 0.007, 3);
    let mut m = Model::prop(name).with(body, wood, 0.017, 2600).with(hoops, RUSTED, 0.012, 1700);
    if foul {
        let boil = join(
            (0..13).map(|i| {
                let a = i as f32 * 2.4;
                let r = (i as f32 / 13.0).sqrt() * 0.24;
                ball(v(a.sin() * r, 0.90, a.cos() * r), 0.030 + hash(i, 2, 5) * 0.045)
            }),
            0.02,
        );
        let run = join(
            [0.4f32, 1.9, 3.6, 5.0].map(|a| {
                let l = 0.35 + hash((a * 10.0) as usize, 1, 5) * 0.45;
                chain(
                    &[
                        (v(a.sin() * 0.27, 0.955, a.cos() * 0.27), 0.030),
                        (v(a.sin() * 0.335, 0.90, a.cos() * 0.335), 0.026),
                        (v(a.sin() * 0.385, 0.90 - l * 0.5, a.cos() * 0.385), 0.022),
                        (v(a.sin() * 0.385, 0.90 - l, a.cos() * 0.385), 0.028),
                    ],
                    0.02,
                )
            }),
            0.02,
        );
        m = m
            .with(run, Paint::new(Matter::Flesh, [0.13, 0.19, 0.03], [0.085, 0.12, 0.025], 0.10), 0.012, 1000)
            .with(boil, ember([0.19, 0.29, 0.02]), 0.013, 900);
    } else {
        // Branded, so nobody drinks it.
        let mark = skull().sized(1.25).stretched(v(1.0, 1.0, 0.35)).moved(v(0.0, 0.36, 0.365));
        let pitch = join(
            (0..9).map(|i| {
                let a = i as f32 * 0.7;
                let l = 0.12 + hash(i, 1, 6) * 0.34;
                limb(
                    v(a.sin() * 0.33, 0.95, a.cos() * 0.33),
                    v(a.sin() * 0.375, 0.95 - l, a.cos() * 0.375),
                    0.034,
                    0.020,
                )
            }),
            0.03,
        );
        m = m
            .with(mark, RUSTED, 0.009, 1000)
            .with(
                pitch,
                Paint::new(Matter::Flesh, [0.022, 0.019, 0.019], [0.03, 0.025, 0.02], 0.10),
                0.014,
                900,
            )
            .with(
                join(
                    (0..9).map(|i| {
                        let a = i as f32 * 2.4;
                        let r = (i as f32 / 9.0).sqrt() * 0.20;
                        ball(v(a.sin() * r, 0.905, a.cos() * r), 0.018 + hash(i, 4, 6) * 0.026)
                    }),
                    0.0,
                )
                .lumpy(0.03, 0.008, 4),
                ember([0.80, 0.13, 0.015]),
                0.010,
                420,
            );
    }
    m
}

/// Planks nailed round something heavy.
fn box_form(half: f32, seed: u32) -> (Form, Form) {
    let planks =
        Form::new(Vec3::splat(-half) + v(0.0, half, 0.0), Vec3::splat(half) + v(0.0, half, 0.0), move |p| {
            let q = p - v(0.0, half, 0.0);
            let a = q.abs();
            // Which way the boards run on this side.
            let along = if a.y > a.x.max(a.z) { q.x } else { q.y };
            let t = (along + half) / (half * 2.0) * 4.0;
            let gap = (1.0 - (t.fract().min(1.0 - t.fract()) * 14.0).min(1.0)) * 0.018;
            let off = noise(v(t.floor() * 3.0, seed as f32, 0.0), seed) * 0.012;
            let grain = noise(v(q.x * 9.0, q.y * 52.0, q.z * 9.0), seed + 1) * 0.004;
            (a.max_element() - half + 0.022 + gap + off + grain) * 0.8
        });
    let mut frame = Vec::new();
    for s in [-1.0f32, 1.0] {
        for t in [-1.0f32, 1.0] {
            let e = half - 0.018;
            frame.push(block(v(s * e, half, t * e), v(0.034, half, 0.034), 0.006));
            frame.push(block(v(s * e, half + t * e, 0.0), v(0.034, 0.034, half), 0.006));
            frame.push(block(v(0.0, half + t * e, s * e), v(half, 0.034, 0.034), 0.006));
        }
    }
    (planks, join(frame, 0.0).lumpy(0.07, 0.010, seed))
}

fn crate_(name: &str, half: f32, seed: u32) -> Model {
    let (planks, frame) = box_form(half, seed);
    Model::prop(name).with(planks, TIMBER, 0.018, 1600).with(frame, TIMBER, 0.016, 1500)
}

fn stack() -> Model {
    let (a, af) = box_form(0.34, 5);
    let (b, bf) = box_form(0.25, 6);
    let turn = |f: Form| f.ry(0.42).moved(v(0.06, 0.67, -0.03));
    let cloth_over = Form::new(v(-0.40, 0.2, -0.05), v(0.30, 0.80, 0.45), |p| {
        let z =
            if p.y > 0.675 { p.z - 0.355 } else { (p.z - 0.362 - (p.x * 24.0).sin() * 0.010).abs() - 0.012 };
        let end = 0.36 + rough(v(p.x * 6.0, 0.0, 0.0), 5) * 0.12 - p.y;
        z.max(end).max(p.x.abs() - 0.24).max(p.y - 0.70) * 0.7
    });
    Model::prop("crates")
        .with(join([a, turn(b)], 0.0), TIMBER, 0.019, 2600)
        .with(join([af, turn(bf)], 0.0), TIMBER, 0.017, 2300)
        .with(cloth_over, Paint { stain: BLOOD, stained: 0.5, ..LINEN }, 0.016, 700)
        .with(skull().rz(0.4).ry(0.5).moved(v(-0.22, 0.70, 0.14)), BONE, 0.0085, 900)
}

fn coffin_shape(long: f32) -> impl Fn(Vec2) -> f32 + Send + Sync + Clone + 'static {
    poly(vec![
        Vec2::new(-0.17, -long),
        Vec2::new(0.17, -long),
        Vec2::new(0.30, long * 0.42),
        Vec2::new(0.19, long),
        Vec2::new(-0.19, long),
        Vec2::new(-0.30, long * 0.42),
    ])
}

fn boards(f: Form, seed: u32) -> Form {
    f.worn(0.014, move |p| {
        let t = p.x * 8.5 + 0.3;
        let gap = (1.0 - (t.fract().abs().min(1.0 - t.fract().abs()) * 16.0).min(1.0)) * -0.010;
        gap + noise(v(p.x * 60.0, p.y * 6.0, p.z * 6.0), seed) * 0.004
    })
}

fn coffin_box() -> Form {
    let (out, inn) = (coffin_shape(0.88), coffin_shape(0.88));
    boards(plate(Vec2::new(-0.33, -0.92), Vec2::new(0.33, 0.92), 0.0, 0.17, 0.008, out), 3).cut(
        &plate(Vec2::new(-0.33, -0.92), Vec2::new(0.33, 0.92), 0.0, 0.17, 0.0, move |p| inn(p) + 0.030)
            .moved(v(0.0, 0.0, 0.035)),
        0.0,
    )
}

fn coffin() -> Model {
    let lid = boards(
        plate(Vec2::new(-0.33, -0.92), Vec2::new(0.33, 0.92), 0.0, 0.020, 0.006, coffin_shape(0.90)),
        4,
    );
    let (hand, claws) = claw(1.05, 0.05);
    let out = |f: &Form| f.moved(v(-0.78, -1.545, 0.0)).rz(0.5).ry(0.2).moved(v(0.24, 0.36, 0.05));
    Model::prop("coffin")
        .with(coffin_box().rx(-PI * 0.5).moved(v(0.0, 0.17, 0.0)), TIMBER, 0.016, 2600)
        .with(lid.rx(-PI * 0.5).ry(0.13).rz(0.10).moved(v(-0.05, 0.385, 0.03)), TIMBER, 0.016, 1200)
        .with(
            out(&hand).and(&limb(v(0.02, 0.28, 0.05), v(0.22, 0.35, 0.05), 0.030, 0.024), 0.02),
            crate::paint::CORPSE,
            0.009,
            900,
        )
        .with(out(&claws), IRON, 0.006, 300)
}

/// Stood on end so the occupant can watch.
fn coffin_up() -> Model {
    let dead = join(
        [
            ribs(0.95),
            backbone(),
            pelvis(),
            skull().rx(0.4).rz(0.2).moved(v(0.0, 1.64, 0.02)),
            bone(v(0.17, 1.50, 0.02), v(0.19, 1.24, 0.03), 0.019).both(),
            bone(v(0.19, 1.22, 0.04), v(0.02, 1.33, 0.13), 0.014).both(),
            bone(v(0.09, 0.98, 0.0), v(0.09, 0.56, 0.05), 0.022).both(),
            bone(v(0.09, 0.54, 0.05), v(0.08, 0.14, 0.0), 0.019).both(),
        ],
        0.0,
    )
    .sized(0.93)
    .moved(v(0.0, 0.03, -0.02));
    let shroud = Drape {
        top: (1.30, 0.14),
        foot: (0.12, 0.17),
        flat: 0.7,
        folds: 6.0,
        deep: 0.02,
        rags: 0.52,
        wrap: PI,
        back: 0.0,
        thick: 0.013,
        seed: 6,
    }
    .hang();
    Model::prop("coffin_up")
        .with(coffin_box().moved(v(0.0, 0.90, 0.0)).rx(-0.10), TIMBER, 0.016, 3000)
        .with(dead.rx(-0.10), BONE, 0.0115, 4200)
        .with(shroud.rx(-0.10), LINEN, 0.014, 1900)
}

fn table() -> Model {
    let top = boards(block(v(0.0, 0.0, 0.0), v(0.62, 0.030, 0.34), 0.008).rx(PI * 0.5), 5).rx(-PI * 0.5);
    let legs = join(
        [(-0.5f32, -0.25f32), (-0.5, 0.25), (0.5, 0.25)]
            .map(|(x, z)| block(v(x, -0.27, z), v(0.036, 0.27, 0.036), 0.008)),
        0.0,
    )
    .lumpy(0.08, 0.012, 2);
    let cleaver = plate(Vec2::new(-0.10, -0.05), Vec2::new(0.10, 0.05), 0.0, 0.006, 0.001, |p| {
        (p.x.abs() - 0.09).max(p.y.abs() - 0.045)
    });
    let tip = |f: Form| f.rz(-0.30).moved(v(0.0, 0.42, 0.0));
    Model::prop("table")
        .with(tip(top), Paint { stain: BLOOD, stained: 0.55, ..TIMBER }, 0.016, 1200)
        .with(tip(legs), TIMBER, 0.016, 700)
        .with(
            tip(cleaver
                .rz(0.7)
                .moved(v(-0.12, 0.10, 0.06))
                .and(&limb(v(-0.05, 0.16, 0.06), v(0.05, 0.25, 0.06), 0.014, 0.014), 0.0)),
            STEEL,
            0.006,
            400,
        )
        .with(tip(skull().rz(1.1).moved(v(-0.32, 0.09, -0.08))), BONE, 0.0085, 900)
}

/// For people who had not remembered enough yet.
fn rack() -> Model {
    let frame = join(
        [
            block(v(-0.34, 0.62, 0.0), v(0.045, 0.045, 0.85), 0.008),
            block(v(0.34, 0.62, 0.0), v(0.045, 0.045, 0.85), 0.008),
            block(v(-0.34, 0.31, -0.72), v(0.045, 0.31, 0.045), 0.008).both(),
            block(v(-0.34, 0.31, 0.72), v(0.045, 0.31, 0.045), 0.008).both(),
        ],
        0.0,
    )
    .lumpy(0.09, 0.014, 4);
    let slats = join(
        (0..7).map(|i| block(v(0.0, 0.63, -0.48 + i as f32 * 0.16), v(0.33, 0.018, 0.050), 0.006).rx(0.0)),
        0.0,
    )
    .lumpy(0.07, 0.010, 6);
    let rollers = join(
        [-0.76f32, 0.76].map(|z| {
            drum(Vec3::ZERO, 0.42, 0.065, 0.065, 0.010).rz(PI * 0.5).moved(v(0.0, 0.70, z)).and(
                &join(
                    (0..4).map(|i| {
                        limb(Vec3::ZERO, v(0.0, 0.22, 0.0), 0.017, 0.014)
                            .rx(i as f32 * PI * 0.5 + 0.3)
                            .moved(v(0.44, 0.70, z))
                    }),
                    0.0,
                ),
                0.004,
            )
        }),
        0.0,
    );
    let ropes = join(
        [-0.18f32, 0.18].into_iter().flat_map(|x| {
            [-1.0f32, 1.0].map(move |s| limb(v(x, 0.765, s * 0.74), v(x * 0.8, 0.72, s * 0.52), 0.011, 0.011))
        }),
        0.0,
    );
    let left = join(
        [
            bone(v(-0.14, 0.70, -0.5), v(-0.13, 0.70, -0.22), 0.016),
            bone(v(0.14, 0.70, 0.5), v(0.12, 0.70, 0.10), 0.020),
            ribs(0.95).rx(-PI * 0.5).moved(v(0.02, 0.74, 1.28)),
        ],
        0.0,
    );
    Model::prop("rack")
        .with(frame, TIMBER, 0.018, 1200)
        .with(slats, Paint { stain: BLOOD, stained: 0.62, ..TIMBER }, 0.017, 900)
        .with(rollers, TIMBER, 0.014, 1300)
        .with(ropes, LINEN, 0.009, 300)
        .with(left, BONE, 0.011, 2400)
}

/// A man-shaped cage. It was not made to his measure; he was made to its.
fn gibbet() -> Model {
    let pole = join(
        [
            limb(v(0.0, 0.0, -0.30), v(0.0, 1.95, -0.30), 0.055, 0.045),
            limb(v(0.0, 1.88, -0.32), v(0.0, 1.90, 0.16), 0.045, 0.040),
            limb(v(0.0, 1.50, -0.30), v(0.0, 1.88, 0.02), 0.030, 0.030),
        ],
        0.01,
    )
    .lumpy(0.09, 0.016, 4);
    let foot = stone(v(0.0, 0.07, -0.30), v(0.24, 0.07, 0.17));
    let rings = [(1.52f32, 0.10f32), (1.36, 0.20), (1.02, 0.21), (0.68, 0.17), (0.36, 0.13)];
    let mut cage: Vec<Form> =
        rings.iter().map(|(y, r)| hoop(v(0.0, *y, 0.10), *r, Vec2::new(0.007, 0.018))).collect();
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0;
        let pts: Vec<(Vec3, f32)> = std::iter::once((v(0.0, 1.66, 0.10), 0.009))
            .chain(rings.iter().map(|(y, r)| (v(a.sin() * r, *y, a.cos() * r + 0.10), 0.0095)))
            .collect();
        cage.push(chain(&pts, 0.004));
    }
    cage.push(links(&[v(0.0, 1.86, 0.10), v(0.0, 1.66, 0.10)], 0.045));
    let dead = join(
        [
            ribs(0.92),
            backbone(),
            pelvis(),
            skull().rx(0.7).rz(0.5).moved(v(0.03, 1.62, 0.03)),
            bone(v(0.16, 1.50, 0.0), v(0.17, 1.22, 0.02), 0.018).both(),
            bone(v(0.17, 1.21, 0.02), v(0.12, 0.96, 0.10), 0.013).both(),
            bone(v(0.08, 0.96, 0.0), v(0.09, 0.62, 0.10), 0.021).both(),
            bone(v(0.09, 0.61, 0.10), v(0.06, 0.26, 0.0), 0.018).both(),
        ],
        0.0,
    )
    .sized(0.86)
    .moved(v(0.0, 0.10, 0.10));
    let rag =
        Drape { top: (0.98, 0.13), foot: (0.52, 0.17), folds: 5.0, rags: 0.5, seed: 22, ..Drape::SKIRT }
            .hang()
            .moved(v(0.0, 0.0, 0.10));
    Model::prop("gibbet")
        .with(pole, TIMBER, 0.017, 1200)
        .with(foot, CARVED, 0.022, 400)
        .with(join(cage, 0.0), RUSTED, 0.0085, 3800)
        .with(dead, BONE, 0.0115, 3800)
        .with(rag, LINEN, 0.014, 900)
}

fn stocks() -> Model {
    let board = plate(Vec2::new(-0.52, 0.72), Vec2::new(0.52, 1.06), 0.0, 0.040, 0.008, |p| {
        let out = (p.x.abs() - 0.50).max((p.y - 0.89).abs() - 0.155);
        out.max(0.085 - p.distance(Vec2::new(0.0, 0.89)))
            .max(0.050 - p.distance(Vec2::new(-0.29, 0.89)))
            .max(0.050 - p.distance(Vec2::new(0.29, 0.89)))
            .max(0.006 - (p.y - 0.89).abs())
    })
    .lumpy(0.08, 0.012, 3);
    let posts = block(v(0.44, 0.52, -0.02), v(0.055, 0.52, 0.055), 0.01)
        .both()
        .and(&block(v(0.0, 0.05, 0.0), v(0.52, 0.05, 0.10), 0.01), 0.0)
        .lumpy(0.09, 0.014, 5);
    let head = skull().and(&jaw().rx(0.3), 0.0).rx(0.5).moved(v(0.0, 0.79, 0.11));
    let (hand, _) = claw(1.0, 0.02);
    let hands = hand.moved(v(-0.76, -1.545, 0.0)).ry(-PI * 0.5).rx(0.5).moved(v(0.29, 0.89, 0.05)).both();
    Model::prop("stocks")
        .with(board, Paint { stain: BLOOD, stained: 0.45, ..TIMBER }, 0.014, 1700)
        .with(posts, TIMBER, 0.017, 900)
        .with(head, BONE, 0.008, 1500)
        .with(hands, BONE, 0.008, 1200)
}

fn brazier() -> Model {
    let bowl = egg(v(0.0, 0.80, 0.0), v(0.30, 0.20, 0.30))
        .cut(&egg(v(0.0, 0.86, 0.0), v(0.27, 0.19, 0.27)), 0.004)
        .cut(&block(v(0.0, 1.0, 0.0), v(0.5, 0.17, 0.5), 0.0), 0.01);
    let legs = join(
        (0..3).map(|i| {
            chain(
                &[(v(0.0, 0.78, 0.27), 0.020), (v(0.0, 0.40, 0.15), 0.017), (v(0.0, 0.0, 0.31), 0.022)],
                0.03,
            )
            .ry(i as f32 * TAU / 3.0)
        }),
        0.0,
    )
    .and(&hoop(v(0.0, 0.40, 0.0), 0.15, Vec2::splat(0.012)), 0.004);
    let teeth = join(
        (0..12)
            .map(|i| limb(v(0.0, 0.80, 0.285), v(0.0, 0.96, 0.33), 0.016, 0.003).ry(i as f32 * TAU / 12.0)),
        0.0,
    );
    let coals = join(
        (0..18).map(|i| {
            let a = i as f32 * 2.4;
            let r = (i as f32 / 18.0).sqrt() * 0.21;
            block(Vec3::ZERO, Vec3::splat(0.045), 0.012).ry(a).rx(a * 0.7).moved(v(
                a.sin() * r,
                0.80 + (0.21 - r) * 0.25,
                a.cos() * r,
            ))
        }),
        0.0,
    );
    let hot = egg(v(0.0, 0.775, 0.0), v(0.235, 0.075, 0.235));
    Model::prop("brazier")
        .with(join([bowl, legs, teeth], 0.004), RUSTED, 0.0125, 3000)
        .with(coals, Paint::new(Matter::Earth, [0.045, 0.036, 0.034], [0.07, 0.05, 0.045], 0.95), 0.014, 1100)
        .with(hot, ember([1.0, 0.26, 0.03]), 0.018, 300)
}

fn chest_body(lid: bool) -> (Form, Form) {
    // Half a barrel on a box, with the join at y .38.
    let whole = move |p: Vec3| {
        let r =
            if p.y > 0.38 { Vec2::new((p.y - 0.38) * 1.15, p.z).length() - 0.29 } else { p.z.abs() - 0.29 };
        r.max(p.x.abs() - 0.46).max(-p.y)
    };
    let part = move |p: Vec3| if lid { 0.385 - p.y } else { p.y - 0.375 };
    let (lo, hi) = if lid {
        (v(-0.5, 0.36, -0.34), v(0.5, 0.68, 0.34))
    } else {
        (v(-0.5, 0.0, -0.34), v(0.5, 0.40, 0.34))
    };
    let wood = Form::new(lo, hi, move |p| {
        let t = if p.y > 0.38 { (p.y - 0.38).atan2(p.z) * 2.6 } else { p.y * 9.0 };
        let gap = (1.0 - (t.fract().abs().min(1.0 - t.fract().abs()) * 13.0).min(1.0)) * 0.012;
        let d = whole(p) + 0.018 + gap - noise(v(p.x * 6.0, p.y * 50.0, p.z * 50.0), 3) * 0.003;
        d.max(part(p)).max(-0.035 - whole(p)) * 0.8
    });
    let iron = Form::new(lo, hi, move |p| {
        let strap = (p.x.abs() - 0.28).abs() - 0.035;
        let ends = 0.42 - p.x.abs();
        let rim = (p.y - 0.38).abs() - 0.034;
        let d = strap.min(ends).min(rim);
        let studs = ((p.y * 11.0).fract() - 0.5).hypot(((p.x.abs() - 0.28) * 11.0).clamp(-0.5, 0.5));
        whole(p).max(-0.030 - whole(p)).max(d).max(part(p)) * 0.8 - (0.25 - studs).max(0.0) * 0.02
    })
    .lumpy(0.06, 0.006, 5);
    (wood, iron)
}

const COFFER: Paint = Paint { base: [0.20, 0.115, 0.075], alt: [0.115, 0.075, 0.058], ..TIMBER };

fn chest() -> Model {
    let (wood, iron) = chest_body(false);
    let feet = join(
        [(-0.42f32, 0.25f32), (-0.42, -0.25)].map(|(x, z)| egg(v(x, 0.025, z), v(0.060, 0.045, 0.060))),
        0.0,
    )
    .both();
    let hoard = egg(v(0.0, 0.26, 0.0), v(0.40, 0.10, 0.24)).worn(0.03, |p| {
        let (near, _, id) = crate::form::cells(p * 17.0, 4);
        (id - 0.5) * 0.03 - near * 0.02
    });
    Model::prop("chest")
        .with(wood, COFFER, 0.014, 2600)
        .with(iron.and(&feet, 0.0), RUSTED, 0.012, 3000)
        .with(hoard, OLD_GOLD, 0.012, 1800)
        .with(
            skull().sized(1.0).stretched(v(1.0, 1.0, 0.7)).moved(v(0.0, 0.14, 0.285)),
            OLD_GOLD,
            0.0075,
            1300,
        )
}

/// Hinged at its origin: the back edge of the chest.
fn chest_lid() -> Model {
    let (wood, iron) = chest_body(true);
    let home = v(0.0, -0.38, 0.29);
    let hasp =
        block(v(0.0, 0.42, 0.30), v(0.045, 0.065, 0.014), 0.008).and(&ball(v(0.0, 0.37, 0.315), 0.022), 0.01);
    let teeth = join(
        (0..11).map(|i| {
            limb(
                v(-0.35 + i as f32 * 0.07, 0.395, 0.262),
                v(-0.35 + i as f32 * 0.07, 0.33, 0.255),
                0.017,
                0.002,
            )
        }),
        0.0,
    );
    Model::prop("chest_lid")
        .with(wood.moved(home), COFFER, 0.014, 2200)
        .with(iron.and(&hasp, 0.0).moved(home), RUSTED, 0.012, 2600)
        .with(teeth.moved(home), BONE, 0.008, 700)
}

/// The way down. Every hand that was dragged through left something.
fn archway() -> Model {
    let arch = |p: Vec2, half: f32| {
        if p.y < 1.35 {
            p.x.abs() - half
        } else {
            Vec2::new(p.x.abs() + half * 0.45, p.y - 1.35).length() - half * 1.45
        }
    };
    let frame = Form::new(v(-1.35, 0.0, -0.30), v(1.35, 3.1, 0.34), move |p| {
        let a = arch(Vec2::new(p.x, p.y), 0.78);
        let turn = if p.y < 1.35 { p.y * 2.7 } else { p.x.abs().atan2(p.y - 1.0) * 5.0 + 0.4 };
        let gap = ((turn.fract() - 0.5).abs() * 2.0 - 0.88).max(0.0) * 0.45;
        let step = if a < 0.16 { 0.0 } else { 0.08 };
        (0.0 - a).max(a - 0.42 + gap).max(p.z.abs() - 0.24 + step + gap).max(-p.y) * 0.75
    })
    .lumpy(0.12, 0.030, 3)
    .worn(0.01, |p| rough(p * 17.0, 4) * 0.009);
    let mut heads = Vec::new();
    for i in 0..13 {
        let t = (i as f32 / 12.0 - 0.5) * 2.0;
        let a = t * 1.15;
        let at = v(
            a.sin() * 1.44 - t.signum() * 0.351 * (t.abs() > 0.01) as u8 as f32,
            1.35 + a.cos() * 1.18 - 0.03,
            0.22,
        );
        heads.push(skull().sized(1.30 + hash(i, 1, 3) * 0.2).rz(-a * 0.7).moved(at));
    }
    for s in [-1.0f32, 1.0] {
        for i in 0..4 {
            heads.push(skull().sized(1.35).ry(s * (0.2 + hash(i, 2, 3) * 0.3)).moved(v(
                s * 1.0,
                0.16 + i as f32 * 0.33,
                0.22,
            )));
        }
    }
    let key = skull()
        .sized(2.4)
        .and(&jaw().sized(2.4).rx(0.25).moved(v(0.0, -0.03, 0.03)), 0.0)
        .moved(v(0.0, 2.46, 0.13));
    let horns = chain(
        &[
            (v(0.12, 2.86, 0.16), 0.070),
            (v(0.38, 3.00, 0.14), 0.055),
            (v(0.62, 2.92, 0.20), 0.036),
            (v(0.74, 3.10, 0.26), 0.006),
        ],
        0.04,
    )
    .both();
    // Steps, going the wrong way.
    let steps = join(
        (0..5).map(|i| stone(v(0.0, -0.10 - i as f32 * 0.16, 0.45 - i as f32 * 0.24), v(0.76, 0.10, 0.17))),
        0.0,
    );
    let dark = Paint::new(Matter::Cloth, [0.003; 3], [0.002; 3], 1.0);
    let gloom = Form::new(v(-0.8, -0.9, -0.24), v(0.8, 2.6, -0.16), move |p| {
        arch(Vec2::new(p.x, p.y), 0.80).max((p.z + 0.20).abs() - 0.015)
    });
    let red = join([v(0.066, 2.72, 0.29), v(-0.066, 2.72, 0.29)].map(|p| ball(p, 0.026)), 0.0);
    Model::prop("archway")
        .with(frame, CARVED, 0.024, 4600)
        .with(join(heads, 0.0), BONE, 0.0125, 8500)
        .with(key, BONE, 0.014, 3000)
        .with(horns, Paint { base: [0.25, 0.20, 0.15], alt: [0.16, 0.12, 0.095], ..BONE }, 0.014, 900)
        .with(steps, FLAG, 0.024, 1600)
        .with(gloom, dark, 0.05, 120)
        .with(red, ember([1.0, 0.18, 0.04]), 0.011, 160)
}

/// A hand of iron holding a fire. Origin on the wall, +z out.
fn sconce() -> Model {
    let plate_ = plate(Vec2::new(-0.09, -0.26), Vec2::new(0.09, 0.20), 0.0, 0.014, 0.004, |p| {
        (p.x.abs() * 1.5 + (p.y + 0.03).abs() * 0.75 - 0.15).max(p.x.abs() - 0.075)
    })
    .lumpy(0.05, 0.006, 3)
    .moved(v(0.0, 0.0, 0.014));
    let arm_ = chain(
        &[(v(0.0, -0.10, 0.02), 0.024), (v(0.0, -0.13, 0.15), 0.022), (v(0.0, 0.00, 0.25), 0.024)],
        0.03,
    );
    let ring = hoop(v(0.0, 0.16, 0.26), 0.075, Vec2::new(0.010, 0.016));
    let fingers = join(
        (0..5).map(|i| {
            let a = i as f32 * TAU / 5.0;
            let d = v(a.sin(), 0.0, a.cos());
            chain(
                &[
                    (v(0.0, 0.0, 0.26), 0.019),
                    (v(0.0, 0.08, 0.26) + d * 0.088, 0.015),
                    (v(0.0, 0.20, 0.26) + d * 0.095, 0.012),
                    (v(0.0, 0.30, 0.26) + d * 0.060, 0.003),
                ],
                0.008,
            )
        }),
        0.012,
    );
    let torch = limb(v(0.0, -0.12, 0.26), v(0.0, 0.24, 0.26), 0.030, 0.040);
    let head = egg(v(0.0, 0.31, 0.26), v(0.070, 0.095, 0.070))
        .worn(0.012, |p| ((p.y * 130.0) + p.x * 60.0).cos() * 0.005 + rough(p * 20.0, 3) * 0.008);
    Model::prop("sconce")
        .with(join([plate_, arm_, ring, fingers], 0.004), RUSTED, 0.0085, 2600)
        .with(torch, TIMBER, 0.010, 400)
        .with(head, Paint::new(Matter::Cloth, [0.045, 0.030, 0.024], [0.03, 0.022, 0.02], 1.0), 0.010, 600)
        .with(
            egg(v(0.0, 0.37, 0.26), v(0.052, 0.060, 0.052)).lumpy(0.03, 0.02, 5),
            ember([1.0, 0.36, 0.05]),
            0.011,
            240,
        )
}

/// What is left of a banner, hung flat against a wall. Origin at the floor.
fn hanging(name: &str, dye: [f32; 3], seed: u32) -> Model {
    let sheet = Form::new(v(-0.46, 0.75, 0.24), v(0.46, 2.52, 0.40), move |p| {
        let drop = (2.42 - p.y) / 1.5;
        let z = 0.305
            + (p.x * 17.0 + noise(p * 2.0, seed) * 2.0).sin() * 0.018 * (0.3 + drop)
            + noise(p * 3.0, seed + 1) * 0.02;
        let end =
            1.0 + rough(v(p.x * 7.0, 0.3, 0.0), seed + 2) * 0.38 + (p.x.abs() * 3.0 - 0.5).max(0.0) * 0.12;
        let holes = 0.05 - (rough(v(p.x * 5.0, p.y * 3.0, 0.0), seed + 3) + 0.80 - drop * 0.24) * 0.1;
        let side = p.x.abs() - 0.39 + drop * 0.05 + noise(v(0.0, p.y * 9.0, p.x.signum()), seed + 4) * 0.03;
        ((p.z - z).abs() - 0.009).max(end - p.y).max(p.y - 2.43).max(side).max(holes) * 0.6
    });
    let badge = skull().sized(2.1).stretched(v(1.0, 1.0, 0.10)).moved(v(0.0, 1.72, 0.32));
    let rod = limb(v(-0.47, 2.43, 0.31), v(0.47, 2.45, 0.31), 0.018, 0.018)
        .and(&limb(v(-0.47, 2.43, 0.31), v(-0.56, 2.43, 0.31), 0.030, 0.002), 0.0)
        .and(&limb(v(0.47, 2.45, 0.31), v(0.56, 2.45, 0.31), 0.030, 0.002), 0.0)
        .and(&limb(v(0.3, 2.44, 0.31), v(0.3, 2.48, 0.20), 0.012, 0.012).both(), 0.0);
    Model::prop(name)
        .with(sheet, cloth(dye), 0.016, 3200)
        .with(
            badge,
            Paint { stained: 0.5, ..cloth([dye[0] * 0.5 + 0.17, dye[1] * 0.5 + 0.15, dye[2] * 0.5 + 0.115]) },
            0.012,
            1500,
        )
        .with(rod, RUSTED, 0.011, 500)
}

/// A plate full of holes, 1.7 m across.
fn trap() -> Model {
    let form = Form::new(v(-0.84, -0.12, -0.84), v(0.84, 0.06, 0.84), |p| {
        let q = Vec2::new(p.x, p.z);
        let m = q.abs().max_element();
        let g = (q / 0.30).round().clamp(Vec2::splat(-2.0), Vec2::splat(2.0)) * 0.30;
        let hole = 0.052 - q.distance(g);
        let lip = (1.0 - ((q.distance(g) - 0.068).abs() / 0.018).min(1.0)) * 0.010;
        let border = if m > 0.75 { 0.022 } else { 0.0 };
        (p.y - 0.008 - border - lip - rough(p * 12.0, 3) * 0.004)
            .max(m - 0.83)
            .max(-0.11 - p.y)
            .max(hole * 0.7)
            * 0.75
    });
    Model::prop("trap").with(form, Paint { stain: BLOOD, stained: 0.52, ..RUSTED }, 0.014, 7000)
}

fn spikes() -> Model {
    let all = join(
        (0..25).map(|i| {
            let (x, z) = ((i % 5) as f32 * 0.30 - 0.60, (i / 5) as f32 * 0.30 - 0.60);
            let tall = 0.52 + hash(i, 1, 4) * 0.16;
            limb(
                v(x, 0.0, z),
                v(x + (hash(i, 2, 4) - 0.5) * 0.04, tall, z + (hash(i, 3, 4) - 0.5) * 0.04),
                0.034,
                0.002,
            )
            .and(&limb(v(x, tall * 0.5, z), v(x + 0.05, tall * 0.38, z), 0.014, 0.001), 0.006)
        }),
        0.0,
    );
    Model::prop("spikes").with(all, Paint { stain: BLOOD, stained: 0.62, ..STEEL }, 0.0135, 3600)
}

/// Things worth stooping for, in three degrees of worth.
fn loot(rank: usize) -> Model {
    let sword = |a: f32, m: Paint| {
        let blade = plate(Vec2::new(-0.045, 0.0), Vec2::new(0.045, 0.62), 0.0, 0.011, 0.002, |p| {
            (p.x.abs() - 0.034 + (p.y - 0.52).max(0.0) * 0.4).max(-p.y).max(p.y - 0.62)
        });
        let hilt = join(
            [
                limb(v(-0.10, 0.0, 0.0), v(0.10, 0.0, 0.0), 0.016, 0.016),
                limb(v(0.0, 0.0, 0.0), v(0.0, -0.15, 0.0), 0.014, 0.014),
                ball(v(0.0, -0.17, 0.0), 0.027),
            ],
            0.0,
        );
        (blade.rx(-PI * 0.5).ry(a), hilt.rx(-PI * 0.5).ry(a), m)
    };
    let bag = egg(v(0.0, 0.10, 0.0), v(0.155, 0.115, 0.145))
        .and(&limb(v(0.0, 0.18, 0.0), v(0.03, 0.27, 0.0), 0.045, 0.060), 0.05)
        .worn(0.012, |p| {
            (p.x.atan2(p.z) * 9.0).cos() * 0.008 * (p.y * 5.0).min(1.0) + rough(p * 12.0, 3) * 0.008
        });
    let tie = hoop(v(0.012, 0.205, 0.0), 0.052, Vec2::splat(0.011));
    let bag = Model::prop(["loot_low", "loot_mid", "loot_high"][rank])
        .with(bag, LEATHER, 0.011, 1300)
        .with(tie, LINEN, 0.007, 350);
    if rank == 0 {
        return bag.with(bone(v(0.10, 0.03, 0.14), v(-0.18, 0.03, 0.20), 0.018), BONE, 0.008, 300);
    }
    let (blade, hilt, metal) = sword(0.7, if rank == 2 { OLD_GOLD } else { IRON });
    let at = v(-0.10, 0.045, 0.20);
    let mut m = bag.with(blade.moved(at), STEEL, 0.0075, 700).with(hilt.moved(at), metal, 0.007, 700);
    if rank == 2 {
        let crown = hoop(v(0.0, 0.03, 0.0), 0.082, Vec2::new(0.009, 0.024))
            .and(
                &join(
                    (0..7).map(|i| {
                        limb(v(0.0, 0.04, 0.082), v(0.0, 0.12, 0.094), 0.013, 0.003).ry(i as f32 * TAU / 7.0)
                    }),
                    0.0,
                ),
                0.004,
            )
            .rx(0.35)
            .moved(v(0.20, 0.03, 0.10));
        m = m
            .with(crown, OLD_GOLD, 0.0065, 1300)
            .with(skull().rz(-0.3).ry(-0.5).moved(v(-0.22, 0.0, -0.04)), BONE, 0.0075, 1000)
            .with(coin_form(26, 0.24, 7), OLD_GOLD, 0.007, 1700);
    }
    m
}

fn coin_form(count: usize, wide: f32, seed: u32) -> Form {
    join(
        (0..count).map(|i| {
            let h = |k| hash(i, k, seed);
            let a = i as f32 * 2.4;
            let r = ((i as f32 + 0.5) / count as f32).sqrt() * wide;
            let up = 0.008 + (1.0 - r / wide) * wide * 0.42 * h(1);
            drum(Vec3::ZERO, 0.0055, 0.024, 0.024, 0.002)
                .rx((h(2) - 0.5) * 1.5)
                .rz((h(3) - 0.5) * 1.5)
                .moved(v(a.sin() * r, up, a.cos() * r))
        }),
        0.0,
    )
}

fn coins(name: &str, count: usize, wide: f32, seed: u32) -> Model {
    let mound = egg(v(0.0, -0.01, 0.0), v(wide * 0.75, wide * 0.32, wide * 0.75))
        .within(&block(v(0.0, 0.5, 0.0), v(1.0, 0.5, 1.0), 0.0))
        .worn(0.02, |p| {
            let (near, _, id) = crate::form::cells(p * 21.0, 4);
            (id - 0.5) * 0.02 - near * 0.014
        });
    Model::prop(name)
        .with(coin_form(count, wide, seed), OLD_GOLD, 0.0072, count * 50)
        .with(mound, OLD_GOLD, 0.0095, 900)
}

fn rubble_heap() -> Model {
    let stones = join(
        (0..20).map(|i| {
            let h = |k| hash(i, k, 31);
            let a = i as f32 * 2.4;
            let r = (i as f32 / 20.0).sqrt() * 0.40;
            let s = 0.055 + h(1) * 0.085;
            block(Vec3::ZERO, v(s, s * 0.7, s * 0.85), s * 0.2)
                .rx((h(2) - 0.5) * 1.6)
                .ry(h(3) * TAU)
                .moved(v(a.sin() * r, 0.03 + (0.40 - r) * 0.42, a.cos() * r))
        }),
        0.0,
    )
    .lumpy(0.09, 0.022, 5);
    Model::prop("rubble").with(stones, FLAG, 0.017, 2000).with(
        egg(v(0.0, -0.02, 0.0), v(0.46, 0.13, 0.46))
            .within(&block(v(0.0, 0.5, 0.0), v(1.0, 0.5, 1.0), 0.0))
            .lumpy(0.1, 0.04, 3),
        DIRT,
        0.024,
        500,
    )
}

/// A shroud of web for a corner between -x and -z walls.
fn webs() -> Model {
    let web = Form::new(v(-0.45, 0.6, -0.45), v(0.45, 1.9, 0.45), |p| {
        let q = Vec2::new(p.x + 0.42, p.z + 0.42);
        let r = q.length();
        let a = q.y.atan2(q.x);
        let sagging = 1.72 - r * 0.75 - (r * 4.0).sin() * 0.03 - ((a * 5.0).cos() * 0.5 + 0.5) * 0.06 * r;
        let sheet = (p.y - sagging).abs() * 0.75;
        let spoke = ((a * 6.4 + noise(p * 3.0, 4) * 0.6).fract() - 0.5).abs() * r * 0.16;
        let ring = (((r + (a * 6.4 * PI).sin().abs() * 0.03) * 13.0).fract() - 0.5).abs() / 13.0;
        let thread = spoke.min(ring) * 0.9;
        Vec2::new(sheet, thread).length().max(r - 0.72) - 0.0052
    });
    Model::prop("web").with(
        web,
        Paint::new(Matter::Cloth, [0.30, 0.29, 0.27], [0.22, 0.21, 0.20], 1.0),
        0.009,
        2600,
    )
}
