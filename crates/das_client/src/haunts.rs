//! What moves into a spell's ground and stays while it lasts: crows, pyres.

use crate::{
    Screen,
    fx::{Fx, Particle, ground},
    library::Library,
    session::{Content, Session},
};
use bevy::prelude::*;
use das_rules::Pcg32;
use das_sim::{EntityKind, Pose};
use std::{collections::HashMap, f32::consts::TAU};

const FLOCK: usize = 16;

/// One crow, going round something it has plans for.
#[derive(Component)]
struct Crow {
    zone: u32,
    centre: Vec2,
    reach: f32,
    phase: f32,
    pace: f32,
    age: f32,
    /// Counts up once there is nothing left to eat.
    leaving: f32,
    beat: bool,
}

#[derive(Component)]
struct Pyre {
    zone: u32,
    age: f32,
    leaving: f32,
}

#[derive(Resource)]
struct Rookery {
    wings: [Handle<Mesh>; 2],
    stake: Handle<Mesh>,
    known: HashMap<u32, bool>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Game), setup)
        .add_systems(
            Update,
            (gather, fly, burn).chain().run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
        )
        .add_systems(OnExit(Screen::Game), clear);
}

fn setup(mut commands: Commands, mut library: ResMut<Library>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut prop = |name| library.prop(&mut meshes, name);
    commands.insert_resource(Rookery {
        wings: [prop("crow_up"), prop("crow_down")],
        stake: prop("stake"),
        known: HashMap::new(),
    });
}

/// Matches what is on the ground to the zones the server says exist.
fn gather(
    mut commands: Commands,
    session: Res<Session>,
    content: Res<Content>,
    library: Res<Library>,
    mut rookery: ResMut<Rookery>,
    mut crows: Query<&mut Crow>,
    mut pyres: Query<&mut Pyre>,
    mut dice: Local<Option<Pcg32>>,
) {
    let rng = dice.get_or_insert_with(|| Pcg32::new(66, 6));
    let rookery = &mut *rookery;
    rookery.known.values_mut().for_each(|here| *here = false);
    session.client.interpolated(|e, pos, _| {
        let EntityKind::Zone(ability) = e.kind else { return };
        let def = content.ability(ability);
        let (feast, pyre) = (def.id == "crow_feast", def.id == "nine_pyres");
        if !(feast || pyre && e.pose == Pose::Live) || rookery.known.insert(e.id, true).is_some() {
            return;
        }
        if feast {
            for i in 0..FLOCK {
                commands.spawn((
                    Mesh3d(rookery.wings[i % 2].clone()),
                    MeshMaterial3d(library.thing.clone()),
                    Transform::from_translation(ground(pos, 9.0)),
                    Crow {
                        zone: e.id,
                        centre: pos,
                        reach: e.radius(),
                        phase: i as f32 / FLOCK as f32 * TAU + rng.range_f32(-0.3, 0.3),
                        pace: rng.range_f32(1.5, 2.6) * if i % 4 == 0 { -1.0 } else { 1.0 },
                        age: rng.range_f32(-0.25, 0.0),
                        leaving: 0.0,
                        beat: false,
                    },
                ));
            }
        } else if e.id % 2 == 0 {
            // Every other fire has somebody's place in it.
            commands.spawn((
                Mesh3d(rookery.stake.clone()),
                MeshMaterial3d(library.thing.clone()),
                Transform::from_translation(ground(pos, -2.0))
                    .with_rotation(Quat::from_rotation_y(rng.range_f32(0.0, TAU))),
                Pyre { zone: e.id, age: 0.0, leaving: 0.0 },
            ));
        }
    });
    rookery.known.retain(|_, here| *here);
    let gone = |zone: u32| !rookery.known.contains_key(&zone);
    for mut c in &mut crows {
        if c.leaving <= 0.0 && gone(c.zone) {
            c.leaving = 0.001;
        }
    }
    for mut p in &mut pyres {
        if p.leaving <= 0.0 && gone(p.zone) {
            p.leaving = 0.001;
        }
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    rookery: Res<Rookery>,
    mut fx: ResMut<Fx>,
    mut all: Query<(Entity, &mut Crow, &mut Transform, &mut Mesh3d)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut c, mut at, mut mesh) in &mut all {
        c.age += dt;
        if c.leaving > 0.0 {
            c.leaving += dt;
            if c.leaving > 1.3 {
                commands.entity(e).despawn();
                continue;
            }
        }
        // Down out of the dark, round and round with the odd stoop, then away.
        let turn = c.phase + c.age * c.pace;
        let come = 1.0 - (c.age / 0.5).clamp(0.0, 1.0);
        let away = c.leaving * c.leaving * 5.0;
        let stoop = (c.age * 2.3 + c.phase * 3.0).sin() * 0.5 + 0.5;
        let wide = c.reach * (0.30 + 0.60 * stoop) + away * 1.4 + come * 3.0;
        let high = 0.45 + stoop * 1.35 + (c.phase * 5.0).sin().abs() * 0.5 + away + come * come * 7.0;
        let next = ground(c.centre + Vec2::from_angle(turn) * wide, high);
        let heading = next - at.translation;
        if heading.length_squared() > 1e-6 {
            let forward = heading.normalize();
            let level =
                Quat::from_rotation_arc(Vec3::Z, Vec3::new(forward.x, 0.0, forward.z).normalize_or(Vec3::Z));
            at.rotation = level
                * Quat::from_rotation_x(-forward.y * 0.8)
                * Quat::from_rotation_z(c.pace.signum() * 0.45);
        }
        at.translation = next;
        at.scale = Vec3::splat(1.35 + (c.phase * 9.0).sin() * 0.25);
        let beat = (c.age * 6.5 + c.phase * 2.0).fract() < 0.5;
        if beat != c.beat {
            c.beat = beat;
            mesh.0 = rookery.wings[usize::from(beat)].clone();
        }
        if c.leaving <= 0.0 && high < 0.9 && fx.chance(dt * 5.0) {
            // It took something.
            let blood = LinearRgba::new(0.16, 0.004, 0.004, 0.9);
            for _ in 0..3 {
                fx.smoke(Particle { gravity: 9.0, ..Particle::spark(next, Vec3::Y * 2.0, 1.6, blood) });
            }
            fx.mark(ground_xz(next), 0.22, LinearRgba::new(0.05, 0.003, 0.003, 0.8));
        }
    }
}

