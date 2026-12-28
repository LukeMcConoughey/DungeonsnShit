//! Turns a generated floor into geometry, torches and lights.

use crate::{
    Screen,
    art::{Art, Sculpt},
    camera::Shake,
    fx::{Fx, Particle},
    session::{Content, GameEvent, Session},
    settings::{Quality, Settings},
};
use bevy::{light::NotShadowCaster, prelude::*};
use das_worldgen::{Floor, Tile};

const CHUNK: i32 = 16;
const WALL_HEIGHT: f32 = 2.7;
/// Walls between the camera and the floor are cut down so nothing hides.
const FRONT_HEIGHT: f32 = 0.75;
const WATER_DEPTH: f32 = 0.38;

/// Everything that belongs to the current floor.
#[derive(Component)]
pub struct LevelPart;

#[derive(Component)]
struct Chunk(IVec2);

#[derive(Component)]
struct Torch {
    seed: f32,
    base: f32,
}

/// The light that follows the hero.
#[derive(Component)]
struct Lantern;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (rebuild, flicker, carry_lantern, ripple)
            .run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
    )
    .add_systems(OnExit(Screen::Game), clear);
}

fn clear(mut commands: Commands, parts: Query<Entity, With<LevelPart>>) {
    for e in &parts {
        commands.entity(e).despawn();
    }
}

