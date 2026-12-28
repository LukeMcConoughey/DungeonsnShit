//! Imps, minions and heroes, alive and otherwise.

use super::{Happening, Reign, hand::Grasp, place, reigning};
use crate::{
    Screen,
    actors::{Actor, Remains, Stage, Workshop, pose_recruit, spawn_kept},
    fx::{Fx, Particle, Style},
    markers::Cue,
    session::Content,
    settings::Settings,
};
use bevy::{light::NotShadowCaster, mesh::MeshTag, prelude::*};
use das_keep::{Doing, Event, Kind, Side, Unit, world::Missile};
use das_rules::effects::Status;
use das_sim::{EntityKind, EntitySnap, Pose};
use std::collections::HashMap;

#[derive(Resource, Default)]
struct Folk {
    live: HashMap<u32, Entity>,
    /// By who they were.
    fallen: HashMap<u32, Entity>,
    boulders: HashMap<u32, Entity>,
    banner: Option<Entity>,
}

/// Belongs to the dungeon, but is nobody.
#[derive(Component)]
struct Effect;

pub fn plugin(app: &mut App) {
    app.init_resource::<Folk>()
        .add_systems(Update, (reel, walk, lie, fly).chain().run_if(reigning))
        .add_systems(OnExit(Screen::Keep), clear);
}

fn clear(mut commands: Commands, mut folk: ResMut<Folk>, effects: Query<Entity, With<Effect>>) {
    // Whoever is an actor is cleared away with the other actors.
    for e in &effects {
        commands.entity(e).despawn();
    }
    *folk = Folk::default();
}

/// Reacts to blows and deaths.
fn reel(
    mut commands: Commands,
    mut events: MessageReader<Happening>,
    reign: Res<Reign>,
    mut folk: ResMut<Folk>,
    mut actors: Query<&mut Actor>,
) {
    for Happening(e) in events.read() {
        match e {
            Event::Struck { id, heavy, .. } => {
                if let Some(mut a) = folk.live.get(id).and_then(|e| actors.get_mut(*e).ok()) {
                    a.strike(*heavy);
                }
            }
            Event::Slapped { id, .. } => {
                if let Some(mut a) = folk.live.get(id).and_then(|e| actors.get_mut(*e).ok()) {
                    a.strike(true);
                }
            }
            Event::Died { id, dir, .. } => {
                let Some(e) = folk.live.remove(id) else { continue };
                let stays = reign.keep.bodies.iter().any(|b| b.was == *id);
                let lasts = if stays { f32::MAX } else { 1.5 };
                commands.entity(e).insert(Remains::new(Vec3::new(dir.x, 0.0, dir.y) * 3.0, lasts));
                if stays {
                    folk.fallen.insert(*id, e);
                }
            }
            _ => {}
        }
    }
}

/// How long one swing of a pick takes.
const STROKE: f32 = 0.62;

/// What a unit is doing, in terms the animation understands.
fn cue(u: &Unit, pos: Vec2, clock: f32) -> Cue {
    let part = |f: f32| (f.clamp(0.0, 1.0) * 255.0) as u8;
    let (pose, progress) = match u.doing {
        Doing::Work => {
            let t = (clock / STROKE + u.id as f32 * 0.37).fract();
            if t < 0.6 {
                (Pose::Winding(0), part(t / 0.6))
            } else {
                (Pose::Recovering(0), part((t - 0.6) / 0.4))
            }
        }
        Doing::Swing { left, total, .. } => (Pose::Winding(0), part(1.0 - left / total)),
        Doing::Rest { left, total } => (Pose::Recovering(0), part(1.0 - left / total)),
        Doing::Sleep => (Pose::Asleep, 0),
        Doing::Study => (Pose::Raising, 0),
        _ => (Pose::Idle, 0),
    };
    let mut status = 0;
    if matches!(u.doing, Doing::Reel { .. } | Doing::Held) {
        status |= Status::Staggered.bit();
    }
    if u.hasted > 0.0 && u.kind != Kind::Imp {
        status |= Status::Burning.bit();
    }
    if u.expires.is_some() {
        status |= Status::Chilled.bit();
    }
    let snap = EntitySnap {
        id: u.id,
        kind: EntityKind::Monster(0),
        at: [0; 2],
        facing: 0,
        health: part(u.health / u.max_health),
        pose,
        progress,
        status,
        elite: false,
        title: 0,
        strain: 0,
        size: 6,
    };
    Cue { snap, pos: pos * super::TILE, dir: u.dir, local: false, keen: false }
}

