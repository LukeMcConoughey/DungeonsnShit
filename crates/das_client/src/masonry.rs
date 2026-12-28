//! Decides which sculpted piece goes where: turns a grid of tiles into walls,
//! floors, corners and clutter. Pure and repeatable, so breaking a wall only
//! changes its surroundings.
//!
//! The camera always looks north, so walls on the near side of a room are sunk
//! until only a kerb shows, and nothing ever hides the action.

use crate::library::{paint, surface};
use bevy::prelude::*;
use das_art::{Pack, Shape};
use das_worldgen::{Tile, TileMap};

/// How tall each kind of wall piece is. The rest of it stands below the floor.
const FULL: f32 = 2.9;
const LOW: f32 = 1.72;
const SILL: f32 = 0.70;
const POST: f32 = 3.07;
pub const TALL: f32 = 2.75;
const MIDDLE: f32 = 1.5;
const KERB: f32 = 0.34;
pub const WATER_DEPTH: f32 = 0.42;

/// What a room is for, which decides what lies around in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Passage,
    Hall,
    Crypt,
    Store,
    Shrine,
    Ruin,
    Hoard,
}

pub struct Placed {
    pub prop: &'static str,
    pub at: Transform,
}

/// Something that burns without being a full light source.
pub struct Candle {
    pub at: Vec3,
    pub size: f32,
}

#[derive(Default)]
pub struct Plan {
    pub placed: Vec<Placed>,
    pub candles: Vec<Candle>,
}

/// Stable per-tile variation without storing anything. `salt` gives
/// independent values for the same tile.
pub fn vary(t: IVec2, salt: u32) -> f32 {
    let h = (t.x.wrapping_mul(73_856_093) ^ t.y.wrapping_mul(19_349_663)) as u32;
    let h = (h ^ salt.wrapping_mul(83_492_791)).wrapping_mul(2_654_435_761);
    let h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    ((h ^ (h >> 13)) >> 8 & 0xFFFF) as f32 / 65535.0
}

