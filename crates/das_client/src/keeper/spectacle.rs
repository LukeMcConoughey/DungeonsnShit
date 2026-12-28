//! What happenings look and sound like.

use super::{Happening, Reign, TALL, centre, hand::Grasp, place, reigning};
use crate::{
    art::Art,
    camera::Shake,
    fx::{self, Fx, Particle, Style},
    settings::Settings,
};
use bevy::prelude::*;
use das_keep::{Event, Ground, Kind, Spell, Trap, map::between, world::Missile};
use das_rules::effects::DamageKind;

/// A bolt from the ceiling that is still in the eye.
struct Bolt {
    at: Vec3,
    age: f32,
    seed: f32,
}

/// Rock on its way down.
struct Rock {
    at: Vec3,
    age: f32,
}

#[derive(Resource, Default)]
struct Sky {
    bolts: Vec<Bolt>,
    rocks: Vec<Rock>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Sky>().add_systems(Update, (show, linger).chain().run_if(reigning));
}

const DUST: LinearRgba = LinearRgba::new(0.20, 0.145, 0.10, 0.55);
const GOLD: LinearRgba = LinearRgba::new(3.2, 2.1, 0.6, 1.0);

fn crumble(fx: &mut Fx, at: Vec3, n: usize, gold: bool) {
    for i in 0..n {
        let off = fx.random_in_disc(0.9);
        fx.smoke(Particle {
            life: 1.4,
            ..Particle::puff(at + off + Vec3::Y * (i % 5) as f32 * 0.35, 1.3, DUST, 0.62)
        });
        let c = if gold && i % 2 == 0 { GOLD } else { LinearRgba::new(0.28, 0.19, 0.12, 1.0) };
        let p =
            Particle { life: 0.8, size: 0.09, ..Particle::spark(at + off + Vec3::Y, Vec3::Y * 3.0, 2.4, c) };
        if gold && i % 2 == 0 { fx.glow(p) } else { fx.smoke(p) }
    }
}