fn walk(
    mut commands: Commands,
    time: Res<Time>,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    content: Res<Content>,
    settings: Res<Settings>,
    mut folk: ResMut<Folk>,
    mut stage: ResMut<Stage>,
    mut shop: Workshop,
    mut fx: ResMut<Fx>,
    mut actors: Query<(&mut Actor, &mut Transform), Without<Remains>>,
    mut joints: Query<&mut Transform, Without<Actor>>,
    mut tags: Query<&mut MeshTag>,
) {
    let dt = if reign.paused { 0.0 } else { time.delta_secs().min(0.05) };
    let k = &reign.keep;
    for u in &k.units {
        let mut pos = reign.at(u.id, u.pos);
        let held = k.hand.iter().position(|h| *h == u.id);
        if held.is_some() {
            pos = grasp.cursor;
        }
        let cue = cue(u, pos, k.time + reign.blend * das_keep::DT);
        let Some(e) = folk.live.get(&u.id) else {
            let e = spawn_kept(&mut commands, &mut stage, &mut shop, &content, u.kind, &cue);
            folk.live.insert(u.id, e);
            continue;
        };
        let Ok((mut a, mut root)) = actors.get_mut(*e) else { continue };
        if dt > 0.0 {
            pose_recruit(&mut a, &mut root, &shop.library, &mut joints, &cue, dt);
            a.finish(&cue, dt, &mut tags);
        }
        let high = a.height();
        if let Some(i) = held {
            // Hangs from the fingers, with the others under it.
            let a = i as f32 * 2.4 + 0.6;
            let ring = if i == 0 { 0.0 } else { 0.55 };
            root.translation = place(pos, 2.0 - i as f32 * 0.12) + Vec3::new(a.cos(), 0.0, a.sin()) * ring;
            root.rotation *= Quat::from_rotation_z((k.time * 5.0 + i as f32).sin() * 0.25);
            continue;
        }
        // Up on the furniture.
        root.translation.y = if u.doing == Doing::Sleep { 0.22 } else { 0.03 };
        let feet = place(pos, 0.06);
        let black = LinearRgba::new(0.0, 0.0, 0.0, 0.62);
        fx.ground.ring(feet, 0.0, 0.62, black, black.with_alpha(0.0));
        let hovered = grasp.unit == Some(u.id);
        let side = if u.side == Side::Heroes {
            Some(LinearRgba::new(0.30, 0.62, 1.0, 0.85))
        } else if hovered {
            Some(LinearRgba::new(1.0, 0.62, 0.16, 0.95))
        } else if u.kind != Kind::Imp {
            Some(settings.vision.hostile() * 0.55)
        } else {
            None
        };
        if let Some(c) = side {
            fx.light.ring(place(pos, 0.12), 0.50, 0.60, c.with_alpha(0.0), c.with_alpha(0.75));
            fx.light.ring(place(pos, 0.12), 0.60, 0.70, c.with_alpha(0.75), c.with_alpha(0.0));
        }
        if u.health < u.max_health - 0.5 || hovered {
            bar(&mut fx, place(pos, high + 0.35), u);
        }
        if u.load > 0 && fx.chance(dt * 5.0) {
            fx.glow(Particle::glint(place(pos, 0.9), LinearRgba::new(3.2, 2.2, 0.7, 0.9), 0.07));
        }
        if u.hasted > 0.0 && fx.chance(dt * 9.0) {
            let off = fx.random_in_disc(0.35);
            fx.glow(Particle {
                velocity: Vec3::Y * 1.6,
                ..Particle::new(place(pos, 0.6) + off, LinearRgba::new(3.0, 0.7, 0.10, 0.8), 0.05, 0.7)
            });
        }
        if u.gripe > 0.75 && fx.chance(dt * 2.0) {
            fx.smoke(Particle::puff(place(pos, high), 0.2, LinearRgba::new(0.02, 0.02, 0.02, 0.6), 0.24));
        }
    }
}