fn pick(from: &[&'static str], roll: f32) -> &'static str {
    from[((roll * from.len() as f32) as usize).min(from.len() - 1)]
}

/// Whether the tile is stone all the way up.
pub fn solid(map: &TileMap, t: IVec2) -> bool {
    matches!(map.get(t), Tile::Rock | Tile::Cracked)
}

/// How high the face of rock `t` towards `d` stands.
pub fn height(map: &TileMap, t: IVec2, d: IVec2) -> f32 {
    if d == IVec2::NEG_Y {
        return KERB;
    }
    let beyond = |n: i32| !solid(map, t - IVec2::Y * n);
    match (d.y, beyond(1), beyond(2)) {
        (1, true, _) => KERB,
        (1, _, true) => MIDDLE,
        (0, true, _) => KERB,
        (0, ..) => MIDDLE,
        _ => TALL,
    }
}

/// How far solid rock is drawn before it is lost in the dark.
const CRUST: i32 = 5;

/// The surface of the rock around a point outside the rooms, and how much light
/// reaches it. It stands as high as the walls it backs, and never so high that
/// it hides a floor behind it.
pub fn crust(map: &TileMap, p: Vec2) -> (f32, f32) {
    let home = p.floor().as_ivec2();
    let (mut sum, mut total, mut near) = (0.0, 0.0, f32::MAX);
    let mut limit = f32::MAX;
    for dy in -CRUST..=CRUST {
        for dx in -CRUST..=CRUST {
            let t = home + IVec2::new(dx, dy);
            if solid(map, t) {
                continue;
            }
            // From the point to the nearest part of that open tile.
            let to = p.clamp(t.as_vec2(), t.as_vec2() + 1.0) - p;
            let gap = to.length();
            near = near.min(gap);
            let toward = to.normalize_or_zero().y;
            let high = if toward > 0.6 {
                TALL
            } else if toward > -0.6 {
                MIDDLE
            } else {
                KERB
            };
            let weight = 1.0 / (0.05 + gap.powi(4));
            sum += high * weight;
            total += weight;
            if to.y <= 0.0 && to.x.abs() < 1.5 {
                limit = limit.min(KERB - 0.08 + to.y.abs() * 1.05);
            }
        }
    }
    if total == 0.0 {
        return (KERB, 0.0);
    }
    let lump = |size: f32, salt: u32| {
        let q = p * size;
        let (c, f) = (q.floor().as_ivec2(), q.fract_gl());
        let f = f * f * (Vec2::splat(3.0) - f * 2.0);
        let at = |x: i32, y: i32| vary(c + IVec2::new(x, y), salt);
        at(0, 0).lerp(at(1, 0), f.x).lerp(at(0, 1).lerp(at(1, 1), f.x), f.y)
    };
    let rough = ((lump(1.3, 21) - 0.6) * 0.42 + (lump(3.7, 22) - 0.5) * 0.20) * (near * 1.8).min(1.0);
    let light = (1.0 - near / (CRUST as f32 - 0.5)).clamp(0.0, 1.0);
    ((sum / total).min(limit) - 0.1 + rough - near * 0.12, light * light)
}

/// Corners of the rock to a metre.
pub const FACETS: i32 = 4;

/// Where a corner of the rock's grid really lies. Edges that meet a
/// floor stay put; the rest wander, or the grid would show.
pub fn stray(map: &TileMap, c: IVec2) -> Vec2 {
    let p = c.as_vec2() / FACETS as f32;
    let near = |d: IVec2| !solid(map, (p + d.as_vec2() * 0.2).floor().as_ivec2());
    if [IVec2::ONE, IVec2::NEG_ONE, IVec2::new(1, -1), IVec2::new(-1, 1)].into_iter().any(near) {
        return p;
    }
    p + Vec2::new(vary(c, 31) - 0.5, vary(c, 37) - 0.5) * 0.2
}

/// Plans tiles `min..max`. `faces` answers where torches hang.
pub fn plan(
    map: &TileMap,
    min: IVec2,
    max: IVec2,
    theme: &dyn Fn(IVec2) -> Theme,
    torch: &dyn Fn(IVec2, IVec2) -> bool,
) -> Plan {
    let mut plan = Plan::default();
    for y in min.y..max.y {
        for x in min.x..max.x {
            let t = IVec2::new(x, y);
            match map.get(t) {
                Tile::Rock | Tile::Cracked => {
                    for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                        if !solid(map, t + d) {
                            wall(&mut plan, map, t, d, theme(t + d), torch);
                        }
                    }
                    posts(&mut plan, map, t);
                }
                tile => {
                    ground(&mut plan, map, t, tile, theme(t), theme(block(t)));
                    if tile == Tile::Pillar {
                        pillar(&mut plan, t, theme(t));
                    } else if tile == Tile::Floor {
                        clutter(&mut plan, map, t, theme(t), torch);
                    }
                }
            }
        }
    }
    plan
}

fn yaw(d: IVec2) -> f32 {
    (d.x as f32).atan2(d.y as f32)
}

fn wall(
    plan: &mut Plan,
    map: &TileMap,
    t: IVec2,
    d: IVec2,
    theme: Theme,
    torch: &dyn Fn(IVec2, IVec2) -> bool,
) {
    let along = d.perp().abs();
    let high = height(map, t, d);
    let same =
        |t: IVec2| map.get(t) == Tile::Rock && !solid(map, t + d) && (height(map, t, d) - high).abs() < 0.01;
    let step = t.dot(along);
    // Pairs line up with even coordinates, wherever the run starts.
    let mate = if step.rem_euclid(2) == 0 { t + along } else { t - along };
    let paired = map.get(t) == Tile::Rock && same(mate);
    if paired && step.rem_euclid(2) == 1 {
        return;
    }
    let mut centre = t.as_vec2() + 0.5 + d.as_vec2() * 0.27;
    if paired {
        centre += along.as_vec2() * 0.5;
    }
    let lit = torch(t, d) || (paired && torch(mate, d));
    let (name, tall) = if map.get(t) == Tile::Cracked {
        ("wall_cracked", FULL)
    } else if high == TALL {
        (if paired { wall_kind(t, d, theme, lit) } else { "wall_half" }, FULL)
    } else if high == MIDDLE {
        (if paired { "wall_low" } else { "wall_low_half" }, LOW)
    } else if paired {
        (pick(&["kerb_a", "kerb_b"], vary(t, 12)), SILL)
    } else {
        ("kerb_half", SILL)
    };
    let rough = (vary(t, 3) - 0.5) * 0.05;
    plan.placed.push(Placed {
        prop: name,
        at: Transform::from_xyz(centre.x, high - tall + rough, centre.y)
            .with_rotation(Quat::from_rotation_y(yaw(d)))
            .with_scale(Vec3::new(1.004, 1.0, 1.0)),
    });
    if paired && high == TALL && !lit && matches!(name, "wall_a" | "wall_b" | "wall_c") {
        hangings(plan, t, centre, theme);
    }
}

fn wall_kind(t: IVec2, d: IVec2, theme: Theme, lit: bool) -> &'static str {
    let roll = vary(t, 11);
    let plain = pick(&["wall_a", "wall_b", "wall_c"], vary(t, 12));
    if lit || d.y != 1 {
        return plain;
    }
    let special: &[&'static str] = match theme {
        Theme::Crypt => &["wall_niches", "wall_bones", "wall_niches", "wall_mourner"],
        Theme::Store => &["wall_shackled", "wall_gate", "wall_buttress", "wall_shackled"],
        Theme::Hall => &["wall_buttress", "wall_mourner", "wall_gate", "wall_buttress"],
        Theme::Hoard => &["wall_bones", "wall_buttress", "wall_gate"],
        Theme::Shrine => &["wall_mourner", "wall_bones", "wall_buttress"],
        Theme::Ruin => &["wall_broken", "wall_broken", "wall_niches"],
        Theme::Passage => &["wall_niches", "wall_gate", "wall_shackled", "wall_broken"],
    };
    const OFTEN: f32 = 0.56;
    if roll < OFTEN { pick(special, roll / OFTEN) } else { plain }
}