fn show(
    mut commands: Commands,
    mut events: MessageReader<Happening>,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    settings: Res<Settings>,
    art: Res<Art>,
    mut fx: ResMut<Fx>,
    mut shake: ResMut<Shake>,
    mut sky: ResMut<Sky>,
) {
    let k = &reign.keep;
    let near = |p: Vec2| (1.0 - p.distance(grasp.focus) / 14.0).clamp(0.0, 1.0);
    let hero = |id: u32| k.unit(id).is_some_and(|u| u.side == das_keep::Side::Heroes);
    for Happening(e) in events.read() {
        match e {
            Event::Chipped(t) => {
                let gold = k.map.ground(*t) == Ground::Gold;
                let digger = k.units.iter().find(|u| u.goal == das_keep::world::Goal::Dig(*t));
                let at = digger.map_or(centre(*t, 1.0), |u| place(u.pos + u.dir * 0.45, 0.8));
                crumble(&mut fx, at - Vec3::Y * 0.6, 3, gold);
            }
            Event::Opened(t, was) => {
                crumble(&mut fx, centre(*t, 0.2), 26, *was == Ground::Gold);
                shake.add(0.10 * near(t.as_vec2()));
            }
            Event::Claimed(t) => {
                let at = centre(*t, 0.12);
                fx.ring(at, 1.0, LinearRgba::rgb(1.6, 0.34, 0.08), 0.6);
                for _ in 0..8 {
                    let off = fx.random_in_disc(0.8);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.8,
                        ..Particle::new(at + off, LinearRgba::new(3.0, 0.6, 0.10, 0.9), 0.05, 0.9)
                    });
                }
            }
            Event::Built(..) => shake.add(0.15),
            Event::Struck { id, pos, dir, damage, heavy, .. } => {
                let at = place(*pos, 1.1);
                let d = Vec3::new(dir.x, 0.0, dir.y);
                let bony = k.unit(*id).is_some_and(|u| u.kind == Kind::Skeleton);
                let blood = if bony {
                    LinearRgba::new(0.42, 0.36, 0.26, 1.0)
                } else {
                    LinearRgba::new(0.30, 0.012, 0.008, 1.0)
                };
                for _ in 0..if *heavy { 16 } else { 7 } {
                    fx.smoke(Particle {
                        life: 0.7,
                        size: 0.07,
                        ..Particle::spark(at, d * 3.0 + Vec3::Y * 2.0, 1.9, blood)
                    });
                }
                fx.glow(Particle::glint(
                    at,
                    LinearRgba::new(2.6, 1.7, 0.9, 0.9),
                    if *heavy { 0.6 } else { 0.32 },
                ));
                if !bony {
                    fx.mark(*pos * super::TILE + *dir * 0.6, 0.45, blood.with_alpha(0.8));
                }
                if settings.damage_numbers && *damage >= 5.0 && near(*pos) > 0.0 {
                    let color =
                        if hero(*id) { Color::srgb(1.0, 0.82, 0.46) } else { Color::srgb(0.92, 0.34, 0.26) };
                    let size = if *heavy { 25.0 } else { 17.0 };
                    fx::float(
                        &mut commands,
                        &art,
                        at + Vec3::Y * 0.9,
                        format!("{damage:.0}"),
                        color,
                        size,
                        0.8,
                    );
                }
            }
            Event::HeartStruck { .. } => {
                shake.add(0.25);
                let at = place(k.map.heart.as_vec2() + 0.5, 1.8);
                for _ in 0..14 {
                    let c = LinearRgba::new(0.4, 0.01, 0.008, 1.0);
                    fx.smoke(Particle {
                        life: 0.9,
                        size: 0.12,
                        ..Particle::spark(at, Vec3::Y * 3.0, 4.0, c)
                    });
                }
                fx::flash(&mut commands, at + Vec3::Y, LinearRgba::rgb(1.0, 0.1, 0.05), 900_000.0, 0.4);
            }
            Event::Burst { kind, pos, radius } => {
                let at = place(*pos, 0.6);
                let sort = match kind {
                    Missile::Fire => DamageKind::Fire,
                    Missile::Curse => DamageKind::Venom,
                    Missile::Bolt => DamageKind::Physical,
                };
                if *radius > 0.0 {
                    fx.burst(at, *radius * super::TILE * 0.7, sort);
                    shake.add(0.18 * near(*pos));
                }
            }
            Event::Slammed { pos, radius } => {
                let at = place(*pos, 0.15);
                fx.ring(at, *radius * super::TILE, LinearRgba::rgb(0.9, 0.62, 0.34), 0.4);
                crumble(&mut fx, at, 14, false);
                shake.add(0.35 * near(*pos));
            }
            Event::Died { pos, kind, .. } => {
                fx.mark(*pos * super::TILE, 1.0, LinearRgba::new(0.16, 0.006, 0.004, 0.85));
                if *kind == Kind::Lord {
                    shake.add(1.0);
                }
            }
            Event::Sprung { trap, at } => {
                let p = centre(*at, 0.3);
                match trap {
                    Trap::Spikes => fx.glow(Particle::glint(p, LinearRgba::new(2.0, 1.9, 1.8, 0.9), 0.8)),
                    Trap::Vent => fx.burst(p, 2.0, DamageKind::Fire),
                    Trap::Boulder => crumble(&mut fx, p, 20, false),
                }
                shake.add(0.2 * near(at.as_vec2()));
            }
            Event::Rose { pos, .. } | Event::Arrived { pos, .. } => {
                let raised = matches!(e, Event::Rose { .. });
                let c = if raised {
                    LinearRgba::new(0.35, 1.6, 0.6, 0.9)
                } else {
                    LinearRgba::new(1.0, 0.35, 2.6, 0.9)
                };
                let at = place(*pos, 0.15);
                fx.ring(at, 1.6, c, 0.7);
                for _ in 0..26 {
                    let off = fx.random_in_disc(0.8);
                    fx.glow(Particle { velocity: Vec3::Y * 3.0, ..Particle::new(at + off, c, 0.07, 1.1) });
                }
                if raised {
                    crumble(&mut fx, at, 9, false);
                }
            }
            Event::Dropped { pos, .. } => {
                for _ in 0..8 {
                    fx.smoke(Particle::puff(place(*pos, 0.1), 1.3, DUST, 0.35));
                }
            }
            Event::Slapped { pos, .. } => {
                fx.glow(Particle::glint(place(*pos, 1.2), LinearRgba::new(3.0, 1.5, 0.6, 1.0), 0.9));
                shake.add(0.12);
            }
            Event::Levelled { pos, .. } => {
                let at = place(*pos, 0.12);
                fx.ring(at, 1.2, LinearRgba::rgb(1.6, 1.0, 0.30), 0.7);
                for _ in 0..18 {
                    let off = fx.random_in_disc(0.5);
                    fx.glow(Particle { velocity: Vec3::Y * 2.8, ..Particle::new(at + off, GOLD, 0.05, 1.0) });
                }
            }
            Event::Banked { pos, gold } => {
                if near(*pos) > 0.1 {
                    fx::float(
                        &mut commands,
                        &art,
                        place(*pos, 1.4),
                        format!("+{gold}"),
                        Color::srgb(1.0, 0.80, 0.32),
                        18.0,
                        1.0,
                    );
                }
                for _ in 0..8 {
                    fx.glow(Particle::spark(place(*pos, 0.6), Vec3::Y * 3.0, 1.2, GOLD));
                }
            }
            Event::Cast { spell, level, pos, also } => {
                cast(&mut commands, &mut fx, &mut shake, &mut sky, *spell, *level, *pos, also);
            }
            Event::Changed(_)
            | Event::Loosed { .. }
            | Event::Grabbed(_)
            | Event::Learned(_)
            | Event::Say(..)
            | Event::Ended(_) => {}
        }
    }
}

