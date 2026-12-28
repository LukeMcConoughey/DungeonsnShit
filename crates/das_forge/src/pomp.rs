//! The pieces that a room is remembered by: one great thing for the middle of
//! each, doors, a Lord's standard, and the mouth of hell.
//!
//! References: iron maidens, tomb effigies, armillary spheres, tympanums,
//! bell cauldrons, taiko, Mayan altars and the teeth of lampreys.

use crate::{
    Model,
    fiends::bone,
    form::{Form, all as join, ball, block, chain, drum, egg, hoop, limb, noise, rough, v},
    heroes::skull,
    paint::{BONE, GORE, IRON, LEATHER, LINEN, Paint, STEEL, STONE, TIMBER, cloth, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const GILT: Paint = Paint::new(Matter::Iron, [0.92, 0.62, 0.17], [0.72, 0.42, 0.09], 0.28)
    .edge([1.0, 0.86, 0.46], 0.9)
    .deep([0.24, 0.10, 0.03]);
const BASALT: Paint = Paint::new(Matter::Stone, [0.165, 0.150, 0.175], [0.110, 0.100, 0.125], 0.55)
    .edge([0.40, 0.37, 0.42], 0.8)
    .deep([0.020, 0.014, 0.022]);
const MARBLE: Paint = Paint::new(Matter::Stone, [0.50, 0.505, 0.475], [0.36, 0.375, 0.355], 0.55)
    .edge([0.74, 0.74, 0.68], 0.7)
    .deep([0.05, 0.06, 0.05])
    .stain([0.10, 0.17, 0.075], 0.45);
const OAK: Paint = Paint { base: [0.33, 0.20, 0.115], alt: [0.22, 0.13, 0.08], ..TIMBER };

pub fn all() -> Vec<Model> {
    vec![
        door(),
        idol(),
        den(),
        cauldron(),
        gauntlet(),
        orrery(),
        effigy(),
        maiden(),
        war_drum(),
        standard(),
        maw(),
        claws(),
    ]
}

fn ringed(n: usize, f: Form, turn: f32) -> Form {
    join((0..n).map(|i| f.ry(i as f32 * TAU / n as f32 + turn)), 0.0)
}

/// Across a passage two metres wide, hung in stone, with a face on it.
fn door() -> Model {
    let frame = join(
        [
            block(v(0.90, 1.05, 0.0), v(0.13, 1.05, 0.30), 0.04).both(),
            block(v(0.0, 2.08, 0.0), v(1.03, 0.17, 0.33), 0.05),
            block(v(0.0, 2.26, 0.0), v(0.34, 0.14, 0.36), 0.05),
        ],
        0.03,
    )
    .lumpy(0.10, 0.02, 5);
    let leaf = Form::new(v(-0.8, 0.0, -0.13), v(0.8, 1.94, 0.13), |p| {
        let plank = ((p.x / 0.265).fract().abs() - 0.5).abs();
        let gap = (1.0 - ((0.5 - plank) / 0.05).min(1.0)).max(0.0) * 0.03;
        let grain = (p.x * 60.0 + noise(p * 3.0, 3) * 6.0).sin() * 0.004;
        ((p.z.abs() - 0.085 + gap + grain).max(p.x.abs() - 0.79).max(p.y - 1.93).max(0.02 - p.y)) * 0.6
    });
    let bands = join(
        [0.36, 1.04, 1.66]
            .into_iter()
            .flat_map(|y| {
                let mut v_ = vec![block(v(0.0, y, 0.0), v(0.80, 0.065, 0.115), 0.015)];
                for i in 0..6 {
                    let x = -0.68 + i as f32 * 0.272;
                    v_.push(ball(v(x, y, 0.115), 0.042));
                    v_.push(ball(v(x, y, -0.115), 0.042));
                }
                v_
            })
            .collect::<Vec<_>>(),
        0.0,
    );
    let ring =
        |s: f32| hoop(Vec3::ZERO, 0.13, Vec2::splat(0.026)).rx(FRAC_PI_2).moved(v(0.0, 0.92, 0.17 * s));
    let faces = skull().sized(2.3).moved(v(0.0, 1.10, 0.06));
    let back = faces.ry(PI);
    Model::prop("keep_door")
        .with(frame, BASALT, 0.032, 1400)
        .with(leaf, OAK, 0.024, 1600)
        .with(bands.and(&ring(1.0), 0.0).and(&ring(-1.0), 0.0), IRON, 0.018, 1800)
        .with(faces.and(&back, 0.0), BONE, 0.018, 900)
}

/// What the gold is for: something sits on it.
fn idol() -> Model {
    let mound = egg(v(0.0, -0.05, 0.0), v(0.98, 0.62, 0.98))
        .within(&block(v(0.0, 0.5, 0.0), v(1.1, 0.5, 1.1), 0.0))
        .worn(0.06, |p| {
            let (near, _, id) = crate::form::cells(p * 9.0, 4);
            (id - 0.5) * 0.06 - near * 0.03
        });
    let head = skull().sized(4.6).rx(-0.14).moved(v(0.0, 0.40, 0.05));
    let horns = chain(
        &[
            (v(0.26, 1.10, 0.0), 0.12),
            (v(0.66, 1.24, -0.08), 0.10),
            (v(0.86, 1.62, 0.0), 0.065),
            (v(0.74, 1.98, 0.16), 0.015),
        ],
        0.06,
    )
    .both()
    .worn(0.03, |p| ((p.x.abs() * 22.0 + p.y * 14.0).sin() * 0.5 + 0.5) * 0.022);
    let eyes = ball(v(0.135, 0.93, 0.30), 0.062).both();
    let crown = join(
        [hoop(v(0.0, 1.28, -0.02), 0.31, Vec2::new(0.035, 0.05))].into_iter().chain((0..7).map(|i| {
            limb(v(0.31, 1.28, 0.0), v(0.37, 1.56, 0.0), 0.040, 0.008)
                .ry(i as f32 * TAU / 7.0)
                .moved(v(0.0, 0.0, -0.02))
        })),
        0.02,
    );
    let coins = join(
        (0..46).map(|i| {
            let a = i as f32 * 2.4;
            let r = ((i as f32 + 0.5) / 46.0).sqrt() * 1.0;
            let up = (1.0 - (r * 0.98).powi(2)).max(0.0).sqrt() * 0.56;
            drum(Vec3::ZERO, 0.015, 0.075, 0.075, 0.005)
                .rx((i as f32 * 1.7).sin() * 0.8)
                .rz((i as f32 * 2.9).sin() * 0.8)
                .moved(v(a.sin() * r, up, a.cos() * r))
        }),
        0.0,
    );
    Model::prop("great_idol")
        .with(mound, GILT, 0.032, 1500)
        .with(coins, GILT, 0.014, 1500)
        .with(head, GILT, 0.026, 2600)
        .with(horns, BASALT, 0.022, 1100)
        .with(crown, GILT, 0.016, 900)
        .with(eyes, ember([1.0, 0.20, 0.03]), 0.016, 240)
}

/// A tent of hides and ribs, round something that smoulders.
fn den() -> Model {
    let ribs_ = ringed(
        9,
        chain(
            &[
                (v(0.92, 0.0, 0.0), 0.060),
                (v(0.86, 0.65, 0.0), 0.052),
                (v(0.52, 1.22, 0.0), 0.040),
                (v(0.10, 1.52, 0.0), 0.018),
            ],
            0.04,
        ),
        0.2,
    )
    .lumpy(0.10, 0.012, 3);
    let hide = Form::new(v(-1.0, 0.0, -1.0), v(1.0, 1.6, 1.0), |p| {
        let q = Vec2::new(p.x, p.z);
        let a = q.y.atan2(q.x);
        let sag = (a * 4.5 + 0.9).cos().abs() * 0.05;
        // The same curve as the ribs.
        let r = 0.90 * (1.0 - (p.y / 1.62).powi(3)).max(0.0) - sag;
        let shell = ((q.length() - r).abs() - 0.016).max(0.03 - p.y);
        // Open on one side, and torn round the top.
        let gape = 0.62 - (a - FRAC_PI_2).abs();
        let torn = p.y - 1.30 - rough(p * 5.0, 8) * 0.12;
        shell.max(gape * 0.7).max(torn) * 0.5
    });
    let bed = egg(v(0.0, 0.03, -0.12), v(0.66, 0.14, 0.52)).lumpy(0.10, 0.035, 5);
    let pit = hoop(v(0.0, 0.05, 0.72), 0.20, Vec2::splat(0.055)).lumpy(0.09, 0.025, 6);
    let coals = egg(v(0.0, 0.04, 0.72), v(0.17, 0.06, 0.17)).lumpy(0.05, 0.02, 7);
    let trophies = join(
        [
            skull().sized(1.9).ry(0.4).moved(v(0.10, 1.40, 0.10)),
            skull().sized(1.4).ry(-0.9).moved(v(-0.72, 0.02, 0.62)),
            bone(v(0.50, 0.05, 0.80), v(0.82, 0.06, 0.55), 0.040),
            bone(v(-0.40, 0.06, 0.86), v(-0.16, 0.05, 0.98), 0.034),
        ],
        0.0,
    );
    Model::prop("great_den")
        .with(ribs_, BONE, 0.020, 2000)
        .with(hide, Paint { base: [0.34, 0.20, 0.13], alt: [0.22, 0.12, 0.085], ..LEATHER }, 0.022, 2600)
        .with(bed, cloth([0.33, 0.09, 0.075]), 0.026, 700)
        .with(pit, STONE, 0.018, 500)
        .with(coals, ember([1.0, 0.32, 0.05]), 0.016, 260)
        .with(trophies, BONE, 0.015, 1200)
}

/// Dinner, and whoever was late for it.
fn cauldron() -> Model {
    let bowl = egg(v(0.0, 0.72, 0.0), v(0.66, 0.60, 0.66))
        .cut(&egg(v(0.0, 0.80, 0.0), v(0.58, 0.56, 0.58)), 0.02)
        .within(&block(v(0.0, 0.5, 0.0), v(1.0, 0.56, 1.0), 0.0))
        .and(&hoop(v(0.0, 1.05, 0.0), 0.61, Vec2::new(0.055, 0.045)), 0.02)
        .lumpy(0.12, 0.010, 4);
    let legs = ringed(
        3,
        chain(&[(v(0.42, 0.40, 0.0), 0.075), (v(0.62, 0.18, 0.0), 0.06), (v(0.60, 0.0, 0.0), 0.085)], 0.04),
        0.4,
    );
    let stew = drum(v(0.0, 0.96, 0.0), 0.05, 0.57, 0.57, 0.02)
        .worn(0.05, |p| rough(p * 5.0, 6) * 0.03 + ((p.x * 11.0).sin() * (p.z * 9.0).cos()) * 0.012);
    let bits = join(
        [
            skull().sized(2.0).rx(-0.7).ry(0.5).moved(v(0.16, 0.88, 0.14)),
            bone(v(-0.34, 0.95, 0.10), v(-0.14, 1.42, 0.02), 0.045),
            bone(v(-0.05, 0.98, -0.34), v(0.20, 1.30, -0.44), 0.038),
        ],
        0.0,
    );
    let hand = join(
        [limb(v(-0.28, 0.90, 0.34), v(-0.32, 1.26, 0.40), 0.055, 0.042)].into_iter().chain((0..4).map(|i| {
            let a = i as f32 * 0.4 - 0.6;
            chain(
                &[
                    (v(-0.32, 1.26, 0.40), 0.030),
                    (v(-0.32 + a.sin() * 0.09, 1.38, 0.42), 0.020),
                    (v(-0.32 + a.sin() * 0.13, 1.42, 0.50), 0.012),
                ],
                0.02,
            )
        })),
        0.02,
    );
    let logs = join(
        (0..6).map(|i| limb(v(0.12, 0.08, 0.0), v(0.78, 0.07, 0.10), 0.070, 0.060).ry(i as f32 * TAU / 6.0)),
        0.0,
    )
    .lumpy(0.08, 0.015, 8);
    let fire = ringed(5, egg(v(0.26, 0.20, 0.0), v(0.075, 0.16, 0.06)), 0.3);
    Model::prop("great_cauldron")
        .with(bowl.and(&legs, 0.03), IRON, 0.026, 2200)
        .with(
            stew,
            Paint { base: [0.34, 0.33, 0.085], alt: [0.24, 0.20, 0.05], rough: 0.18, ..GORE },
            0.026,
            700,
        )
        .with(bits, BONE, 0.016, 1700)
        .with(hand, Paint::new(Matter::Flesh, [0.42, 0.37, 0.30], [0.32, 0.26, 0.24], 0.5), 0.013, 700)
        .with(logs, OAK, 0.020, 600)
        .with(fire, ember([1.0, 0.36, 0.05]), 0.018, 400)
}

/// Arms that go round. Those who are slow learn.
fn gauntlet() -> Model {
    let post = join(
        [
            limb(v(0.0, 0.0, 0.0), v(0.0, 2.15, 0.0), 0.150, 0.115),
            drum(v(0.0, 0.08, 0.0), 0.08, 0.48, 0.42, 0.03),
            drum(v(0.0, 2.10, 0.0), 0.07, 0.20, 0.16, 0.03),
        ],
        0.04,
    )
    .lumpy(0.10, 0.012, 4);
    let arm = |y: f32, a: f32, l: f32| limb(v(0.0, y, 0.0), v(l, y - 0.03, 0.0), 0.060, 0.045).ry(a);
    let arms = join(
        [arm(0.75, 0.3, 0.86), arm(0.75, 0.3 + PI, 0.86), arm(1.35, 1.7, 0.90), arm(1.35, 1.7 + PI, 0.90)],
        0.0,
    );
    let blade = |y: f32, a: f32| {
        Form::new(v(0.46, y - 0.34, -0.05), v(1.0, y + 0.34, 0.05), move |p| {
            let q = Vec2::new(p.x - 0.64, p.y - y);
            let moon = (q.length() - 0.32).max(0.27 - Vec2::new(q.x + 0.15, q.y).length());
            moon.max(p.z.abs() - 0.024) * 0.6
        })
        .ry(a)
    };
    let blades = join([blade(1.35, 1.7), blade(1.35, 1.7 + PI), blade(0.75, 0.3)], 0.0);
    let ball_ = |a: f32| {
        let c = v(0.86, 0.40, 0.0);
        let mut all = vec![ball(c, 0.135), limb(v(0.86, 0.72, 0.0), c, 0.018, 0.018)];
        for i in 0..9 {
            let t = i as f32 * 2.4;
            let y = 1.0 - (i as f32 + 0.5) / 4.5;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let d = v(t.cos() * r, y, t.sin() * r);
            all.push(limb(c + d * 0.10, c + d * 0.24, 0.032, 0.004));
        }
        join(all, 0.0).ry(a)
    };
    let bands = join([0.45, 1.05, 1.65].map(|y| hoop(v(0.0, y, 0.0), 0.145, Vec2::new(0.028, 0.045))), 0.0);
    Model::prop("great_gauntlet")
        .with(post.and(&arms, 0.02), OAK, 0.026, 1500)
        .with(blades, STEEL, 0.013, 1100)
        .with(ball_(0.3 + PI).and(&bands, 0.0), IRON, 0.016, 1600)
        .with(skull().sized(2.2).moved(v(0.0, 2.12, 0.02)), BONE, 0.018, 700)
}

/// The heavens, as worked out from underneath.
fn orrery() -> Model {
    let foot = join(
        [
            drum(v(0.0, 0.07, 0.0), 0.07, 0.52, 0.42, 0.03),
            limb(v(0.0, 0.1, 0.0), v(0.0, 0.62, 0.0), 0.11, 0.07),
            ball(v(0.0, 0.40, 0.0), 0.13),
        ],
        0.04,
    );
    let mid = v(0.0, 1.32, 0.0);
    let ring = |r: f32, x: f32, z: f32, thick: f32| {
        hoop(Vec3::ZERO, r, Vec2::new(thick, thick * 1.7)).rx(x).rz(z).moved(mid)
    };
    let rings = join(
        [ring(0.82, 0.25, 0.10, 0.030), ring(0.70, 1.25, 0.55, 0.026), ring(0.58, -0.85, 1.1, 0.024)],
        0.0,
    );
    let cradle =
        chain(&[(v(0.0, 0.62, 0.0), 0.05), (v(0.46, 0.72, 0.0), 0.040), (v(0.80, 1.18, 0.0), 0.030)], 0.03)
            .both();
    let head = skull().sized(3.3).moved(v(0.0, 1.00, -0.02));
    let world = |a: f32, r: f32, y: f32, s: f32| ball(mid + v(a.cos() * r, y, a.sin() * r), s);
    let worlds = join(
        [world(0.6, 0.82, 0.14, 0.085), world(2.9, 0.70, -0.30, 0.070), world(4.4, 0.60, 0.33, 0.055)],
        0.0,
    );
    let eyes = ball(v(0.096, 1.365, 0.215), 0.045).both();
    let books =
        join(
            (0..7).map(|i| {
                let a = i as f32 * 0.9;
                block(v(0.0, 0.06 + (i % 3) as f32 * 0.11, 0.0), v(0.17, 0.05, 0.12), 0.012)
                    .ry(a * 1.7)
                    .moved(v(a.cos() * 0.68, 0.0, a.sin() * 0.68))
            }),
            0.0,
        );
    Model::prop("great_orrery")
        .with(foot, BASALT, 0.024, 900)
        .with(rings.and(&cradle, 0.0), GILT, 0.014, 2800)
        .with(head, BONE, 0.022, 1500)
        .with(worlds.and(&eyes, 0.0), ember([0.45, 0.22, 1.0]), 0.015, 700)
        .with(books, Paint { base: [0.32, 0.075, 0.085], alt: [0.10, 0.17, 0.17], ..LEATHER }, 0.018, 700)
}

/// Somebody who will not stop grieving, in stone.
fn effigy() -> Model {
    let tomb = join(
        [
            block(v(0.0, 0.10, 0.0), v(0.86, 0.10, 0.62), 0.03),
            block(v(0.0, 0.38, 0.0), v(0.72, 0.22, 0.48), 0.03),
            block(v(0.0, 0.64, 0.0), v(0.84, 0.065, 0.58), 0.03),
        ],
        0.02,
    )
    .worn(0.05, |p| {
        // Blind arches along the sides.
        let bay = ((p.x / 0.30 + 0.5).fract() - 0.5).abs() * 0.30;
        let arch = bay.max((p.y - 0.42).max(0.0) * 0.8);
        let side = p.y > 0.20 && p.y < 0.54;
        if side && arch < 0.10 { 0.035 } else { rough(p * 6.0, 4) * 0.008 }
    });
    let robe = Form::new(v(-0.5, 0.66, -0.45), v(0.5, 2.0, 0.45), |p| {
        let y = (p.y - 0.70) / 1.05;
        let wide = 0.36 - y.clamp(0.0, 1.0) * 0.20;
        let lean = v(0.0, 0.0, y * y * 0.16);
        let q = p - lean;
        let a = q.z.atan2(q.x);
        let fold = (a * 9.0 + p.y * 2.0).sin() * 0.018 * (1.2 - y);
        let body = Vec2::new(q.x, q.z * 1.12).length() - wide + fold;
        let hood = (q - v(0.0, 1.78, 0.06)).length() - 0.165;
        let k = 0.10;
        let h = (0.5 + 0.5 * (hood - body.max(p.y - 1.72)) / k).clamp(0.0, 1.0);
        let whole = hood + (body.max(p.y - 1.72) - hood) * h - k * h * (1.0 - h);
        let face = (q - v(0.0, 1.75, 0.22)).length() - 0.115;
        whole.max(-face).max(0.70 - p.y) * 0.6
    });
    let wing = join(
        (0..9).map(|i| {
            let t = i as f32 / 8.0;
            let from = v(0.10 + t * 0.34, 1.55 + t * 0.52 - t * t * 0.10, -0.12 - t * 0.10);
            let to = from + v(0.10 + t * 0.24, -0.95 + t * 0.22, -0.06);
            limb(from, to, 0.060, 0.022).stretched(v(1.0, 1.0, 0.8))
        }),
        0.035,
    )
    .and(
        &chain(
            &[(v(0.05, 1.45, -0.10), 0.07), (v(0.26, 1.90, -0.18), 0.06), (v(0.50, 2.02, -0.24), 0.035)],
            0.04,
        ),
        0.03,
    )
    .both();
    let candles = join(
        [
            v(0.70, 0.70, 0.42),
            v(-0.70, 0.70, 0.42),
            v(0.58, 0.70, 0.50),
            v(-0.50, 0.70, 0.48),
            v(0.0, 0.70, 0.50),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, p)| limb(p, p + v(0.0, 0.10 + (i % 3) as f32 * 0.05, 0.0), 0.036, 0.030)),
        0.0,
    );
    let flames = join(
        [
            v(0.70, 0.86, 0.42),
            v(-0.70, 0.91, 0.42),
            v(0.58, 0.96, 0.50),
            v(-0.50, 0.86, 0.48),
            v(0.0, 0.91, 0.50),
        ]
        .map(|p| egg(p, v(0.022, 0.050, 0.022))),
        0.0,
    );
    Model::prop("great_effigy")
        .with(tomb, MARBLE, 0.026, 1700)
        .with(robe, MARBLE, 0.022, 1900)
        .with(wing, MARBLE, 0.020, 2000)
        .with(candles, Paint { base: [0.72, 0.64, 0.46], ..BONE }, 0.013, 500)
        .with(flames, ember([0.35, 1.0, 0.48]), 0.009, 350)
}

/// She is open, which is the worst part.
fn maiden() -> Model {
    let shape = |p: Vec3, swell: f32| {
        let y = p.y;
        let wide = if y < 1.35 {
            0.33 - (y - 0.55).abs() * 0.05
        } else {
            0.33 - ((y - 1.35) / 0.35).clamp(0.0, 1.0) * 0.17
        } + swell;
        let body = Vec2::new(p.x, p.z).length() - wide;
        let head = (p - v(0.0, 1.88, 0.0)).length() - 0.205 - swell;
        body.max(y - 1.72).max(0.06 - y).min(head)
    };
    let back = Form::new(v(-0.5, 0.0, -0.5), v(0.5, 2.2, 0.5), move |p| {
        (shape(p, 0.0).max(-shape(p, -0.055)).max(p.z - 0.02) + rough(p * 6.0, 4) * 0.012) * 0.6
    });
    let half = Form::new(v(-0.5, 0.0, 0.0), v(0.5, 2.2, 0.5), move |p| {
        (shape(p, 0.01).max(-shape(p, -0.045)).max(0.02 - p.z) + rough(p * 6.0, 5) * 0.012) * 0.6
    });
    // The lid has come away on its hinge.
    let hinge = v(-0.34, 0.0, 0.0);
    let lid = half.moved(-hinge).ry(-1.95).moved(hinge);
    let spikes = |front: bool| {
        join(
            (0..18).map(|i| {
                let y = 0.35 + (i / 3) as f32 * 0.24;
                let a = [-0.7f32, 0.0, 0.7][(i % 3) as usize] + if front { FRAC_PI_2 } else { -FRAC_PI_2 };
                let d = v(a.cos(), 0.0, a.sin());
                limb(v(0.0, y, 0.0) + d * 0.29, v(0.0, y, 0.0) + d * 0.10, 0.026, 0.003)
            }),
            0.0,
        )
    };
    let front = spikes(true).moved(-hinge).ry(-1.95).moved(hinge);
    let base = drum(v(0.0, 0.05, 0.0), 0.05, 0.62, 0.56, 0.02).lumpy(0.1, 0.012, 7);
    let pool = egg(v(0.12, 0.10, 0.34), v(0.40, 0.022, 0.30)).lumpy(0.12, 0.02, 8);
    let chains =
        join(
            (0..14).map(|i| {
                let t = i as f32 / 13.0;
                hoop(Vec3::ZERO, 0.042, Vec2::splat(0.013))
                    .rx(if i % 2 == 0 { 0.0 } else { FRAC_PI_2 })
                    .moved(v(0.42 + t * 0.32, 1.30 - t * 1.18 + (t * PI).sin() * -0.1, 0.12))
            }),
            0.0,
        );
    let face = skull().sized(1.9).moved(v(0.0, 1.70, -0.10));
    Model::prop("great_maiden")
        .with(back.and(&lid, 0.0), IRON, 0.020, 3600)
        .with(spikes(false).and(&front, 0.0), STEEL, 0.010, 1300)
        .with(base, BASALT, 0.026, 500)
        .with(
            pool,
            Paint { base: [0.42, 0.018, 0.014], alt: [0.28, 0.010, 0.010], rough: 0.10, ..GORE },
            0.024,
            300,
        )
        .with(chains, IRON, 0.009, 800)
        .with(face, BONE, 0.016, 700)
}

/// It is beaten when they come. Everyone below feels it in their teeth.
fn war_drum() -> Model {
    let mid = v(0.0, 1.12, 0.0);
    let shell = Form::new(v(-0.85, 0.3, -0.62), v(0.85, 1.95, 0.62), move |p| {
        let q = p - mid;
        let r = Vec2::new(q.x, q.y).length();
        let belly = 0.70 + (1.0 - (q.z / 0.52).powi(2)).max(0.0) * 0.10;
        let stave = ((q.y.atan2(q.x) / TAU * 22.0).fract() - 0.5).abs();
        ((r - belly).max(q.z.abs() - 0.49) + (1.0 - (stave / 0.06).min(1.0)) * 0.014) * 0.6
    });
    let skin =
        |s: f32| drum(Vec3::ZERO, 0.045, 0.70, 0.70, 0.01).rx(FRAC_PI_2).moved(mid + v(0.0, 0.0, 0.50 * s));
    let hoops = |s: f32| {
        hoop(Vec3::ZERO, 0.745, Vec2::new(0.040, 0.045)).rx(FRAC_PI_2).moved(mid + v(0.0, 0.0, 0.48 * s))
    };
    let studs = join(
        (0..18).flat_map(|i| {
            let a = i as f32 * TAU / 18.0;
            [1.0, -1.0].map(|s| ball(mid + v(a.cos() * 0.735, a.sin() * 0.735, 0.51 * s), 0.036))
        }),
        0.0,
    );
    let sign = |s: f32| {
        // An open hand, in something red.
        join(
            [egg(v(0.0, -0.10, 0.0), v(0.17, 0.19, 0.02))].into_iter().chain((0..5).map(|i| {
                let a = (i as f32 - 2.0) * 0.36;
                limb(v(a.sin() * 0.12, 0.0, 0.0), v(a.sin() * 0.44, a.cos() * 0.40 - 0.02, 0.0), 0.050, 0.034)
            })),
            0.03,
        )
        .stretched(v(1.0, 1.0, 0.6))
        .moved(mid + v(0.0, 0.0, 0.545 * s))
    };
    let trestle = join(
        [
            limb(v(-0.78, 0.0, 0.52), v(0.50, 0.72, 0.52), 0.075, 0.055),
            limb(v(0.78, 0.0, 0.52), v(-0.50, 0.72, 0.52), 0.075, 0.055),
        ],
        0.02,
    )
    .and(
        &join(
            [
                limb(v(-0.78, 0.0, -0.52), v(0.50, 0.72, -0.52), 0.075, 0.055),
                limb(v(0.78, 0.0, -0.52), v(-0.50, 0.72, -0.52), 0.075, 0.055),
            ],
            0.02,
        ),
        0.0,
    );
    let horns = chain(
        &[
            (v(0.52, 1.72, 0.0), 0.10),
            (v(0.86, 1.98, 0.0), 0.075),
            (v(0.88, 2.38, 0.0), 0.045),
            (v(0.66, 2.62, 0.0), 0.010),
        ],
        0.05,
    )
    .both();
    Model::prop("great_drum")
        .with(shell, Paint { base: [0.42, 0.075, 0.055], alt: [0.28, 0.05, 0.04], ..OAK }, 0.026, 1700)
        .with(
            skin(1.0).and(&skin(-1.0), 0.0),
            Paint { base: [0.60, 0.50, 0.36], alt: [0.48, 0.38, 0.26], ..LINEN },
            0.024,
            700,
        )
        .with(hoops(1.0).and(&hoops(-1.0), 0.0).and(&studs, 0.0), IRON, 0.018, 1700)
        .with(
            sign(1.0).and(&sign(-1.0), 0.0),
            Paint { base: [0.40, 0.018, 0.014], alt: [0.28, 0.01, 0.01], ..GORE },
            0.014,
            900,
        )
        .with(trestle, OAK, 0.024, 700)
        .with(horns, BONE, 0.018, 900)
}

/// A Lord's own: white cloth and a gilded sun, as if it were daytime.
fn standard() -> Model {
    let pole = limb(v(0.0, 0.0, 0.0), v(0.0, 3.6, 0.0), 0.050, 0.040)
        .and(&limb(v(-0.62, 3.10, 0.0), v(0.62, 3.10, 0.0), 0.032, 0.032), 0.02)
        .and(&drum(v(0.0, 0.05, 0.0), 0.05, 0.28, 0.20, 0.02), 0.03);
    let flag = Form::new(v(-0.60, 1.05, -0.12), v(0.60, 3.12, 0.28), |p| {
        let fold = (p.x * 7.0 + p.y * 1.1).sin() * 0.045 * (3.12 - p.y);
        let tail = 1.15 + (0.34 - (p.x.abs() - 0.28).abs()) * -0.9 + 0.30;
        ((p.z - 0.075 - fold).abs() - 0.024).max(p.x.abs() - 0.56).max(tail - p.y) * 0.6
    });
    let sun = join(
        [hoop(Vec3::ZERO, 0.19, Vec2::new(0.030, 0.024)).rx(FRAC_PI_2), ball(Vec3::ZERO, 0.095)]
            .into_iter()
            .chain((0..12).map(|i| {
                let a = i as f32 * TAU / 12.0;
                let l = if i % 2 == 0 { 0.40 } else { 0.30 };
                limb(v(a.cos() * 0.20, a.sin() * 0.20, 0.0), v(a.cos() * l, a.sin() * l, 0.0), 0.030, 0.006)
            })),
        0.01,
    )
    .moved(v(0.0, 3.72, 0.0));
    let glow = ball(v(0.0, 3.72, 0.0), 0.115);
    Model::prop("lord_standard")
        .with(pole, GILT, 0.020, 700)
        .with(flag, cloth([0.62, 0.62, 0.60]), 0.026, 1300)
        .with(sun, GILT, 0.013, 1300)
        .with(glow, ember([0.75, 0.90, 1.0]), 0.02, 200)
}

/// A mouth in the ground, a metre from its middle to its gums.
fn maw() -> Model {
    let lip = Form::new(v(-1.35, -0.4, -1.35), v(1.35, 0.42, 1.35), |p| {
        let q = Vec2::new(p.x, p.z);
        let a = q.y.atan2(q.x);
        let edge = 1.02 + (a * 5.0).sin() * 0.05 + (a * 9.0 + 1.0).sin() * 0.04;
        let r = q.length() - edge;
        let ridge = Vec2::new(r - 0.10, p.y - 0.02).length() - 0.17;
        (ridge + rough(p * 4.0, 5) * 0.07) * 0.55
    });
    let gums = Form::new(v(-1.1, -0.5, -1.1), v(1.1, 0.12, 1.1), |p| {
        let q = Vec2::new(p.x, p.z);
        let a = q.y.atan2(q.x);
        let edge = 1.0 + (a * 5.0).sin() * 0.05 + (a * 9.0 + 1.0).sin() * 0.04;
        let r = q.length() - edge;
        ((r.abs() - 0.09).max(p.y - 0.06).max(-0.45 - p.y) + noise(p * 9.0, 3) * 0.015) * 0.6
    });
    let teeth = join(
        (0..19).map(|i| {
            let h = noise(v(i as f32 * 3.1, 0.7, 1.3), 5) * 0.5 + 0.5;
            let a = i as f32 * TAU / 19.0;
            let tall = 0.42 + h * 0.42;
            chain(
                &[
                    (v(1.02, -0.06, 0.0), 0.105),
                    (v(0.98, tall * 0.55, 0.0), 0.075),
                    (v(0.76 - h * 0.1, tall, 0.0), 0.008),
                ],
                0.04,
            )
            .ry(a)
        }),
        0.0,
    )
    .worn(0.02, |p| ((p.y * 26.0).sin() * 0.5 + 0.5) * 0.012);
    let throat = Form::new(v(-1.0, -0.42, -1.0), v(1.0, 0.0, 1.0), |p| {
        let q = Vec2::new(p.x, p.z);
        let r = q.length();
        let arm = (q.y.atan2(q.x) * 4.0 + r * 7.0).sin();
        let top = -0.36 + r * r * 0.26 + arm * 0.035;
        (p.y - top).max(r - 0.99).max(-0.42 - p.y) * 0.55
    });
    Model::prop("maw")
        .with(lip, BASALT, 0.038, 2200)
        .with(gums, Paint { base: [0.46, 0.05, 0.035], ..GORE }, 0.030, 1200)
        .with(teeth, Paint { base: [0.62, 0.52, 0.38], ..BONE }, 0.022, 2200)
        .with(throat, ember([1.0, 0.24, 0.03]), 0.040, 900)
}

/// What comes out of it.
fn claws() -> Model {
    let arm = chain(
        &[
            (v(0.0, -0.3, 0.0), 0.10),
            (v(0.05, 0.40, 0.0), 0.075),
            (v(-0.05, 0.95, 0.05), 0.055),
            (v(0.0, 1.10, 0.10), 0.075),
        ],
        0.05,
    )
    .worn(0.03, |p| ((p.y * 18.0 + noise(p * 5.0, 2) * 3.0).sin() * 0.5 + 0.5) * 0.02);
    let fingers = join(
        (0..5).map(|i| {
            let a = (i as f32 - 2.0) * 0.42;
            let d = v(a.sin(), 0.0, a.cos());
            chain(
                &[
                    (v(0.0, 1.10, 0.10) + d * 0.05, 0.038),
                    (v(0.0, 1.30, 0.10) + d * 0.18, 0.030),
                    (v(0.0, 1.32, 0.10) + d * 0.34, 0.022),
                    (v(0.0, 1.14, 0.10) + d * 0.44, 0.004),
                ],
                0.02,
            )
        }),
        0.02,
    );
    let char_ = Paint::new(Matter::Flesh, [0.16, 0.06, 0.045], [0.10, 0.035, 0.03], 0.5)
        .edge([0.72, 0.20, 0.05], 0.55)
        .deep([0.45, 0.07, 0.01]);
    Model::prop("hell_arm").with(arm.and(&fingers, 0.03), char_, 0.020, 1300)
}
