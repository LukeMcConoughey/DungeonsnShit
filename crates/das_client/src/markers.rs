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
    /// Its next blow is a certain critical.
    pub keen: bool,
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
                settings.vision.friendly() * 0.35
            } else {
                let c = db.archetypes[archetype as usize].color;
                LinearRgba::rgb(c[0], c[1], c[2]) * 0.5
            };
            let soft = color.with_alpha(0.0);
            fx.ground.ring(
                ground(cue.pos, 0.045),
                r * 1.35,
                r * 1.6,
                soft,
                color.with_alpha(if cue.local { 0.22 } else { 0.4 }),
            );
            if cue.keen {
                let t = fx.pulse(9.0);
                let c = LinearRgba::rgb(1.0, 0.95, 0.85);
                fx.light.brush(Style::Seal, 0.0).patch(
                    ground(cue.pos, 0.05),
                    r * 2.3,
                    0.0,
                    c.with_alpha(0.5 + 0.3 * t),
                );
                fx.light.brush(Style::Flat, 0.0);
                if fx.chance(dt * 30.0) {
                    let off = fx.random_in_disc(r * 1.6);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 2.4,
                        ..Particle::new(feet + off, LinearRgba::new(1.5, 1.35, 1.0, 0.7), 0.045, 0.6)
                    });
                }
            }
            // A tick showing exactly where attacks will go.
            let side = cue.dir.perp() * 0.13;
            let tip = cue.pos + cue.dir * (r * 1.6 + 0.3);
            let base = cue.pos + cue.dir * (r * 1.6 + 0.05);
            let c = color.with_alpha(0.5);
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
                let power = usize::from(snap.title).checked_sub(1).and_then(|i| db.elites.get(i));
                let [red, green, blue] = power.map_or([1.0, 0.62, 0.15], |p| p.color);
                let c = LinearRgba::rgb(red, green, blue) * 0.4;
                fx.ground.ring(
                    ground(cue.pos, 0.045),
                    r * 1.4,
                    r * 1.75,
                    c.with_alpha(0.0),
                    c.with_alpha(0.5),
                );
                if fx.chance(dt * 14.0) {
                    let off = fx.random_in_disc(r * 1.3);
                    fx.smoke(Particle {
                        velocity: Vec3::Y * 1.4,
                        ..Particle::puff(feet + off, 0.2, (c * 0.3).with_alpha(0.5), 0.3)
                    });
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.6,
                        ..Particle::new(feet + off, (c * 5.0).with_alpha(0.7), 0.045, 1.1)
                    });
                }
            }
            let boss = matches!(db.monsters[k as usize].figure, Figure::King);
            if !boss && snap.health < 255 && snap.health > 0 {
                let width = if snap.elite { 0.75 } else { 0.48 };
                let fill = f32::from(snap.health) / 255.0;
                bar(
                    fx,
                    ground(cue.pos, height + 0.45),
                    width,
                    fill,
                    settings.vision.health().to_linear(),
                    1.0,
                );
            }
            if snap.has(Status::Staggered) {
                dazed(fx, cue.pos, height, r);
            } else if snap.strain > 12 && snap.health > 0 {
                // Fills as its balance goes. Full means it staggers.
                let width = if boss || snap.elite { 0.75 } else { 0.48 };
                let fill = f32::from(snap.strain) / 255.0;
                let at = ground(cue.pos, height + 0.45) - fx.up * 0.12;
                bar(fx, at, width, fill, LinearRgba::rgb(0.62, 0.50, 0.34), 0.5);
            }
            if bony && snap.pose == Pose::Asleep {
                // Sleeping soldiers seep, so an ambush is never a surprise twice.
                if fx.chance(dt * 2.0) {
                    fx.glow(Particle {
                        velocity: Vec3::Y * 0.4,
                        ..Particle::new(
                            ground(cue.pos, 0.5),
                            LinearRgba::new(0.35, 0.6, 0.35, 0.35),
                            0.08,
                            1.4,
                        )
                    });
                }
            }
        }
        _ => {}
    }
}

