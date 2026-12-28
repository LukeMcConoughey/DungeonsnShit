//! Imps, minions and heroes, alive and otherwise.

use super::{Happening, Reign, centre, hand::Grasp, place, reigning};
use crate::{
    Screen,
    actors::{Actor, Remains, Stage, Workshop, pose_recruit, spawn_kept},
    fx::{Fx, Particle, Style},
    markers::Cue,
    session::Content,
};
use bevy::{light::NotShadowCaster, mesh::MeshTag, prelude::*};
use das_keep::{
    Doing, Event, Keep, Kind, Side, Unit,
    map::{square, tile},
    world::{Blaze, Field, Missile},
};
use das_rules::effects::Status;
use das_sim::{EntityKind, EntitySnap, Pose};
use std::collections::HashMap;

#[derive(Resource, Default)]
struct Folk {
    live: HashMap<u32, Entity>,
    /// By who they were.
    fallen: HashMap<u32, Entity>,
    boulders: HashMap<u32, Entity>,
    /// How far each is drawn from where the rules have them, so that a crowd can be read.
    aside: HashMap<u32, Vec2>,
    banner: Option<Entity>,
    standard: Option<Entity>,
    /// What came up out of the ground, by where.
    mouths: HashMap<IVec2, Vec<Entity>>,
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
    mut actors: Query<(&mut Actor, &mut Transform)>,
) {
    for Happening(e) in events.read() {
        match e {
            Event::Struck { id, heavy, .. } => {
                if let Some((mut a, _)) = folk.live.get(id).and_then(|e| actors.get_mut(*e).ok()) {
                    a.strike(*heavy);
                }
            }
            Event::Slapped { id, .. } => {
                if let Some((mut a, _)) = folk.live.get(id).and_then(|e| actors.get_mut(*e).ok()) {
                    a.strike(true);
                }
            }
            Event::Died { id, dir, kind: e_kind, pos } => {
                let Some(e) = folk.live.remove(id) else { continue };
                let stays = reign.keep.bodies.iter().any(|b| b.was == *id);
                let lord = matches!(e_kind, Kind::Lord);
                let lasts = if stays {
                    f32::MAX
                } else if lord {
                    4.2
                } else {
                    1.5
                };
                // Nobody falls into a wall if there is floor to fall on.
                let map = &reign.keep.map;
                let size = das_keep::world::girth(*e_kind) * 3.6;
                let clear = |d: Vec2| (1..=4).all(|n| map.open(tile(*pos + d * size * n as f32 / 4.0)));
                let turn = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.2, -2.2, 2.8, -2.8]
                    .into_iter()
                    .find(|a| clear(Vec2::from_angle(*a).rotate(*dir)))
                    .unwrap_or(0.0);
                let dir = Vec2::from_angle(turn).rotate(*dir);
                if let Ok((_, mut at)) = actors.get_mut(e) {
                    at.rotation = Quat::from_rotation_y((-dir.x).atan2(-dir.y));
                }
                let shove = if lord { 0.8 } else { 3.0 };
                commands.entity(e).insert(Remains::new(Vec3::new(dir.x, 0.0, dir.y) * shove, lasts));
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
    mut folk: ResMut<Folk>,
    mut stage: ResMut<Stage>,
    mut shop: Workshop,
    mut fx: ResMut<Fx>,
    mut actors: Query<(&mut Actor, &mut Transform), Without<Remains>>,
    mut joints: Query<&mut Transform, Without<Actor>>,
    mut tags: Query<&mut MeshTag>,
) {
    let dt = if reign.frozen() { 0.0 } else { time.delta_secs().min(0.05) * reign.speed * reign.slowed };
    let k = &reign.keep;
    make_room(&mut folk.aside, &reign, &grasp, time.delta_secs());
    let bare = grasp.bare || grasp.scene > 0.3;
    for u in &k.units {
        let mut pos = reign.at(u.id, u.pos) + folk.aside.get(&u.id).copied().unwrap_or_default();
        let held = k.hand.iter().position(|h| *h == u.id);
        if held.is_some() {
            pos = grasp.cursor;
        }
        let foe = u.side == Side::Heroes;
        let cue = cue(u, pos, k.time + reign.blend * das_keep::DT);
        let Some(e) = folk.live.get(&u.id) else {
            let e = {
                // A Lord who changed sides is still himself.
                let land = u.lord.unwrap_or_else(|| k.guise(u).look);
                let kind = if u.lord.is_some() { Kind::Lord } else { u.kind };
                spawn_kept(&mut commands, &mut stage, &mut shop, &content, kind, foe, land, &cue)
            };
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
        // Cold light under whoever came down here, warm under whoever lives here.
        let side = if foe {
            Some(LinearRgba::new(0.30, 0.62, 1.0, 0.85))
        } else if hovered || k.ridden == Some(u.id) {
            Some(LinearRgba::new(1.3, 0.80, 0.24, 0.95))
        } else if u.kind != Kind::Imp {
            // Green, because everything else down here is on fire.
            Some(LinearRgba::new(0.30, 0.80, 0.16, 0.50))
        } else {
            None
        };
        let wide = das_keep::world::girth(u.kind) * super::TILE;
        if let Some(c) = side.filter(|_| !bare) {
            let r = wide.max(0.55);
            fx.light.ring(place(pos, 0.12), r - 0.10, r, c.with_alpha(0.0), c.with_alpha(c.alpha * 0.8));
            fx.light.ring(place(pos, 0.12), r, r + 0.09, c.with_alpha(c.alpha * 0.8), c.with_alpha(0.0));
        }
        let share = u.health / u.max_health;
        // Theirs always, yours only when it matters, or nobody can tell what is what.
        let hurt = if foe { share < 0.995 } else { u.kind != Kind::Imp && share < 0.55 };
        if foe && u.kind == Kind::Lord && !bare {
            crowned(&mut fx, place(pos, high + 0.30), place(pos, 0.13), wide.max(0.9));
        }
        // The Lord has one at the top of the screen.
        if u.kind != Kind::Lord && (hovered || hurt) && !bare {
            let c = if foe {
                LinearRgba::new(0.10, 0.36, 0.85, 1.0)
            } else {
                // The colour of the ring at their feet.
                LinearRgba::new(0.24, 0.62, 0.10, 1.0)
            };
            bar(&mut fx, place(pos, high + 0.35), u, c, hovered, if foe { 1.6 } else { 1.0 });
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

/// The rules let friends share a corridor. The eye does not, so they are drawn a little apart.
fn make_room(aside: &mut HashMap<u32, Vec2>, reign: &Reign, grasp: &Grasp, dt: f32) {
    /// The furthest anybody is drawn from where they are.
    const FAR: f32 = 0.30;
    /// How far from a Lord's entrance, or his end, everybody else is drawn.
    const STAGE: f32 = 1.9;
    let k = &reign.keep;
    let fixed =
        |u: &Unit| u.held() || k.ridden == Some(u.id) || matches!(u.doing, Doing::Sleep | Doing::Study);
    let crowd: Vec<(u32, Vec2, f32)> = k
        .units
        .iter()
        .filter(|u| u.kind != Kind::Imp && !fixed(u))
        .map(|u| (u.id, reign.at(u.id, u.pos), das_keep::world::girth(u.kind) * 1.12))
        .collect();
    let mut off = vec![Vec2::ZERO; crowd.len()];
    for _ in 0..3 {
        for i in 0..crowd.len() {
            for j in i + 1..crowd.len() {
                let gap = (crowd[i].1 + off[i]) - (crowd[j].1 + off[j]);
                let short = crowd[i].2 + crowd[j].2 - gap.length();
                if short <= 0.0 {
                    continue;
                }
                let away = gap.try_normalize().unwrap_or_else(|| Vec2::from_angle(crowd[i].0 as f32));
                off[i] += away * short * 0.4;
                off[j] -= away * short * 0.4;
            }
        }
    }
    let ease = 1.0 - (-7.0 * dt).exp();
    let wanted: HashMap<u32, Vec2> = crowd
        .iter()
        .zip(&off)
        .map(|((id, at, wide), o)| {
            let mut o = o.clamp_length_max(FAR);
            // They all step back from whoever has the stage.
            let from = *at + o - grasp.star;
            let near = STAGE * grasp.scene - from.length();
            if near > 0.0 && k.unit(*id).is_some_and(|u| u.kind != Kind::Lord || u.side == Side::Keeper) {
                // Nobody stands between them and the audience.
                let back = grasp.back();
                let away = from.normalize_or(-back);
                let front = away.dot(back).max(0.0);
                let side = back.perp() * if back.perp().dot(away) < 0.0 { -1.0 } else { 1.0 };
                o += (away + side * front * 1.2).normalize_or(side) * (near + front * 0.9);
            }
            // Nobody is drawn inside a wall.
            let clear = |o: Vec2| k.map.open(tile(*at + o + o.normalize_or_zero() * *wide * 0.6));
            let o = [o, Vec2::new(o.x, 0.0), Vec2::new(0.0, o.y)].into_iter().find(|o| clear(*o));
            (*id, o.unwrap_or_default())
        })
        .collect();
    aside.retain(|id, o| wanted.contains_key(id) || o.length() > 0.01);
    for id in wanted.keys() {
        aside.entry(*id).or_default();
    }
    for (id, o) in aside.iter_mut() {
        *o = o.lerp(wanted.get(id).copied().unwrap_or_default(), ease);
    }
}

/// Which of the fifteen squares of a numeral are filled, a row at a time.
const DIGITS: [u16; 10] = [
    0b111_101_101_101_111,
    0b010_110_010_010_111,
    0b111_001_111_100_111,
    0b111_001_111_001_111,
    0b101_101_111_001_001,
    0b111_100_111_001_111,
    0b111_100_111_101_111,
    0b111_001_010_010_010,
    0b111_101_111_101_111,
    0b111_101_111_001_111,
];

/// Nobody should have to look for the Lord.
fn crowned(fx: &mut Fx, at: Vec3, feet: Vec3, wide: f32) {
    let gold = LinearRgba::new(1.9, 1.15, 0.30, 0.95);
    let clear = gold.with_alpha(0.0);
    let beat = 1.0 + fx.pulse(2.4) * 0.05;
    let r = wide * beat;
    fx.light.ring(feet, r - 0.22, r, clear, gold);
    fx.light.ring(feet, r, r + 0.10, gold, clear);
    fx.light.ring(feet, r + 0.20, r + 0.26, gold.with_alpha(0.5), gold.with_alpha(0.5));
    let (right, up) = (fx.right, fx.up);
    let p = |x: f32, y: f32| at + right * x + up * y;
    for (grow, c) in
        [(0.05, LinearRgba::new(0.0, 0.0, 0.0, 0.9)), (0.0, LinearRgba::new(1.0, 0.66, 0.16, 1.0))]
    {
        let g = grow;
        fx.overlay
            .quad([p(-0.30 - g, -g), p(0.30 + g, -g), p(0.30 + g, 0.11 + g), p(-0.30 - g, 0.11 + g)], [c; 4]);
        for (x, tall) in [(-0.22, 0.30), (0.0, 0.42), (0.22, 0.30)] {
            let half = 0.10 + g;
            let tip = p(x, tall + g * 1.6);
            fx.overlay.quad([p(x - half, 0.08), p(x + half, 0.08), tip, tip], [c; 4]);
        }
    }
}

/// Health, with the level beside it.
fn bar(fx: &mut Fx, at: Vec3, u: &Unit, c: LinearRgba, full: bool, thick: f32) {
    let (right, up) = (fx.right, fx.up);
    let share = (u.health / u.max_health).clamp(0.0, 1.0);
    let mut slab = |x0: f32, x1: f32, y0: f32, y1: f32, c: LinearRgba| {
        let p = |x: f32, y: f32| at + right * x + up * y;
        fx.overlay.quad([p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], [c; 4]);
    };
    let half = 0.44;
    let black = LinearRgba::new(0.0, 0.0, 0.0, 0.85);
    slab(-half - 0.04, half + 0.04, -0.04, 0.09 * thick + 0.04, black);
    slab(-half, -half + half * 2.0 * share, 0.0, 0.09 * thick, c.with_alpha(1.0));
    // The rest is for whoever is being looked at.
    if !full {
        return;
    }
    slab(-half - 0.29, -half - 0.03, -0.09, 0.18, black);
    let level = usize::from(u.level);
    let digits: &[usize] = if level > 9 { &[level / 10 % 10, level % 10] } else { &[level] };
    let dot = 0.036;
    let wide = digits.len() as f32 * 4.0 - 1.0;
    let left = -half - 0.16 - wide * dot * 0.5;
    for (n, d) in digits.iter().enumerate() {
        for i in (0..15).filter(|i| DIGITS[*d] & (1 << (14 - i)) != 0) {
            let x = left + ((i % 3) + n * 4) as f32 * dot;
            let y = 0.045 + (2.0 - (i / 3) as f32) * dot;
            slab(x, x + dot, y - dot * 0.5, y + dot * 0.5, LinearRgba::new(1.0, 0.78, 0.36, 1.0));
        }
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
        blaze(&mut fx, k, f, dt);
    }
    mouths(&mut commands, k, &mut folk, &mut shop, &mut props);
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
    match (&k.standard, folk.standard) {
        (Some(b), None) => {
            let mesh = shop.library.prop(&mut shop.meshes, "lord_standard");
            let at = Transform::from_translation(place(b.pos, 0.0)).with_scale(Vec3::splat(1.35));
            folk.standard = Some(raise(&mut commands, &shop, mesh, at));
        }
        (None, Some(e)) => {
            commands.entity(e).despawn();
            folk.standard = None;
        }
        (Some(b), Some(_)) => {
            let t = (fx.clock * 0.8).fract();
            let c = LinearRgba::new(1.5, 1.2, 0.55, 0.7 * (1.0 - t));
            fx.light.ring(place(b.pos, 0.12), t * 5.0, t * 5.0 + 0.3, c, c.with_alpha(0.0));
        }
        _ => {}
    }
}

fn raise(commands: &mut Commands, shop: &Workshop, mesh: Handle<Mesh>, at: Transform) -> Entity {
    let look = MeshMaterial3d(shop.library.thing.clone());
    commands.spawn((Effect, Mesh3d(mesh), look, MeshTag::default(), at)).id()
}

/// Ground that is on fire, or worse. It stops at the walls.
fn blaze(fx: &mut Fx, k: &Keep, f: &Field, dt: f32) {
    let r = f.radius * super::TILE;
    let at = place(f.pos, 0.10);
    let fade = (f.left / 0.6).min(1.0) * ((f.total - f.left) / 0.25).clamp(0.0, 1.0);
    let gas = f.sort == Blaze::Gas;
    let (c, style) = match f.sort {
        Blaze::Gas => (LinearRgba::new(0.42, 0.72, 0.10, 0.62 * fade), Style::Venom),
        Blaze::Hell(_) => (LinearRgba::new(0.44, 0.066, 0.010, 0.8 * fade), Style::Fire),
        _ => (LinearRgba::new(1.0, 0.34, 0.07, 0.8 * fade), Style::Fire),
    };
    let open = |t: IVec2| !k.map.ground(t).solid();
    fx.ground.brush(style, 7.0);
    let reach = f.radius.ceil() as i32;
    for t in square(tile(f.pos), reach).filter(|t| open(*t)) {
        let far = (t.as_vec2() + 0.5).distance(f.pos) / f.radius;
        if far < 1.05 {
            let c = c.with_alpha(c.alpha * (1.25 - far).min(1.0));
            fx.ground.patch(centre(t, 0.10), 1.35, fx_turn(t.as_vec2()), c);
        }
    }
    fx.ground.brush(Style::Flat, 0.0);
    if !gas {
        let edge = LinearRgba::new(0.75, 0.10, 0.01, 0.35 * fade);
        fx.light.ring(at, r * 0.90, r, c.with_alpha(0.0), edge);
    }
    for _ in 0..(r * dt * if gas { 26.0 } else { 38.0 }).ceil() as usize {
        let off = fx.random_in_disc(r * 0.95);
        if !open(tile((at + off).xz() / super::TILE)) {
            continue;
        }
        if gas {
            let c = LinearRgba::new(0.13, 0.19, 0.03, 0.5 * fade);
            fx.smoke(Particle { life: 1.5, ..Particle::puff(at + off + Vec3::Y * 0.3, 0.5, c, 0.6) });
        } else {
            let mut flame = Particle::flame(at + off);
            flame.velocity *= 1.5;
            flame.size *= 0.62;
            fx.glow(flame);
        }
    }
}

/// The part of a Hellmouth that is not on fire.
fn mouths(
    commands: &mut Commands,
    k: &Keep,
    folk: &mut Folk,
    shop: &mut Workshop,
    props: &mut Query<&mut Transform, With<Effect>>,
) {
    folk.mouths.retain(|t, all| {
        let there = k.fields.iter().any(|f| matches!(f.sort, Blaze::Hell(_)) && tile(f.pos) == *t);
        if !there {
            for e in all {
                commands.entity(*e).despawn();
            }
        }
        there
    });
    for f in &k.fields {
        let Blaze::Hell(level) = f.sort else { continue };
        let power = f32::from(level);
        let age = f.total - f.left;
        // Up like something that has been waiting, down like something that is full.
        let up = (age * 3.2).min(1.0);
        let up = 1.0 - (1.0 - up).powi(3);
        let up = up.min((f.left * 1.8).clamp(0.0, 1.0));
        let size = 0.95 + power * 0.42;
        let chew = 1.0 + (age * 5.5).sin() * 0.05;
        let middle = place(f.pos, -1.5 * (1.0 - up));
        let mut poses =
            vec![Transform::from_translation(middle).with_scale(Vec3::new(size * chew, size, size * chew))];
        for i in 0..usize::from(level) * 3 {
            let turn = i as f32 * 2.4 + f.pos.x;
            let far = f.radius * if i % 2 == 0 { 0.62 } else { 0.86 };
            let at = f.pos + Vec2::from_angle(turn) * far;
            if k.map.ground(tile(at)).solid() {
                continue;
            }
            // They grope about, each in its own time.
            let t = age * 2.6 + i as f32 * 1.9;
            let lean = Quat::from_rotation_y(-turn + t.sin() * 0.5)
                * Quat::from_rotation_z(0.18 + (t * 1.3).sin() * 0.22)
                * Quat::from_rotation_x((t * 0.9).cos() * 0.25);
            let late = (up * 1.6 - i as f32 * 0.07).clamp(0.0, 1.0);
            poses.push(
                Transform::from_translation(place(at, -1.9 * (1.0 - late)))
                    .with_rotation(lean)
                    .with_scale(Vec3::splat(0.85 + power * 0.18)),
            );
        }
        let all = folk.mouths.entry(tile(f.pos)).or_default();
        for (i, pose) in poses.into_iter().enumerate() {
            if let Some(e) = all.get(i) {
                if let Ok(mut t) = props.get_mut(*e) {
                    *t = pose;
                }
                continue;
            }
            let name = if i == 0 { "maw" } else { "hell_arm" };
            let mesh = shop.library.prop(&mut shop.meshes, name);
            all.push(raise(commands, shop, mesh, pose));
        }
    }
}

fn fx_turn(p: Vec2) -> f32 {
    p.x * 1.3 + p.y
}
