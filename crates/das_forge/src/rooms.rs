//! Walls and floors, in metres. Walls face +z with their middle at the origin
//! and stand on the floor; slabs lie with their top at zero.
//!
//! References: bone churches, plague crypts, gothic blind arcades, and the
//! cheap coursed rubble that castles are mostly made of.

use crate::{
    Model,
    fiends::{backbone, bone, pelvis, ribs},
    form::{Form, all as join, ball, block, cells, chain, drum, egg, hoop, limb, noise, rough, v},
    heroes::{Drape, claw, hood, links, sag, skull},
    paint::{BLOOD, BONE, IRON, Paint, SLIME, TIMBER, cloth},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// How tall walls are.
pub const HIGH: f32 = 2.9;
const STEP: f32 = 0.024;
const WALL: usize = 2600;

/// Wall stone: cold, wet and very old.
pub const MASONRY: Paint = Paint::new(Matter::Stone, [0.225, 0.220, 0.222], [0.145, 0.145, 0.155], 0.84)
    .edge([0.36, 0.345, 0.325], 0.65)
    .deep([0.026, 0.024, 0.024])
    .stain([0.085, 0.090, 0.055], 0.42);
/// Finer stone, carved while somebody still cared.
pub const CARVED: Paint = Paint::new(Matter::Stone, [0.295, 0.280, 0.262], [0.205, 0.195, 0.190], 0.78)
    .edge([0.46, 0.435, 0.40], 0.7)
    .deep([0.030, 0.027, 0.025])
    .stain([0.085, 0.075, 0.052], 0.44);
pub const FLAG: Paint = Paint::new(Matter::Stone, [0.205, 0.195, 0.190], [0.135, 0.130, 0.134], 0.74)
    .edge([0.34, 0.32, 0.30], 0.6)
    .deep([0.022, 0.020, 0.018])
    .stain([0.075, 0.062, 0.042], 0.46);
pub const DIRT: Paint = Paint::new(Matter::Earth, [0.135, 0.105, 0.082], [0.085, 0.070, 0.058], 0.95)
    .edge([0.21, 0.17, 0.135], 0.4)
    .deep([0.022, 0.017, 0.014])
    .stain([0.05, 0.040, 0.032], 0.4);
const RUSTED: Paint = Paint { stain: [0.27, 0.115, 0.05], stained: 0.6, ..IRON };

pub fn all() -> Vec<Model> {
    let mut all = vec![
        wall("wall_a", 1.0, 1),
        wall("wall_b", 1.0, 2),
        wall("wall_c", 1.0, 3),
        wall("wall_half", 0.5, 4),
        lower("wall_low", 1.0, 1.72, 1500, 14),
        lower("wall_low_half", 0.5, 1.72, 800, 15),
        lower("kerb_a", 1.0, 0.70, 800, 16),
        lower("kerb_b", 1.0, 0.70, 800, 17),
        lower("kerb_half", 0.5, 0.70, 420, 18),
        cracked(),
        broken(),
        niches(),
        arcade(),
        gate(),
        ossuary(),
        shackled(),
        buttress(),
        post(),
        column("column", 1.62, 5),
        column("column_low", 0.95, 6),
        bank(),
        grate(),
        seal(),
        ground("dirt_wide", 1.0, 31),
    ];
    for (i, name) in ["slab_a", "slab_b", "slab_c", "slab_d"].into_iter().enumerate() {
        all.push(slabs(name, 0.5, 40 + i as u32, 0.0));
    }
    for (i, name) in ["worn_a", "worn_b", "worn_c"].into_iter().enumerate() {
        all.push(slabs(name, 0.5, 50 + i as u32, 1.0));
    }
    for (i, name) in ["flag_a", "flag_b", "flag_c"].into_iter().enumerate() {
        all.push(slabs(name, 1.0, 60 + i as u32, 0.3));
    }
    for (i, name) in ["dirt_a", "dirt_b", "dirt_c"].into_iter().enumerate() {
        all.push(ground(name, 0.5, 70 + i as u32));
    }
    all
}

fn hash(a: i32, b: i32, seed: u32) -> f32 {
    noise(v(a as f32 * 7.31 + 0.37, b as f32 * 5.17 + 0.71, seed as f32 * 3.3 + 0.13), seed) * 0.5 + 0.5
}

/// Rows of uneven blocks between `-half` and `half`. Each sits at its own
/// depth, and a few have fallen out.
fn masonry(half: f32, tall: f32, seed: u32) -> Form {
    let rows = (tall / 0.36).round().max(1.0);
    let row = tall / rows;
    Form::new(v(-half, 0.0, -0.25), v(half, tall, 0.30), move |p| {
        // Joints waver.
        let q =
            Vec2::new(p.x, p.y) + Vec2::new(noise(p * 3.1, seed + 9), noise(p * 2.7 + 5.0, seed + 8)) * 0.022;
        let r = (q.y / row).floor();
        let up = q.y - r * row;
        let count =
            (half * 2.0 / 0.52).round().max(1.0) + if hash(r as i32, 1, seed) > 0.62 { 1.0 } else { 0.0 };
        let wide = half * 2.0 / count;
        // Whole blocks at the ends, so neighbouring pieces meet cleanly.
        let shift = if (r as i32) % 2 == 0 { 0.0 } else { wide * 0.5 };
        let x = q.x + half + shift;
        let c = (x / wide).floor();
        let along = x - c * wide;
        let first = shift > 0.0 && c < 1.0;
        let last = shift > 0.0 && c >= count;
        let left = if first { along + 1.0 } else { along };
        let right = if last { wide - along + 1.0 } else { wide - along };
        let edge = left.min(right).min(up).min(row - up);
        let (ci, ri) = (c as i32, r as i32);
        let out = 0.205 + hash(ci, ri, seed + 2) * 0.055;
        let gone = hash(ci * 3, ri, seed + 4) > 0.84 && !first && !last;
        let out = if gone { 0.10 } else { out };
        let chamfer = (1.0 - (edge / 0.050).clamp(0.0, 1.0)).powi(2) * if gone { 0.02 } else { 0.095 };
        // Tilted faces, chiselled unevenly.
        let tilt = (hash(ci, ri, seed + 5) - 0.5) * 0.08 * (along / wide - 0.5)
            + (hash(ci, ri, seed + 6) - 0.5) * 0.07 * (up / row - 0.5);
        let chew = rough(p * 6.0, seed) * 0.018 + rough(p * 19.0, seed + 1) * 0.0085;
        let front = p.z - (out - chamfer + tilt + chew);
        let bounds =
            (p.x.abs() - half).max(p.y - tall + chamfer * 0.3 - chew * 0.6).max(-p.y).max(-0.25 - p.z);
        front.max(bounds) * 0.62
    })
}

fn wall(name: &str, half: f32, seed: u32) -> Model {
    Model::prop(name).with(
        masonry(half, HIGH, seed * 13),
        MASONRY,
        STEP,
        if half < 0.9 { WALL / 2 } else { WALL },
    )
}

/// Walls that would hide the action are drawn sunk, so most of them need not exist.
fn lower(name: &str, half: f32, tall: f32, faces: usize, seed: u32) -> Model {
    Model::prop(name).with(masonry(half, tall, seed * 13), MASONRY, STEP, faces)
}

/// Loose stones at the foot of something.
fn rubble(half: Vec2, count: usize, size: f32, seed: u32) -> Form {
    join(
        (0..count).map(|i| {
            let h = |k: i32| hash(i as i32, k, seed);
            let r = size * (0.45 + h(1) * 0.9);
            let at = v((h(2) * 2.0 - 1.0) * half.x * 1.2, r * 0.35, (h(3) * 2.0 - 1.0) * half.y * 1.2);
            block(Vec3::ZERO, v(r, r * (0.45 + h(4) * 0.4), r * (0.6 + h(5) * 0.4)), r * 0.22)
                .rz((h(6) - 0.5) * 0.9)
                .ry(h(7) * TAU)
                .moved(at)
        }),
        0.0,
    )
    .lumpy(0.09, size * 0.16, seed)
}

fn cracked() -> Model {
    // Ready to come down: daylight between the stones, if there were any.
    let split = |p: Vec3| {
        (p.x - noise(v(0.0, p.y * 1.9, 0.0), 77) * 0.22 - noise(v(0.0, p.y * 7.0, 0.0), 78) * 0.05).abs()
    };
    let base = masonry(0.5, HIGH, 91);
    let cut = Form::new(base.lo, base.hi, move |p| {
        let wide = 0.018 + (1.0 - (p.y / HIGH - 0.45).abs() * 1.6).max(0.0) * 0.055;
        let branch = (p.y - 1.25 - p.x * 1.3 - noise(p * 4.0, 79) * 0.08).abs() - 0.02;
        base.at(p).max((wide - split(p)) * 0.7).max((0.0 - branch) * 0.5)
    });
    Model::prop("wall_cracked").with(cut, MASONRY, 0.022, 2200).with(
        rubble(Vec2::new(0.42, 0.10), 9, 0.085, 5).moved(v(0.0, 0.0, 0.34)),
        MASONRY,
        0.018,
        700,
    )
}

fn broken() -> Model {
    let base = masonry(1.0, HIGH, 57);
    let cut = Form::new(base.lo, base.hi, move |p| {
        let line = 1.95 + (p.x * 2.1 + 0.6).sin() * 0.42 + hash((p.x * 4.2).floor() as i32, 3, 8) * 0.30;
        let deep = p.z > -0.02;
        let bite = if deep { p.y - line } else { p.y - line - 0.75 };
        base.at(p).max(bite * 0.6)
    });
    let dead_roots = join(
        (0..7).map(|i| {
            let x = -0.8 + i as f32 * 0.27;
            let l = 0.6 + hash(i, 2, 3) * 0.9;
            chain(
                &[
                    (v(x, 2.45, 0.02), 0.026),
                    (v(x + 0.06, 2.45 - l * 0.35, 0.22), 0.020),
                    (v(x - 0.05, 2.45 - l * 0.7, 0.265), 0.013),
                    (v(x + 0.07, 2.45 - l, 0.28), 0.004),
                ],
                0.02,
            )
        }),
        0.02,
    )
    .lumpy(0.05, 0.008, 4);
    Model::prop("wall_broken")
        .with(cut, MASONRY, STEP, WALL)
        .with(dead_roots, Paint { base: [0.13, 0.095, 0.07], ..TIMBER }, 0.014, 900)
        .with(rubble(Vec2::new(0.8, 0.13), 16, 0.12, 6).moved(v(0.0, 0.0, 0.40)), MASONRY, 0.022, 1100)
}

/// Shelves for the dead, and the dead.
fn niches() -> Model {
    let mut holes = Vec::new();
    for y in [0.52f32, 1.18, 1.84] {
        for x in [-0.5f32, 0.5] {
            holes.push(
                block(v(x, y, 0.15), v(0.40, 0.235, 0.27), 0.05)
                    .and(&egg(v(x, y + 0.17, 0.15), v(0.36, 0.13, 0.27)), 0.03),
            );
        }
    }
    let wall = masonry(1.0, HIGH, 23).cut(&join(holes, 0.0), 0.02);
    let mut lying = Vec::new();
    for (i, (x, y)) in [(-0.5f32, 0.52f32), (0.5, 0.52), (-0.5, 1.18), (0.5, 1.18), (-0.5, 1.84), (0.5, 1.84)]
        .into_iter()
        .enumerate()
    {
        let floor = y - 0.225;
        match i % 3 {
            0 => {
                for k in 0..4 {
                    let h = |n| hash(i as i32 * 5 + k, n, 9);
                    lying.push(skull().sized(1.15).ry((h(1) - 0.5) * 1.6).rz((h(2) - 0.5) * 0.5).moved(v(
                        x - 0.27 + k as f32 * 0.18,
                        floor + 0.02,
                        0.10 + h(3) * 0.05,
                    )));
                }
            }
            1 => {
                lying.push(skull().sized(1.15).rz(1.2).ry(0.3).moved(v(x + 0.20, floor + 0.09, 0.12)));
                lying.push(ribs(0.9).rz(PI * 0.5).rx(0.4).moved(v(x + 1.44, floor + 0.10, 0.02)));
                lying.push(bone(v(x - 0.10, floor + 0.04, 0.12), v(x - 0.38, floor + 0.035, 0.18), 0.026));
                lying.push(bone(v(x - 0.08, floor + 0.04, 0.05), v(x - 0.37, floor + 0.05, 0.04), 0.026));
            }
            _ => {
                for k in 0..9 {
                    let h = |n| hash(i as i32 * 7 + k, n, 19);
                    lying.push(bone(
                        v(x - 0.32 + h(1) * 0.1, floor + 0.03 + k as f32 * 0.022, 0.05 + h(2) * 0.14),
                        v(x + 0.24 + h(3) * 0.1, floor + 0.03 + k as f32 * 0.022, 0.05 + h(4) * 0.14),
                        0.024,
                    ));
                }
                lying.push(skull().sized(1.15).ry(0.4).moved(v(x, floor + 0.215, 0.12)));
            }
        }
    }
    let rag = Drape {
        top: (0.30, 0.30),
        foot: (-0.32, 0.34),
        flat: 0.24,
        folds: 7.0,
        deep: 0.02,
        rags: 0.5,
        wrap: 1.3,
        back: 0.0,
        thick: 0.02,
        seed: 7,
    }
    .hang()
    .ry(PI)
    .moved(v(-0.5, 1.02, 0.20));
    Model::prop("wall_niches")
        .with(wall, MASONRY, STEP, 3400)
        .with(join(lying, 0.0), BONE, 0.0125, 5200)
        .with(rag, cloth([0.17, 0.155, 0.125]), 0.018, 900)
}

/// Pointed arch: distance in the plane, negative inside.
fn pointed(p: Vec2, half: f32, spring: f32, base: f32) -> f32 {
    if p.y < spring {
        (p.x.abs() - half).max(base - p.y)
    } else {
        // Two circles, each centred on the far springing point.
        Vec2::new(p.x.abs() + half * 0.55, p.y - spring).length() - half * 1.55
    }
}

/// A blind arch with somebody carved in it who has not been allowed a face.
fn arcade() -> Model {
    let base = masonry(1.0, HIGH, 37);
    let wall = Form::new(base.lo, base.hi, move |p| {
        let a = pointed(Vec2::new(p.x, p.y), 0.50, 1.45, 0.22);
        base.at(p).max((-a).min(p.z + 0.12) * 0.7)
    });
    let trim = Form::new(v(-0.75, 0.0, -0.10), v(0.75, 2.7, 0.40), |p| {
        let a = pointed(Vec2::new(p.x, p.y), 0.55, 1.45, 0.14);
        let ring = |at: f32, z: f32, r: f32| Vec2::new(a - at, p.z - z).length() - r;
        ring(0.0, 0.245, 0.055).min(ring(0.085, 0.275, 0.036)).min(ring(-0.065, 0.16, 0.034))
    })
    .cut(&block(v(0.0, -0.5, 0.0), v(2.0, 0.5, 2.0), 0.0), 0.0)
    .lumpy(0.10, 0.018, 4);
    let sill = block(v(0.0, 0.17, 0.20), v(0.62, 0.07, 0.17), 0.02).lumpy(0.08, 0.015, 3);
    let robe = Drape {
        top: (1.60, 0.150),
        foot: (0.0, 0.29),
        flat: 0.72,
        folds: 11.0,
        deep: 0.036,
        rags: 0.0,
        wrap: PI,
        back: 0.0,
        thick: 0.05,
        seed: 3,
    }
    .hang()
    .and(&limb(v(0.0, 0.1, 0.0), v(0.0, 1.5, 0.0), 0.20, 0.12), 0.05);
    let (hand, _) = claw(1.2, 0.02);
    let hands = hand.moved(v(-0.80, -1.55, 0.0)).rz(1.45).rx(0.25).moved(v(0.055, 1.22, 0.175)).both();
    let arms = chain(
        &[(v(0.18, 1.50, 0.0), 0.085), (v(0.235, 1.22, 0.05), 0.085), (v(0.07, 1.20, 0.16), 0.062)],
        0.05,
    )
    .both();
    let figure =
        join([robe, arms, hands, hood(1.15, 0.05).moved(v(0.0, 1.62, 0.02))], 0.02).lumpy(0.12, 0.010, 8);
    Model::prop("wall_mourner")
        .with(wall, MASONRY, STEP, 2400)
        .with(trim, CARVED, 0.018, 2600)
        .with(sill, CARVED, 0.018, 400)
        .with(figure.sized(0.98).moved(v(0.0, 0.23, 0.10)), CARVED, 0.0145, 4600)
}

/// A gate nobody has the key to. The dark behind it goes on.
fn gate() -> Model {
    let base = masonry(1.0, HIGH, 47);
    let wall = Form::new(base.lo, base.hi, move |p| {
        let a = pointed(Vec2::new(p.x, p.y), 0.58, 1.35, -0.1);
        base.at(p).max((-a).min(p.z + 0.20) * 0.7)
    });
    let trim = Form::new(v(-0.85, 0.0, 0.0), v(0.85, 2.7, 0.40), |p| {
        let a = pointed(Vec2::new(p.x, p.y), 0.65, 1.35, -1.0);
        // Wedges, not one bent stone.
        let turn = if p.y < 1.35 { p.y * 3.4 } else { (p.x.abs()).atan2(p.y - 1.0) * 5.4 + 0.4 };
        let gap = ((turn.fract() - 0.5).abs() * 2.0 - 0.90).max(0.0) * 0.5;
        ((a.abs() - 0.085 + gap).max((p.z - 0.17).abs() - 0.125 + gap)) * 0.8
    })
    .lumpy(0.10, 0.018, 4);
    let mut bars: Vec<Form> = (0..7)
        .map(|i| {
            let x = -0.48 + i as f32 * 0.16;
            let top = 1.35 + (0.86 * (1.0 - (x / 0.62).powi(2))).max(0.0).sqrt() * 0.92;
            let bend = if i == 4 { 0.07 } else { 0.0 };
            chain(
                &[
                    (v(x, 0.0, 0.08), 0.0175),
                    (v(x + bend, 0.8, 0.08 + bend), 0.0175),
                    (v(x, 1.3, 0.08), 0.0175),
                    (v(x, top, 0.08), 0.0175),
                ],
                0.01,
            )
        })
        .collect();
    for y in [0.35f32, 1.0, 1.62] {
        bars.push(block(v(0.0, y, 0.085), v(0.56, 0.026, 0.014), 0.004));
    }
    bars.push(links(&sag(v(-0.12, 1.02, 0.125), v(0.14, 0.98, 0.125), 0.16, 7), 0.05));
    bars.push(block(v(0.0, 0.80, 0.135), v(0.055, 0.065, 0.025), 0.012));
    let reach = {
        let (hand, _) = claw(1.0, 0.03);
        bone(v(0.30, 0.42, -0.1), v(0.36, 0.52, 0.20), 0.022)
            .and(&hand.moved(v(-0.80, -1.55, 0.0)).ry(-PI * 0.5).moved(v(0.36, 0.53, 0.25)), 0.0)
    };
    let dark = Paint::new(Matter::Cloth, [0.004; 3], [0.003; 3], 1.0);
    Model::prop("wall_gate")
        .with(wall, MASONRY, STEP, 2000)
        .with(block(v(0.0, 1.1, -0.185), v(0.58, 1.12, 0.012), 0.0), dark, 0.04, 60)
        .with(trim, CARVED, 0.018, 2200)
        .with(join(bars, 0.0).lumpy(0.04, 0.004, 6), RUSTED, 0.0125, 3200)
        .with(reach, BONE, 0.009, 900)
}

/// A wall built from what there was most of.
fn ossuary() -> Model {
    let base = masonry(1.0, HIGH, 67);
    let wall = Form::new(base.lo, base.hi, move |p| {
        let hole = (p.x.abs() - 0.93).max((p.y - 1.17).abs() - 0.99);
        base.at(p).max((-hole).min(p.z - 0.02) * 0.7)
    });
    let mut ends = Vec::new();
    let mut heads = Vec::new();
    for r in 0..9 {
        let y = 0.27 + r as f32 * 0.225;
        if r % 3 == 1 {
            for i in 0..9 {
                let h = |k| hash(i, r * 9 + k, 5);
                heads.push(
                    skull()
                        .sized(1.02 + h(4) * 0.12)
                        .ry((h(1) - 0.5) * 0.7)
                        .rz((h(2) - 0.5) * 0.35)
                        .moved(v(-0.82 + i as f32 * 0.205, y - 0.105, 0.105 + h(3) * 0.035)),
                );
            }
        } else {
            for row in 0..3 {
                for i in 0..21 {
                    let h = |k| hash(i, r * 9 + row * 31 + k, 6);
                    let c = v(
                        -0.88 + i as f32 * 0.088 + (row % 2) as f32 * 0.044,
                        y - 0.075 + row as f32 * 0.073,
                        0.14 + h(1) * 0.05,
                    );
                    // Thigh bones, knuckles outward.
                    ends.push(
                        ball(c + v(0.017, h(2) * 0.012, 0.0), 0.0275)
                            .and(&ball(c - v(0.017, h(3) * 0.012, 0.0), 0.0275), 0.012)
                            .and(&limb(c, c - Vec3::Z * 0.12, 0.022, 0.018), 0.012),
                    );
                }
            }
        }
    }
    let lintel = block(v(0.0, 2.21, 0.19), v(1.0, 0.075, 0.12), 0.02)
        .and(&block(v(0.0, 0.10, 0.19), v(1.0, 0.10, 0.12), 0.02), 0.0)
        .lumpy(0.10, 0.02, 4);
    let old = Paint { base: [0.40, 0.335, 0.24], alt: [0.26, 0.20, 0.135], ..BONE };
    let back = block(v(0.0, 1.17, 0.03), v(0.94, 1.0, 0.03), 0.0);
    Model::prop("wall_bones")
        .with(wall, MASONRY, STEP, 1200)
        .with(lintel, CARVED, 0.022, 900)
        .with(back, Paint { base: [0.06, 0.045, 0.035], alt: [0.04, 0.03, 0.025], ..DIRT }, 0.05, 40)
        .with(join(ends, 0.0), old, 0.0135, 9000)
        .with(join(heads, 0.0), old, 0.0125, 6500)
}

/// He was going to be fed on Thursday.
fn shackled() -> Model {
    let ring = |x: f32, y: f32| {
        hoop(Vec3::ZERO, 0.045, Vec2::splat(0.0125))
            .rx(PI * 0.5)
            .moved(v(x, y, 0.29))
            .and(&ball(v(x, y + 0.045, 0.255), 0.032), 0.0)
    };
    let chains = join(
        [
            ring(-0.46, 2.10),
            ring(0.46, 2.10),
            links(&sag(v(-0.46, 2.05, 0.30), v(-0.37, 1.70, 0.31), 0.02, 6), 0.05),
            links(&sag(v(0.46, 2.05, 0.30), v(0.37, 1.70, 0.31), 0.02, 6), 0.05),
            hoop(v(-0.36, 1.655, 0.31), 0.034, Vec2::new(0.012, 0.02)),
            hoop(v(0.36, 1.655, 0.31), 0.034, Vec2::new(0.012, 0.02)),
            links(&sag(v(-0.8, 1.9, 0.29), v(-0.72, 1.2, 0.30), 0.0, 11), 0.05),
            ring(-0.8, 1.94),
        ],
        0.0,
    );
    let (hand, _) = claw(1.0, 0.02);
    let body = join([ribs(1.0), backbone(), pelvis()], 0.0).moved(v(0.0, -0.36, 0.40)).rx(0.0);
    let limbs = join(
        [
            bone(v(0.18, 1.18, 0.38), v(0.30, 1.40, 0.36), 0.019),
            bone(v(0.30, 1.40, 0.36), v(0.36, 1.66, 0.31), 0.014),
            bone(v(0.09, 0.66, 0.40), v(0.17, 0.33, 0.52), 0.022),
            bone(v(0.17, 0.33, 0.52), v(0.15, 0.05, 0.36), 0.019),
        ],
        0.0,
    )
    .both()
    .and(&hand.moved(v(-0.78, -1.545, 0.0)).rz(PI * 0.5).moved(v(0.36, 1.70, 0.31)).both(), 0.0);
    let head = skull().rx(0.75).rz(0.35).moved(v(0.03, 1.21, 0.46));
    let rags =
        Drape { top: (0.74, 0.150), foot: (0.26, 0.20), folds: 5.0, rags: 0.46, seed: 31, ..Drape::SKIRT }
            .hang()
            .moved(v(0.0, 0.0, 0.40));
    let smear = Paint { stain: BLOOD, stained: 0.40, ..MASONRY };
    Model::prop("wall_shackled")
        .with(masonry(1.0, HIGH, 83), smear, STEP, WALL)
        .with(chains, RUSTED, 0.0125, 3600)
        .with(body, BONE, 0.0105, 3000)
        .with(limbs, BONE, 0.0105, 1700)
        .with(head, BONE, 0.0085, 1100)
        .with(rags, cloth([0.20, 0.17, 0.13]), 0.016, 1000)
}

/// Clustered shafts, for walls that want to look like a cathedral's.
fn shafts(tall: f32, r: f32) -> Form {
    Form::new(v(-r * 1.5, 0.0, -r * 1.5), v(r * 1.5, tall, r * 1.5), move |p| {
        let flat = Vec2::new(p.x, p.z);
        let mut d = flat.length() - r * 0.80;
        for i in 0..8 {
            let a = Vec2::from_angle(i as f32 * TAU / 8.0);
            let thick = if i % 2 == 0 { 0.30 } else { 0.20 };
            d = d.min((flat - a * r * 0.80).length() - r * thick);
        }
        // Drum joints.
        let joint = ((p.y / 0.42).fract() - 0.5).abs() * 2.0;
        d += (joint - 0.94).max(0.0) * 0.22;
        d.max(p.y - tall).max(-p.y) * 0.8
    })
}

fn buttress() -> Model {
    let foot = block(v(0.0, 0.13, 0.27), v(0.32, 0.13, 0.20), 0.02)
        .and(&block(v(0.0, 0.31, 0.26), v(0.26, 0.06, 0.16), 0.03), 0.01);
    let head = drum(v(0.0, 2.32, 0.24), 0.13, 0.15, 0.30, 0.02)
        .and(&block(v(0.0, 2.52, 0.25), v(0.31, 0.07, 0.19), 0.015), 0.01);
    // Something squats under the capital.
    let gargoyle = join(
        [
            skull().sized(1.35).rx(0.35).moved(v(0.0, 1.98, 0.50)),
            egg(v(0.0, 1.98, 0.38), v(0.13, 0.14, 0.12)),
            chain(
                &[(v(0.08, 2.05, 0.40), 0.045), (v(0.20, 1.95, 0.46), 0.035), (v(0.15, 1.80, 0.44), 0.030)],
                0.02,
            )
            .both(),
            chain(
                &[(v(0.055, 2.16, 0.46), 0.030), (v(0.13, 2.25, 0.44), 0.020), (v(0.12, 2.35, 0.50), 0.004)],
                0.02,
            )
            .both(),
        ],
        0.03,
    );
    Model::prop("wall_buttress")
        .with(masonry(1.0, HIGH, 29), MASONRY, STEP, WALL)
        .with(shafts(2.3, 0.155).moved(v(0.0, 0.0, 0.26)).lumpy(0.09, 0.012, 4), CARVED, 0.018, 2200)
        .with(join([foot, head], 0.0).lumpy(0.09, 0.016, 5), CARVED, 0.020, 1500)
        .with(gargoyle, CARVED, 0.013, 2200)
}

/// Stands where two walls meet.
fn post() -> Model {
    let half = 0.29;
    let body = Form::new(v(-half, 0.0, -half), v(half, 3.05, half), move |p| {
        let row = 0.42;
        let r = (p.y / row).floor();
        let up = p.y - r * row;
        let h = |k| hash(r as i32, k, 13);
        let edge = up.min(row - up);
        let c = (1.0 - (edge / 0.045).clamp(0.0, 1.0)).powi(2) * 0.045;
        let s = half - 0.045 + h(1) * 0.03 - c + rough(p * 7.0, 2) * 0.018;
        let q = Vec2::new(p.x - (h(2) - 0.5) * 0.03, p.z - (h(3) - 0.5) * 0.03).abs();
        // Knocked-off corners.
        let corner = (q.x + q.y) * std::f32::consts::FRAC_1_SQRT_2 - s * 1.27;
        (q.x.max(q.y) - s).max(corner).max(p.y - 2.86 + c).max(-p.y) * 0.7
    });
    let cap = block(v(0.0, 2.88, 0.0), v(0.32, 0.06, 0.32), 0.02)
        .and(&drum(v(0.0, 3.0, 0.0), 0.075, 0.25, 0.08, 0.02), 0.02)
        .lumpy(0.09, 0.020, 7);
    Model::prop("post").with(body, MASONRY, 0.024, 1300).with(cap, CARVED, 0.022, 600)
}

fn column(name: &str, tall: f32, seed: u32) -> Model {
    let snapped = shafts(tall + 0.3, 0.30).worn(0.05, move |p| rough(p * 6.0, seed) * 0.022);
    let snapped = Form::new(snapped.lo, snapped.hi, move |p| {
        let line = tall + p.x * 0.45 + rough(p * 3.5, seed + 3) * 0.20;
        snapped.at(p).max((p.y - line) * 0.7)
    });
    let foot = join(
        [
            block(v(0.0, 0.07, 0.0), v(0.47, 0.07, 0.47), 0.018),
            drum(v(0.0, 0.19, 0.0), 0.055, 0.45, 0.40, 0.03),
            hoop(v(0.0, 0.29, 0.0), 0.34, Vec2::splat(0.05)),
        ],
        0.012,
    )
    .lumpy(0.10, 0.018, seed);
    let roots = links(
        &(0..34)
            .map(|i| {
                let a = i as f32 * 0.42;
                v(a.sin() * 0.40, 0.62 + i as f32 * 0.008, a.cos() * 0.40)
            })
            .collect::<Vec<_>>(),
        0.075,
    );
    Model::prop(name)
        .with(snapped, CARVED, 0.020, 3400)
        .with(foot, CARVED, 0.020, 1200)
        .with(roots, RUSTED, 0.014, 2600)
        .with(
            rubble(Vec2::splat(0.42), 9, 0.075, seed).cut(&drum(v(0.0, 0.2, 0.0), 0.4, 0.42, 0.42, 0.0), 0.0),
            CARVED,
            0.018,
            500,
        )
}

/// The side of a pool.
fn bank() -> Model {
    Model::prop("bank").with(
        masonry(0.5, 0.62, 11),
        Paint { stain: SLIME, stained: 0.62, ..MASONRY },
        0.026,
        420,
    )
}

/// Uneven flagstones filling a square. `ruin` breaks and tips them.
fn slabs(name: &str, half: f32, seed: u32, ruin: f32) -> Model {
    let count = if half > 0.9 {
        [2.0f32, 3.0, 2.0][seed as usize % 3]
    } else {
        [1.0f32, 2.0, 1.0, 2.0][seed as usize % 4]
    };
    let cell = half * 2.0 / count;
    let form = Form::new(v(-half, -0.16, -half), v(half, 0.09, half), move |p| {
        let q = Vec2::new(p.x + half, p.z + half)
            + Vec2::new(noise(p * 2.6, seed), noise(p * 2.6 + 9.0, seed)) * 0.018;
        let c = (q / cell).floor().clamp(Vec2::ZERO, Vec2::splat(count - 1.0));
        let f = q - c * cell;
        let h = |k: i32| hash(c.x as i32 * 5 + c.y as i32, k, seed);
        let mut edge = f.x.min(f.y).min(cell - f.x).min(cell - f.y);
        // Cracks right through.
        let (near, next, id) = cells(v(p.x * 2.4, 0.0, p.z * 2.4), seed + 5);
        let split = h(9) < 0.25 + ruin * 0.6;
        let shard = if split { id } else { 0.5 };
        if split {
            edge = edge.min((next - near) * 0.17);
        }
        let joint = (1.0 - (edge / 0.034).clamp(0.0, 1.0)).powi(2) * 0.075;
        let tip = (f - cell * 0.5) / cell;
        let lean = (tip.x * (h(1) - 0.5) + tip.y * (h(2) - 0.5)) * (0.028 + ruin * 0.05);
        let gone = split && ruin > 0.5 && shard > 0.86;
        let top = (h(3) - 0.75) * 0.022 + lean + (shard - 0.5) * 0.045 * ruin
            - joint
            - f32::from(u8::from(gone)) * 0.06
            + rough(p * 5.0, seed + 1) * 0.010
            + rough(p * 17.0, seed + 2) * 0.005;
        (p.y - top).max(-0.15 - p.y).max(p.x.abs().max(p.z.abs()) - half) * 0.7
    });
    let faces = if half > 0.9 { 1700 } else { 560 };
    Model::prop(name).with(form, FLAG, if half > 0.9 { 0.022 } else { 0.019 }, faces)
}

/// Trodden filth with things in it.
fn ground(name: &str, half: f32, seed: u32) -> Model {
    let soil = Form::new(v(-half, -0.16, -half), v(half, 0.10, half), move |p| {
        // Flat at the rim, so pieces meet.
        let rim = ((half - p.x.abs().max(p.z.abs())) / 0.16).clamp(0.0, 1.0);
        let top = -0.030 + (rough(p * 3.2, seed) * 0.045 + rough(p * 11.0, seed + 1) * 0.020) * rim;
        (p.y - top).max(-0.15 - p.y).max(p.x.abs().max(p.z.abs()) - half) * 0.7
    });
    let stones =
        rubble(Vec2::splat(half * 0.72), (half * 26.0) as usize, 0.060, seed).moved(v(0.0, -0.035, 0.0));
    let faces = if half > 0.9 { 1100 } else { 380 };
    let mut m = Model::prop(name).with(soil, DIRT, 0.026, faces).with(stones, FLAG, 0.018, faces);
    if seed % 3 == 1 {
        let bits = bone(v(-0.2, -0.01, 0.12), v(0.1, 0.0, 0.2), 0.022)
            .and(&bone(v(0.05, 0.0, -0.22), v(0.25, -0.01, -0.02), 0.018), 0.0)
            .and(&skull().rx(-0.7).rz(0.5).moved(v(-0.12, -0.075, -0.16)), 0.0);
        m = m.with(bits, BONE, 0.0095, 1100);
    }
    m
}

/// A drain. Fingers come up through it.
fn grate() -> Model {
    let frame = Form::new(v(-1.0, -0.5, -1.0), v(1.0, 0.06, 1.0), |p| {
        let m = p.x.abs().max(p.z.abs());
        let stones = ((if p.x.abs() > p.z.abs() { p.z } else { p.x }) * 1.5 + 0.2).fract();
        let gap = (1.0 - (stones.min(1.0 - stones) * 18.0).min(1.0)) * 0.04;
        let rim = (p.y - rough(p * 6.0, 4) * 0.012 + gap
            - (1.0 - ((m - 0.70) / 0.05).clamp(0.0, 1.0)) * -0.02)
            .max(0.68 - m);
        let pit = p.y + 0.42;
        rim.min(pit).max(m - 1.0).max(-0.5 - p.y) * 0.7
    });
    let bars = join(
        (0..9)
            .map(|i| {
                let x = -0.60 + i as f32 * 0.15;
                limb(v(x, -0.035, -0.70), v(x + if i == 3 { 0.05 } else { 0.0 }, -0.035, 0.70), 0.020, 0.020)
            })
            .chain([-0.35f32, 0.0, 0.35].map(|z| block(v(0.0, -0.040, z), v(0.70, 0.014, 0.028), 0.004))),
        0.0,
    )
    .lumpy(0.05, 0.006, 3);
    let (hand, nails) = claw(1.05, 0.05);
    let place = |f: &Form| f.moved(v(-0.80, -1.55, 0.0)).rz(1.2).moved(v(0.08, -0.03, 0.18));
    Model::prop("grate")
        .with(frame, FLAG, 0.028, 1800)
        .with(bars, RUSTED, 0.015, 1500)
        .with(
            place(&hand).and(&limb(v(0.05, -0.4, 0.18), v(0.07, -0.06, 0.18), 0.030, 0.026), 0.02),
            Paint { stain: BLOOD, ..crate::paint::CORPSE },
            0.010,
            1000,
        )
        .with(place(&nails), IRON, 0.007, 300)
}

/// What the floor was before it was a floor.
fn seal() -> Model {
    let form = Form::new(v(-1.0, -0.16, -1.0), v(1.0, 0.07, 1.0), |p| {
        let q = Vec2::new(p.x, p.z);
        let r = q.length();
        let a = q.y.atan2(q.x);
        let line = |d: f32, w: f32| (1.0 - (d.abs() / w).min(1.0)).powf(0.7);
        let mut deep = line(r - 0.90, 0.022).max(line(r - 0.68, 0.018)).max(line(r - 0.26, 0.018));
        // Seven strokes joining every third point.
        for i in 0..7 {
            let at = |k: i32| Vec2::from_angle(k as f32 * TAU / 7.0 - PI * 0.5) * 0.68;
            let (s, e) = (at(i), at(i + 3));
            let t = ((q - s).dot(e - s) / (e - s).length_squared()).clamp(0.0, 1.0);
            deep = deep.max(line(q.distance(s + (e - s) * t), 0.016));
        }
        // Letters round the outside.
        let cell = (a / TAU * 42.0).floor();
        let (u, w) = ((a / TAU * 42.0).fract() - 0.5, (r - 0.79) / 0.075);
        if w.abs() < 1.0 && u.abs() < 0.34 {
            let g = noise(v(cell * 3.7, (u * 3.5).round(), (w * 1.6).round()), 9);
            deep = deep.max(if g > 0.05 { 0.8 } else { 0.0 });
        }
        let edge = 1.0 - p.x.abs().max(p.z.abs());
        let joint = (1.0 - (edge / 0.03).clamp(0.0, 1.0)).powi(2) * 0.05;
        let (near, next, _) = cells(v(p.x * 1.5, 0.0, p.z * 1.5), 5);
        let crack = (1.0 - ((next - near) / 0.05).min(1.0)) * 0.018;
        let top = -deep * 0.026 - joint - crack + rough(p * 6.0, 6) * 0.007;
        (p.y - top).max(-0.15 - p.y).max(-edge) * 0.7
    });
    Model::prop("seal").with(
        form,
        Paint { deep: [0.085, 0.008, 0.007], stain: BLOOD, stained: 0.34, ..FLAG },
        0.0125,
        9000,
    )
}
