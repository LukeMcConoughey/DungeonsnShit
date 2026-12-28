//! Everything drawn on or around actors that is not the actor: shadows,
//! telegraphs, health bars, areas of effect and status.

use crate::{
    fx::{self, Fx, Particle, Style, ground},
    palette,
    settings::Settings,
};
use bevy::prelude::*;
use das_rules::{
    ContentDb,
    content::Figure,
    effects::{DamageKind, Shape, Status},
};
use das_sim::{EntityKind, EntitySnap, Pose};
use das_worldgen::TileMap;

/// One entity as it should look this frame.
pub struct Cue {
    pub snap: EntitySnap,
    pub pos: Vec2,
    pub dir: Vec2,
    /// The hero this client controls.
    pub local: bool,
}

/// Shadow, telegraph, health bar and status effects around an actor.
pub fn adorn(
    fx: &mut Fx,
    height: f32,
    bony: bool,
    cue: &Cue,
    ability: Option<u16>,
    db: &ContentDb,
    map: Option<&TileMap>,
    settings: &Settings,
    dt: f32,
) {
    let snap = &cue.snap;
    let r = snap.radius();
    let feet = ground(cue.pos, 0.035);
    let black = LinearRgba::new(0.0, 0.0, 0.0, 0.55);
    fx.ground.ring(feet, 0.0, r * 1.7, black, black.with_alpha(0.0));
    if snap.status != 0 {
        fx::status_particles(fx, snap.status, ground(cue.pos, 0.0), height, dt * 22.0);
    }
    match snap.kind {
        EntityKind::Hero { archetype, .. } => {
            let color = if cue.local {
                settings.vision.friendly()
            } else {
                let c = db.archetypes[archetype as usize].color;
                LinearRgba::rgb(c[0], c[1], c[2])
            };
            let soft = color.with_alpha(0.0);
            fx.ground.ring(ground(cue.pos, 0.045), r * 1.35, r * 1.6, soft, color.with_alpha(0.55));
            // A tick showing exactly where attacks will go.
            let side = cue.dir.perp() * 0.13;
            let tip = cue.pos + cue.dir * (r * 1.6 + 0.3);
            let base = cue.pos + cue.dir * (r * 1.6 + 0.05);
            let c = color.with_alpha(0.7);
            fx.ground.quad(
                [
                    ground(base - side, 0.045),
                    ground(base + side, 0.045),
                    ground(tip, 0.045),
                    ground(tip, 0.045),
                ],
                [c; 4],
            );
        }
        EntityKind::Monster(k) => {
            if matches!(snap.pose, Pose::Winding(_))
                && let Some(id) = ability
            {
                let t = f32::from(snap.progress) / 255.0;
                telegraph(fx, db.ability(id).shape, cue.pos, cue.dir, r, t, settings.vision.hostile(), map);
            }
            if snap.elite {
                let c = LinearRgba::rgb(1.0, 0.62, 0.15);
                fx.ground.ring(
                    ground(cue.pos, 0.045),
                    r * 1.4,
                    r * 1.75,
                    c.with_alpha(0.0),
                    c.with_alpha(0.8),
                );
                if fx.chance(dt * 14.0) {
                    let off = fx.random_in_disc(r * 1.3);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.3,
                        ..Particle::new(feet + off, LinearRgba::new(3.0, 1.6, 0.3, 0.7), 0.1, 1.1)
                    });
                }
            }
            let boss = matches!(db.monsters[k as usize].figure, Figure::King);
            if !boss && snap.health < 255 && snap.health > 0 {
                let width = if snap.elite { 0.75 } else { 0.48 };
                let fill = f32::from(snap.health) / 255.0;
                bar(fx, ground(cue.pos, height + 0.45), width, fill, settings.vision.health().to_linear());
            }
            if bony && snap.pose == Pose::Asleep {
                // Sleeping soldiers seep, so an ambush is never a surprise twice.
                if fx.chance(dt * 2.0) {
                    fx.glow(Particle {
                        velocity: Vec3::Y * 0.4,
                        ..Particle::new(ground(cue.pos, 0.5), LinearRgba::new(0.2, 0.8, 1.4, 0.4), 0.12, 1.4)
                    });
                }
            }
        }
        _ => {}
    }
}

fn bar(fx: &mut Fx, at: Vec3, half: f32, fill: f32, color: LinearRgba) {
    let (r, u) = (fx.right, fx.up * 0.055);
    let mut rect = |from: f32, to: f32, grow: f32, c: LinearRgba| {
        let (a, b) = (at + r * (from - grow), at + r * (to + grow));
        let u = u * (1.0 + grow * 9.0);
        fx.overlay.quad([a + u, b + u, b - u, a - u], [c; 4]);
    };
    rect(-half, half, 0.035, LinearRgba::new(0.0, 0.0, 0.0, 0.8));
    rect(-half, -half + half * 2.0 * fill, 0.0, color * 1.5);
}