/// A blade over the head and a seal underneath: finish it now.
fn dazed(fx: &mut Fx, at: Vec2, height: f32, r: f32) {
    let blood = LinearRgba::rgb(2.4, 0.42, 0.12);
    let t = fx.pulse(7.0);
    fx.light.brush(Style::Seal, 0.0).patch(
        ground(at, 0.05),
        r * 2.4,
        0.0,
        (blood * 0.22).with_alpha(0.4 + 0.4 * t),
    );
    let (right, up) = (fx.right * 0.42, fx.up * 0.42);
    let p = ground(at, height + 0.62 + t * 0.09);
    let corners = [p - right + up, p + right + up, p + right - up, p - right - up];
    fx.overlay.brush(Style::Doom, 0.0).quad(corners, [blood; 4]);
    fx.overlay.brush(Style::Flat, 0.0);
    fx.light.brush(Style::Flat, 0.0);
}

fn bar(fx: &mut Fx, at: Vec3, half: f32, fill: f32, color: LinearRgba, thick: f32) {
    let (r, u) = (fx.right, fx.up * 0.055 * thick);
    let mut rect = |from: f32, to: f32, grow: f32, c: LinearRgba| {
        let (a, b) = (at + r * (from - grow), at + r * (to + grow));
        let u = u * (1.0 + grow * 9.0);
        fx.overlay.quad([a + u, b + u, b - u, a - u], [c; 4]);
    };
    rect(-half, half, 0.035, LinearRgba::new(0.0, 0.0, 0.0, 0.8));
    rect(-half, -half + half * 2.0 * fill, 0.0, color * 0.55);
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
        Shape::Zone { .. } | Shape::Fissure { .. } => {
            fx.ground.ring(over, radius * 1.1, radius * 1.1 + 0.5 * t, c(0.6), c(0.0));
        }
    }
    fx.ground.brush(Style::Flat, 0.0);
}

