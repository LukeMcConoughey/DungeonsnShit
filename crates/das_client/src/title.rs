//! The scenes behind the title: a dungeon with a heart in it, and, some way
//! behind that, the heroes waiting in a crypt.

use crate::{
    Screen,
    actors::{Actor, Stage, Workshop, pose_recruit, spawn_kept, spawn_recruit},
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
            (
                set_table.run_if(not(any_with_component::<Table>)),
                set_hearth.run_if(not(any_with_component::<Hearth>)),
                pose_table,
                warm,
            )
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

/// Belongs to the dungeon behind the title.
#[derive(Component)]
struct Hearth;

#[derive(Component)]
struct Throb;

/// Who stands round it: where, and which way.
#[derive(Component, Clone, Copy)]
struct Courtier(Vec2, Vec2);

/// How far behind the crypt it is.
pub const HEARTH: Vec3 = Vec3::new(0.0, 0.0, 60.0);

fn set_hearth(mut commands: Commands, content: Res<Content>, mut stage: ResMut<Stage>, mut shop: Workshop) {
    use das_keep::Kind;
    let turn = |a: f32| Quat::from_rotation_y(a);
    let mut slab = |name: &'static str, at: Vec3, spin: f32, size: Vec3| {
        let mesh = shop.library.slab(&mut shop.meshes, name);
        commands.spawn((
            Hearth,
            Mesh3d(mesh),
            MeshMaterial3d(shop.library.yard.clone()),
            Transform::from_translation(HEARTH + at).with_rotation(turn(spin)).with_scale(size),
        ));
    };
    let quarter = std::f32::consts::FRAC_PI_2;
    for z in -3i32..5 {
        for x in -7i32..8 {
            let n = (x * 7 + z * 13).rem_euclid(5);
            let at = Vec3::new(x as f32 * 2.0, 0.0, z as f32 * 2.0);
            if z == -3 || z == -2 && x.abs() > 4 {
                let name = ["brick_a", "brick_b", "brick_c", "brick_b", "brick_c"][n as usize];
                for y in 0..3 {
                    slab(name, at + Vec3::Y * y as f32 * 2.1, n as f32 * quarter, Vec3::ONE);
                }
            } else {
                let name = if n < 2 { "claimed_a" } else { "claimed_b" };
                slab(name, at, n as f32 * quarter, Vec3::ONE);
            }
        }
    }
    for (name, x, z, spin, size) in [
        ("plinth", 0.0, 0.0, 0.0, 1.0),
        ("great_idol", 5.6, -1.4, -0.5, 1.15),
        ("great_effigy", -5.4, -2.0, 0.35, 1.15),
        ("hoard_large", 7.7, 0.6, 1.0, 1.0),
        ("hoard_small", 4.0, 0.4, 2.0, 1.1),
        ("brazier", -2.9, -2.6, 0.0, 1.3),
        ("brazier", 2.9, -2.6, 0.0, 1.3),
        ("great_orrery", -8.0, 0.4, 0.2, 1.0),
    ] {
        slab(name, Vec3::new(x, 0.0, z), spin, Vec3::splat(size));
    }
    let mesh = shop.library.prop(&mut shop.meshes, "great_heart");
    commands.spawn((
        Hearth,
        Throb,
        Mesh3d(mesh),
        MeshMaterial3d(shop.library.thing.clone()),
        bevy::mesh::MeshTag::default(),
        Transform::from_translation(HEARTH + Vec3::Y * 1.55),
    ));
    for x in [-2.9, 2.9] {
        commands.spawn((Hearth, Fire(1.5), Transform::from_translation(HEARTH + Vec3::new(x, 1.25, -2.6))));
    }
    for (at, color, power, range, shadows) in [
        (Vec3::new(0.0, 3.4, 2.4), Color::srgb(1.0, 0.16, 0.08), 420_000.0, 15.0, true),
        (Vec3::new(-2.9, 2.5, -1.9), Color::srgb(1.0, 0.46, 0.16), 210_000.0, 11.0, false),
        (Vec3::new(2.9, 2.5, -1.9), Color::srgb(1.0, 0.46, 0.16), 210_000.0, 11.0, false),
        (Vec3::new(-7.4, 3.0, 2.0), Color::srgb(0.46, 0.30, 1.0), 420_000.0, 13.0, false),
        (Vec3::new(6.4, 3.4, 3.0), Color::srgb(1.0, 0.72, 0.30), 260_000.0, 12.0, false),
        (Vec3::new(-1.5, 2.4, 6.4), Color::srgb(0.44, 0.60, 1.0), 200_000.0, 11.0, false),
    ] {
        let mut e = commands.spawn((
            Hearth,
            PointLight { color, intensity: power, range, shadow_maps_enabled: shadows, ..default() },
            Transform::from_translation(HEARTH + at),
        ));
        if shadows {
            e.insert(Throb);
        }
    }
    for (kind, x, z) in [
        (Kind::Knight, 2.7, 2.2),
        (Kind::Necromancer, -3.2, 1.6),
        (Kind::Bloater, 5.0, 2.9),
        (Kind::Skeleton, 3.9, -0.6),
        (Kind::Ghoul, 7.0, 1.0),
        (Kind::Imp, 1.4, 3.5),
        (Kind::Imp, -1.7, 3.2),
    ] {
        let pos = HEARTH.xz() + Vec2::new(x, z);
        let c = Courtier(pos, Vec2::new(-x * 0.32, 1.0).normalize());
        let e = spawn_kept(&mut commands, &mut stage, &mut shop, &content, kind, false, 0, &court(&c));
        commands.entity(e).insert((Hearth, c));
    }
}