fn ground_xz(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut fx: ResMut<Fx>,
    mut all: Query<(Entity, &mut Pyre, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut p, mut at) in &mut all {
        p.age += dt;
        if p.leaving > 0.0 {
            p.leaving += dt;
        }
        let up = 1.0 - (1.0 - (p.age / 0.16).min(1.0)).powi(3);
        let down = (p.leaving / 0.9).min(1.0);
        if down >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        at.translation.y = (up - 1.0) * 1.9 - down * down * 1.9;
        if p.leaving <= 0.0 {
            for _ in 0..2 {
                if fx.chance(dt * 16.0) {
                    let off = fx.random_in_disc(0.3);
                    let h = 0.2 + p.age.fract() * 1.1;
                    let foot = Vec3::new(at.translation.x, h, at.translation.z) + off * (1.2 - h * 0.5);
                    fx.glow(Particle { size: 0.34, velocity: Vec3::Y * 1.7, ..Particle::flame(foot) });
                }
            }
            if fx.chance(dt * 5.0) {
                let top = Vec3::new(at.translation.x, 1.9, at.translation.z);
                fx.smoke(Particle {
                    velocity: Vec3::Y * 1.3,
                    ..Particle::puff(top, 0.5, LinearRgba::new(0.016, 0.013, 0.012, 0.55), 0.5)
                });
            }
        }
    }
}

fn clear(mut commands: Commands, all: Query<Entity, Or<(With<Crow>, With<Pyre>)>>) {
    for e in &all {
        commands.entity(e).despawn();
    }
}