/// What is left of the banners.
fn hangings(plan: &mut Plan, t: IVec2, centre: Vec2, theme: Theme) {
    let roll = vary(t, 23);
    let choice = match theme {
        Theme::Hall | Theme::Hoard | Theme::Ruin => "banner_a",
        Theme::Shrine | Theme::Crypt => "banner_b",
        _ => return,
    };
    if roll < 0.55 {
        plan.placed.push(Placed { prop: choice, at: Transform::from_xyz(centre.x, TALL - FULL, centre.y) });
    }
}

/// Fills the square gap where two walls meet at an inside corner.
fn posts(plan: &mut Plan, map: &TileMap, t: IVec2) {
    for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
        let open = t + IVec2::new(dx, dy);
        let (side, front) = (t + IVec2::X * dx, t + IVec2::Y * dy);
        if solid(map, open) || !solid(map, side) || !solid(map, front) {
            continue;
        }
        // `side` faces `open` along y, and `front` along x.
        let a = height(map, side, IVec2::Y * dy);
        let b = height(map, front, IVec2::X * dx);
        let high = a.max(b) + 0.12;
        let at = t.as_vec2() + 0.5 + Vec2::new(dx as f32, dy as f32) * 0.24;
        plan.placed.push(Placed {
            prop: "post",
            at: Transform::from_xyz(at.x, high - POST, at.y).with_rotation(quarter(t, 19)),
        });
    }
}

const PLAIN: [&str; 4] = ["slab_a", "slab_b", "slab_c", "slab_d"];
const WORN: [&str; 3] = ["worn_a", "worn_b", "worn_c"];
const DIRT: [&str; 3] = ["dirt_a", "dirt_b", "dirt_c"];
const WIDE: [&str; 3] = ["flag_a", "flag_b", "flag_c"];

/// One of the four ways a square piece can lie.
fn quarter(t: IVec2, salt: u32) -> Quat {
    Quat::from_rotation_y((vary(t, salt) * 4.0).floor() * std::f32::consts::FRAC_PI_2)
}

/// The corner of the even two-metre block a tile is in.
fn block(t: IVec2) -> IVec2 {
    t.map(|v| v.div_euclid(2) * 2)
}