/// The colour of a spell, for its light, its circle and its gauge.
pub fn hue(s: Spell) -> LinearRgba {
    match s {
        Spell::Imp => LinearRgba::rgb(1.0, 0.45, 0.12),
        Spell::Bolt => LinearRgba::rgb(0.55, 0.60, 1.6),
        Spell::Mend => LinearRgba::rgb(0.35, 1.2, 0.45),
        Spell::Frenzy => LinearRgba::rgb(1.5, 0.16, 0.08),
        Spell::Rally => LinearRgba::rgb(1.3, 0.70, 0.18),
        Spell::CaveIn => LinearRgba::rgb(0.80, 0.58, 0.36),
        Spell::Raise => LinearRgba::rgb(0.25, 1.1, 0.80),
        Spell::Hellmouth => LinearRgba::rgb(1.6, 0.42, 0.06),
    }
}

fn cast(
    commands: &mut Commands,
    fx: &mut Fx,
    shake: &mut Shake,
    sky: &mut Sky,
    spell: Spell,
    level: u8,
    pos: Vec2,
    also: &[Vec2],
) {
    let c = hue(spell);
    let power = f32::from(level);
    let at = place(pos, 0.15);
    let wide = das_keep::Keep::width(spell, level) * super::TILE;
    fx.ring(at, wide.max(1.2), c, 0.5 + power * 0.1);
    fx::flash(commands, at + Vec3::Y * 2.5, c, 500_000.0 * power, 0.35 + power * 0.12);
    shake.add([0.10, 0.28, 0.60][usize::from(level.clamp(1, 3)) - 1]);
    let rise = |fx: &mut Fx, at: Vec3, n: usize| {
        for _ in 0..n {
            let off = fx.random_in_disc(0.6);
            fx.glow(Particle {
                velocity: Vec3::Y * 2.6,
                ..Particle::new(
                    at + off,
                    LinearRgba::new(c.red * 2.0, c.green * 2.0, c.blue * 2.0, 0.9),
                    0.07,
                    1.1,
                )
            });
        }
    };
    match spell {
        Spell::Bolt => {
            for (i, p) in also.iter().enumerate() {
                // One after another, so that a storm is a storm.
                let wait = if level == 3 { i as f32 * 0.055 } else { i as f32 * 0.03 };
                sky.bolts.push(Bolt { at: place(*p, 0.1), age: -wait, seed: i as f32 * 3.7 + pos.x });
            }
            if also.is_empty() {
                sky.bolts.push(Bolt { at, age: 0.0, seed: pos.x });
            }
        }
        Spell::CaveIn => {
            for i in 0..(7 * usize::from(level)) {
                let off = fx.random_in_disc(wide * 0.9);
                sky.rocks.push(Rock { at: at + off, age: -(i as f32) * 0.03 });
            }
            crumble(fx, at, 20 * usize::from(level), false);
        }
        Spell::Hellmouth => {
            fx.burst(at, wide * 0.8, DamageKind::Fire);
            rise(fx, at, 30);
        }
        Spell::Imp => {
            fx.burst(at, 0.9, DamageKind::Fire);
            rise(fx, at, 20);
        }
        _ => {
            for _ in 0..(30 * usize::from(level)) {
                let off = fx.random_in_disc(wide);
                rise(fx, at + off, 1);
            }
            for p in also {
                rise(fx, place(*p, 0.2), 14);
                fx.ring(place(*p, 0.14), 0.9, c, 0.6);
            }
        }
    }
}