/// Shows where a blow will land and how soon. Fills up as the time runs out.
fn telegraph(
    fx: &mut Fx,
    shape: Shape,
    pos: Vec2,
    dir: Vec2,
    radius: f32,
    t: f32,
    color: LinearRgba,
    map: Option<&TileMap>,
) {
    let c = |a: f32| color.with_alpha(a);
    let at = ground(pos, 0.05);
    let over = ground(pos, 0.055);
    fx.ground.brush(Style::Threat, 0.0);
    match shape {
        Shape::Arc { range, degrees } => {
            let half = degrees.to_radians() * 0.5;
            fx.ground.sector(at, dir, half, 0.0, range, c(0.10), c(0.30));
            fx.ground.sector(over, dir, half, 0.0, range * t, c(0.18), c(0.55));
            fx.ground.sector(over, dir, half, range - 0.06, range, c(0.9), c(0.9));
        }
        Shape::Nova { radius } => {
            fx.ground.ring(at, 0.0, radius, c(0.08), c(0.30));
            fx.ground.ring(over, 0.0, radius * t, c(0.15), c(0.5));
            fx.ground.ring(over, radius - 0.07, radius, c(0.9), c(0.9));
        }
        Shape::Dash { distance, width } => {
            let end = ground(pos + dir * distance, 0.05);
            fx.ground.strip(at, end, width, c(0.15), c(0.28));
            fx.ground.strip(over, over + ground(dir * distance * t, 0.0), width, c(0.2), c(0.5));
        }
        Shape::Projectile { range, spread, .. } if spread < 300.0 => {
            let mut reach = range.min(9.0);
            // Stop at the first wall, as the shot will.
            if let Some(tile) = map.and_then(|m| m.raycast(pos, pos + dir * reach)) {
                reach = (tile.as_vec2() + 0.5).distance(pos) - 0.4;
            }
            fx.ground.strip(
                at + ground(dir * radius, 0.0),
                at + ground(dir * reach, 0.0),
                0.09 + 0.12 * t,
                c(0.55 * t),
                c(0.0),
            );
        }
        Shape::Projectile { .. } => {
            fx.ground.ring(over, radius * 1.4, radius * 1.4 + 1.2 * t, c(0.6), c(0.0));
        }
        Shape::Zone { .. } => {
            fx.ground.ring(over, radius * 1.1, radius * 1.1 + 0.5 * t, c(0.6), c(0.0));
        }
    }
    fx.ground.brush(Style::Flat, 0.0);
}

pub fn draw_zone(fx: &mut Fx, hostile: bool, db: &ContentDb, cue: &Cue, settings: &Settings, dt: f32) {
    let EntityKind::Zone(id) = cue.snap.kind else { return };
    let def = db.ability(id);
    let r = cue.snap.radius();
    let side = if hostile { settings.vision.hostile() } else { settings.vision.friendly() };
    let at = ground(cue.pos, 0.05);
    let over = ground(cue.pos, 0.056);
    if cue.snap.pose == Pose::Arming {
        // Your own spells need less shouting about.
        let k = if hostile { 1.0 } else { 0.35 };
        let t = f32::from(cue.snap.progress) / 255.0;
        fx.ground.brush(Style::Threat, 0.0);
        fx.ground.ring(at, 0.0, r, side.with_alpha(0.08 * k), side.with_alpha(0.30 * k));
        fx.ground.ring(over, 0.0, r * t, side.with_alpha(0.12 * k), side.with_alpha(0.5 * k));
        fx.ground.brush(Style::Seal, 0.0).patch(over, r, 0.0, side.with_alpha(0.35 + 0.6 * t));
        fx.ground.brush(Style::Flat, 0.0).ring(over, r - 0.05, r, side.with_alpha(0.9), side.with_alpha(0.9));
        return;
    }
    let oily = def.damage.is_none() && def.inflicts.iter().any(|i| i.status == Status::Oiled);
    if oily {
        fx.ground.brush(Style::Oil, 0.0).ring(at, 0.0, r * 1.06, LinearRgba::WHITE, LinearRgba::WHITE);
        fx.ground.brush(Style::Flat, 0.0);
        fx.ground.ring(over, r - 0.06, r, side.with_alpha(0.5), side.with_alpha(0.5));
        return;
    }
    let kind = def.damage.map_or(DamageKind::Venom, |d| d.kind);
    let c = palette::damage(kind);
    let style = match kind {
        DamageKind::Fire => Style::Fire,
        DamageKind::Cold => Style::Frost,
        DamageKind::Storm => Style::Storm,
        DamageKind::Venom => Style::Venom,
        DamageKind::Physical => Style::Threat,
    };
    let depth = if style == Style::Threat { 0.15 } else { 0.95 };
    fx.ground.brush(style, 0.0).ring(at, 0.0, r * 1.05, c.with_alpha(depth), c.with_alpha(depth));
    fx.ground.brush(Style::Flat, 0.0).ring(over, r - 0.05, r, side.with_alpha(0.6), side.with_alpha(0.6));
    let busy = dt * r * r * 3.2;
    for _ in 0..4 {
        if !fx.chance(busy) {
            continue;
        }
        let off = fx.random_in_disc(r * 0.92);
        let p = ground(cue.pos, 0.15) + off;
        match kind {
            DamageKind::Venom => {
                fx.smoke(Particle::puff(p, 0.4, LinearRgba::new(0.14, 0.34, 0.05, 0.34), 0.6));
                fx.glow(Particle {
                    velocity: Vec3::Y * 0.9,
                    ..Particle::new(p, LinearRgba::new(0.4, 1.2, 0.15, 0.6), 0.09, 1.1)
                });
            }
            DamageKind::Fire => fx.glow(Particle { size: 0.38, ..Particle::flame(p) }),
            DamageKind::Cold => {
                fx.smoke(Particle::puff(p, 0.4, LinearRgba::new(0.20, 0.34, 0.5, 0.26), 0.6));
                fx.glow(Particle {
                    velocity: Vec3::Y * 1.4,
                    ..Particle::new(p, LinearRgba::new(0.5, 1.3, 2.4, 0.7), 0.1, 0.8)
                });
            }
            DamageKind::Storm => fx.glow(Particle { scatter: 2.0, ..Particle::new(p, c * 3.0, 0.1, 0.25) }),
            DamageKind::Physical => {}
        }
    }
}