pub fn draw_zone(fx: &mut Fx, hostile: bool, db: &ContentDb, cue: &Cue, settings: &Settings, dt: f32) {
    let EntityKind::Zone(id) = cue.snap.kind else { return };
    let def = db.ability(id);
    let r = cue.snap.radius();
    let own = palette::damage(def.damage.map_or(DamageKind::Venom, |d| d.kind)) * 0.10;
    let side = if hostile { settings.vision.hostile() } else { own };
    let at = ground(cue.pos, 0.05);
    let over = ground(cue.pos, 0.056);
    if cue.snap.pose == Pose::Arming {
        if def.id == "meteor" {
            // It comes from off screen, and it is on fire.
            let left = 1.0 - f32::from(cue.snap.progress) / 255.0;
            let p = ground(cue.pos, 0.6) + Vec3::new(-5.0, 15.0, -4.0) * left;
            let hot = LinearRgba::new(3.4, 1.1, 0.2, 1.0);
            fx.comet(p, Vec3::new(5.0, -15.0, 4.0), 1.7, hot, 3.0);
            for _ in 0..3 {
                fx.glow(Particle { size: 0.9, life: 0.4, scatter: 1.5, ..Particle::flame(p) });
            }
            fx.smoke(Particle::puff(p, 1.0, LinearRgba::new(0.06, 0.05, 0.05, 0.6), 1.0));
        }
        // Your own spells need less shouting about.
        let k = if hostile { 1.0 } else { 0.35 };
        let t = f32::from(cue.snap.progress) / 255.0;
        fx.ground.brush(Style::Threat, 0.0);
        fx.ground.ring(at, 0.0, r, side.with_alpha(0.08 * k), side.with_alpha(0.30 * k));
        fx.ground.ring(over, 0.0, r * t, side.with_alpha(0.12 * k), side.with_alpha(0.5 * k));
        let seal = if hostile { side } else { side * 1.4 };
        fx.ground.brush(Style::Seal, 0.0).patch(over, r, 0.0, seal.with_alpha(0.35 + 0.6 * t));
        fx.ground.brush(Style::Flat, 0.0).ring(
            over,
            r - 0.05,
            r,
            side.with_alpha(0.9 * k),
            side.with_alpha(0.9 * k),
        );
        return;
    }
    // Other people's fires need an edge you can see. Yours only just.
    let rim = if hostile { 0.6 } else { 0.16 };
    let oily = def.damage.is_none() && def.inflicts.iter().any(|i| i.status == Status::Oiled);
    if oily {
        fx.ground.brush(Style::Oil, 0.0).ring(at, 0.0, r * 1.06, LinearRgba::WHITE, LinearRgba::WHITE);
        fx.ground.brush(Style::Flat, 0.0);
        fx.ground.ring(over, r - 0.06, r, side.with_alpha(rim), side.with_alpha(rim));
        return;
    }
    let kind = def.damage.map_or(DamageKind::Venom, |d| d.kind);
    // The crows are shadow enough. See `haunts`.
    let feast = def.id == "crow_feast";
    let c = if feast { LinearRgba::rgb(0.10, 0.004, 0.004) } else { palette::damage(kind) * 0.35 };
    let style = match kind {
        DamageKind::Physical if feast => Style::Splat,
        DamageKind::Fire => Style::Fire,
        DamageKind::Cold => Style::Frost,
        DamageKind::Storm => Style::Storm,
        DamageKind::Venom => Style::Venom,
        DamageKind::Physical => Style::Threat,
    };
    let depth = match style {
        Style::Threat => 0.15,
        Style::Splat => 0.45,
        Style::Venom => 0.6,
        _ => 0.95,
    };
    fx.ground.brush(style, 0.0).ring(at, 0.0, r * 1.05, c.with_alpha(depth), c.with_alpha(depth));
    fx.ground.brush(Style::Flat, 0.0).ring(over, r - 0.05, r, side.with_alpha(rim), side.with_alpha(rim));
    let busy = dt * r * r * 3.2;
    for _ in 0..4 {
        if !fx.chance(busy) {
            continue;
        }
        let off = fx.random_in_disc(r * 0.92);
        let p = ground(cue.pos, 0.15) + off;
        match kind {
            DamageKind::Venom => {
                fx.smoke(Particle::puff(p, 0.4, LinearRgba::new(0.036, 0.048, 0.008, 0.42), 0.6));
                fx.glow(Particle {
                    velocity: Vec3::Y * 0.9,
                    ..Particle::new(p, LinearRgba::new(0.35, 0.5, 0.06, 0.5), 0.06, 1.1)
                });
            }
            DamageKind::Fire => {
                fx.glow(Particle { size: 0.36, ..Particle::flame(p) });
                if fx.chance(0.3) {
                    let soot = LinearRgba::new(0.014, 0.011, 0.010, 0.5);
                    fx.smoke(Particle { velocity: Vec3::Y * 1.5, ..Particle::puff(p, 0.4, soot, 0.5) });
                }
            }
            DamageKind::Cold => {
                fx.smoke(Particle::puff(p, 0.4, LinearRgba::new(0.05, 0.066, 0.072, 0.26), 0.6));
                fx.glow(Particle {
                    velocity: Vec3::Y * 1.4,
                    ..Particle::new(p, LinearRgba::new(0.6, 0.95, 1.15, 0.5), 0.045, 0.8)
                });
            }
            DamageKind::Storm => fx.glow(Particle { scatter: 2.0, ..Particle::new(p, c * 3.0, 0.1, 0.25) }),
            DamageKind::Physical if feast => {
                fx.smoke(Particle {
                    gravity: 0.6,
                    life: 1.4,
                    ..Particle::puff(p + Vec3::Y, 0.8, LinearRgba::new(0.006, 0.006, 0.008, 0.8), 0.09)
                });
            }
            DamageKind::Physical => {
                // A rain of arrows, seen as streaks and splinters.
                let up = Vec3::new(-0.5, 5.0, -0.8);
                fx.glow(Particle {
                    velocity: up * -5.5,
                    gravity: 0.01,
                    drag: 0.0,
                    style: Style::Streak,
                    ..Particle::new(p + up, LinearRgba::new(1.7, 1.6, 1.3, 0.9), 0.09, 0.19)
                });
                fx.smoke(Particle::puff(p, 0.7, LinearRgba::new(0.2, 0.18, 0.16, 0.35), 0.25));
            }
        }
    }
}
