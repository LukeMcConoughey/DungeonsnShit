//! The scene behind the title: the heroes waiting in a crypt.

use crate::{
    Screen,
    actors::{Actor, Stage, Workshop, pose_recruit, spawn_recruit},
    fx::{Fx, Particle},
    level,
    markers::Cue,
    masonry::{self, Placed, Theme},
    session::Content,
};
use bevy::prelude::*;
use das_sim::{EntityKind, EntitySnap, Pose};
use das_worldgen::{Tile, TileMap};
use std::collections::HashMap;

#[derive(Component)]
struct Table;

#[derive(Component)]
struct Recruit(u16);

#[derive(Component)]
struct Spotlight;

/// Burns; the number scales it.
#[derive(Component)]
struct Fire(f32);

pub fn plugin(app: &mut App) {
    app
        // Not on entering the state: the first entry comes before start-up systems.
        .add_systems(
            Update,
            (set_table.run_if(not(any_with_component::<Table>)), pose_table)
                .chain()
                .run_if(in_state(Screen::Menu)),
        )
        .add_systems(OnExit(Screen::Menu), clear_table);
}

fn recruit_cue(class: u16, chosen: bool) -> Cue {
    let x = (f32::from(class) - 1.0) * 2.35;
    // The chosen hero has stepped forward, and the light finds them.
    let pos = Vec2::new(x, if chosen { 0.75 } else { -0.35 });
    let snap = EntitySnap {
        id: u32::from(class) * 7 + 1,
        kind: EntityKind::Hero { archetype: class as u8, player: 0 },
        at: [0; 2],
        facing: 0,
        health: 255,
        pose: Pose::Idle,
        progress: 0,
        status: 0,
        elite: false,
        title: 0,
        strain: 0,
        size: 6,
    };
    Cue { snap, pos, dir: Vec2::new(-x * 0.1, 1.0).normalize(), local: false, keen: false }
}

/// Tiles of the set, and how far its middle is from the world's.
const SIZE: IVec2 = IVec2::new(26, 14);
const BACK: i32 = 4;

fn set_table(mut commands: Commands, content: Res<Content>, mut stage: ResMut<Stage>, mut shop: Workshop) {
    let db = &*content.0;
    for class in 0..db.archetypes.len() as u16 {
        let cue = recruit_cue(class, false);
        let e = spawn_recruit(&mut commands, &mut stage, &mut shop, db, class as u8, &cue);
        commands.entity(e).insert((Table, Recruit(class)));
    }
    let mut map = TileMap::new(SIZE.x, SIZE.y);
    for y in BACK..SIZE.y {
        for x in 0..SIZE.x {
            map.set(IVec2::new(x, y), Tile::Floor);
        }
    }
    let middle = SIZE.x / 2;
    let torch =
        |t: IVec2, _: IVec2| t == IVec2::new(middle - 4, BACK - 1) || t == IVec2::new(middle + 4, BACK - 1);
    let mut plan = masonry::plan(&map, IVec2::ZERO, SIZE, &|_| Theme::Hall, &torch);
    // Another course on top, so the wall goes up into the dark.
    for x in (0..SIZE.x).step_by(2) {
        plan.placed.push(Placed {
            prop: "wall_a",
            at: Transform::from_xyz(x as f32 + 1.0, masonry::TALL, BACK as f32 - 0.27),
        });
    }
    let origin = Vec3::new(-(middle as f32), 0.0, -(BACK as f32) - 2.4);
    let heap = masonry::raise(&shop.library.pack, &map, &plan);
    commands.spawn((
        Table,
        Mesh3d(shop.meshes.add(level::build(heap))),
        MeshMaterial3d(shop.library.stone.clone()),
        Transform::from_translation(origin),
    ));
    for c in plan.candles {
        commands.spawn((Table, Fire(0.42 * c.size), Transform::from_translation(origin + c.at)));
    }
    for x in [-3.9, 3.9] {
        let shop = &mut shop;
        let mesh = shop.library.prop(&mut shop.meshes, "sconce");
        let at = Vec3::new(x, 1.7, -2.4);
        commands.spawn((
            Table,
            Mesh3d(mesh),
            MeshMaterial3d(shop.library.thing.clone()),
            Transform::from_translation(at),
        ));
        commands.spawn((Table, Fire(1.0), Transform::from_translation(at + Vec3::new(0.0, 0.40, 0.26))));
        commands.spawn((
            Table,
            PointLight {
                color: Color::srgb(1.0, 0.45, 0.17),
                intensity: 170_000.0,
                range: 12.0,
                ..default()
            },
            Transform::from_translation(at + Vec3::new(0.0, 0.8, 0.7)),
        ));
    }
    // Cold light from a crack above and behind, so they stand out from the wall.
    for x in [-3.2, 0.0, 3.2] {
        commands.spawn((
            Table,
            PointLight {
                color: Color::srgb(0.42, 0.66, 0.74),
                intensity: 105_000.0,
                range: 6.0,
                ..default()
            },
            Transform::from_xyz(x, 3.1, -1.35),
        ));
    }
    commands.spawn((
        Table,
        Spotlight,
        PointLight {
            color: Color::srgb(1.0, 0.86, 0.68),
            intensity: 330_000.0,
            range: 12.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(0.0, 3.0, 3.1),
    ));
}

fn pose_table(
    time: Res<Time>,
    menu: Res<crate::menus::Menu>,
    shop: Workshop,
    mut fx: ResMut<Fx>,
    mut recruits: Query<(&Recruit, &mut Actor, &mut Transform), Without<Spotlight>>,
    mut joints: Query<&mut Transform, (Without<Actor>, Without<Spotlight>, Without<Fire>)>,
    fires: Query<(&Fire, &Transform), (Without<Actor>, Without<Spotlight>)>,
    mut spot: Query<&mut Transform, With<Spotlight>>,
    mut places: Local<HashMap<u16, Vec2>>,
) {
    let dt = time.delta_secs().min(0.05);
    let ease = 1.0 - (-7.0 * dt).exp();
    for (r, mut actor, mut root) in &mut recruits {
        let mut cue = recruit_cue(r.0, menu.class == r.0);
        let at = places.entry(r.0).or_insert(cue.pos);
        *at = at.lerp(cue.pos, ease);
        cue.pos = *at;
        pose_recruit(&mut actor, &mut root, &shop.library, &mut joints, &cue, dt);
        if menu.class == r.0 {
            for mut s in &mut spot {
                s.translation.x += (at.x * 0.8 - s.translation.x) * ease;
            }
        }
    }
    for (fire, at) in &fires {
        if fx.chance(dt * 40.0) {
            let mut p = Particle::flame(at.translation);
            p.size *= fire.0;
            p.velocity *= fire.0;
            p.scatter *= fire.0;
            fx.glow(p);
        }
    }
}

fn clear_table(mut commands: Commands, table: Query<Entity, With<Table>>) {
    for e in &table {
        commands.entity(e).despawn();
    }
}
