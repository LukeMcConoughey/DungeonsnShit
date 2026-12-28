//! Decides which modelled piece goes where: turns a grid of tiles into walls,
//! floors, corners and clutter. Pure and repeatable, so breaking a wall only
//! changes its surroundings.
//!
//! The camera always looks north, so walls on the near side of a room are sunk
//! until only a kerb shows, and nothing ever hides the action.

use bevy::prelude::*;
use das_art::{Pack, Shape};
use das_worldgen::{Tile, TileMap};

/// Pieces were modelled on a two-metre grid; ours is one metre.
const FIT: f32 = 0.5;
const COURSE: f32 = 2.9;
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
    let cell = (p * 2.0).round().as_ivec2();
    let rough = (vary(cell, 21) - 0.6) * 0.3 * (near * 1.5).min(1.0);
    let light = (1.0 - near / (CRUST as f32 - 0.5)).clamp(0.0, 1.0);
    ((sum / total).min(limit) - 0.1 + rough - near * 0.12, light * light)
}

/// Where a corner of the rock's half-tile grid really lies. Edges that meet a
/// floor stay put; the rest wander, or the grid would show.
pub fn stray(map: &TileMap, c: IVec2) -> Vec2 {
    let p = c.as_vec2() * 0.5;
    let near = |d: IVec2| !solid(map, (p + d.as_vec2() * 0.3).floor().as_ivec2());
    if [IVec2::ONE, IVec2::NEG_ONE, IVec2::new(1, -1), IVec2::new(-1, 1)].into_iter().any(near) {
        return p;
    }
    p + Vec2::new(vary(c, 31) - 0.5, vary(c, 37) - 0.5) * 0.42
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
    let (name, width) = if map.get(t) == Tile::Cracked {
        ("wall_cracked", 0.25)
    } else if paired {
        centre += along.as_vec2() * 0.5;
        let lit = torch(t, d) || torch(mate, d);
        (wall_kind(t, d, high, theme, lit), FIT)
    } else {
        ("wall_half", FIT)
    };
    // Half pieces start at their left edge instead of their middle.
    let shift = if name == "wall_half" { -0.5 } else { 0.0 };
    let turn = Quat::from_rotation_y(yaw(d));
    let sink = high - COURSE;
    let rough = (vary(t, 3) - 0.5) * 0.03;
    let at = Vec3::new(centre.x, sink + rough, centre.y) + turn * Vec3::X * shift;
    plan.placed.push(Placed {
        prop: name,
        at: Transform { translation: at, rotation: turn, scale: Vec3::new(width * 1.002, COURSE / 4.0, FIT) },
    });
    if paired && high == TALL && d.y == 1 {
        hangings(plan, t, centre, theme, torch(t, d) || torch(mate, d));
    }
}

fn wall_kind(t: IVec2, d: IVec2, high: f32, theme: Theme, lit: bool) -> &'static str {
    let roll = vary(t, 11);
    if high < TALL || lit || d.y != 1 {
        return if roll < 0.12 && high == TALL { "wall_cracked" } else { "wall" };
    }
    let special: &[&'static str] = match theme {
        Theme::Crypt => &["wall_arched", "wall_gated", "wall_cracked", "wall_archedwindow_gated"],
        Theme::Store => &["wall_shelves", "wall_window_closed", "wall_cracked"],
        Theme::Hall | Theme::Hoard => &["wall_pillar", "wall_arched", "wall_archedwindow_gated"],
        Theme::Shrine => &["wall_arched", "wall_pillar"],
        Theme::Ruin => &["wall_broken", "wall_cracked", "wall_cracked"],
        Theme::Passage => &["wall_cracked", "wall_gated"],
    };
    if roll < 0.42 { pick(special, roll / 0.42) } else { "wall" }
}

/// Cloth and shelves on the far wall of a room.
fn hangings(plan: &mut Plan, t: IVec2, centre: Vec2, theme: Theme, lit: bool) {
    let roll = vary(t, 23);
    if lit || vary(t, 11) < 0.42 || roll > 0.45 {
        return;
    }
    let choice: &[&'static str] = match theme {
        Theme::Hall => &["banner_patternA_red", "banner_red", "banner_shield_red", "banner_thin_red"],
        Theme::Hoard => &["banner_shield_red", "banner_triple_red"],
        Theme::Shrine => &["banner_patternB_blue", "banner_thin_blue"],
        Theme::Crypt => &["banner_thin_blue", "banner_patternC_blue"],
        _ => return,
    };
    plan.placed.push(Placed {
        prop: pick(choice, roll / 0.45),
        at: Transform::from_xyz(centre.x, TALL - COURSE, centre.y).with_scale(Vec3::new(
            FIT,
            COURSE / 4.0,
            FIT,
        )),
    });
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
            prop: "grave_pillar",
            at: Transform::from_xyz(at.x, high - 3.15, at.y).with_scale(Vec3::new(0.56, 0.716, 0.56)),
        });
    }
}

