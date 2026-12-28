//! What comes when it is called: broken floor, ice, briars, chains, pyres and
//! crows. About a metre tall, standing on the origin.

use crate::{
    Model,
    fiends::bone,
    form::{Form, all as join, ball, block, chain, drum, egg, limb, noise, plate, poly, rough, v},
    heroes::{claw, links},
    paint::{BONE, GORE, IRON, Paint, SLIME, SOOT, STONE, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

const RIME: Paint = Paint::new(Matter::Flesh, [0.26, 0.36, 0.40], [0.13, 0.20, 0.24], 0.22)
    .deep([0.02, 0.035, 0.045])
    .edge([0.62, 0.74, 0.78], 0.9)
    .stain([0.09, 0.09, 0.08], 0.3);
const CHAR: Paint = Paint::new(Matter::Wood, [0.055, 0.048, 0.045], [0.10, 0.09, 0.085], 0.95)
    .deep([0.30, 0.05, 0.01])
    .edge([0.20, 0.18, 0.17], 0.5);
const CANE: Paint = Paint::new(Matter::Wood, [0.115, 0.105, 0.055], [0.16, 0.07, 0.05], 0.7)
    .edge([0.34, 0.27, 0.15], 0.7)
    .deep([0.02, 0.02, 0.012])
    .stain(SLIME, 0.4);
const PLUME: Paint = Paint::new(Matter::Cloth, [0.055, 0.055, 0.066], [0.030, 0.029, 0.038], 0.5)
    .edge([0.17, 0.17, 0.21], 0.8)
    .deep([0.006, 0.006, 0.007]);

pub fn all() -> Vec<Model> {
    vec![
        teeth("teeth_a", 3),
        teeth("teeth_b", 17),
        rime("rime_a", 5, false),
        rime("rime_b", 29, true),
        briar("briar_a", 7),
        briar("briar_b", 23),
        stake(),
        fetters(),
        crow("crow_up", 0.75),
        crow("crow_down", -0.45),
        heart(),
        coals(),
    ]
}

/// Nobody's, any more. Still going.
fn heart() -> Model {
    let muscle = join(
        [
            egg(v(0.02, 0.0, 0.0), v(0.115, 0.15, 0.10)).rz(0.45),
            egg(v(-0.055, 0.075, 0.01), v(0.075, 0.075, 0.07)),
            egg(v(0.065, 0.085, 0.0), v(0.07, 0.07, 0.065)),
            chain(
                &[
                    (v(0.02, 0.10, 0.0), 0.036),
                    (v(0.03, 0.22, 0.0), 0.034),
                    (v(-0.05, 0.27, -0.01), 0.030),
                    (v(-0.11, 0.22, -0.02), 0.028),
                ],
                0.02,
            ),
            limb(v(-0.05, 0.12, 0.0), v(-0.075, 0.22, 0.02), 0.026, 0.024),
            limb(v(0.09, 0.12, 0.0), v(0.135, 0.20, 0.0), 0.022, 0.020),
            chain(
                &[(v(0.05, 0.09, 0.09), 0.008), (v(0.02, 0.0, 0.105), 0.007), (v(0.05, -0.10, 0.075), 0.004)],
                0.01,
            ),
        ],
        0.022,
    )
    .worn(0.008, |p| rough(p * 26.0, 8) * 0.007);
    Model::prop("heart").with(muscle, GORE, 0.009, 1500)
}

/// What is left of somebody's fire, and worth picking up.
fn coals() -> Model {
    let lumps = |from: usize, big: f32| {
        join(
            (from..from + 9).map(|i| {
                let a = i as f32 * 2.399;
                let r = ((i - from) as f32 / 9.0).sqrt() * 0.17;
                let size = big * (0.7 + roll(i, 0, 8) * 0.6);
                block(Vec3::ZERO, v(size, size * 0.7, size * 0.8), 0.012)
                    .rx(roll(i, 1, 8) * 3.0)
                    .ry(a)
                    .moved(v(a.cos() * r, 0.02 + (0.17 - r) * 0.5, a.sin() * r))
            }),
            0.0,
        )
        .lumpy(0.03, 0.008, 4)
    };
    Model::prop("coals").with(lumps(0, 0.050), CHAR, 0.010, 700).with(
        lumps(20, 0.043),
        ember([0.9, 0.17, 0.02]),
        0.011,
        500,
    )
}

fn roll(i: usize, k: u32, seed: u32) -> f32 {
    noise(v(i as f32 * 5.93 + 0.41, k as f32 * 4.71 + 0.83, seed as f32 * 2.7), seed) * 0.5 + 0.5
}

/// Splinters leaning out from the middle: where each stands, which way, how tall.
fn splay(count: usize, seed: u32) -> impl Iterator<Item = (Vec3, Vec3, f32)> {
    (0..count).map(move |i| {
        let a = i as f32 / (count - 1) as f32 * TAU + roll(i, 0, seed) * 1.1;
        let first = i == 0;
        let out = v(a.cos(), 0.0, a.sin());
        let lean = if first { 0.12 } else { 0.35 + roll(i, 1, seed) * 0.55 };
        let tall = if first { 1.05 } else { 0.40 + roll(i, 2, seed) * 0.45 };
        (
            out * if first { 0.04 } else { 0.24 + roll(i, 3, seed) * 0.2 },
            (out * lean + Vec3::Y).normalize(),
            tall,
        )
    })
}

/// Flagstones, stood on end by something underneath.
fn teeth(name: &str, seed: u32) -> Model {
    let slabs = splay(7, seed).enumerate().map(|(i, (foot, up, tall))| {
        let wide = 0.10 + roll(i, 4, seed) * 0.09;
        let point = (roll(i, 5, seed) - 0.5) * wide;
        let outline = poly(vec![
            Vec2::new(-wide, -0.25),
            Vec2::new(wide * 0.9, -0.25),
            Vec2::new(wide, tall * 0.55),
            Vec2::new(point + wide * 0.35, tall * 0.92),
            Vec2::new(point, tall),
            Vec2::new(-wide * 0.8, tall * 0.7),
        ]);
        plate(Vec2::new(-wide, -0.25), Vec2::new(wide, tall), 0.0, 0.05, 0.012, outline)
            .lumpy(0.09, 0.022, seed)
            .ry(roll(i, 6, seed) * TAU)
            .turned(glam::Quat::from_rotation_arc(Vec3::Y, up))
            .moved(foot)
    });
    let dirt = egg(v(0.0, -0.06, 0.0), v(0.52, 0.17, 0.50)).lumpy(0.10, 0.05, seed);
    Model::prop(name).with(join(slabs, 0.0), STONE, 0.022, 900).with(
        dirt,
        Paint { matter: Matter::Earth, ..STONE },
        0.03,
        260,
    )
}

/// Ice that came up in a hurry, and sometimes brought somebody.
fn rime(name: &str, seed: u32, hand: bool) -> Model {
    let spikes = splay(9, seed).enumerate().map(|(i, (foot, up, tall))| {
        let thick = 0.055 + roll(i, 4, seed) * 0.055;
        let turn = roll(i, 5, seed) * TAU;
        // Five uneven sides and a point.
        Form::new(v(-0.2, -0.2, -0.2), v(0.2, tall, 0.2), move |p| {
            let r = thick * (1.0 - (p.y / tall).clamp(0.0, 1.0)).powf(0.75);
            (0..5)
                .map(|k| {
                    let a = turn + k as f32 * TAU / 5.0;
                    p.x * a.cos() + p.z * a.sin() - r * (0.8 + 0.25 * (k % 2) as f32)
                })
                .fold(p.y - tall, f32::max)
        })
        .turned(glam::Quat::from_rotation_arc(Vec3::Y, up))
        .moved(foot)
    });
    let m = Model::prop(name).with(
        join(spikes, 0.0).worn(0.008, |p| rough(p * 17.0, 4) * 0.007),
        RIME,
        0.017,
        1000,
    );
    if !hand {
        return m;
    }
    let (fingers, _) = claw(1.25, 0.10);
    let arm = bone(v(0.10, -0.1, 0.12), v(0.20, 0.46, 0.20), 0.022)
        .and(&bone(v(0.14, -0.1, 0.10), v(0.23, 0.46, 0.17), 0.016), 0.0)
        .and(&fingers.moved(v(-0.78, -1.545, 0.0)).rz(1.45).moved(v(0.21, 0.48, 0.185)), 0.0);
    m.with(arm, Paint { stain: [0.30, 0.38, 0.40], stained: 0.7, ..BONE }, 0.010, 700)
}

/// Canes as thick as a wrist, with thorns to match.
fn briar(name: &str, seed: u32) -> Model {
    let mut canes = Vec::new();
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + roll(i, 0, seed);
        let out = v(a.cos(), 0.0, a.sin());
        let side = v(-out.z, 0.0, out.x) * (roll(i, 1, seed) - 0.5);
        let tall = 0.55 + roll(i, 2, seed) * 0.55;
        let points = [
            (out * 0.05 - Vec3::Y * 0.1, 0.040),
            (out * 0.10 + side * 0.3 + Vec3::Y * tall * 0.55, 0.032),
            (out * 0.30 + side * 0.7 + Vec3::Y * tall, 0.024),
            (out * 0.55 + side + Vec3::Y * tall * 0.80, 0.014),
            (out * 0.68 + side * 1.1 + Vec3::Y * tall * 0.45, 0.004),
        ];
        canes.push(chain(&points, 0.03));
        for k in 0..9 {
            let t = 0.4 + k as f32 * 0.37;
            let at = (t as usize).min(3);
            let p = points[at].0.lerp(points[at + 1].0, t.fract());
            let b = i as f32 * 2.1 + k as f32 * 2.4;
            let d = v(b.cos(), 0.35, b.sin()).normalize();
            canes.push(limb(p, p + d * 0.095, 0.015, 0.0015));
        }
    }
    Model::prop(name).with(join(canes, 0.008).lumpy(0.05, 0.004, seed), CANE, 0.012, 1500)
}

/// They built nine of these for her. She kept count.
fn stake() -> Model {
    let post = drum(v(0.0, 0.85, 0.0), 0.95, 0.085, 0.060, 0.02)
        .cut(&block(v(0.03, 1.86, 0.0), v(0.12, 0.10, 0.12), 0.01).rz(0.5), 0.004)
        .worn(0.02, |p| (rough(p * v(26.0, 4.0, 26.0), 5) * 0.018).max(-0.018));
    let wood = (0..22).map(|i| {
        let a = i as f32 * 2.4;
        let out = v(a.cos(), 0.0, a.sin());
        let foot = out * (0.42 + roll(i, 0, 3) * 0.18);
        let head = out * 0.06 + v(roll(i, 1, 3) - 0.5, 0.0, roll(i, 2, 3) - 0.5) * 0.2;
        let r = 0.022 + roll(i, 3, 3) * 0.022;
        limb(foot + Vec3::Y * 0.02, head + Vec3::Y * (0.34 + roll(i, 4, 3) * 0.4), r, r * 0.8)
    });
    let ring: Vec<Vec3> = (0..=10)
        .map(|i| {
            let a = i as f32 * TAU / 10.0;
            v(a.cos() * 0.115, 1.22 + (a * 2.0).sin() * 0.05, a.sin() * 0.115)
        })
        .collect();
    let loose = links(&[v(0.11, 1.22, 0.02), v(0.17, 1.0, 0.05), v(0.16, 0.74, 0.06)], 0.034);
    let coals = join(
        (0..26).map(|i| {
            let a = i as f32 * 2.399;
            let r = (i as f32 / 26.0).sqrt() * 0.44;
            ball(v(a.cos() * r, 0.03 + (0.44 - r) * 0.35, a.sin() * r), 0.035 + roll(i, 5, 3) * 0.03)
        }),
        0.0,
    )
    .lumpy(0.05, 0.014, 6);
    Model::prop("stake")
        .with(post, CHAR, 0.018, 900)
        .with(join(wood, 0.0).lumpy(0.06, 0.006, 8), CHAR, 0.016, 1500)
        .with(links(&ring, 0.034).and(&loose, 0.0), Paint { stain: SOOT, stained: 0.6, ..IRON }, 0.0085, 1100)
        .with(coals, ember([1.0, 0.24, 0.03]), 0.02, 420)
}

/// A chain hauled taut out of the ground, with what is on the end of it.
fn fetters() -> Model {
    let run = links(&[v(0.0, -0.15, 0.0), v(0.0, 1.62, 0.0)], 0.075);
    let hook = chain(
        &[
            (v(0.0, 1.62, 0.0), 0.026),
            (v(0.0, 1.76, 0.0), 0.030),
            (v(0.085, 1.88, 0.0), 0.030),
            (v(0.20, 1.86, 0.0), 0.026),
            (v(0.25, 1.75, 0.0), 0.018),
            (v(0.215, 1.66, 0.0), 0.002),
        ],
        0.02,
    )
    .and(&limb(v(0.235, 1.79, 0.0), v(0.17, 1.755, 0.0), 0.016, 0.002), 0.01);
    let hole = join(
        (0..8).map(|i| {
            let a = i as f32 * TAU / 8.0 + roll(i, 0, 9) * 0.5;
            let d = 0.20 + roll(i, 1, 9) * 0.12;
            block(Vec3::ZERO, v(0.09, 0.035, 0.07), 0.01).rz(0.5 + roll(i, 2, 9) * 0.5).ry(-a).moved(v(
                a.cos() * d,
                0.03,
                a.sin() * d,
            ))
        }),
        0.0,
    )
    .lumpy(0.06, 0.012, 3);
    Model::prop("fetters")
        .with(run, IRON, 0.014, 1500)
        .with(hook, Paint { stain: crate::paint::BLOOD, stained: 0.5, ..IRON }, 0.010, 420)
        .with(hole, STONE, 0.02, 360)
}

/// A crow with its wings somewhere in the beat. Faces +Z, flying at the origin.
fn crow(name: &str, lift: f32) -> Model {
    let body = join(
        [
            egg(v(0.0, 0.0, 0.0), v(0.062, 0.058, 0.155)),
            limb(v(0.0, 0.015, 0.10), v(0.0, 0.045, 0.185), 0.045, 0.036),
            limb(v(0.0, 0.045, 0.20), v(0.0, 0.022, 0.285), 0.020, 0.004),
            egg(v(0.0, 0.004, -0.23), v(0.055, 0.010, 0.12)),
        ],
        0.03,
    );
    // Fingers at the tip, like something reaching.
    let mut feathers = Vec::new();
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let root = v(0.05 + t * 0.27, 0.01, 0.055 - t * t * 0.02);
        let spread = 0.10 + t * 1.25;
        let long = 0.17 + t * 0.13 - roll(i, 1, 4) * 0.03;
        let tip = root + v(spread.sin(), 0.0, -spread.cos()) * long;
        let flat = 0.35;
        feathers.push(
            limb(root / v(1.0, flat, 1.0), tip / v(1.0, flat, 1.0), 0.026, 0.011)
                .stretched(v(1.0, flat, 1.0)),
        );
    }
    let bend = lift;
    let wing = join(feathers, 0.006)
        .and(&limb(v(0.03, 0.015, 0.05), v(0.33, 0.015, 0.05), 0.024, 0.014), 0.012)
        .rz(bend)
        .both();
    Model::prop(name).with(body.and(&wing, 0.015), PLUME, 0.0095, 620)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_called_stands_about_a_metre_tall() {
        for m in all() {
            let shape = m.cast();
            let top = shape.positions.iter().map(|p| p[1]).fold(0.0f32, f32::max);
            assert!(top > 0.05 && top < 2.1, "{} is {top} m tall", m.name);
        }
    }
}
