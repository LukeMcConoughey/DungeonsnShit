//! What furniture, loot and missiles are made of.

use crate::{actors::Look, art::Sculpt, palette};
use bevy::prelude::*;
use das_rules::{
    ContentDb,
    content::HazardKind,
    effects::{DamageKind, Shape},
    items::Rarity,
};
use std::f32::consts::FRAC_PI_2;

/// Loose pieces of the dead.
pub const BONES: [&str; 6] =
    ["grave_skull", "grave_bone_A", "grave_bone_B", "grave_ribcage", "grave_bone_C", "grave_bone_B"];

/// A prop from the pack, placed relative to the thing it is part of.
pub struct Piece {
    pub prop: &'static str,
    pub at: Transform,
}

fn piece(prop: &'static str, at: Transform, scale: f32) -> Piece {
    Piece { prop, at: at.with_scale(at.scale * scale) }
}

fn ball(r: f32) -> Mesh {
    Sphere::new(r).mesh().uv(12, 8)
}
fn bone(r: f32, length: f32) -> Mesh {
    Capsule3d::new(r, length).mesh().longitudes(8).latitudes(6).build()
}
fn slab(x: f32, y: f32, z: f32) -> Mesh {
    Cuboid::new(x, y, z).into()
}
fn tube(r: f32, h: f32) -> Mesh {
    Cylinder::new(r, h).mesh().resolution(10).build()
}
fn spike(r: f32, h: f32) -> Mesh {
    Cone { radius: r, height: h }.mesh().resolution(7).build()
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
trait Turn {
    fn rx(self, a: f32) -> Self;
    fn ry(self, a: f32) -> Self;
}
impl Turn for Transform {
    fn ry(mut self, a: f32) -> Self {
        self.rotate_local_y(a);
        self
    }
    fn rx(mut self, a: f32) -> Self {
        self.rotate_local_x(a);
        self
    }
}

fn light(r: f32, g: f32, b: f32) -> Color {
    Color::linear_rgb(r, g, b)
}

const WOOD: Color = Color::srgb(0.36, 0.24, 0.14);

fn hazard(db: &ContentDb, k: u16) -> DamageKind {
    db.biomes[0]
        .hazards
        .get(k as usize)
        .filter(|h| h.kind == HazardKind::Barrel)
        .and_then(|h| db.ability(h.ability.id).damage)
        .map_or(DamageKind::Fire, |d| d.kind)
}

pub fn pieces(look: Look, db: &ContentDb, seed: u32) -> Vec<Piece> {
    match look {
        Look::Barrel(k) if hazard(db, k) == DamageKind::Venom => {
            vec![piece("keg", at(0.0, 0.0, 0.0), 0.5)]
        }
        Look::Barrel(_) => vec![piece("barrel_large", at(0.0, 0.0, 0.0), 0.55)],
        Look::Trap => vec![piece("floor_tile_big_spikes", at(0.0, 0.0, 0.0), 0.42)],
        Look::Spikes => vec![piece("floor_tile_big_spikes_part", at(0.0, 0.0, 0.0), 0.42)],
        Look::Chest => {
            let base = at(0.0, 0.0, 0.0);
            vec![piece("chest_gold", base, 0.72), piece("chest_gold_part", at(0.0, 0.36, -0.407), 0.72)]
        }
        Look::Altar => vec![
            piece("grave_plaque", at(0.0, 0.0, 0.0), 0.8),
            piece("grave_shrine_candles", at(0.0, 0.3, 0.0), 0.72),
            piece("grave_skull", at(0.55, 0.3, 0.42).ry(0.4), 0.3),
            piece("grave_candle_triple", at(-0.55, 0.3, 0.4), 0.7),
        ],
        Look::Stairs => vec![
            piece("grave_arch", at(0.0, 0.0, -0.35), 0.62),
            piece("grave_plaque", at(0.0, -0.18, 0.1), 0.9),
        ],
        Look::Inscription => vec![
            piece("grave_gravestone", at(0.0, 0.0, 0.0).ry(0.12), 0.8),
            piece("grave_candle_melted", at(0.55, 0.0, 0.2), 0.55),
        ],
        Look::Corpse(_) => vec![
            piece("grave_ribcage", at(0.0, 0.16, 0.0).rx(-1.2), 0.5),
            piece("grave_skull", at(0.32, 0.0, 0.18).ry(1.0), 0.34),
            piece("grave_bone_A", at(-0.28, 0.06, 0.2).ry(0.8), 0.5),
            piece("grave_bone_C", at(0.05, 0.06, -0.3).ry(2.2), 0.5),
            piece("grave_bone_B", at(-0.35, 0.05, -0.15).ry(seed as f32), 0.5),
        ],
        Look::Item(r) if r >= Rarity::Rare => vec![piece("sword_shield_gold", at(0.0, 0.1, 0.0), 0.36)],
        Look::Item(r) if r >= Rarity::Magic => vec![piece("sword_shield", at(0.0, 0.1, 0.0), 0.33)],
        Look::Item(_) => vec![piece("sword_shield_broken", at(0.0, 0.1, 0.0), 0.33)],
        _ => Vec::new(),
    }
}

pub fn made(look: Look, db: &ContentDb) -> Made {
    match look {
        Look::Embers => {
            let mut p = Made::default();
            for i in 0..5 {
                let a = i as f32 * 1.26;
                let t = at(a.sin() * 0.14, (i % 2) as f32 * 0.09, a.cos() * 0.14);
                p = p.glow(ball(0.055), t, light(4.0, 1.9, 0.4));
            }
            p
        }
        Look::HealthOrb => Made::default().glow(ball(0.15), Transform::default(), light(4.0, 0.15, 0.18)),
        Look::Projectile(a) => {
            let def = db.ability(a);
            let radius = if let Shape::Projectile { radius, .. } = def.shape { radius } else { 0.3 };
            projectile(&def.id, def.damage.map_or(DamageKind::Physical, |d| d.kind), radius)
        }
        _ => Made::default(),
    }
}

/// Coloured shapes made in code rather than taken from the pack.
#[derive(Default)]
pub struct Made {
    pub painted: Sculpt,
    pub glow: Sculpt,
}

impl Made {
    fn paint(mut self, shape: Mesh, t: Transform, c: Color) -> Self {
        self.painted = self.painted.add(shape, t, c);
        self
    }
    fn glow(mut self, shape: Mesh, t: Transform, c: Color) -> Self {
        self.glow = self.glow.add(shape, t, c);
        self
    }
}

fn projectile(id: &str, kind: DamageKind, radius: f32) -> Made {
    if kind == DamageKind::Physical {
        if id.contains("bone") {
            return Made::default()
                .glow(bone(radius * 0.3, 0.5), at(0.0, 0.0, 0.0).rx(FRAC_PI_2), light(1.7, 1.45, 1.0))
                .glow(ball(radius * 0.42), at(0.0, 0.0, 0.25), light(2.2, 1.7, 1.1));
        }
        return Made::default()
            .paint(tube(0.02, 0.7), at(0.0, 0.0, 0.0).rx(FRAC_PI_2), WOOD)
            .glow(spike(0.05, 0.16), at(0.0, 0.0, 0.42).rx(FRAC_PI_2), light(2.0, 2.4, 2.0))
            .paint(slab(0.12, 0.01, 0.16), at(0.0, 0.0, -0.3), Color::srgb(0.7, 0.8, 0.6));
    }
    Made::default().glow(
        ball(radius * 0.6),
        Transform::default(),
        Color::LinearRgba(palette::damage(kind) * 7.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_art::Pack;

    #[test]
    fn every_piece_is_in_the_pack() {
        let pack = Pack::decode(include_bytes!("../../../assets/art.pack")).expect("a readable pack");
        let db = ContentDb::embedded().expect("valid content");
        let looks = [
            Look::Barrel(0),
            Look::Barrel(1),
            Look::Trap,
            Look::Spikes,
            Look::Chest,
            Look::Altar,
            Look::Stairs,
            Look::Inscription,
            Look::Corpse(0),
            Look::Item(Rarity::Common),
            Look::Item(Rarity::Magic),
            Look::Item(Rarity::Rare),
        ];
        for p in looks.into_iter().flat_map(|l| pieces(l, &db, 1)) {
            assert!(pack.prop(p.prop).is_some(), "no prop {}", p.prop);
        }
        assert!(BONES.iter().all(|b| pack.prop(b).is_some()));
    }
}