/// Things that take a moment to land.
fn linger(
    mut commands: Commands,
    time: Res<Time>,
    mut fx: ResMut<Fx>,
    mut sky: ResMut<Sky>,
    grasp: Res<Grasp>,
    reign: Res<Reign>,
) {
    let dt = time.delta_secs();
    for b in &mut sky.bolts {
        let fresh = b.age <= 0.0 && b.age + dt > 0.0;
        b.age += dt;
        if b.age <= 0.0 {
            continue;
        }
        if fresh {
            fx.burst(b.at + Vec3::Y * 0.3, 1.3, DamageKind::Storm);
            fx.mark(b.at.xz(), 0.7, LinearRgba::new(0.006, 0.005, 0.008, 0.8));
            fx::flash(
                &mut commands,
                b.at + Vec3::Y * 2.0,
                LinearRgba::rgb(0.6, 0.65, 1.0),
                1_600_000.0,
                0.22,
            );
        }
        // Drawn afresh every few frames, so it writhes.
        let fade = (1.0 - b.age / 0.32).max(0.0);
        let beat = (b.age * 22.0).floor();
        let kink = |i: f32| {
            let n = ((i * 12.9 + b.seed * 7.7 + beat * 3.1).sin() * 43_758.547).fract();
            let m = ((i * 39.3 + b.seed * 2.1 + beat * 5.7).sin() * 24_634.63).fract();
            Vec3::new(n, 0.0, m) * 0.55
        };
        let right = fx.right;
        let mut last = b.at;
        for i in 1..=9 {
            let y = i as f32 * 1.1;
            let next = b.at + Vec3::Y * y + kink(i as f32) * (y * 0.12 + 0.35);
            for (w, c) in
                [(0.34, LinearRgba::new(0.30, 0.34, 1.1, 0.35)), (0.09, LinearRgba::new(3.2, 3.2, 4.6, 1.0))]
            {
                let c = c.with_alpha(c.alpha * fade);
                fx.light
                    .quad([last - right * w, last + right * w, next + right * w, next - right * w], [c; 4]);
            }
            last = next;
        }
    }
    sky.bolts.retain(|b| b.age < 0.32);
    for r in &mut sky.rocks {
        let fresh = r.age < 0.0;
        r.age += dt * 3.2;
        if fresh {
            continue;
        }
        let y = 9.0 * (1.0 - r.age * r.age).max(0.0);
        if r.age < 1.0 {
            let c = LinearRgba::new(0.17, 0.125, 0.09, 1.0);
            let (right, up) = (fx.right * 0.42, fx.up * 0.36);
            let p = r.at + Vec3::Y * y;
            fx.overlay.brush(Style::Splat, r.at.x.floor().abs());
            fx.overlay.quad([p - right - up, p + right - up, p + right + up, p - right + up], [c; 4]);
            fx.overlay.brush(Style::Flat, 0.0);
        } else {
            crumble(&mut fx, r.at, 5, false);
        }
    }
    sky.rocks.retain(|r| r.age < 1.0);

    // What dragging the hand over the ground would do.
    if let Some((a, b)) = grasp.stretch() {
        let k = &reign.keep;
        let c = grasp.ink();
        for t in between(a, b).filter(|t| grasp.suits(k, *t)).take(900) {
            let y = super::ground::top(k, t);
            let at = centre(t, y);
            let glow = 0.55 + 0.25 * fx.pulse(7.0);
            fx.light.patch(at, 0.90, 0.0, c.with_alpha(0.16 * glow));
            let corner = |x: f32, z: f32| at + Vec3::new(x, 0.0, z);
            let e = 0.95;
            for (p, q) in [
                (corner(-e, -e), corner(e, -e)),
                (corner(e, -e), corner(e, e)),
                (corner(e, e), corner(-e, e)),
                (corner(-e, e), corner(-e, -e)),
            ] {
                fx.light.strip(p, q, 0.075, c.with_alpha(glow), c.with_alpha(glow));
            }
        }
    }
    let _ = TALL;
}