const PLAIN: [&str; 2] = ["floor_tile_small", "floor_tile_small"];
const WORN: [&str; 4] = [
    "floor_tile_small_broken_A",
    "floor_tile_small_broken_B",
    "floor_tile_small_weeds_A",
    "floor_tile_small_weeds_B",
];
const DIRT: [&str; 5] = [
    "floor_dirt_small_A",
    "floor_dirt_small_B",
    "floor_dirt_small_C",
    "floor_dirt_small_D",
    "floor_dirt_small_weeds",
];

/// The corner of the even two-metre block a tile is in.
fn block(t: IVec2) -> IVec2 {
    t.map(|v| v.div_euclid(2) * 2)
}

fn ground(plan: &mut Plan, map: &TileMap, t: IVec2, tile: Tile, theme: Theme, shared: Theme) {
    let quarter = |salt| Quat::from_rotation_y((vary(t, salt) * 4.0).floor() * std::f32::consts::FRAC_PI_2);
    let mid = t.as_vec2() + 0.5;
    if tile == Tile::Water {
        plan.placed.push(Placed {
            prop: pick(&DIRT[..4], vary(t, 5)),
            at: Transform::from_xyz(mid.x, -WATER_DEPTH, mid.y)
                .with_rotation(quarter(6))
                .with_scale(Vec3::splat(FIT)),
        });
        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            if matches!(map.get(t + d), Tile::Floor | Tile::Pillar) {
                // The bank of the pool: a wall that ends just below the floor.
                let turn = Quat::from_rotation_y(yaw(-d));
                let c = mid + d.as_vec2() * 0.68;
                plan.placed.push(Placed {
                    prop: "wall_half",
                    at: Transform {
                        translation: Vec3::new(c.x, -COURSE * 0.5 - 0.03, c.y) + turn * Vec3::X * -0.5,
                        rotation: turn,
                        scale: Vec3::new(FIT, COURSE / 8.0, FIT * 0.7),
                    },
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
        let name = if roll < 0.05 {
            "floor_tile_big_grate"
        } else if shared == Theme::Ruin {
            "floor_dirt_large"
        } else {
            "floor_tile_large"
        };
        plan.placed.push(Placed {
            prop: name,
            at: Transform::from_xyz(base.x as f32 + 1.0, 0.0, base.y as f32 + 1.0)
                .with_rotation(quarter(8))
                .with_scale(Vec3::splat(FIT)),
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
    let settle = (vary(t, 9) - 0.5) * 0.035;
    plan.placed.push(Placed {
        prop: pick(set, vary(t, 5)),
        at: Transform::from_xyz(mid.x, settle, mid.y).with_rotation(quarter(6)).with_scale(Vec3::splat(FIT)),
    });
}

/// Things that block the way. All are low enough to see over.
fn pillar(plan: &mut Plan, t: IVec2, theme: Theme) {
    let roll = vary(t, 61);
    let options: &[(&'static str, f32)] = match theme {
        Theme::Store => &[
            ("crates_stacked", 0.46),
            ("barrel_large", 0.55),
            ("box_large", 0.6),
            ("barrel_small_stack", 0.6),
        ],
        Theme::Crypt => &[("grave_grave_A", 0.52), ("grave_grave_B", 0.52), ("grave_grave_A_destroyed", 0.5)],
        Theme::Shrine => &[("grave_shrine_candles", 0.85), ("grave_shrine", 0.85)],
        _ => &[("column", 1.05), ("column", 1.05)],
    };
    let (prop, size) = options[((roll * options.len() as f32) as usize).min(options.len() - 1)];
    let c = t.as_vec2() + 0.5;
    let turn = if prop == "column" { 0.0 } else { (vary(t, 62) - 0.5) * 0.35 };
    if prop == "column" {
        plan.placed.push(Placed {
            prop: "grave_plaque",
            at: Transform::from_xyz(c.x, 0.0, c.y).with_scale(Vec3::new(0.5, 0.6, 0.5)),
        });
    }
    if prop == "grave_shrine_candles" {
        plan.candles.push(Candle { at: Vec3::new(c.x, 1.45, c.y + 0.1), size: 1.0 });
    }
    plan.placed.push(Placed {
        prop,
        at: Transform::from_xyz(c.x, 0.0, c.y)
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(size)),
    });
}

/// Small things gathered against the walls, where nobody trips over them.
fn clutter(plan: &mut Plan, map: &TileMap, t: IVec2, theme: Theme, torch: &dyn Fn(IVec2, IVec2) -> bool) {
    let sides = [IVec2::NEG_Y, IVec2::X, IVec2::NEG_X, IVec2::Y].map(|d| (d, solid(map, t + d)));
    let count = sides.iter().filter(|s| s.1).count();
    let Some((d, _)) = sides.into_iter().find(|s| s.1) else { return };
    // Passages are too narrow to share, and near walls are too low to lean on.
    if count > 2 || (map.get(t + d) == Tile::Cracked) {
        return;
    }
    let corner = count == 2;
    let chance = match theme {
        Theme::Passage => 0.10,
        Theme::Hall => 0.22,
        Theme::Hoard | Theme::Store => 0.55,
        _ => 0.36,
    } * if corner { 2.0 } else { 1.0 };
    let roll = vary(t, 71);
    if roll > chance || torch(t + d, -d) {
        return;
    }
    // Name, scale, height of its flame if it has one.
    type Item = (&'static str, f32, f32);
    const CANDLES: [Item; 3] =
        [("candle_triple", 0.7, 0.62), ("candle_lit", 0.6, 0.62), ("grave_candle_melted", 0.7, 0.42)];
    const BONES: [Item; 4] = [
        ("grave_skull", 0.36, 0.0),
        ("grave_skull_candle", 0.4, 0.47),
        ("grave_bone_A", 0.6, 0.0),
        ("grave_ribcage", 0.55, 0.0),
    ];
    const STORES: [Item; 7] = [
        ("barrel_small", 0.75, 0.0),
        ("box_small", 0.72, 0.0),
        ("box_small_decorated", 0.6, 0.0),
        ("trunk_medium_A", 0.75, 0.0),
        ("trunk_small_B", 0.8, 0.0),
        ("keg", 0.4, 0.0),
        ("barrel_large", 0.4, 0.0),
    ];
    const RICHES: [Item; 5] = [
        ("coin_stack_large", 0.5, 0.0),
        ("coin_stack_medium", 0.6, 0.0),
        ("coin_stack_small", 0.7, 0.0),
        ("trunk_medium_C", 0.75, 0.0),
        ("candle_triple", 0.7, 0.62),
    ];
    const WRECK: [Item; 4] = [
        ("table_medium_broken", 0.36, 0.0),
        ("stool", 0.7, 0.0),
        ("barrel_small", 0.7, 0.0),
        ("grave_bone_C", 0.6, 0.0),
    ];
    let set: &[Item] = match theme {
        Theme::Shrine => &CANDLES,
        Theme::Crypt if vary(t, 72) < 0.35 => &CANDLES,
        Theme::Crypt | Theme::Passage => &BONES,
        Theme::Store => &STORES,
        Theme::Hoard => &RICHES,
        Theme::Hall if vary(t, 72) < 0.6 => &CANDLES,
        Theme::Hall => &STORES,
        Theme::Ruin => &WRECK,
    };
    let into: Vec2 = sides.iter().filter(|s| s.1).map(|(d, _)| d.as_vec2() * 0.22).sum();
    let slide = d.as_vec2().perp() * (vary(t, 73) - 0.5) * if corner { 0.1 } else { 0.55 };
    let c = t.as_vec2() + 0.5 + into + slide;
    let (prop, size, flame) = set[((vary(t, 74) * set.len() as f32) as usize).min(set.len() - 1)];
    let lift = if prop.starts_with("grave_bone") || prop.starts_with("grave_rib") { 0.1 } else { 0.0 };
    let turn = yaw(-d) + (vary(t, 75) - 0.5) * 1.4;
    plan.placed.push(Placed {
        prop,
        at: Transform::from_xyz(c.x, lift, c.y)
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(size)),
    });
    if flame > 0.0 {
        plan.candles.push(Candle { at: Vec3::new(c.x, flame, c.y), size: 0.55 });
    }
}

/// Everything using one texture, merged.
pub struct Heap {
    pub texture: u8,
    pub shape: Shape,
    /// Occlusion in rgb, dryness in alpha.
    pub colors: Vec<[f32; 4]>,
}

/// Merges placed pieces and bakes soft shadow into their corners.
pub fn raise(pack: &Pack, map: &TileMap, plan: &Plan) -> Vec<Heap> {
    let mut heaps: Vec<Heap> = Vec::new();
    for p in &plan.placed {
        let Some(prop) = pack.prop(p.prop) else {
            error!("no prop called {} in the art pack", p.prop);
            continue;
        };
        let heap = match heaps.iter().position(|h| h.texture == prop.texture) {
            Some(i) => &mut heaps[i],
            None => {
                heaps.push(Heap { texture: prop.texture, shape: Shape::default(), colors: Vec::new() });
                heaps.last_mut().expect("just pushed")
            }
        };
        let from = heap.shape.positions.len();
        let mut shape = prop.shape.clone();
        shape.transform(p.at.to_matrix());
        heap.shape.append(&shape);
        let tint = 0.88 + vary(p.at.translation.xz().as_ivec2(), 99) * 0.24;
        heap.colors.extend(heap.shape.positions[from..].iter().map(|v| shade(map, Vec3::from(*v), tint)));
    }
    heaps
}

fn shade(map: &TileMap, p: Vec3, tint: f32) -> [f32; 4] {
    // How much stone stands around this point.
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
    let light = (1.0 - walls * 0.95 * low).clamp(0.12, 1.0) * tint;
    let dry = 1.0 - (wet * 1.6 * (1.0 - (p.y / 0.5).clamp(0.0, 1.0))).min(1.0);
    [light, light, light, dry]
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