fn ground(plan: &mut Plan, map: &TileMap, t: IVec2, tile: Tile, theme: Theme, shared: Theme) {
    let mid = t.as_vec2() + 0.5;
    if tile == Tile::Water {
        plan.placed.push(Placed {
            prop: pick(&DIRT, vary(t, 5)),
            at: Transform::from_xyz(mid.x, -WATER_DEPTH, mid.y).with_rotation(quarter(t, 6)),
        });
        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            if matches!(map.get(t + d), Tile::Floor | Tile::Pillar) {
                // The bank of the pool: a wall that ends just below the floor.
                let turn = Quat::from_rotation_y(yaw(-d));
                let c = mid + d.as_vec2() * 0.70;
                plan.placed.push(Placed {
                    prop: "bank",
                    at: Transform::from_xyz(c.x, -0.62 - 0.03, c.y).with_rotation(turn),
                });
            }
        }
        return;
    }
    // Two-metre slabs where a whole even block is floor.
    let base = block(t);
    // All four tiles have to agree, or one leaves a hole for a slab that never comes.
    let slab = match shared {
        Theme::Hall | Theme::Hoard | Theme::Shrine => 0.62,
        Theme::Crypt => 0.4,
        _ => 0.22,
    };
    let big = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(x, y)| {
        let q = base + IVec2::new(*x, *y);
        map.get(q) == Tile::Floor
            && [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y].iter().all(|d| map.get(q + *d) != Tile::Water)
    });
    let roll = vary(base, 41);
    if big && roll < slab {
        if t != base {
            return;
        }
        let name = if roll < 0.035 {
            "grate"
        } else if roll < 0.075 && matches!(shared, Theme::Shrine | Theme::Hall | Theme::Crypt) {
            "seal"
        } else if shared == Theme::Ruin || roll < 0.10 {
            "dirt_wide"
        } else {
            pick(&WIDE, vary(t, 5))
        };
        plan.placed.push(Placed {
            prop: name,
            at: Transform::from_xyz(base.x as f32 + 1.0, 0.0, base.y as f32 + 1.0)
                .with_rotation(quarter(t, 8)),
        });
        return;
    }
    // Damage and dirt come in patches rather than evenly.
    let patch = vary(t.map(|v| v.div_euclid(3)), 47) * 0.6 + vary(t, 48) * 0.4;
    let (worn, dirt) = match theme {
        Theme::Ruin => (0.75, 0.42),
        Theme::Crypt => (0.55, 0.25),
        Theme::Passage => (0.5, 0.3),
        _ => (0.3, 0.12),
    };
    let set: &[&'static str] = if patch < dirt {
        &DIRT
    } else if patch < worn {
        &WORN
    } else {
        &PLAIN
    };
    let settle = (vary(t, 9) - 0.6) * 0.03;
    plan.placed.push(Placed {
        prop: pick(set, vary(t, 5)),
        at: Transform::from_xyz(mid.x, settle, mid.y).with_rotation(quarter(t, 6)),
    });
}

/// Where a candle or a fire burns on a prop.
fn flames(prop: &str) -> &'static [(f32, f32, f32, f32)] {
    match prop {
        "candles_a" => &[(0.0, 0.34, 0.0, 0.5), (0.10, 0.22, 0.05, 0.35), (-0.08, 0.26, 0.07, 0.35)],
        "candles_b" => &[(0.0, 0.47, 0.0, 0.5)],
        "candelabrum" => &[(-0.22, 1.22, 0.0, 0.35), (0.0, 1.32, 0.0, 0.45), (0.22, 1.22, 0.0, 0.35)],
        "brazier" => &[(0.0, 0.86, 0.0, 2.0), (0.10, 0.84, 0.06, 1.5), (-0.09, 0.84, -0.05, 1.5)],
        _ => &[],
    }
}

fn stand(plan: &mut Plan, prop: &'static str, at: Transform) {
    plan.candles.extend(
        flames(prop)
            .iter()
            .map(|(x, y, z, size)| Candle { at: at.transform_point(Vec3::new(*x, *y, *z)), size: *size }),
    );
    plan.placed.push(Placed { prop, at });
}

