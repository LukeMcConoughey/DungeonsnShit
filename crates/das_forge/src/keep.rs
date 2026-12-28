//! What the Keeper sees from above. A tile is two metres across; solid ones are
//! whole blocks, so any side can be dug out and there is always something there.
//!
//! These have to read at a glance from fifteen metres up, so shapes are
//! chunkier and paint is richer than anything meant for eye level.
//!
//! References: spoil heaps, ore samples, ossuary chapels, torture museums,
//! mason's marks, and rats.

use crate::{
    Model,
    fiends::{bone, ribs},
    form::{Form, all as join, ball, block, cells, chain, drum, egg, hoop, limb, noise, rough, v},
    heroes::{ARM_L, Drape, FAIR, FINE, FOOT_L, LEG_L, TRUNK, arm, bare, claw, head_at, leg, skull, trunk},
    on,
    paint::{BLOOD, BONE, BRASS, GORE, IRON, LEATHER, LINEN, Paint, STEEL, TIMBER, cloth, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// How tall a block of anything is.
pub const TALL: f32 = 2.1;

const SOIL: Paint = Paint::new(Matter::Earth, [0.36, 0.235, 0.150], [0.27, 0.170, 0.110], 0.95)
    .edge([0.52, 0.365, 0.240], 0.55)
    .deep([0.075, 0.045, 0.030])
    .stain([0.16, 0.105, 0.070], 0.25);
const PEBBLE: Paint = Paint::new(Matter::Stone, [0.42, 0.385, 0.345], [0.31, 0.285, 0.265], 0.8)
    .edge([0.60, 0.555, 0.49], 0.7)
    .deep([0.07, 0.06, 0.05]);
const ORE: Paint = Paint::new(Matter::Iron, [0.93, 0.62, 0.16], [0.80, 0.46, 0.10], 0.30)
    .edge([1.0, 0.86, 0.42], 0.9)
    .deep([0.30, 0.13, 0.03]);
/// What the gold grows in.
const HOST: Paint = Paint { base: [0.27, 0.205, 0.175], alt: [0.20, 0.150, 0.130], ..PEBBLE };
const CRAG: Paint = Paint::new(Matter::Stone, [0.155, 0.150, 0.180], [0.105, 0.105, 0.130], 0.75)
    .edge([0.30, 0.295, 0.345], 0.8)
    .deep([0.020, 0.018, 0.026]);
const BRICK: Paint = Paint::new(Matter::Stone, [0.40, 0.335, 0.290], [0.30, 0.245, 0.220], 0.80)
    .edge([0.60, 0.515, 0.44], 0.8)
    .deep([0.055, 0.040, 0.035])
    .stain([0.13, 0.105, 0.070], 0.32);
const CAP: Paint = Paint::new(Matter::Stone, [0.47, 0.415, 0.365], [0.37, 0.32, 0.285], 0.74)
    .edge([0.68, 0.60, 0.52], 0.8)
    .deep([0.07, 0.055, 0.045])
    .stain([0.17, 0.135, 0.095], 0.3);
const TILE: Paint = Paint::new(Matter::Stone, [0.375, 0.325, 0.315], [0.285, 0.245, 0.245], 0.62)
    .edge([0.58, 0.51, 0.475], 0.75)
    .deep([0.055, 0.042, 0.042])
    .stain([0.17, 0.105, 0.085], 0.3);
const DARK_TILE: Paint = Paint::new(Matter::Stone, [0.150, 0.125, 0.155], [0.105, 0.090, 0.115], 0.45)
    .edge([0.33, 0.29, 0.34], 0.8)
    .deep([0.025, 0.018, 0.026]);
const STRAW: Paint = Paint::new(Matter::Wood, [0.56, 0.42, 0.185], [0.42, 0.30, 0.125], 0.95)
    .edge([0.76, 0.60, 0.30], 0.6)
    .deep([0.11, 0.070, 0.030])
    .stain([0.22, 0.14, 0.065], 0.3);
const PLANK: Paint = Paint::new(Matter::Wood, [0.36, 0.225, 0.130], [0.265, 0.160, 0.095], 0.82)
    .edge([0.53, 0.37, 0.235], 0.6)
    .deep([0.050, 0.030, 0.020])
    .stain([0.17, 0.095, 0.060], 0.3);
const SAND: Paint = Paint::new(Matter::Earth, [0.50, 0.395, 0.265], [0.40, 0.305, 0.200], 0.98)
    .edge([0.63, 0.52, 0.37], 0.4)
    .deep([0.15, 0.105, 0.070])
    .stain([0.26, 0.09, 0.060], 0.3);
const GRAVE: Paint = Paint::new(Matter::Earth, [0.185, 0.165, 0.150], [0.125, 0.125, 0.115], 0.95)
    .edge([0.30, 0.28, 0.25], 0.5)
    .deep([0.030, 0.027, 0.026])
    .stain([0.10, 0.145, 0.060], 0.45);
const RUSTED: Paint = Paint { stain: [0.33, 0.13, 0.05], stained: 0.55, ..IRON };
const HIDE: Paint = Paint::new(Matter::Flesh, [0.50, 0.215, 0.125], [0.39, 0.150, 0.095], 0.45)
    .edge([0.70, 0.37, 0.22], 0.55)
    .deep([0.12, 0.030, 0.022])
    .stain([0.20, 0.08, 0.05], 0.3);
/// The Keeper's own skin, whatever it is.
const HAND: Paint = Paint::new(Matter::Flesh, [0.52, 0.42, 0.36], [0.40, 0.30, 0.285], 0.42)
    .edge([0.72, 0.62, 0.53], 0.5)
    .deep([0.17, 0.055, 0.060])
    .stain([0.27, 0.10, 0.10], 0.25);
const NAIL: Paint =
    Paint::new(Matter::Bone, [0.12, 0.085, 0.075], [0.08, 0.06, 0.055], 0.25).edge([0.40, 0.31, 0.25], 0.8);

pub fn all() -> Vec<Model> {
    let mut all = Vec::new();
    for (i, name) in ["earth_a", "earth_b", "earth_c"].into_iter().enumerate() {
        all.push(earth(name, 11 + i as u32 * 7));
    }
    for (i, name) in ["gold_a", "gold_b"].into_iter().enumerate() {
        all.push(gold(name, 41 + i as u32 * 9));
    }
    for (i, name) in ["crag_a", "crag_b"].into_iter().enumerate() {
        all.push(crag(name, 61 + i as u32 * 5));
    }
    for (i, name) in ["brick_a", "brick_b", "brick_c"].into_iter().enumerate() {
        all.push(brick(name, 71 + i as u32 * 11, i));
    }
    // Most ground is never seen but from above, so only its top is made.
    for (i, name) in ["earth_lid_a", "earth_lid_b", "earth_lid_c"].into_iter().enumerate() {
        let seed = 11 + i as u32 * 7;
        all.push(Model::prop(name).with(lid(mass(TALL, seed, 1.0)), SOIL, 0.050, 380).with(
            lid(studs(17, 0.12, TALL, seed)),
            PEBBLE,
            0.028,
            150,
        ));
    }
    for (i, name) in ["gold_lid_a", "gold_lid_b"].into_iter().enumerate() {
        let seed = 41 + i as u32 * 9;
        all.push(Model::prop(name).with(lid(mass(TALL, seed, 1.15)), HOST, 0.050, 380).with(
            lid(nuggets(seed)),
            ORE,
            0.020,
            620,
        ));
    }
    for (i, name) in ["crag_lid_a", "crag_lid_b"].into_iter().enumerate() {
        all.push(Model::prop(name).with(lid(slate(61 + i as u32 * 5)), CRAG, 0.055, 600));
    }
    all.extend([
        dug("dug_a", 5),
        dug("dug_b", 6),
        claimed("claimed_a", 3),
        claimed("claimed_b", 4),
        planks("floor_planks", 9),
        vault_floor(),
        straw(),
        sand(),
        chequer(),
        graves(),
        cells_floor(),
        guard_floor(),
        molten(),
        pool_bed(),
        nest(),
        dummy(),
        bookcase(),
        lectern(),
        rat(),
        cheese(),
        great_heart(),
        plinth(),
        portal(),
        way_in(),
        boulder(),
        vent(),
        pickaxe(),
        banner(),
        hoard("hoard_small", 26, 0.42, 3),
        hoard("hoard_large", 60, 0.74, 7),
        imp(),
    ]);
    all.extend(hands());
    all
}

fn hash(a: i32, b: i32, seed: u32) -> f32 {
    noise(v(a as f32 * 7.31 + 0.37, b as f32 * 5.17 + 0.71, seed as f32 * 3.3 + 0.13), seed) * 0.5 + 0.5
}

/// A block of ground: bulging, uneven, a little narrower than its tile, so that
/// a field of them shows where to dig.
fn mass(tall: f32, seed: u32, chew: f32) -> Form {
    Form::new(v(-1.06, -0.12, -1.06), v(1.06, tall + 0.16, 1.06), move |p| {
        let q = v(p.x.abs(), p.y, p.z.abs());
        let round = 0.20;
        let d = v(q.x - 0.985, q.y - tall, q.z - 0.985) + round;
        let shape = d.max(Vec3::ZERO).length() + d.max_element().min(0.0) - round;
        // Clods, then grit.
        let (near, next, id) = cells(p * 2.1, seed);
        let clod = (id - 0.5) * 0.10 - (1.0 - ((next - near) / 0.16).min(1.0)) * 0.05;
        let skin = rough(p * 3.4, seed + 1) * 0.07 + rough(p * 10.0, seed + 2) * 0.025;
        (shape - (clod + skin) * chew).max(-0.10 - p.y) * 0.62
    })
}

/// The part of a block that shows over its neighbours.
fn lid(f: Form) -> Form {
    f.within(&block(v(0.0, TALL + 0.55, 0.0), v(1.2, 1.0, 1.2), 0.0))
}

/// Stones stuck in the faces of a block.
fn studs(count: usize, size: f32, tall: f32, seed: u32) -> Form {
    join(
        (0..count as i32).map(|i| {
            let h = |k: i32| hash(i, k, seed);
            let r = size * (0.5 + h(1) * 0.9);
            let (a, b) = (h(2) * 1.6 - 0.8, h(3) * (tall - 0.4) + 0.2);
            let at = match i % 5 {
                0 => v(a, b, 0.96),
                1 => v(a, b, -0.96),
                2 => v(0.96, b, a),
                3 => v(-0.96, b, a),
                _ => v(a, tall - 0.02, h(4) * 1.6 - 0.8),
            };
            egg(Vec3::ZERO, v(r, r * (0.6 + h(5) * 0.3), r * 0.8)).ry(h(6) * TAU).rz(h(7) - 0.5).moved(at)
        }),
        0.0,
    )
    .lumpy(0.12, size * 0.22, seed)
}

fn earth(name: &str, seed: u32) -> Model {
    let roots = join(
        (0..5).map(|i| {
            let x = -0.75 + i as f32 * 0.37 + hash(i, 9, seed) * 0.1;
            let l = 0.5 + hash(i, 2, seed) * 0.8;
            let (s, c) = if i % 2 == 0 { (1.0, 0.0) } else { (0.0, 1.0) };
            let put = |a: f32, y: f32, out: f32| v(a * s + out * c, y, a * c + out * s);
            chain(
                &[
                    (put(x, TALL - 0.04, 0.80), 0.040),
                    (put(x + 0.05, TALL - 0.14, 0.99), 0.034),
                    (put(x - 0.08, TALL - l * 0.6, 1.01), 0.022),
                    (put(x + 0.10, TALL - l, 1.00), 0.006),
                ],
                0.03,
            )
        }),
        0.02,
    );
    Model::prop(name)
        .with(mass(TALL, seed, 1.0), SOIL, 0.045, 1500)
        .with(studs(17, 0.12, TALL, seed), PEBBLE, 0.024, 900)
        .with(roots, TIMBER, 0.017, 420)
}

/// A seam: crystals of it, growing out of dark rock in clusters.
fn nuggets(seed: u32) -> Form {
    let mut lumps = Vec::new();
    for i in 0..25 {
        let h = |k: i32| hash(i, k, seed);
        let (a, b) = (h(2) * 1.5 - 0.75, h(3) * 1.5 + 0.3);
        let (at, out) = match i % 5 {
            0 => (v(a, b, 0.90), Vec3::Z),
            1 => (v(a, b, -0.90), Vec3::NEG_Z),
            2 => (v(0.90, b, a), Vec3::X),
            3 => (v(-0.90, b, a), Vec3::NEG_X),
            _ => (v(a, TALL - 0.08, h(4) * 1.4 - 0.7), Vec3::Y),
        };
        for k in 0..4 {
            let g = |n: i32| hash(i * 9 + k, n, seed + 1) - 0.5;
            let size = 0.075 + h(5) * 0.055 + g(1) * 0.05;
            let side = v(g(2), g(3), g(4)) * 0.42;
            // Cubes, mostly, as the mineral is.
            lumps.push(
                block(Vec3::ZERO, Vec3::splat(size), size * 0.12)
                    .rx(g(5) * 2.2)
                    .ry(g(6) * 3.0)
                    .rz(g(7) * 2.2)
                    .moved(at + side * (Vec3::ONE - out.abs()) + out * (0.05 + g(8) * 0.08)),
            );
        }
    }
    join(lumps, 0.0).lumpy(0.10, 0.010, seed)
}

fn gold(name: &str, seed: u32) -> Model {
    Model::prop(name).with(mass(TALL, seed, 1.15), HOST, 0.045, 1300).with(nuggets(seed), ORE, 0.018, 3000)
}

/// Slabs of slate on end, higher than anything that can be dug.
fn slate(seed: u32) -> Form {
    Form::new(v(-1.04, -0.1, -1.04), v(1.04, 3.3, 1.04), move |p| {
        let (near, next, id) = cells(v(p.x * 1.25, p.y * 0.10, p.z * 1.25), seed);
        let top = 2.45 + id * 0.75 + (p.x * (id - 0.5) + p.z * (0.5 - id)) * 0.5;
        let gap = (1.0 - ((next - near) / 0.16).min(1.0)) * 0.22;
        let side = p.x.abs().max(p.z.abs()) - 1.0 + rough(p * 2.4, seed + 1) * 0.05;
        let up = p.y - top + gap * 1.6 + rough(p * 5.0, seed + 2) * 0.06;
        up.max(side + gap * 0.4).max(-0.1 - p.y) * 0.5
    })
}

fn crag(name: &str, seed: u32) -> Model {
    Model::prop(name).with(slate(seed), CRAG, 0.05, 1500)
}

/// Reinforced: coursed blocks on every side, a carved coping, and corner posts.
fn brick(name: &str, seed: u32, sort: usize) -> Model {
    let row = 0.36;
    let body = Form::new(v(-1.0, -0.1, -1.0), v(1.0, TALL - 0.18, 1.0), move |p| {
        let side = p.x.abs() > p.z.abs();
        let (along, out) = if side { (p.z, p.x.abs()) } else { (p.x, p.z.abs()) };
        let face = i32::from(side) * 2 + i32::from(if side { p.x > 0.0 } else { p.z > 0.0 });
        let w = noise(p * 3.0, seed) * 0.018;
        let r = ((p.y + w) / row).floor();
        let up = p.y + w - r * row;
        let wide = 0.5;
        let shift = if r as i32 % 2 == 0 { 0.0 } else { wide * 0.5 };
        let a = along + 1.0 + shift + w;
        let c = (a / wide).floor();
        let f = a - c * wide;
        let edge = f.min(wide - f).min(up).min(row - up);
        let h = |k: i32| hash(c as i32 + face * 11, r as i32 * 3 + k, seed);
        let joint = (1.0 - (edge / 0.055).clamp(0.0, 1.0)).powi(2) * 0.10;
        let at = 0.90 + h(0) * 0.075 - joint + (h(1) - 0.5) * 0.10 * (f / wide - 0.5);
        (out - at - rough(p * 6.0, seed + 1) * 0.018).max(p.y - TALL + 0.18).max(-0.1 - p.y) * 0.6
    });
    let coping = Form::new(v(-1.02, TALL - 0.30, -1.02), v(1.02, TALL + 0.06, 1.02), move |p| {
        let m = p.x.abs().max(p.z.abs());
        let d = v(m - 0.995, (p.y - TALL + 0.11).abs() - 0.13, 0.0) + 0.045;
        let slab = d.max(Vec3::ZERO).length() + d.x.max(d.y).min(0.0) - 0.045;
        // A sunken panel, and a moulding round it.
        let sunk = ((0.70 - m) / 0.04).clamp(0.0, 1.0) * 0.055 * f32::from(u8::from(p.y > TALL - 0.1));
        let line = (1.0 - ((m - 0.84).abs() / 0.030).min(1.0)) * 0.035;
        (slab + sunk + line + rough(p * 7.0, seed + 3) * 0.014) * 0.6
    });
    let post = Form::new(v(-1.0, 0.0, -1.0), v(1.0, TALL - 0.14, 1.0), move |p| {
        let q = Vec2::new(p.x.abs() - 0.87, p.z.abs() - 0.87);
        let flare = (1.0 - (p.y / 0.35).min(1.0)) * 0.05 + ((p.y - TALL + 0.55) / 0.4).clamp(0.0, 1.0) * 0.05;
        (q.abs().max_element() - 0.095 - flare + rough(p * 8.0, seed + 4) * 0.012).max(p.y - TALL + 0.16)
            * 0.7
    });
    // Something set in the middle of the top, seen from above.
    let sign = match sort {
        0 => skull().sized(2.6).rx(-PI * 0.5).moved(v(0.0, TALL - 0.16, 0.30)),
        1 => join(
            [
                hoop(v(0.0, TALL - 0.02, 0.0), 0.42, Vec2::splat(0.045)),
                block(v(0.0, TALL - 0.03, 0.0), v(0.055, 0.045, 0.42), 0.02),
                block(v(0.0, TALL - 0.03, 0.0), v(0.42, 0.045, 0.055), 0.02),
            ],
            0.02,
        ),
        _ => join(
            (0..4).map(|i| {
                block(v(0.30, TALL - 0.03, 0.30), v(0.20, 0.05, 0.20), 0.03).ry(i as f32 * PI * 0.5)
            }),
            0.0,
        ),
    }
    .lumpy(0.08, 0.012, seed);
    let sign_paint = if sort == 0 { BONE } else { CAP };
    Model::prop(name)
        .with(body, BRICK, 0.035, 2300)
        .with(coping, CAP, 0.032, 1100)
        .with(post, CAP, 0.030, 900)
        .with(sign, sign_paint, 0.022, 600)
}

/// A floor tile from a height above it: `top` gives the relief.
fn tile(step: f32, top: impl Fn(Vec3) -> f32 + Send + Sync + 'static) -> (Form, f32) {
    let form = Form::new(v(-1.0, -0.16, -1.0), v(1.0, 0.14, 1.0), move |p| {
        (p.y - top(p)).max(-0.15 - p.y).max(p.x.abs().max(p.z.abs()) - 1.0) * 0.65
    });
    (form, step)
}

fn floor(name: &str, paint: Paint, faces: usize, top: impl Fn(Vec3) -> f32 + Send + Sync + 'static) -> Model {
    let (form, step) = tile(0.028, top);
    Model::prop(name).with(form, paint, step, faces)
}

fn rim(p: Vec3) -> f32 {
    1.0 - p.x.abs().max(p.z.abs())
}

fn dug(name: &str, seed: u32) -> Model {
    let stones = join(
        (0..13).map(|i| {
            let h = |k: i32| hash(i, k, seed);
            let r = 0.045 + h(1) * 0.075;
            egg(Vec3::ZERO, v(r, r * 0.6, r * 0.8)).ry(h(2) * TAU).moved(v(
                h(3) * 1.6 - 0.8,
                -0.01,
                h(4) * 1.6 - 0.8,
            ))
        }),
        0.0,
    );
    floor(name, SOIL, 800, move |p| {
        let flat = (rim(p) / 0.16).clamp(0.0, 1.0);
        -0.03 + (rough(p * 2.6, seed) * 0.07 + rough(p * 9.0, seed + 1) * 0.025) * flat
    })
    .with(stones.lumpy(0.1, 0.012, seed), PEBBLE, 0.018, 500)
}

/// Yours, and marked as such: a dressed slab with a stone set in the middle
/// that never quite goes out.
fn claimed(name: &str, seed: u32) -> Model {
    let slab = floor(name, TILE, 1700, move |p| {
        let q = Vec2::new(p.x, p.z);
        let m = rim(p);
        let r = q.length();
        let joint = (1.0 - (m / 0.055).clamp(0.0, 1.0)).powi(2) * 0.085;
        // An octagon let into the square, with a groove either side of it.
        let oct = q.abs().max_element().max((q.x.abs() + q.y.abs()) * std::f32::consts::FRAC_1_SQRT_2);
        let line = |d: f32, w: f32| 1.0 - (d.abs() / w).min(1.0);
        let groove = line(oct - 0.62, 0.030) * 0.035 + line(oct - 0.34, 0.026) * 0.030;
        let spokes = if oct > 0.34 && oct < 0.62 {
            let a = (q.y.atan2(q.x) / TAU * 8.0 + 0.5).fract() - 0.5;
            line(a * r, 0.022) * 0.028
        } else {
            0.0
        };
        let cup = (1.0 - (r / 0.15).min(1.0)).sqrt() * 0.05;
        let (near, next, _) = cells(v(p.x * 1.3, 0.0, p.z * 1.3), seed);
        let crack = (1.0 - ((next - near) / 0.030).min(1.0)) * 0.022;
        let lean = (p.x * (hash(1, 1, seed) - 0.5) + p.z * (hash(1, 2, seed) - 0.5)) * 0.018;
        0.012 - joint - groove - spokes - cup - crack + lean + rough(p * 6.0, seed + 1) * 0.010
    });
    slab.with(egg(v(0.0, 0.010, 0.0), v(0.095, 0.045, 0.095)), ember([0.95, 0.10, 0.045]), 0.014, 130).with(
        hoop(v(0.0, 0.006, 0.0), 0.125, Vec2::new(0.030, 0.026)),
        BRASS,
        0.014,
        260,
    )
}

fn boards(p: Vec3, count: f32, seed: u32) -> f32 {
    let k = 2.0 / count;
    let i = ((p.x + 1.0) / k).floor().clamp(0.0, count - 1.0);
    let f = p.x + 1.0 - i * k;
    let edge = f.min(k - f);
    let end = hash(i as i32, 3, seed) * 1.2 - 0.6;
    let butt = (p.z - end).abs();
    let high = hash(i as i32, i32::from(p.z > end), seed) * 0.028;
    let gap = (1.0 - (edge.min(butt) / 0.022).min(1.0)).powi(2) * 0.06;
    let nail = [end - 0.09, end + 0.09]
        .iter()
        .map(|z| 1.0 - (Vec2::new(f - k * 0.5, p.z - z).length() / 0.028).min(1.0))
        .fold(0.0, f32::max);
    high - gap + nail * 0.014 + rough(v(p.x * 16.0, 0.0, p.z * 2.4), seed + 1) * 0.012
}

fn planks(name: &str, seed: u32) -> Model {
    // The larder. Nobody has scrubbed it, and there has been a great deal to scrub.
    let paint = Paint { stain: [0.30, 0.045, 0.030], stained: 0.42, ..PLANK };
    floor(name, paint, 1700, move |p| boards(p, 5.0, seed) - 0.02)
}

fn vault_floor() -> Model {
    // Iron-bound flags for the hoard, and a brass inlay to show where the money goes.
    floor("floor_vault", DARK_TILE, 1300, |p| {
        let m = rim(p);
        let diag = (p.x.abs() + p.z.abs() - 0.62).abs();
        -(1.0 - (m / 0.05).clamp(0.0, 1.0)).powi(2) * 0.07 - (1.0 - (diag / 0.03).min(1.0)) * 0.03
            + rough(p * 7.0, 3) * 0.008
    })
    .with(
        join(
            [0.0f32, 1.0, 2.0, 3.0]
                .map(|i| block(v(0.31, 0.0, 0.31), v(0.44, 0.022, 0.018), 0.006).ry(0.0).ry(i * PI * 0.5))
                .map(|f| f.ry(0.0)),
            0.0,
        )
        .ry(0.0),
        Paint { base: [0.72, 0.48, 0.15], alt: [0.55, 0.35, 0.10], ..ORE },
        0.014,
        300,
    )
}

fn straws(count: i32, half: f32, up: f32, seed: u32) -> Form {
    join(
        (0..count).map(|i| {
            let h = |k: i32| hash(i, k, seed);
            let at = v(h(1) * 2.0 * half - half, up + h(5) * 0.05, h(2) * 2.0 * half - half);
            let d = Vec2::from_angle(h(3) * TAU) * (0.12 + h(4) * 0.12);
            let l = v(d.x, (h(6) - 0.5) * 0.06, d.y);
            limb(at - l, at + l, 0.013, 0.008)
        }),
        0.0,
    )
}

fn straw() -> Model {
    let paint = Paint { base: [0.40, 0.29, 0.145], alt: [0.30, 0.21, 0.105], ..SOIL };
    floor("floor_straw", paint, 900, |p| {
        let flat = (rim(p) / 0.14).clamp(0.0, 1.0);
        -0.02 + (rough(p * 3.0, 8) * 0.05 + rough(p * 14.0, 9) * 0.022) * flat
    })
    .with(straws(46, 0.82, 0.03, 5), STRAW, 0.013, 1500)
}

fn sand() -> Model {
    // Raked once, then fallen on.
    floor("floor_sand", SAND, 1100, |p| {
        let flat = (rim(p) / 0.10).clamp(0.0, 1.0);
        let ring = (Vec2::new(p.x, p.z).length() * 24.0 + noise(p * 2.0, 3) * 5.0).sin();
        -0.015 + (ring * 0.010 + rough(p * 3.0, 14) * 0.045 + rough(p * 12.0, 15) * 0.012) * flat
    })
}

fn chequer() -> Model {
    // Two paints, so two forms: dark slabs, and pale ones between them.
    let part = |pale: bool| {
        tile(0.026, move |p| {
            let c = v(p.x + 1.0, 0.0, p.z + 1.0) * 1.5;
            let odd = (c.x.floor() + c.z.floor()) as i32 % 2 != 0;
            let f = Vec2::new(c.x.fract(), c.z.fract());
            let edge = f.x.min(f.y).min(1.0 - f.x).min(1.0 - f.y);
            let joint = (1.0 - (edge / 0.06).min(1.0)).powi(2) * 0.05;
            if odd == pale { 0.006 - joint + rough(p * 6.0, 2) * 0.006 } else { -0.09 }
        })
        .0
    };
    let pale = Paint { base: [0.50, 0.455, 0.40], alt: [0.40, 0.355, 0.315], ..CAP };
    let dark = Paint { base: [0.145, 0.185, 0.225], alt: [0.095, 0.125, 0.165], ..DARK_TILE };
    Model::prop("floor_chequer").with(part(true), pale, 0.026, 900).with(part(false), dark, 0.026, 900)
}

fn graves() -> Model {
    let mound = egg(v(0.0, -0.06, 0.12), v(0.36, 0.24, 0.66)).lumpy(0.13, 0.05, 6);
    let bits = bone(v(0.30, 0.10, 0.40), v(0.06, 0.18, 0.20), 0.030)
        .and(&skull().sized(1.5).rx(-0.9).ry(0.5).moved(v(-0.62, 0.02, 0.62)), 0.0);
    floor("floor_grave", GRAVE, 900, |p| {
        let flat = (rim(p) / 0.14).clamp(0.0, 1.0);
        -0.02 + (rough(p * 2.8, 18) * 0.06 + rough(p * 11.0, 19) * 0.025) * flat
    })
    .with(mound, GRAVE, 0.030, 600)
    .with(bits, BONE, 0.016, 500)
}

fn cells_floor() -> Model {
    // Slopes to a drain, so it can be sluiced.
    let paint = Paint { stain: [0.33, 0.030, 0.022], stained: 0.55, ..TILE };
    floor("floor_drain", paint, 1500, |p| {
        let q = Vec2::new(p.x, p.z) + Vec2::new(noise(p * 2.0, 1), noise(p * 2.0, 2)) * 0.03;
        let r = q.length();
        let f = (q + 1.0) * 1.5;
        let edge = f.x.fract().min(f.y.fract()).min(1.0 - f.x.fract()).min(1.0 - f.y.fract());
        let joint = (1.0 - (edge / 0.07).min(1.0)).powi(2) * 0.05;
        let hole = if r < 0.20 { 0.12 } else { 0.0 };
        (r - 1.0).min(0.0) * 0.035 - joint - hole + rough(p * 6.0, 4) * 0.012
    })
    .with(
        join(
            (-2..=2).map(|i| {
                let x = i as f32 * 0.075;
                limb(v(x, -0.045, -0.2), v(x, -0.045, 0.2), 0.014, 0.014)
            }),
            0.0,
        ),
        RUSTED,
        0.012,
        260,
    )
}

fn guard_floor() -> Model {
    let red = Paint { base: [0.42, 0.120, 0.085], alt: [0.32, 0.085, 0.065], ..TILE };
    floor("floor_guard", red, 1300, |p| {
        let f = Vec2::new(p.x + p.z, p.x - p.z) * 1.0 + 10.0;
        let g = Vec2::new(f.x.fract(), f.y.fract());
        let edge = g.x.min(g.y).min(1.0 - g.x).min(1.0 - g.y).min(rim(p) * 1.4);
        -(1.0 - (edge / 0.055).min(1.0)).powi(2) * 0.055 + rough(p * 6.0, 7) * 0.012
    })
}

/// Crust on fire. The crust is one paint, what shows between it another.
fn molten() -> Model {
    let crust = Form::new(v(-1.0, -0.4, -1.0), v(1.0, 0.0, 1.0), |p| {
        let (near, next, id) = cells(v(p.x * 1.7, 0.0, p.z * 1.7), 3);
        let gap = 0.10 - (next - near);
        let top = -0.20 + id * 0.07 + rough(p * 7.0, 5) * 0.03;
        (p.y - top).max(gap * 0.4).max(-0.38 - p.y).max(-rim(p) - 0.0) * 0.6
    });
    let glow = Form::new(v(-1.0, -0.4, -1.0), v(1.0, -0.2, 1.0), |p| {
        (p.y + 0.24 - rough(p * 3.0, 8) * 0.03).max(-0.38 - p.y).max(-rim(p)) * 0.7
    });
    Model::prop("molten")
        .with(crust, Paint { base: [0.13, 0.075, 0.060], alt: [0.08, 0.05, 0.045], ..CRAG }, 0.030, 700)
        .with(glow, ember([1.0, 0.33, 0.05]), 0.05, 200)
}

fn pool_bed() -> Model {
    floor("pool", Paint { base: [0.13, 0.155, 0.145], alt: [0.09, 0.11, 0.105], ..SOIL }, 500, |p| {
        -0.13 + rough(p * 3.0, 12) * 0.02
    })
}

fn nest() -> Model {
    let ring = Form::new(v(-0.85, 0.0, -0.72), v(0.85, 0.42, 0.72), |p| {
        let a = p.z.atan2(p.x);
        let q = Vec2::new(p.x, p.z * 1.18);
        let d = Vec2::new(q.length() - 0.60, p.y - 0.12);
        let strands = (a * 22.0 + p.y * 34.0 + noise(p * 6.0, 4) * 3.0).sin() * 0.014;
        (d.length() - 0.155 + strands - rough(p * 8.0, 5) * 0.035) * 0.6
    });
    let rag = egg(v(0.05, 0.09, 0.02), v(0.52, 0.09, 0.42))
        .worn(0.03, |p| ((p.x * 9.0 + p.z * 5.0 + noise(p * 4.0, 7) * 2.0).sin() * 0.5 + 0.5) * 0.03);
    let relics = join(
        [
            bone(v(-0.75, 0.22, 0.35), v(-0.40, 0.28, 0.58), 0.034),
            skull().sized(1.5).ry(0.7).rx(-0.3).moved(v(0.62, 0.20, 0.38)),
            bone(v(0.70, 0.20, -0.30), v(0.36, 0.30, -0.52), 0.030),
        ],
        0.0,
    );
    Model::prop("nest")
        .with(ring, STRAW, 0.024, 1500)
        .with(straws(30, 0.55, 0.20, 23), STRAW, 0.013, 700)
        .with(rag, cloth([0.36, 0.10, 0.085]), 0.026, 500)
        .with(relics, BONE, 0.015, 900)
}

/// Something to hit. It has been somebody.
fn dummy() -> Model {
    let post = join(
        [
            limb(v(0.0, 0.0, 0.0), v(0.02, 1.80, 0.0), 0.070, 0.055),
            limb(v(-0.62, 1.38, 0.0), v(0.62, 1.42, 0.02), 0.045, 0.045),
            block(v(0.0, 0.05, 0.0), v(0.42, 0.06, 0.07), 0.02),
            block(v(0.0, 0.05, 0.0), v(0.07, 0.06, 0.42), 0.02),
        ],
        0.02,
    )
    .lumpy(0.10, 0.012, 3);
    let sack = join(
        [
            egg(v(0.0, 1.22, 0.02), v(0.27, 0.36, 0.21)),
            egg(v(0.0, 1.76, 0.02), v(0.165, 0.19, 0.165)),
            limb(v(0.0, 1.45, 0.0), v(0.0, 1.62, 0.0), 0.11, 0.10),
        ],
        0.06,
    )
    .lumpy(0.13, 0.025, 6);
    let ropes = join(
        [
            hoop(v(0.0, 1.05, 0.02), 0.235, Vec2::splat(0.022)).stretched(v(1.0, 1.0, 0.8)),
            hoop(v(0.0, 1.36, 0.02), 0.245, Vec2::splat(0.022)).stretched(v(1.0, 1.0, 0.8)),
            hoop(v(0.0, 1.57, 0.0), 0.115, Vec2::splat(0.024)),
        ],
        0.0,
    );
    let target = hoop(Vec3::ZERO, 0.10, Vec2::new(0.022, 0.012))
        .and(&ball(Vec3::ZERO, 0.035), 0.0)
        .rx(PI * 0.5)
        .moved(v(0.0, 1.22, 0.225));
    let helm = drum(v(0.0, 1.90, 0.02), 0.085, 0.185, 0.115, 0.03).lumpy(0.10, 0.012, 9);
    Model::prop("dummy")
        .with(post, PLANK, 0.022, 700)
        .with(sack, Paint { base: [0.52, 0.40, 0.255], alt: [0.40, 0.30, 0.19], ..LINEN }, 0.022, 1000)
        .with(ropes, LEATHER, 0.014, 700)
        .with(target, ember([0.60, 0.05, 0.03]), 0.013, 250)
        .with(helm, RUSTED, 0.018, 350)
}

fn bookcase() -> Model {
    let shelf = |y: f32| block(v(0.0, y, 0.0), v(0.86, 0.035, 0.24), 0.01);
    let frame = join(
        [
            block(v(-0.86, 0.92, 0.0), v(0.055, 0.92, 0.27), 0.015),
            block(v(0.86, 0.92, 0.0), v(0.055, 0.92, 0.27), 0.015),
            block(v(0.0, 0.92, -0.22), v(0.86, 0.90, 0.03), 0.01),
            shelf(0.07),
            shelf(0.62),
            shelf(1.18),
            block(v(0.0, 1.80, 0.0), v(0.97, 0.07, 0.31), 0.03),
        ],
        0.0,
    )
    .lumpy(0.05, 0.010, 4);
    let books = |tone: i32| {
        let mut all = Vec::new();
        for s in 0..3 {
            let mut x = -0.78f32;
            let mut i = 0;
            while x < 0.72 {
                let h = |k: i32| hash(i * 3 + s * 41, k, 6);
                let wide = 0.030 + h(1) * 0.035;
                let tall = 0.16 + h(2) * 0.07;
                let base = [0.105, 0.655, 1.215][s as usize];
                if i % 3 == tone && h(3) > 0.12 {
                    let lean = if h(4) > 0.8 { 0.2 } else { 0.0 };
                    all.push(block(v(0.0, tall, 0.0), v(wide * 0.92, tall, 0.15), 0.012).rz(lean).moved(v(
                        x + wide,
                        base,
                        0.05 + h(5) * 0.04,
                    )));
                }
                x += wide * 2.0 + 0.008;
                i += 1;
            }
        }
        // And some lying on top.
        all.push(
            block(v(-0.45 + tone as f32 * 0.36, 1.92 + tone as f32 * 0.02, 0.02), v(0.17, 0.05, 0.12), 0.014)
                .ry(tone as f32 * 0.5),
        );
        join(all, 0.0)
    };
    let hide =
        |c: [f32; 3]| Paint { base: c, alt: c.map(|x| x * 0.65), ..LEATHER }.edge([0.62, 0.48, 0.28], 0.6);
    Model::prop("bookcase")
        .with(frame, PLANK, 0.028, 900)
        .with(books(0), hide([0.44, 0.10, 0.075]), 0.017, 900)
        .with(books(1), hide([0.10, 0.23, 0.215]), 0.017, 900)
        .with(books(2), hide([0.38, 0.27, 0.115]), 0.017, 900)
}

fn lectern() -> Model {
    let stand = join(
        [
            drum(v(0.0, 0.06, 0.0), 0.06, 0.30, 0.24, 0.02),
            limb(v(0.0, 0.08, 0.0), v(0.0, 0.95, 0.0), 0.060, 0.050),
            ball(v(0.0, 0.50, 0.0), 0.095),
            block(Vec3::ZERO, v(0.36, 0.030, 0.26), 0.015).rx(0.45).moved(v(0.0, 1.02, 0.0)),
        ],
        0.03,
    );
    let page = |s: f32| {
        egg(Vec3::ZERO, v(0.165, 0.030, 0.205))
            .moved(v(0.155 * s, 0.050, 0.0))
            .rx(0.45)
            .moved(v(0.0, 1.02, 0.0))
    };
    Model::prop("lectern")
        .with(stand, PLANK, 0.017, 1000)
        .with(
            page(1.0).and(&page(-1.0), 0.01),
            Paint { base: [0.70, 0.60, 0.42], alt: [0.58, 0.48, 0.33], ..LINEN },
            0.013,
            400,
        )
        .with(
            limb(v(0.42, 1.02, 0.0), v(0.42, 1.20, 0.0), 0.035, 0.030),
            Paint { base: [0.72, 0.64, 0.46], ..BONE },
            0.012,
            200,
        )
        .with(egg(v(0.42, 1.27, 0.0), v(0.018, 0.045, 0.018)), ember([1.0, 0.62, 0.20]), 0.007, 120)
}

fn rat() -> Model {
    let body = join(
        [
            egg(v(0.0, 0.085, -0.05), v(0.075, 0.078, 0.125)),
            egg(v(0.0, 0.090, 0.095), v(0.045, 0.045, 0.075)),
            limb(v(0.0, 0.085, 0.13), v(0.0, 0.070, 0.20), 0.030, 0.012),
            egg(v(0.034, 0.140, 0.085), v(0.022, 0.026, 0.008)).both(),
            limb(v(0.045, 0.04, 0.05), v(0.050, 0.008, 0.075), 0.014, 0.009).both(),
            limb(v(0.055, 0.04, -0.09), v(0.060, 0.008, -0.05), 0.020, 0.010).both(),
        ],
        0.028,
    )
    .lumpy(0.02, 0.005, 3);
    let tail = chain(
        &[
            (v(0.0, 0.06, -0.16), 0.014),
            (v(0.03, 0.02, -0.26), 0.011),
            (v(-0.03, 0.014, -0.36), 0.008),
            (v(0.03, 0.012, -0.46), 0.003),
        ],
        0.01,
    );
    let fur = Paint { base: [0.33, 0.245, 0.19], alt: [0.22, 0.165, 0.135], ..LEATHER };
    let pink = Paint { base: [0.62, 0.36, 0.31], alt: [0.50, 0.27, 0.24], ..HIDE };
    // Twice the size a rat should be. That is what they are fed on.
    let big = 1.75;
    Model::prop("rat").with(body.sized(big), fur, 0.014, 650).with(tail.sized(big), pink, 0.012, 200).with(
        egg(v(0.020, 0.105, 0.150), Vec3::splat(0.0085)).both().sized(big),
        ember([0.9, 0.12, 0.03]),
        0.006,
        90,
    )
}

/// What the rats are after.
fn cheese() -> Model {
    let barrel = drum(v(0.0, 0.34, 0.0), 0.34, 0.27, 0.27, 0.05).worn(0.05, |p| {
        let a = p.z.atan2(p.x);
        ((a * 7.0).sin().abs() * -0.012 + 0.012) + (p.y - 0.34).powi(2) * 0.30
    });
    let hoops = join([0.16f32, 0.52].map(|y| hoop(v(0.0, y, 0.0), 0.292, Vec2::new(0.022, 0.034))), 0.0);
    let meat = join(
        [
            limb(v(-0.10, 0.74, 0.04), v(0.17, 0.78, -0.05), 0.105, 0.060),
            bone(v(0.17, 0.78, -0.05), v(0.36, 0.81, -0.10), 0.030),
        ],
        0.02,
    );
    Model::prop("larder").with(barrel, PLANK, 0.024, 600).with(hoops, RUSTED, 0.016, 400).with(
        meat,
        Paint { base: [0.55, 0.19, 0.13], alt: [0.42, 0.12, 0.09], ..GORE },
        0.018,
        400,
    )
}

/// The Heart: as large as a cart, and still attached to everything.
fn great_heart() -> Model {
    let muscle = join(
        [
            egg(v(0.06, 0.0, 0.0), v(0.74, 0.96, 0.66)).rz(0.42),
            egg(v(-0.42, 0.56, 0.05), v(0.48, 0.46, 0.44)),
            egg(v(0.44, 0.58, 0.0), v(0.46, 0.44, 0.42)),
        ],
        0.20,
    )
    .worn(0.09, |p| {
        // Fibres wind round it.
        let a = p.z.atan2(p.x);
        let fibre = ((a * 9.0 + p.y * 5.0 + noise(p * 2.0, 4) * 3.0).sin() * 0.5 + 0.5) * 0.030;
        let split = 1.0 - ((p.x * 0.8 + p.y * 0.35 + noise(p * 1.6, 6) * 0.18).abs() / 0.10).min(1.0);
        fibre + split * 0.06 * f32::from(u8::from(p.z > 0.0)) + rough(p * 7.0, 5) * 0.015
    });
    let pipe = |points: &[(Vec3, f32)]| chain(points, 0.08);
    let tubes = join(
        [
            pipe(&[
                (v(0.05, 0.75, 0.0), 0.20),
                (v(0.10, 1.25, 0.0), 0.19),
                (v(-0.25, 1.55, -0.05), 0.17),
                (v(-0.62, 1.30, -0.10), 0.15),
                (v(-0.95, 0.60, -0.25), 0.10),
                (v(-1.15, -0.65, -0.35), 0.07),
            ]),
            pipe(&[
                (v(0.45, 0.85, 0.0), 0.15),
                (v(0.72, 1.20, 0.05), 0.13),
                (v(1.02, 0.65, 0.15), 0.10),
                (v(1.15, -0.70, 0.30), 0.06),
            ]),
            pipe(&[
                (v(-0.30, 0.90, 0.20), 0.12),
                (v(-0.38, 1.20, 0.40), 0.10),
                (v(-0.55, 0.85, 0.75), 0.075),
                (v(-0.60, -0.70, 0.95), 0.05),
            ]),
            pipe(&[(v(0.30, 0.80, -0.25), 0.12), (v(0.45, 1.10, -0.55), 0.09), (v(0.55, -0.70, -1.0), 0.05)]),
        ],
        0.05,
    )
    .lumpy(0.10, 0.018, 9);
    let veins = join(
        (0..12).map(|i| {
            let a = i as f32 * 0.55 + 0.2;
            let at = |y: f32, w: f32| {
                let r = (1.0 - (y * 0.86).powi(2)).max(0.05).sqrt();
                let b = a + (y * 3.0 + i as f32).sin() * 0.35;
                v(b.cos() * r * 0.78 + y * -0.20 + 0.03, y, b.sin() * r * 0.68) * w
            };
            chain(
                &[
                    (at(0.55, 1.03), 0.034),
                    (at(0.15, 1.05), 0.028),
                    (at(-0.30, 1.05), 0.020),
                    (at(-0.70, 1.0), 0.008),
                ],
                0.03,
            )
        }),
        0.01,
    );
    let flesh = Paint { base: [0.56, 0.070, 0.055], alt: [0.38, 0.035, 0.040], ..GORE }
        .edge([0.85, 0.24, 0.17], 0.6)
        .deep([0.10, 0.004, 0.008]);
    Model::prop("great_heart")
        .with(muscle, flesh, 0.035, 4200)
        .with(tubes, Paint { base: [0.45, 0.13, 0.12], alt: [0.30, 0.07, 0.085], ..flesh }, 0.030, 2600)
        .with(veins, ember([0.95, 0.10, 0.03]), 0.020, 1400)
}

/// Three tiles across: steps, claws of iron, and a gutter for what drips.
fn plinth() -> Model {
    let steps = Form::new(v(-3.0, 0.0, -3.0), v(3.0, 0.95, 3.0), |p| {
        let q = Vec2::new(p.x, p.z);
        let oct = q.abs().max_element().max((q.x.abs() + q.y.abs()) * std::f32::consts::FRAC_1_SQRT_2 * 1.06);
        let ring = |r: f32, h: f32| (oct - r).max(p.y - h);
        let a = (q.y.atan2(q.x) / TAU * 32.0).fract();
        let joint = (1.0 - (a.min(1.0 - a) / 0.12).min(1.0)) * 0.025;
        let stair = ring(2.92, 0.22).min(ring(2.42, 0.46)).min(ring(1.95, 0.70));
        let bowl = (q.length() - 1.45).max(0.42 - p.y);
        let cut = stair.max(-bowl);
        (cut + joint + rough(p * 4.0, 3) * 0.02) * 0.40
    });
    let ribs_ = join(
        (0..8).map(|i| {
            chain(
                &[
                    (v(1.95, 0.55, 0.0), 0.17),
                    (v(2.10, 1.25, 0.0), 0.125),
                    (v(1.80, 2.00, 0.0), 0.085),
                    (v(1.22, 2.45, 0.0), 0.018),
                ],
                0.06,
            )
            .and(&ball(v(1.98, 0.62, 0.0), 0.25), 0.05)
            .ry(i as f32 * TAU / 8.0 + TAU / 16.0)
        }),
        0.0,
    )
    .lumpy(0.12, 0.030, 6);
    let blood = drum(v(0.0, 0.50, 0.0), 0.05, 1.44, 1.44, 0.02).worn(0.02, |p| rough(p * 3.0, 4) * 0.015);
    let runes = join(
        (0..16).map(|i| {
            block(v(2.18, 0.475, 0.0), v(0.10, 0.018, 0.045 + 0.03 * (i % 3) as f32), 0.008)
                .ry(i as f32 * TAU / 16.0)
        }),
        0.0,
    );
    let red = Paint { base: [0.62, 0.030, 0.020], alt: [0.45, 0.016, 0.014], rough: 0.12, ..GORE };
    Model::prop("plinth")
        .with(steps, CAP, 0.055, 4200)
        .with(ribs_, Paint { base: [0.34, 0.30, 0.29], alt: [0.24, 0.21, 0.21], ..STEEL }, 0.040, 2600)
        .with(blood, red, 0.05, 500)
        .with(runes, ember([1.0, 0.20, 0.06]), 0.02, 500)
}

/// Where the hired help climbs out of. Three tiles across.
fn portal() -> Model {
    let ring = Form::new(v(-2.95, -0.4, -2.95), v(2.95, 0.75, 2.95), |p| {
        let q = Vec2::new(p.x, p.z);
        let r = q.length();
        let a = (q.y.atan2(q.x) / TAU * 20.0).fract();
        let joint = (1.0 - (a.min(1.0 - a) / 0.07).min(1.0)) * 0.07;
        let kerb =
            (r - 2.85).max(p.y - 0.34 - hash((q.y.atan2(q.x) / TAU * 20.0).floor() as i32, 1, 3) * 0.16);
        (kerb.max(1.95 - r) + joint + rough(p * 3.6, 5) * 0.04) * 0.55
    });
    let horns = join(
        (0..5).map(|i| {
            chain(
                &[
                    (v(2.45, 0.2, 0.0), 0.27),
                    (v(2.75, 0.95, 0.0), 0.20),
                    (v(2.55, 1.75, 0.0), 0.12),
                    (v(2.00, 2.25, 0.0), 0.02),
                ],
                0.08,
            )
            .ry(i as f32 * TAU / 5.0 + 0.32)
        }),
        0.0,
    )
    .worn(0.03, |p| ((p.y * 16.0).sin() * 0.5 + 0.5) * 0.022);
    let swirl = Form::new(v(-2.0, -0.35, -2.0), v(2.0, 0.2, 2.0), |p| {
        let q = Vec2::new(p.x, p.z);
        let r = q.length();
        let arm = (q.y.atan2(q.x) * 3.0 + r * 4.2).sin();
        let top = -0.30 + r * 0.14 + arm * 0.05;
        (p.y - top).max(r - 1.99).max(-0.35 - p.y).max(0.12 - arm - 0.5) * 0.5
    });
    let dark = Form::new(v(-2.0, -0.4, -2.0), v(2.0, 0.05, 2.0), |p| {
        let r = Vec2::new(p.x, p.z).length();
        (p.y + 0.33 - r * 0.14).max(r - 2.0).max(-0.39 - p.y) * 0.7
    });
    Model::prop("portal")
        .with(ring, CRAG, 0.050, 2600)
        .with(horns, BONE, 0.035, 1500)
        .with(dark, ember([0.10, 0.015, 0.20]), 0.07, 300)
        .with(swirl, ember([0.42, 0.13, 0.95]), 0.035, 1500)
}

/// Where the heroes come from: a rope, a hole and daylight.
fn way_in() -> Model {
    let steps = join(
        (0..5).map(|i| {
            block(v(0.0, 0.10 + i as f32 * 0.19, 0.55 - i as f32 * 0.32), v(0.72, 0.13, 0.22), 0.03)
        }),
        0.0,
    )
    .lumpy(0.09, 0.03, 4);
    let posts = join(
        [
            block(v(0.84, 0.95, -0.80), v(0.12, 0.95, 0.12), 0.03),
            block(v(-0.84, 0.95, -0.80), v(0.12, 0.95, 0.12), 0.03),
            block(v(0.0, 1.95, -0.80), v(1.0, 0.13, 0.15), 0.04),
        ],
        0.0,
    )
    .lumpy(0.08, 0.02, 7);
    let day = block(v(0.0, 1.35, -0.86), v(0.70, 0.50, 0.03), 0.01);
    Model::prop("way_in").with(steps, CAP, 0.035, 900).with(posts, PLANK, 0.030, 600).with(
        day,
        ember([0.55, 0.75, 0.95]),
        0.04,
        100,
    )
}

fn boulder() -> Model {
    let stone = ball(Vec3::ZERO, 0.74).worn(0.08, |p| {
        let (near, next, id) = cells(p * 2.0, 5);
        (1.0 - ((next - near) / 0.10).min(1.0)) * 0.035 + id * 0.05
    });
    Model::prop("boulder").with(stone, PEBBLE, 0.040, 1100)
}

fn vent() -> Model {
    let mouth = Form::new(v(-0.62, 0.0, -0.62), v(0.62, 0.36, 0.62), |p| {
        let r = Vec2::new(p.x, p.z).length();
        let cone = (r - 0.60 + p.y * 0.75).max(p.y - 0.32);
        (cone.max(0.24 + p.y * 0.1 - r) + rough(p * 5.0, 6) * 0.05) * 0.6
    });
    Model::prop("vent").with(mouth, CRAG, 0.028, 800).with(
        drum(v(0.0, 0.10, 0.0), 0.04, 0.27, 0.27, 0.02),
        ember([1.0, 0.36, 0.05]),
        0.03,
        120,
    )
}

fn pickaxe() -> Model {
    let haft = limb(v(0.0, -0.30, 0.0), v(0.0, 0.62, 0.0), 0.024, 0.021);
    let head = chain(
        &[
            (v(0.0, 0.50, -0.40), 0.007),
            (v(0.0, 0.60, -0.18), 0.030),
            (v(0.0, 0.62, 0.0), 0.046),
            (v(0.0, 0.60, 0.18), 0.030),
            (v(0.0, 0.50, 0.40), 0.007),
        ],
        0.01,
    )
    .stretched(v(0.75, 1.0, 1.0));
    Model::prop("Pickaxe").with(haft, PLANK, 0.012, 200).with(head, RUSTED, 0.012, 420)
}

fn banner() -> Model {
    let pole = limb(v(0.0, 0.0, 0.0), v(0.0, 3.2, 0.0), 0.045, 0.035)
        .and(&limb(v(-0.55, 2.95, 0.0), v(0.55, 2.95, 0.0), 0.030, 0.030), 0.02);
    let flag = Form::new(v(-0.52, 1.15, -0.14), v(0.52, 2.96, 0.14), |p| {
        let fold = (p.x * 9.0 + p.y * 1.3).sin() * 0.05 * (2.96 - p.y);
        let tail = 1.35 + ((p.x * 6.2).abs().fract() - 0.5).abs() * 0.5 + rough(p * 8.0, 4) * 0.06;
        ((p.z - fold).abs() - 0.014).max(p.x.abs() - 0.48).max(tail - p.y) * 0.6
    });
    let red = cloth([0.58, 0.055, 0.040]);
    Model::prop("war_banner")
        .with(pole, PLANK, 0.022, 300)
        .with(flag, red, 0.024, 1200)
        .with(skull().sized(2.0).moved(v(0.0, 3.12, 0.0)), BONE, 0.020, 600)
        .with(ribs(1.2).sized(0.9).moved(v(0.0, 0.72, 0.10)), BONE, 0.012, 900)
}

fn hoard(name: &str, count: i32, wide: f32, seed: u32) -> Model {
    let gold = Paint { base: [0.95, 0.66, 0.18], alt: [0.80, 0.48, 0.10], ..ORE };
    let mound = egg(v(0.0, -0.02, 0.0), v(wide, wide * 0.52, wide))
        .within(&block(v(0.0, 0.5, 0.0), v(1.0, 0.5, 1.0), 0.0))
        .worn(0.05, |p| {
            let (near, _, id) = cells(p * 11.0, 4);
            (id - 0.5) * 0.05 - near * 0.03
        });
    let coins = join(
        (0..count).map(|i| {
            let h = |k| hash(i, k, seed);
            let a = i as f32 * 2.4;
            let r = ((i as f32 + 0.5) / count as f32).sqrt() * wide * 1.12;
            let up = ((1.0 - (r / wide).powi(2)).max(0.0)).sqrt() * wide * 0.52;
            drum(Vec3::ZERO, 0.013, 0.062, 0.062, 0.005)
                .rx((h(2) - 0.5) * 1.6)
                .rz((h(3) - 0.5) * 1.6)
                .moved(v(a.sin() * r, up + 0.012, a.cos() * r))
        }),
        0.0,
    );
    let jewels = |k: i32| {
        join(
            (0..if wide > 0.6 { 4 } else { 2 }).map(|i| {
                let a = i as f32 * 1.7 + k as f32 * 2.1;
                let r = wide * 0.55;
                egg(Vec3::ZERO, v(0.055, 0.045, 0.055)).moved(v(a.sin() * r, wide * 0.45, a.cos() * r))
            }),
            0.0,
        )
    };
    let mut m = Model::prop(name)
        .with(mound, gold, 0.028, if wide > 0.6 { 1100 } else { 600 })
        .with(coins, gold, 0.013, count as usize * 34)
        .with(jewels(0), ember([0.75, 0.03, 0.06]), 0.014, 220)
        .with(jewels(1), ember([0.05, 0.42, 0.50]), 0.014, 220);
    if wide > 0.6 {
        let cup = join(
            [
                drum(v(0.0, 0.03, 0.0), 0.02, 0.10, 0.08, 0.01),
                limb(v(0.0, 0.03, 0.0), v(0.0, 0.20, 0.0), 0.025, 0.030),
                drum(v(0.0, 0.29, 0.0), 0.10, 0.06, 0.12, 0.02)
                    .cut(&drum(v(0.0, 0.33, 0.0), 0.10, 0.05, 0.10, 0.02), 0.01),
            ],
            0.015,
        )
        .rz(0.5)
        .moved(v(0.30, 0.33, 0.30));
        m = m.with(cup, gold, 0.013, 700);
    }
    m
}

/// An imp: mostly ears and grievance.
fn imp() -> Model {
    let body = join(
        [
            trunk(0.92),
            egg(v(0.0, 1.16, 0.055), v(0.150, 0.150, 0.125)),
            egg(v(0.0, 1.50, -0.08), v(0.16, 0.10, 0.08)),
        ],
        0.05,
    )
    .lumpy(0.06, 0.006, 3);
    let head = join(
        [
            egg(v(0.0, 0.140, -0.010), v(0.098, 0.092, 0.105)),
            // Brows, jowls, and a nose to look down.
            limb(v(0.012, 0.165, 0.088), v(0.074, 0.190, 0.058), 0.018, 0.014).both(),
            egg(v(0.036, 0.075, 0.050), v(0.046, 0.044, 0.050)).both(),
            chain(
                &[
                    (v(0.0, 0.140, 0.085), 0.018),
                    (v(0.0, 0.110, 0.150), 0.021),
                    (v(0.0, 0.078, 0.162), 0.013),
                ],
                0.02,
            ),
            limb(v(0.0, 0.035, 0.055), v(0.0, 0.000, 0.085), 0.030, 0.018),
            limb(v(0.0, -0.02, -0.02), v(0.0, 0.08, -0.02), 0.052, 0.050),
        ],
        0.026,
    )
    .cut(&egg(v(0.036, 0.142, 0.096), v(0.022, 0.017, 0.022)).both(), 0.010)
    .cut(&egg(v(0.0, 0.052, 0.090), v(0.050, 0.011, 0.040)), 0.006)
    .lumpy(0.03, 0.003, 5);
    let ear = Form::new(v(0.06, 0.06, -0.10), v(0.36, 0.34, 0.10), |p| {
        // A leaf, cupped forwards.
        let t = ((p.x - 0.08) / 0.27).clamp(0.0, 1.0);
        let c = v(0.08 + 0.27 * t, 0.135 + 0.135 * t * t, -0.02 - 0.05 * t);
        let wide = 0.062 * ((t * PI * 0.86 + 0.32).sin()).max(0.03);
        let q = p - c;
        let cup = (q.y / wide.max(0.01)).powi(2) * 0.014;
        let d = Vec2::new(q.y.abs() - wide, (q.z + cup).abs() - 0.008).max_element();
        d.max(p.x - 0.35).max(0.08 - p.x) * 0.6
    })
    .both();
    let horns = chain(
        &[(v(0.050, 0.205, 0.020), 0.018), (v(0.068, 0.262, 0.020), 0.013), (v(0.056, 0.310, 0.045), 0.003)],
        0.01,
    )
    .both();
    let fangs = join(
        [
            limb(v(0.030, 0.044, 0.096), v(0.034, 0.078, 0.104), 0.0085, 0.002).both(),
            limb(v(0.012, 0.058, 0.108), v(0.012, 0.040, 0.110), 0.006, 0.002).both(),
        ],
        0.0,
    );
    let (hand, nails) = claw(1.55, 0.05);
    let tail = chain(
        &[
            (v(0.0, 1.00, -0.10), 0.034),
            (v(0.05, 0.82, -0.28), 0.024),
            (v(-0.03, 0.70, -0.46), 0.017),
            (v(0.04, 0.80, -0.62), 0.010),
        ],
        0.03,
    )
    .and(&egg(v(0.05, 0.84, -0.66), v(0.045, 0.060, 0.016)), 0.01);
    let satchel = egg(v(0.17, 1.03, -0.02), v(0.075, 0.10, 0.10)).lumpy(0.06, 0.010, 7);
    let strap = hoop(Vec3::ZERO, 0.205, Vec2::new(0.012, 0.022))
        .stretched(v(1.0, 1.0, 0.82))
        .rz(0.85)
        .moved(v(0.0, 1.30, 0.0));
    let size = 1.85;
    Model::figure("Imp")
        .pair(&leg(0.074, 0.050).lumpy(0.045, 0.006, 5), HIDE, &LEG_L, FAIR, 520)
        .pair(&bare(1.30), HIDE, &FOOT_L, FAIR, 420)
        .add(body, HIDE, on(&TRUNK), FAIR, 1300)
        .pair(&arm(0.056, 0.050).lumpy(0.04, 0.007, 8), HIDE, &ARM_L, FAIR, 520)
        .pair(&hand, HIDE, &["hand.l", "wrist.l"], FAIR, 560)
        .pair(&nails, NAIL, &["hand.l"], 0.006, 200)
        .add(head_at(&head, size), HIDE, on(&["head"]), FAIR, 1900)
        .add(head_at(&ear, size), HIDE, on(&["head"]), FAIR, 700)
        .add(head_at(&horns, size), NAIL, on(&["head"]), 0.008, 300)
        .add(head_at(&fangs, size), BONE, on(&["head"]), 0.006, 240)
        .add(
            head_at(&egg(v(0.036, 0.142, 0.086), Vec3::splat(0.0155)).both(), size),
            ember([1.0, 0.72, 0.10]),
            on(&["head"]),
            FINE,
            200,
        )
        .add(tail, HIDE, on(&["hips"]), FAIR, 500)
        .add(satchel.and(&strap, 0.01), LEATHER, on(&["hips", "spine", "chest"]), FAIR, 600)
        .add(
            Drape {
                top: (1.05, 0.165),
                foot: (0.62, 0.21),
                folds: 5.0,
                rags: 0.45,
                seed: 22,
                ..Drape::SKIRT
            }
            .hang(),
            Paint { stain: BLOOD, stained: 0.3, ..cloth([0.30, 0.235, 0.15]) },
            on(&["hips", "skirt.f", "skirt.b", "upperleg.l", "upperleg.r"]),
            FAIR,
            600,
        )
}

/// The hand that does all this. Four ways of holding it. Palm down, fingers
/// towards -z, about a metre long.
fn hands() -> Vec<Model> {
    // For each finger: how far each of its three joints curls, in radians.
    let poses: [(&str, [f32; 5], f32); 4] = [
        ("hand_open", [0.16, 0.10, 0.14, 0.22, 0.10], 1.0),
        ("hand_point", [0.05, 1.25, 1.35, 1.40, 0.75], 0.6),
        ("hand_grip", [0.80, 0.86, 0.92, 0.95, 0.55], 0.75),
        ("hand_cast", [-0.22, -0.30, -0.26, -0.18, -0.20], 1.45),
    ];
    poses
        .into_iter()
        .map(|(name, curl, spread)| {
            let palm = join(
                [
                    block(v(0.0, 0.0, 0.02), v(0.21, 0.075, 0.22), 0.07),
                    egg(v(-0.15, -0.045, 0.06), v(0.085, 0.075, 0.15)),
                    egg(v(0.14, -0.035, 0.10), v(0.080, 0.065, 0.15)),
                    limb(v(0.0, 0.0, 0.20), v(0.0, 0.02, 0.62), 0.105, 0.125),
                ],
                0.07,
            );
            let mut flesh = vec![palm];
            let mut horn = Vec::new();
            let mut cord = Vec::new();
            for (i, curl) in curl.into_iter().enumerate() {
                let thumb = i == 4;
                let (root, side, long) = if thumb {
                    (v(-0.19, -0.02, 0.05), -0.95 * spread.max(0.7), 0.86)
                } else {
                    let x = -0.150 + i as f32 * 0.100;
                    (v(x, 0.005, -0.19), (x + 0.0) * 1.1 * spread, [0.96, 1.08, 1.0, 0.80][i])
                };
                let mut at = root;
                let mut bend = curl * 0.6;
                let mut points = vec![(at, if thumb { 0.066 } else { 0.058 })];
                for (k, l) in [0.21f32, 0.155, 0.115].into_iter().enumerate() {
                    let flat = v(side.sin(), 0.0, -side.cos());
                    let dir = flat * bend.cos() - Vec3::Y * bend.sin();
                    at += dir * l * long;
                    points.push((at, [0.054, 0.044, 0.032][k] * if thumb { 1.15 } else { 1.0 }));
                    // Knuckles.
                    if k < 2 {
                        flesh.push(egg(at + v(0.0, 0.012, 0.0), Vec3::splat([0.062, 0.050][k])));
                    }
                    if k == 2 {
                        horn.push(limb(
                            at - dir * 0.03 + v(0.0, 0.012, 0.0),
                            at + dir * 0.115 - v(0.0, 0.03, 0.0),
                            0.027,
                            0.004,
                        ));
                    }
                    bend += curl;
                }
                flesh.push(chain(&points, 0.02));
                if !thumb {
                    cord.push(limb(root + v(0.0, 0.062, 0.02), v(root.x * 0.5, 0.080, 0.24), 0.014, 0.010));
                }
            }
            flesh.push(join(cord, 0.0));
            let skin = join(flesh, 0.030).worn(0.02, |p| {
                let wrinkle = ((p.z * 46.0 + noise(p * 9.0, 3) * 2.0).sin() * 0.5 + 0.5).powi(3) * 0.004;
                wrinkle + (rough(p * 14.0, 6) + 0.3).max(0.0) * 0.006
            });
            let cuff = join(
                [
                    hoop(v(0.0, 0.0, 0.0), 0.150, Vec2::new(0.035, 0.080))
                        .rx(PI * 0.5)
                        .moved(v(0.0, 0.015, 0.56)),
                    join(
                        (0..9).map(|i| {
                            let a = i as f32 * TAU / 9.0;
                            limb(
                                v(a.cos() * 0.16, a.sin() * 0.16, 0.0),
                                v(a.cos() * 0.27, a.sin() * 0.27, 0.03),
                                0.026,
                                0.002,
                            )
                        }),
                        0.0,
                    )
                    .moved(v(0.0, 0.015, 0.56)),
                ],
                0.01,
            );
            let ring =
                hoop(Vec3::ZERO, 0.056, Vec2::new(0.014, 0.024)).rx(PI * 0.5).moved(v(0.050, 0.0, -0.26));
            Model::prop(name)
                .with(skin, HAND, 0.016, 4200)
                .with(join(horn, 0.0), NAIL, 0.009, 700)
                .with(cuff, RUSTED, 0.015, 1100)
                .with(ring, ORE, 0.009, 260)
        })
        .collect()
}