fn rebuild(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    session: Res<Session>,
    content: Res<Content>,
    settings: Res<Settings>,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shake: ResMut<Shake>,
    mut fx: ResMut<Fx>,
    parts: Query<Entity, With<LevelPart>>,
    chunks: Query<(Entity, &Chunk)>,
) {
    for e in events.read() {
        let Some(floor) = session.floor() else { continue };
        match e {
            GameEvent::FloorReady => {
                for e in &parts {
                    commands.entity(e).despawn();
                }
                shake.jump();
                for y in 0..=floor.map.height / CHUNK {
                    for x in 0..=floor.map.width / CHUNK {
                        spawn_chunk(&mut commands, &art, &mut meshes, floor, IVec2::new(x, y));
                    }
                }
                spawn_lights(&mut commands, &content, &settings, &mut meshes, &mut materials, &art, floor);
            }
            GameEvent::WallBroken(tile) => {
                shake.add(0.4);
                let at = Vec3::new(tile.x as f32 + 0.5, 1.0, tile.y as f32 + 0.5);
                for _ in 0..50 {
                    fx.smoke(Particle::puff(at, 2.6, LinearRgba::new(0.25, 0.24, 0.26, 0.5), 0.7));
                }
                // A tile on a border shows in the next chunk's walls too.
                let touched: Vec<IVec2> = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y]
                    .iter()
                    .map(|d| (*tile + *d).div_euclid(IVec2::splat(CHUNK)))
                    .collect();
                for (e, c) in &chunks {
                    if touched.contains(&c.0) {
                        commands.entity(e).despawn();
                    }
                }
                let mut done: Vec<IVec2> = Vec::new();
                for c in touched {
                    if !done.contains(&c) {
                        done.push(c);
                        spawn_chunk(&mut commands, &art, &mut meshes, floor, c);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Stable per-tile variation without storing anything.
fn vary(t: IVec2) -> f32 {
    let h = (t.x.wrapping_mul(73_856_093) ^ t.y.wrapping_mul(19_349_663)) as u32;
    ((h ^ (h >> 15)).wrapping_mul(2_654_435_761) >> 16) as f32 / 65535.0
}

fn spawn_chunk(commands: &mut Commands, art: &Art, meshes: &mut Assets<Mesh>, floor: &Floor, chunk: IVec2) {
    let map = &floor.map;
    let (mut ground, mut walls, mut caps, mut water) =
        (Sculpt::default(), Sculpt::default(), Sculpt::default(), Sculpt::default());
    let solid = |t: IVec2| !matches!(map.get(t), Tile::Floor | Tile::Water | Tile::Pillar);
    for y in 0..CHUNK {
        for x in 0..CHUNK {
            let t = chunk * CHUNK + IVec2::new(x, y);
            let (fx, fz) = (t.x as f32, t.y as f32);
            let shade = 0.82 + vary(t) * 0.3;
            match map.get(t) {
                Tile::Floor | Tile::Pillar | Tile::Water => {
                    let wet = map.get(t) == Tile::Water;
                    let h = if wet { -WATER_DEPTH } else { 0.0 };
                    // Corners darken next to walls: cheap, stable occlusion.
                    let corner = |dx: i32, dz: i32| {
                        let near = [(dx - 1, dz - 1), (dx, dz - 1), (dx - 1, dz), (dx, dz)]
                            .iter()
                            .filter(|(a, b)| solid(t + IVec2::new(*a, *b)))
                            .count();
                        (1.0 - 0.17 * near as f32) * shade * if wet { 0.45 } else { 1.0 }
                    };
                    floor_quad(
                        &mut ground,
                        fx,
                        fz,
                        h,
                        [corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0)],
                    );
                    if wet {
                        flat(&mut water, fx, fz, -0.10, 0.31, [1.0; 4]);
                        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                            if map.get(t + d) != Tile::Water {
                                face(&mut ground, t, d, -WATER_DEPTH, 0.0, 0.4, true);
                            }
                        }
                    }
                }
                Tile::Rock | Tile::Cracked => {
                    let open = |d: IVec2| !solid(t + d);
                    let touches = (-1..=1).any(|dy| (-1..=1).any(|dx| open(IVec2::new(dx, dy))));
                    if !touches {
                        continue;
                    }
                    let height = wall_height(floor, t);
                    let cracked = map.get(t) == Tile::Cracked;
                    let shade = if cracked { 1.25 } else { shade };
                    flat(&mut caps, fx, fz, height, 0.5, [shade; 4]);
                    for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                        if open(d) {
                            face(&mut walls, t, d, 0.0, height, shade, false);
                        } else if wall_height(floor, t + d) < height {
                            face(&mut walls, t, d, FRONT_HEIGHT, height, shade * 0.7, false);
                        }
                    }
                }
            }
        }
    }
    for (sculpt, material) in
        [(ground, &art.floor), (walls, &art.wall), (caps, &art.cap), (water, &art.water)]
    {
        if sculpt.is_empty() {
            continue;
        }
        let mut mesh = sculpt.build();
        // Needed by the normal maps. Flat quads always have valid tangents.
        if let Err(e) = mesh.generate_tangents() {
            warn!("level mesh has no tangents: {e}");
        }
        let mut e = commands.spawn((
            LevelPart,
            Chunk(chunk),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
        ));
        if material == &art.water {
            e.insert(NotShadowCaster);
        }
    }
    for y in 0..CHUNK {
        for x in 0..CHUNK {
            let t = chunk * CHUNK + IVec2::new(x, y);
            if map.get(t) == Tile::Pillar {
                // Broken off low, so nobody can hide behind one from the camera.
                let h = 1.05 + vary(t) * 0.5;
                let stone = Color::srgb(0.36, 0.37, 0.42);
                let mesh = Sculpt::default()
                    .add(
                        Cuboid::new(0.98, 0.3, 0.98),
                        Transform::from_xyz(0.0, 0.15, 0.0),
                        stone.darker(0.05),
                    )
                    .add(
                        Cylinder::new(0.36, h).mesh().resolution(10),
                        Transform::from_xyz(0.0, h * 0.5, 0.0),
                        stone,
                    )
                    .add(Torus::new(0.3, 0.44), Transform::from_xyz(0.0, 0.36, 0.0), stone)
                    .add(Cuboid::new(0.9, 0.26, 0.9), Transform::from_xyz(0.0, h, 0.0), stone.darker(0.1))
                    .build();
                commands.spawn((
                    LevelPart,
                    Chunk(chunk),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(art.painted.clone()),
                    Transform::from_xyz(t.x as f32 + 0.5, 0.0, t.y as f32 + 0.5)
                        .with_rotation(Quat::from_rotation_y(vary(t) * 0.3)),
                ));
            }
        }
    }
}

/// Low when there is floor on the far side, which is what it would hide.
fn wall_height(floor: &Floor, t: IVec2) -> f32 {
    let open = |d: IVec2| floor.map.walkable(t + d);
    let hides = (1..=2).any(|n| (-1..=1).any(|x| open(IVec2::new(x, -n))));
    let shows = (1..=1).any(|n| open(IVec2::new(0, n)));
    if hides && !shows { FRONT_HEIGHT } else { WALL_HEIGHT + (vary(t) - 0.5) * 0.25 }
}

fn floor_quad(s: &mut Sculpt, x: f32, z: f32, y: f32, light: [f32; 4]) {
    flat(s, x, z, y, 0.25, light);
}

/// A horizontal tile. `scale` sets texture repeats per metre.
fn flat(s: &mut Sculpt, x: f32, z: f32, y: f32, scale: f32, light: [f32; 4]) {
    let corners = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
    let p = corners.map(|(a, b)| Vec3::new(x + a, y, z + b));
    let uv = corners.map(|(a, b)| Vec2::new(x + a, z + b) * scale);
    s.quad_shaded(p, uv, light.map(|l| [l, l, l, 1.0]));
}

/// The side of a tile facing `d`, between two heights. `inward` flips it to
/// face the tile itself, for the banks of a pool.
fn face(s: &mut Sculpt, t: IVec2, d: IVec2, low: f32, high: f32, shade: f32, inward: bool) {
    let centre = t.as_vec2() + 0.5 + d.as_vec2() * 0.5;
    let side = if inward { d.as_vec2().perp() } else { -d.as_vec2().perp() } * 0.5;
    let (a, b) = (centre - side, centre + side);
    let along = |p: Vec2| if d.x != 0 { p.y } else { p.x };
    let p = [
        Vec3::new(a.x, low, a.y),
        Vec3::new(b.x, low, b.y),
        Vec3::new(b.x, high, b.y),
        Vec3::new(a.x, high, a.y),
    ];
    let uv = [
        Vec2::new(along(a), -low) * 0.36,
        Vec2::new(along(b), -low) * 0.36,
        Vec2::new(along(b), -high) * 0.36,
        Vec2::new(along(a), -high) * 0.36,
    ];
    let (foot, head) = (shade * 0.5, shade);
    s.quad_shaded(p, uv, [foot, foot, head, head].map(|l| [l, l, l, 1.0]));
}

fn spawn_lights(
    commands: &mut Commands,
    content: &Content,
    settings: &Settings,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    art: &Art,
    floor: &Floor,
) {
    let glow = content.biomes[0].palette.torch;
    let color = Color::srgb(glow[0], glow[1], glow[2]);
    let wood = Color::srgb(0.16, 0.10, 0.06);
    let bracket = meshes.add(
        Sculpt::default()
            .add(Cylinder::new(0.05, 0.6), Transform::from_xyz(0.0, -0.15, 0.0), wood)
            .add(
                ConicalFrustum { radius_top: 0.16, radius_bottom: 0.07, height: 0.2 },
                Transform::from_xyz(0.0, 0.18, 0.0),
                Color::srgb(0.2, 0.2, 0.22),
            )
            .build(),
    );
    let ember = meshes.add(Sphere::new(0.11).mesh().ico(2).unwrap_or_else(|_| Sphere::new(0.11).into()));
    let coal = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: color.to_linear() * 28.0,
        ..default()
    });
    for (i, (tile, dir)) in floor.torches.iter().enumerate() {
        let at = tile.as_vec2() + 0.5 + dir.as_vec2() * 0.66;
        let pos = Vec3::new(at.x, 1.75, at.y);
        let lean = Quat::from_rotation_arc(
            Vec3::Y,
            Vec3::new(dir.x as f32 * 0.35, 1.0, dir.y as f32 * 0.35).normalize(),
        );
        commands.spawn((
            LevelPart,
            Mesh3d(bracket.clone()),
            MeshMaterial3d(art.painted.clone()),
            NotShadowCaster,
            Transform::from_translation(pos).with_rotation(lean),
        ));
        commands.spawn((
            LevelPart,
            Mesh3d(ember.clone()),
            MeshMaterial3d(coal.clone()),
            NotShadowCaster,
            Transform::from_translation(pos + lean * Vec3::Y * 0.3),
        ));
        let base = 95_000.0;
        commands.spawn((
            LevelPart,
            Torch { seed: i as f32 * 1.7, base },
            PointLight { color, intensity: base, range: 11.0, radius: 0.1, ..default() },
            Transform::from_translation(pos + Vec3::new(dir.x as f32 * 0.35, 0.55, dir.y as f32 * 0.35)),
        ));
    }
    commands.spawn((
        LevelPart,
        Lantern,
        PointLight {
            color: Color::srgb(1.0, 0.82, 0.62),
            intensity: 330_000.0,
            range: 17.0,
            radius: 0.2,
            shadow_maps_enabled: settings.quality != Quality::Low,
            shadow_depth_bias: 0.06,
            shadow_normal_bias: 1.2,
            ..default()
        },
        Transform::default(),
    ));
}