/// Things that block the way. All are low enough to see over.
fn pillar(plan: &mut Plan, t: IVec2, theme: Theme) {
    let options: &[(&'static str, f32)] = match theme {
        Theme::Store => {
            &[("crates", 1.0), ("gibbet", 0.92), ("stocks", 0.9), ("crate", 1.15), ("coffin_up", 0.9)]
        }
        Theme::Crypt => &[
            ("tomb_effigy", 0.62),
            ("headstone", 0.95),
            ("coffin_up", 0.9),
            ("tomb_open", 0.62),
            ("angel", 1.0),
        ],
        Theme::Shrine => &[("angel", 1.0), ("brazier", 1.0), ("angel", 1.1)],
        Theme::Ruin => &[("column_low", 1.0), ("rubble", 1.25), ("column", 1.0), ("grave_cross", 1.0)],
        Theme::Hoard => &[("column", 1.0), ("angel", 1.0)],
        Theme::Hall | Theme::Passage => &[("column", 1.05), ("column", 1.0), ("column_low", 1.05)],
    };
    let (prop, size) = options[((vary(t, 61) * options.len() as f32) as usize).min(options.len() - 1)];
    let c = t.as_vec2() + 0.5;
    let turn = (vary(t, 62) - 0.5) * if prop.starts_with("column") { 6.0 } else { 0.5 };
    let at = Transform::from_xyz(c.x, 0.0, c.y)
        .with_rotation(Quat::from_rotation_y(turn))
        .with_scale(Vec3::splat(size));
    stand(plan, prop, at);
}

/// Small things gathered against the walls, where nobody trips over them.
fn clutter(plan: &mut Plan, map: &TileMap, t: IVec2, theme: Theme, torch: &dyn Fn(IVec2, IVec2) -> bool) {
    let sides = [IVec2::NEG_Y, IVec2::X, IVec2::NEG_X, IVec2::Y].map(|d| (d, solid(map, t + d)));
    let count = sides.iter().filter(|s| s.1).count();
    let Some((d, _)) = sides.into_iter().find(|s| s.1) else {
        // Out in the open, only what fell there.
        if vary(t, 77) < if theme == Theme::Passage { 0.0 } else { 0.022 } {
            let c = t.as_vec2() + 0.5;
            let prop = pick(&["bone_a", "skull", "bone_b", "ribcage"], vary(t, 78));
            let at =
                Transform::from_xyz(c.x, 0.015, c.y).with_rotation(Quat::from_rotation_y(vary(t, 79) * 6.0));
            stand(plan, prop, at);
        }
        return;
    };
    // Passages are too narrow to share, and near walls are too low to lean on.
    if count > 2 || (map.get(t + d) == Tile::Cracked) {
        return;
    }
    let corner = count == 2;
    if corner && sides[0].1 && !sides[3].1 && vary(t, 81) < 0.6 {
        // The web hangs between the walls on -x and -z.
        let turn = if sides[1].1 { -std::f32::consts::FRAC_PI_2 } else { 0.0 };
        let c = t.as_vec2() + 0.5;
        stand(plan, "web", Transform::from_xyz(c.x, 0.1, c.y).with_rotation(Quat::from_rotation_y(turn)));
    }
    let chance = match theme {
        Theme::Passage => 0.12,
        Theme::Hall => 0.24,
        Theme::Hoard | Theme::Store => 0.5,
        _ => 0.38,
    } * if corner { 1.9 } else { 1.0 };
    if vary(t, 71) > chance || torch(t + d, -d) {
        return;
    }
    // Name, scale, and how far it reaches out from the wall.
    type Item = (&'static str, f32, f32);
    const CANDLES: [Item; 4] = [
        ("candles_a", 1.0, 0.2),
        ("candles_b", 1.0, 0.2),
        ("candelabrum", 1.0, 0.25),
        ("candles_a", 1.25, 0.2),
    ];
    const BONES: [Item; 6] = [
        ("bone_heap", 0.95, 0.3),
        ("candles_b", 1.0, 0.2),
        ("skull", 1.0, 0.15),
        ("ribcage", 1.0, 0.2),
        ("bone_heap", 0.7, 0.3),
        ("pelvis", 1.0, 0.15),
    ];
    const CELLS: [Item; 7] = [
        ("crate", 0.85, 0.3),
        ("barrel", 0.0, 0.0),
        ("table", 0.8, 0.3),
        ("bone_heap", 0.7, 0.3),
        ("crates", 0.85, 0.3),
        ("rack", 0.62, 0.3),
        ("skull", 1.0, 0.15),
    ];
    const RICHES: [Item; 5] = [
        ("coins_b", 1.2, 0.25),
        ("coins_a", 1.2, 0.2),
        ("coins_b", 1.6, 0.3),
        ("bone_heap", 0.8, 0.3),
        ("candelabrum", 1.0, 0.25),
    ];
    const WRECK: [Item; 5] = [
        ("rubble", 1.0, 0.3),
        ("rubble", 0.7, 0.25),
        ("table", 0.8, 0.3),
        ("bone_heap", 0.7, 0.3),
        ("grave_cross", 0.8, 0.3),
    ];
    const GRAVES: [Item; 5] = [
        ("headstone", 0.85, 0.32),
        ("coffin", 0.62, 0.3),
        ("grave_cross", 0.9, 0.32),
        ("bone_heap", 0.9, 0.3),
        ("lid", 0.6, 0.3),
    ];
    let set: &[Item] = match theme {
        Theme::Shrine => &CANDLES,
        Theme::Crypt if vary(t, 72) < 0.3 => &CANDLES,
        Theme::Crypt => &GRAVES,
        Theme::Passage => &BONES,
        Theme::Store => &CELLS,
        Theme::Hoard => &RICHES,
        Theme::Hall if vary(t, 72) < 0.6 => &CANDLES,
        Theme::Hall => &BONES,
        Theme::Ruin => &WRECK,
    };
    let (prop, size, reach) = set[((vary(t, 74) * set.len() as f32) as usize).min(set.len() - 1)];
    if size == 0.0 {
        return;
    }
    let into: Vec2 = sides.iter().filter(|s| s.1).map(|(d, _)| d.as_vec2() * (0.44 - reach)).sum();
    let slide = d.as_vec2().perp() * (vary(t, 73) - 0.5) * if corner { 0.1 } else { 0.4 };
    let c = t.as_vec2() + 0.5 + into + slide;
    let turn = yaw(-d) + (vary(t, 75) - 0.5) * if reach > 0.28 { 0.5 } else { 1.6 };
    let at = Transform::from_xyz(c.x, 0.0, c.y)
        .with_rotation(Quat::from_rotation_y(turn))
        .with_scale(Vec3::splat(size));
    stand(plan, prop, at);
}

/// Geometry ready to become one mesh in the stone material.
#[derive(Default)]
pub struct Heap {
    pub shape: Shape,
    /// Linear paint with roughness.
    pub colors: Vec<[f32; 4]>,
    /// Kind of surface and light, then dryness.
    pub surface: Vec<[f32; 2]>,
}

/// Merges placed pieces and bakes soft shadow into their corners.
pub fn raise(pack: &Pack, map: &TileMap, plan: &Plan) -> Heap {
    let mut heap = Heap::default();
    let mut opened: std::collections::HashMap<&str, Shape> = std::collections::HashMap::new();
    for p in &plan.placed {
        let Some(prop) = pack.prop(p.prop) else {
            error!("no prop called {} in the art pack", p.prop);
            continue;
        };
        let mut shape = opened.entry(p.prop).or_insert_with(|| prop.shape.open()).clone();
        shape.transform(p.at.to_matrix());
        let tint = 0.84 + vary((p.at.translation.xz() * 2.0).as_ivec2(), 99) * 0.32;
        for ((at, c), s) in shape.positions.iter().zip(&shape.colors).zip(&shape.surface) {
            let (light, dry) = shade(map, Vec3::from(*at));
            let mut c = paint(*c);
            if s[0] != das_art::Matter::Ember as u8 {
                for v in &mut c[..3] {
                    *v *= tint;
                }
            }
            heap.colors.push(c);
            heap.surface.push([surface(*s, light), dry]);
        }
        heap.shape.append(&shape);
    }
    heap
}

/// How much light the walls around a point let in, and how dry it is.
fn shade(map: &TileMap, p: Vec3) -> (f32, f32) {
    let mut walls = 0.0;
    let mut wet = 0.0f32;
    for i in 0..8 {
        let a = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        for r in [0.35, 0.8] {
            let q = (p.xz() + a * r).floor().as_ivec2();
            if solid(map, q) {
                walls += 1.0 / 16.0;
            } else if map.get(q) == Tile::Water {
                wet += 1.0 / 16.0;
            }
        }
    }
    let low = 1.0 - (p.y / 1.3).clamp(0.0, 1.0);
    let light = (1.0 - walls * 0.85 * low).clamp(0.15, 1.0);
    (light, 1.0 - (wet * 1.6 * (1.0 - (p.y / 0.5).clamp(0.0, 1.0))).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_rules::ContentDb;
    use std::collections::HashSet;

    #[test]
    fn every_piece_used_is_in_the_pack() {
        let pack = Pack::decode(include_bytes!("../../../assets/art.pack")).expect("a readable pack");
        let db = ContentDb::embedded().expect("valid content");
        let all = [
            Theme::Passage,
            Theme::Hall,
            Theme::Crypt,
            Theme::Store,
            Theme::Shrine,
            Theme::Ruin,
            Theme::Hoard,
        ];
        let mut used = HashSet::new();
        for (seed, theme) in all.into_iter().enumerate() {
            let floor = das_worldgen::generate(&db.biomes[0], seed as u64, 2);
            let size = IVec2::new(floor.map.width, floor.map.height);
            let plan = plan(&floor.map, IVec2::ZERO, size, &|_| theme, &|_, _| false);
            used.extend(plan.placed.iter().map(|p| p.prop));
        }
        let missing: Vec<_> = used.iter().filter(|n| pack.prop(n).is_none()).collect();
        assert!(missing.is_empty(), "not in the pack: {missing:?}");
    }
}
