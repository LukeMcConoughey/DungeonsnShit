//! Things that burst out of the floor where a spell lands: stone, ice,
//! thorns, chains.

use crate::{
    Screen,
    fx::{Fx, Particle, ground},
    library::Library,
    materials::FigureMaterial,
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

#[derive(Resource)]
struct Quarry {
    stone: [Handle<Mesh>; 2],
    ice: [Handle<Mesh>; 2],
    thorn: [Handle<Mesh>; 2],
    chain: [Handle<Mesh>; 2],
    paint: Handle<FigureMaterial>,
}

#[derive(Component)]
struct Eruption {
    age: f32,
    lasts: f32,
    size: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Game), setup)
        .add_systems(Update, (erupt, heave).chain().run_if(in_state(Screen::Game)))
        .add_systems(OnExit(Screen::Game), clear);
}

fn setup(mut commands: Commands, mut library: ResMut<Library>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut pair = |names: [&'static str; 2]| names.map(|n| library.prop(&mut meshes, n));
    commands.insert_resource(Quarry {
        stone: pair(["teeth_a", "teeth_b"]),
        ice: pair(["rime_a", "rime_b"]),
        thorn: pair(["briar_a", "briar_b"]),
        chain: pair(["fetters", "fetters"]),
        paint: library.thing.clone(),
    });
}

/// What comes up.
#[derive(Clone, Copy)]
enum Crop {
    Of(DamageKind),
    Chain,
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
    let mut raise = |at: Vec2, size: f32, crop: Crop, fx: &mut Fx| {
        // Nothing grows out of walls, or out of the dark behind them.
        let open = session.as_ref().and_then(|s| s.floor()).is_none_or(|f| !f.map.blocked(at, 0.2));
        if room == 0 || !open {
            return;
        }
        room -= 1;
        let (cuts, lasts) = match crop {
            Crop::Of(DamageKind::Physical | DamageKind::Fire) => (&quarry.stone, 0.85),
            Crop::Of(DamageKind::Cold) => (&quarry.ice, 1.3),
            Crop::Of(DamageKind::Venom) => (&quarry.thorn, 1.1),
            Crop::Of(DamageKind::Storm) => return,
            Crop::Chain => (&quarry.chain, 1.15),
        };
        let mesh = usize::from(rng.chance(0.5));
        commands.spawn((
            Mesh3d(cuts[mesh].clone()),
            MeshMaterial3d(quarry.paint.clone()),
            Transform::from_translation(ground(at, -2.0))
                .with_rotation(Quat::from_rotation_y(rng.range_f32(0.0, std::f32::consts::TAU))),
            Eruption { age: 0.0, lasts: lasts * rng.range_f32(0.85, 1.2), size },
        ));
        let grit = match crop {
            Crop::Of(DamageKind::Cold) => LinearRgba::new(0.20, 0.27, 0.30, 0.9),
            _ => LinearRgba::new(0.10, 0.085, 0.07, 0.95),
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
                    raise(*pos, blast * 1.15, Crop::Of(d.kind), &mut fx);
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

/// Frost stands up in a circle. Chains stand up everywhere.
fn ring(def: &das_rules::effects::AbilityDef, at: Vec2, area: f32, raise: &mut dyn FnMut(Vec2, f32, Crop)) {
    let (Shape::Nova { radius }, Some(d)) = (def.shape, def.damage) else { return };
    let r = radius * area;
    if def.knockback < 0.0 {
        // Three rings of chains, so nobody is out of reach of one.
        for (share, n) in [(0.32, 5u8), (0.62, 9), (0.92, 13)] {
            for i in 0..n {
                let a = (f32::from(i) + share * 5.0) / f32::from(n) * std::f32::consts::TAU;
                raise(at + Vec2::from_angle(a) * r * share, 1.0, Crop::Chain);
            }
        }
    }
    if d.kind == DamageKind::Cold {
        let n = (r * 3.6) as u32;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            raise(at + Vec2::from_angle(a) * r * 0.82, 0.95, Crop::Of(DamageKind::Cold));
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