/// Health, with a dot for every level above the first.
fn bar(fx: &mut Fx, at: Vec3, u: &Unit) {
    let (right, up) = (fx.right, fx.up);
    let share = (u.health / u.max_health).clamp(0.0, 1.0);
    let mut slab = |x0: f32, x1: f32, y0: f32, y1: f32, c: LinearRgba| {
        let p = |x: f32, y: f32| at + right * x + up * y;
        fx.overlay.quad([p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], [c; 4]);
    };
    let half = if u.kind == Kind::Lord { 0.95 } else { 0.48 };
    slab(-half - 0.03, half + 0.03, -0.03, 0.13, LinearRgba::new(0.0, 0.0, 0.0, 0.85));
    let c = if u.side == Side::Heroes {
        LinearRgba::new(0.10, 0.36, 0.85, 1.0)
    } else {
        LinearRgba::new(0.72, 0.09, 0.04, 1.0)
    };
    slab(-half, -half + half * 2.0 * share, 0.0, 0.10, c);
    for i in 1..u.level {
        let x = -half + f32::from(i - 1) * 0.12;
        slab(x, x + 0.075, 0.17, 0.245, LinearRgba::new(1.0, 0.72, 0.25, 1.0));
    }
}

/// Where the fallen are, until they are not needed any more.
fn lie(
    reign: Res<Reign>,
    mut folk: ResMut<Folk>,
    mut fx: ResMut<Fx>,
    time: Res<Time>,
    mut remains: Query<(&mut Remains, &mut Transform)>,
) {
    let k = &reign.keep;
    let ease = 1.0 - (-14.0 * time.delta_secs()).exp();
    folk.fallen.retain(|was, e| {
        let Ok((mut r, mut at)) = remains.get_mut(*e) else { return false };
        let Some(b) = k.bodies.iter().find(|b| b.was == *was) else {
            r.end();
            return false;
        };
        if b.carried.is_some() || b.racked.is_some() {
            let y = if b.racked.is_some() { 0.55 } else { 0.10 };
            at.translation = at.translation.lerp(place(b.pos, y), ease);
        }
        if let Some(t) = b.racked {
            // How far along it is with changing its mind.
            let at = place(b.pos, 1.9);
            let c = LinearRgba::new(0.95, 0.30, 0.08, 1.0);
            let (right, up) = (fx.right, fx.up);
            let edge = at + right * (t - 0.5) * 1.0;
            let left = at - right * 0.5;
            fx.overlay.quad([left, edge, edge + up * 0.09, left + up * 0.09], [c; 4]);
        } else if b.breathing && fx.chance(time.delta_secs() * 3.0) {
            fx.smoke(Particle::puff(place(b.pos, 0.4), 0.15, LinearRgba::new(0.3, 0.3, 0.34, 0.25), 0.16));
        }
        true
    });
}