fn flicker(
    time: Res<Time>,
    session: Res<Session>,
    mut fx: ResMut<Fx>,
    mut torches: Query<(&Torch, &mut PointLight, &Transform)>,
    mut spark: Local<f32>,
) {
    let t = time.elapsed_secs();
    *spark += time.delta_secs() * 26.0;
    let emit = *spark >= 1.0;
    *spark = spark.fract();
    let hero = session.hero_pos();
    for (torch, mut light, at) in &mut torches {
        let n = (t * 9.0 + torch.seed).sin() * 0.5
            + (t * 23.0 + torch.seed * 3.1).sin() * 0.3
            + (t * 4.1 + torch.seed).sin() * 0.4;
        light.intensity = torch.base * (1.0 + n * 0.13);
        let p = at.translation;
        if emit && Vec2::new(p.x, p.z).distance(hero) < 20.0 {
            fx.glow(Particle::flame(p - Vec3::Y * 0.25));
        }
    }
}

fn carry_lantern(session: Res<Session>, mut lantern: Query<&mut Transform, With<Lantern>>) {
    let p = session.hero_pos();
    for mut t in &mut lantern {
        t.translation = Vec3::new(p.x, 3.6, p.y + 0.9);
    }
}

fn ripple(time: Res<Time>, art: Res<Art>, mut materials: ResMut<Assets<StandardMaterial>>) {
    if let Some(mut m) = materials.get_mut(&art.water) {
        let t = time.elapsed_secs();
        m.uv_transform.translation = Vec2::new(t * 0.018 + (t * 0.3).sin() * 0.01, t * 0.011);
    }
}