fn court(c: &Courtier) -> Cue {
    let mut cue = recruit_cue(0, false);
    cue.snap.id = (c.0.x * 31.0) as i32 as u32;
    cue.snap.kind = EntityKind::Monster(0);
    (cue.pos, cue.dir) = (c.0, c.1);
    cue
}

/// The heart beats, and those who live by it shift from one foot to the other.
fn warm(
    time: Res<Time>,
    shop: Workshop,
    mut fx: ResMut<Fx>,
    mut court_: Query<(&Courtier, &mut Actor, &mut Transform), Without<Throb>>,
    mut joints: Query<&mut Transform, (Without<Actor>, Without<Throb>)>,
    mut hearts: Query<(&mut Transform, Option<&mut PointLight>), With<Throb>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (c, mut actor, mut root) in &mut court_ {
        pose_recruit(&mut actor, &mut root, &shop.library, &mut joints, &court(c), dt);
    }
    let phase = (time.elapsed_secs() * 0.8).fract();
    let thump = |at: f32| (-((phase - at) * 13.0).powi(2)).exp();
    let squeeze = thump(0.18) + thump(0.42) * 0.65;
    for (mut t, light) in &mut hearts {
        if let Some(mut l) = light {
            l.intensity = 240_000.0 + squeeze * 420_000.0;
        } else {
            t.scale = Vec3::new(1.0 + squeeze * 0.09, 1.0 - squeeze * 0.05, 1.0 + squeeze * 0.09);
        }
    }
    if fx.chance(dt * 14.0) {
        let off = fx.random_in_disc(7.0);
        let c = LinearRgba::new(3.0, 0.9, 0.2, 0.8);
        let at = HEARTH + off + Vec3::Y * 0.4;
        fx.glow(Particle { velocity: Vec3::Y * 0.8, drag: 0.2, ..Particle::new(at, c, 0.03, 4.0) });
    }
}

fn clear_table(mut commands: Commands, table: Query<Entity, Or<(With<Table>, With<Hearth>)>>) {
    for e in &table {
        commands.entity(e).despawn();
    }
}