/// Missiles, fires, boulders and the banner.
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    reign: Res<Reign>,
    mut folk: ResMut<Folk>,
    mut shop: Workshop,
    mut fx: ResMut<Fx>,
    mut props: Query<&mut Transform, With<Effect>>,
) {
    let k = &reign.keep;
    let dt = time.delta_secs();
    for s in &k.shots {
        let speed = if s.kind == Missile::Bolt { 11.0 } else { 7.5 };
        let at = place(s.pos + s.dir * speed * das_keep::DT * reign.blend, 1.15);
        let dir = Vec3::new(s.dir.x, 0.0, s.dir.y);
        match s.kind {
            Missile::Bolt => {
                let c = LinearRgba::new(1.1, 0.95, 0.75, 0.9);
                fx.light.strip(at - dir * 0.9, at, 0.07, c.with_alpha(0.0), c);
            }
            Missile::Curse => {
                fx.comet(at, dir, 0.20, LinearRgba::new(0.35, 1.6, 0.75, 0.9), s.id as f32);
            }
            Missile::Fire => {
                fx.comet(at, dir, 0.30, LinearRgba::new(2.8, 0.75, 0.10, 0.95), s.id as f32);
                fx.glow(Particle::flame(at));
            }
        }
    }
    for f in &k.fields {
        let r = f.radius * super::TILE;
        let at = place(f.pos, 0.10);
        let fade = (f.left / 0.6).min(1.0) * ((f.total - f.left) / 0.25).min(1.0);
        let c = LinearRgba::new(1.0, 0.28, 0.05, 0.85 * fade);
        fx.ground.brush(Style::Fire, 7.0).patch(at, r, fx_turn(f.pos), c);
        fx.ground.brush(Style::Flat, 0.0);
        fx.light.ring(at, r * 0.88, r, c.with_alpha(0.0), LinearRgba::new(1.6, 0.42, 0.06, 0.7 * fade));
        for _ in 0..(r * dt * 80.0).ceil() as usize {
            let off = fx.random_in_disc(r * 0.9);
            let mut flame = Particle::flame(at + off);
            flame.velocity *= 1.5;
            flame.size *= 0.62;
            fx.glow(flame);
        }
    }
    folk.boulders.retain(|id, e| {
        let there = k.boulders.iter().any(|b| b.id == *id);
        if !there {
            commands.entity(*e).despawn();
        }
        there
    });
    for b in &k.boulders {
        let at = place(b.pos + b.dir * 6.5 * das_keep::DT * reign.blend, 0.80);
        if let Some(mut t) = folk.boulders.get(&b.id).and_then(|e| props.get_mut(*e).ok()) {
            let axis = Vec3::Y.cross(Vec3::new(b.dir.x, 0.0, b.dir.y));
            let rolled = t.translation.distance(at) / 0.74;
            t.rotation = Quat::from_axis_angle(axis, rolled) * t.rotation;
            t.translation = at;
            fx.smoke(Particle::puff(at.with_y(0.1), 0.8, LinearRgba::new(0.16, 0.12, 0.09, 0.5), 0.35));
        } else {
            let mesh = shop.library.prop(&mut shop.meshes, "boulder");
            let e = commands
                .spawn((
                    Effect,
                    Mesh3d(mesh),
                    MeshMaterial3d(shop.library.thing.clone()),
                    MeshTag::default(),
                    Transform::from_translation(at),
                ))
                .id();
            folk.boulders.insert(b.id, e);
        }
    }
    match (&k.banner, folk.banner) {
        (Some(b), None) => {
            let mesh = shop.library.prop(&mut shop.meshes, "war_banner");
            let e = commands
                .spawn((
                    Effect,
                    Mesh3d(mesh),
                    MeshMaterial3d(shop.library.thing.clone()),
                    MeshTag::default(),
                    NotShadowCaster,
                    Transform::from_translation(place(b.pos, 0.0)),
                ))
                .id();
            folk.banner = Some(e);
        }
        (None, Some(e)) => {
            commands.entity(e).despawn();
            folk.banner = None;
        }
        (Some(b), Some(e)) => {
            if let Ok(mut t) = props.get_mut(e) {
                // Drops in from above.
                let goal = place(b.pos, 0.0);
                t.translation = goal.with_y(t.translation.y * (1.0 - (12.0 * dt).min(1.0)));
            }
            let t = fx.clock.fract();
            let c = LinearRgba::new(1.4, 0.30, 0.06, 0.6 * (1.0 - t));
            fx.light.ring(place(b.pos, 0.12), t * 3.0, t * 3.0 + 0.25, c, c.with_alpha(0.0));
        }
        _ => {}
    }
}

fn fx_turn(p: Vec2) -> f32 {
    p.x * 1.3 + p.y
}
