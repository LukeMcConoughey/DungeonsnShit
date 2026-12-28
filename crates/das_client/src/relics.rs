//! What furniture, loot and missiles are made of.

use crate::{actors::Look, art::Sculpt, palette};
use bevy::prelude::*;
use das_rules::{
    ContentDb,
    content::HazardKind,
    effects::{DamageKind, Shape},
    items::Rarity,
};

/// Loose pieces of the dead.
pub const BONES: [&str; 6] = ["skull", "bone_a", "bone_b", "ribcage", "bone_a", "pelvis"];

/// A sculpted prop, placed relative to the thing it is part of.
pub struct Piece {
    pub prop: &'static str,
    pub at: Transform,
}

fn piece(prop: &'static str, at: Transform) -> Piece {
    Piece { prop, at }
}
fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
fn ball(r: f32) -> Mesh {
    Sphere::new(r).mesh().uv(12, 8)
}

fn light(r: f32, g: f32, b: f32) -> Color {
    Color::linear_rgb(r, g, b)
}

fn hazard(db: &ContentDb, k: u16) -> DamageKind {
    db.biomes[0]
        .hazards
        .get(k as usize)
        .filter(|h| h.kind == HazardKind::Barrel)
        .and_then(|h| db.ability(h.ability.id).damage)
        .map_or(DamageKind::Fire, |d| d.kind)
}

pub fn pieces(look: Look, db: &ContentDb) -> Vec<Piece> {
    let one = |prop| vec![piece(prop, Transform::IDENTITY)];
    match look {
        Look::Barrel(k) if hazard(db, k) == DamageKind::Venom => one("keg"),
        Look::Barrel(_) => one("barrel"),
        Look::Trap => one("trap"),
        Look::Spikes => one("spikes"),
        Look::Chest => vec![piece("chest", Transform::IDENTITY), piece("chest_lid", at(0.0, 0.38, -0.29))],
        Look::Projectile(a) => match flying(db, a) {
            Flying::Bone => one("bone_a"),
            Flying::Bolt => one("Bolt"),
            Flying::Spell => Vec::new(),
        },
        Look::Altar => one("altar"),
        Look::Stairs => vec![piece("archway", at(0.0, 0.0, -0.35))],
        Look::Inscription => vec![
            piece("headstone", at(0.0, 0.0, -0.15)),
            piece("candles_a", at(0.52, 0.0, 0.05).with_scale(Vec3::splat(0.8))),
        ],
        Look::Corpse(_) => one("fallen"),
        Look::Item(r) if r >= Rarity::Rare => one("loot_high"),
        Look::Item(r) if r >= Rarity::Magic => one("loot_mid"),
        Look::Item(_) => one("loot_low"),
        _ => Vec::new(),
    }
}

/// What a missile is.
enum Flying {
    Bone,
    Bolt,
    Spell,
}

fn flying(db: &ContentDb, ability: u16) -> Flying {
    let def = db.ability(ability);
    if def.id.contains("bone") || def.id.contains("marrow") {
        Flying::Bone
    } else if def.damage.is_none_or(|d| d.kind == DamageKind::Physical) {
        Flying::Bolt
    } else {
        Flying::Spell
    }
}

/// Lumps of light, for things that have no other substance.
pub fn made(look: Look, db: &ContentDb) -> Sculpt {
    let glow = Sculpt::default();
    match look {
        Look::Embers => (0..5).fold(glow, |g, i| {
            let a = i as f32 * 1.26;
            g.add(
                ball(0.055),
                at(a.sin() * 0.14, (i % 2) as f32 * 0.09, a.cos() * 0.14),
                light(4.0, 1.9, 0.4),
            )
        }),
        Look::HealthOrb => glow.add(ball(0.15), Transform::default(), light(4.0, 0.15, 0.18)),
        Look::Projectile(a) if matches!(flying(db, a), Flying::Spell) => {
            let def = db.ability(a);
            let radius = if let Shape::Projectile { radius, .. } = def.shape { radius } else { 0.3 };
            let kind = def.damage.map_or(DamageKind::Physical, |d| d.kind);
            glow.add(
                ball(radius * 0.34),
                Transform::default(),
                Color::LinearRgba(palette::damage(kind) * 7.0),
            )
        }
        _ => glow,
    }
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
        for p in looks.into_iter().flat_map(|l| pieces(l, &db)) {
            assert!(pack.prop(p.prop).is_some(), "no prop {}", p.prop);
        }
        assert!(BONES.iter().all(|b| pack.prop(b).is_some()));
    }
}
