//! Things that burst out of the floor where a spell lands: stone, ice, thorns.

use crate::{
    Screen,
    fx::{Fx, Particle, ground},
    palette,
    session::{Content, GameEvent, Session},
};
use bevy::prelude::*;
use das_rules::{
    Pcg32,
    effects::{DamageKind, Shape},
};
use das_sim::{SimEvent, motor::MotorEvent};

/// Clusters on screen at once.
const CROWD: usize = 70;
const CUTS: usize = 3;

#[derive(Resource)]
struct Quarry {
    clusters: [Handle<Mesh>; CUTS],
    stone: Handle<StandardMaterial>,
    ice: Handle<StandardMaterial>,
    cinder: Handle<StandardMaterial>,
    thorn: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Eruption {
    age: f32,
    lasts: f32,
    size: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (erupt, heave).chain().run_if(in_state(Screen::Game)))
        .add_systems(OnExit(Screen::Game), clear);
}

/// A handful of splinters leaning away from a common centre.
fn cluster(rng: &mut Pcg32) -> Mesh {
    let mut whole: Option<Mesh> = None;
    let count = 6;
    for i in 0..count {
        let tall = if i == 0 { 1.0 } else { rng.range_f32(0.4, 0.8) };
        let around = i as f32 / (count - 1) as f32 * std::f32::consts::TAU + rng.range_f32(-0.4, 0.4);
        let out = if i == 0 { 0.05 } else { rng.range_f32(0.32, 0.55) };
        let lean = if i == 0 { 0.1 } else { rng.range_f32(0.35, 0.75) };
        let dir = Vec3::new(around.cos(), 0.0, around.sin());
        let shard = Cone { radius: 0.19 * (0.5 + tall * 0.5), height: tall }
            .mesh()
            .resolution(5)
            .build()
            .translated_by(Vec3::Y * tall * 0.42)
            .rotated_by(Quat::from_axis_angle(Vec3::Y.cross(dir), lean) * Quat::from_rotation_y(around * 3.0))
            .translated_by(dir * out);
        match &mut whole {
            Some(w) => {
                // Every shard is the same kind of mesh, so this cannot fail.
                let _ = w.merge(&shard);
            }
            None => whole = Some(shard),
        }
    }
    let mut mesh = whole.unwrap_or_else(|| Cone::default().into());
    // Facets, not a smooth cone: it is broken stone.
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    mesh
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut rng = Pcg32::new(41, 6);
    let mut paint = |color: Color, emissive: LinearRgba, roughness: f32| {
        materials.add(StandardMaterial {
            base_color: color,
            emissive,
            perceptual_roughness: roughness,
            reflectance: 0.6,
            ..default()
        })
    };
    commands.insert_resource(Quarry {
        clusters: std::array::from_fn(|_| meshes.add(cluster(&mut rng))),
        stone: paint(Color::srgb(0.36, 0.33, 0.31), LinearRgba::BLACK, 0.95),
        ice: paint(Color::srgb(0.55, 0.8, 0.98), LinearRgba::rgb(0.03, 0.16, 0.34), 0.12),
        cinder: paint(Color::srgb(0.1, 0.07, 0.06), LinearRgba::rgb(1.6, 0.32, 0.03), 0.9),
        thorn: paint(Color::srgb(0.18, 0.3, 0.1), LinearRgba::rgb(0.02, 0.09, 0.0), 0.7),
    });
}

fn erupt(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    mut fx: ResMut<Fx>,
    session: Option<Res<Session>>,
    content: Res<Content>,
    quarry: Res<Quarry>,
    live: Query<(), With<Eruption>>,
    mut dice: Local<Option<Pcg32>>,
) {
    let rng = dice.get_or_insert_with(|| Pcg32::new(12, 8));
    let mut room = CROWD.saturating_sub(live.iter().count());
    let mut raise = |at: Vec2, size: f32, kind: DamageKind, fx: &mut Fx| {
        // Nothing grows out of walls, or out of the dark behind them.
        let open = session.as_ref().and_then(|s| s.floor()).is_none_or(|f| !f.map.blocked(at, 0.2));
        if room == 0 || !open {
            return;
        }
        room -= 1;
        let material = match kind {
            DamageKind::Physical => &quarry.stone,
            DamageKind::Cold => &quarry.ice,
            DamageKind::Fire => &quarry.cinder,
            DamageKind::Venom => &quarry.thorn,
            DamageKind::Storm => return,
        };
        let mesh = rng.range_f32(0.0, CUTS as f32) as usize % CUTS;
        commands.spawn((
            Mesh3d(quarry.clusters[mesh].clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(ground(at, -2.0))
                .with_rotation(Quat::from_rotation_y(rng.range_f32(0.0, std::f32::consts::TAU))),
            Eruption { age: 0.0, lasts: rng.range_f32(0.7, 1.0), size },
        ));
        let grit = match kind {
            DamageKind::Physical => LinearRgba::new(0.3, 0.26, 0.22, 0.95),
            k => (palette::damage(k) * 1.6).with_alpha(0.9),
        };
        for _ in 0..7 {
            fx.smoke(Particle {
                gravity: 13.0,
                size: 0.07,
                life: 0.8,
                ..Particle::spark(ground(at, 0.2), Vec3::Y * 5.0, 2.6, grit)
            });
        }
    };
    let Some(session) = &session else { return };
    let me = session.me().map_or(0, |m| m.id);
    for e in events.read() {
        match e {
            GameEvent::Sim(SimEvent::Impact { ability, pos, blast }) if *blast > 0.0 => {
                let def = content.ability(*ability);
                if let (Shape::Fissure { duration, .. }, Some(d)) = (def.shape, def.damage)
                    && duration <= 0.0
                {
                    raise(*pos, blast * 1.15, d.kind, &mut fx);
                }
            }
            GameEvent::Sim(SimEvent::Cast { source, ability, pos, area, .. }) if *source != me || me == 0 => {
                ring(content.ability(*ability), *pos, *area, &mut |p, s, k| raise(p, s, k, &mut fx));
            }
            GameEvent::Predicted(MotorEvent::Fired { ability, .. }) => {
                let at = session.hero_pos();
                ring(content.ability(*ability), at, 1.0, &mut |p, s, k| raise(p, s, k, &mut fx));
            }
            _ => {}
        }
    }
}

/// Rings of frost stand up in a circle.
fn ring(
    def: &das_rules::effects::AbilityDef,
    at: Vec2,
    area: f32,
    raise: &mut dyn FnMut(Vec2, f32, DamageKind),
) {
    if let (Shape::Nova { radius }, Some(d)) = (def.shape, def.damage)
        && d.kind == DamageKind::Cold
    {
        let r = radius * area;
        let n = (r * 3.6) as u32;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            raise(at + Vec2::from_angle(a) * r * 0.82, 0.95, DamageKind::Cold);
        }
    }
}

/// Up like a fist, down like a tide.
fn heave(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Eruption, &mut Transform)>) {
    for (e, mut it, mut at) in &mut all {
        it.age += time.delta_secs();
        let up = (it.age / 0.07).min(1.0);
        let settle = 1.0 + 0.18 * (1.0 - ((it.age - 0.07) / 0.12).clamp(0.0, 1.0));
        let down = ((it.age - it.lasts) / 0.5).clamp(0.0, 1.0);
        if down >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let tall = it.size * up * settle;
        at.scale = Vec3::new(it.size, tall.max(0.01), it.size);
        at.translation.y = -down * down * it.size;
    }
}

fn clear(mut commands: Commands, all: Query<Entity, With<Eruption>>) {
    for e in &all {
        commands.entity(e).despawn();
    }
}
