//! Turns a generated floor into geometry, torches and lights.

use crate::{
    Screen,
    art::{Art, Sculpt},
    camera::Shake,
    fx::{Fx, Particle},
    library::{Library, surface},
    masonry::{self, Heap, Theme, vary},
    session::{Content, GameEvent, Session},
    settings::{Quality, Settings},
};
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, VolumetricLight},
    mesh::{Indices, MeshTag, PrimitiveTopology},
    prelude::*,
};
use das_art::Matter;
use das_worldgen::{Floor, RoomRole, Tile, TileMap};
use std::collections::HashMap;

const CHUNK: i32 = 16;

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

/// A candle flame, and how big it is.
#[derive(Component)]
struct Wick(f32);

/// Only the torches nearest the hero cast shadows and light the mist.
const BRIGHT_TORCHES: usize = 2;

/// The light that follows the hero.
#[derive(Component)]
struct Lantern;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (rebuild, flicker, favour, carry_lantern)
            .run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
    )
    .add_systems(OnExit(Screen::Game), clear);
    app.add_systems(Update, ripple.run_if(not(in_state(Screen::Menu))));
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
    mut library: ResMut<Library>,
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
                        spawn_chunk(&mut commands, &art, &library, &mut meshes, floor, IVec2::new(x, y));
                    }
                }
                spawn_lights(&mut commands, &content, &settings, &mut meshes, &mut library, floor);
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
                        spawn_chunk(&mut commands, &art, &library, &mut meshes, floor, c);
                    }
                }
            }
            _ => {}
        }
    }
}

/// What each room is dressed as.
fn themes(floor: &Floor) -> Vec<Theme> {
    floor
        .rooms
        .iter()
        .map(|r| match r.role {
            RoomRole::Start | RoomRole::Exit | RoomRole::Boss => Theme::Hall,
            RoomRole::Altar | RoomRole::Rest => Theme::Shrine,
            RoomRole::Treasure | RoomRole::Secret => Theme::Hoard,
            RoomRole::Elite => Theme::Crypt,
            RoomRole::Combat => {
                let options = [Theme::Crypt, Theme::Store, Theme::Ruin, Theme::Hall];
                options[(vary(r.min, 1) * 3.999) as usize]
            }
        })
        .collect()
}

fn spawn_chunk(
    commands: &mut Commands,
    art: &Art,
    library: &Library,
    meshes: &mut Assets<Mesh>,
    floor: &Floor,
    chunk: IVec2,
) {
    let map = &floor.map;
    let min = chunk * CHUNK;
    let themes = themes(floor);
    let theme =
        |t: IVec2| floor.rooms.iter().position(|r| r.contains(t)).map_or(Theme::Passage, |i| themes[i]);
    let torch = |t: IVec2, d: IVec2| floor.torches.contains(&(t, d));
    let plan = masonry::plan(map, min, min + CHUNK, &theme, &torch);
    let mut heap = masonry::raise(&library.pack, map, &plan);
    crust(&mut heap, map, min);
    if !heap.shape.is_empty() {
        commands.spawn((
            LevelPart,
            Chunk(chunk),
            Mesh3d(meshes.add(build(heap))),
            MeshMaterial3d(library.stone.clone()),
            Transform::default(),
        ));
    }
    for c in plan.candles {
        commands.spawn((LevelPart, Chunk(chunk), Wick(c.size), Transform::from_translation(c.at)));
    }
    let mut water = Sculpt::default();
    for y in min.y..min.y + CHUNK {
        for x in min.x..min.x + CHUNK {
            if map.get(IVec2::new(x, y)) == Tile::Water {
                let corners = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
                let (x, z) = (x as f32, y as f32);
                water.quad(
                    corners.map(|(a, b)| Vec3::new(x + a, -0.13, z + b)),
                    corners.map(|(a, b)| Vec2::new(x + a, z + b) * 0.31),
                    [1.0; 4],
                );
            }
        }
    }
    if !water.is_empty() {
        let mut mesh = water.build();
        // Needed by the normal map. Flat quads always have valid tangents.
        if let Err(e) = mesh.generate_tangents() {
            warn!("water has no tangents: {e}");
        }
        commands.spawn((
            LevelPart,
            Chunk(chunk),
            NotShadowCaster,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(art.water.clone()),
            Transform::default(),
        ));
    }
}

/// A heap of masonry as a mesh.
pub fn build(heap: Heap) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, heap.shape.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, heap.shape.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, heap.surface)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, heap.colors)
        .with_inserted_indices(Indices::U32(heap.shape.indices))
}

/// Broken rock around the rooms of one chunk, so they are dug out of
/// something instead of floating in the dark.
fn crust(heap: &mut Heap, map: &TileMap, min: IVec2) {
    const N: i32 = masonry::FACETS;
    let earth = |light: f32| surface([Matter::Earth as u8, 255], light);
    let mut heights: HashMap<IVec2, (Vec3, f32)> = HashMap::new();
    let mut known: HashMap<IVec2, u32> = HashMap::new();
    let mut at = |c: IVec2| {
        *heights.entry(c).or_insert_with(|| {
            let p = masonry::stray(map, c);
            let (high, light) = masonry::crust(map, p);
            (Vec3::new(p.x, high, p.y), light)
        })
    };
    for y in min.y * N..(min.y + CHUNK) * N {
        for x in min.x * N..(min.x + CHUNK) * N {
            let c = IVec2::new(x, y);
            if !masonry::solid(map, c.div_euclid(IVec2::splat(N))) {
                continue;
            }
            let corners = [c, c + IVec2::Y, c + IVec2::ONE, c + IVec2::X];
            if corners.iter().all(|c| at(*c).1 <= 0.0) {
                continue;
            }
            let ids = corners.map(|c| {
                *known.entry(c).or_insert_with(|| {
                    let (p, light) = at(c);
                    let n = (at(c + IVec2::Y).0 - at(c - IVec2::Y).0)
                        .cross(at(c + IVec2::X).0 - at(c - IVec2::X).0);
                    let i = heap.shape.positions.len() as u32;
                    heap.shape.positions.push(p.to_array());
                    heap.shape.normals.push(n.normalize_or(Vec3::Y).to_array());
                    let k = light * (0.45 + 0.35 * vary(c, 91));
                    heap.colors.push([0.046 * k, 0.033 * k, 0.025 * k, 0.92]);
                    heap.surface.push([earth(light), 1.0]);
                    i
                })
            });
            heap.shape.indices.extend([ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
        }
    }
}

fn spawn_lights(
    commands: &mut Commands,
    content: &Content,
    settings: &Settings,
    meshes: &mut Assets<Mesh>,
    library: &mut Library,
    floor: &Floor,
) {
    let glow = content.biomes[0].palette.torch;
    let color = Color::srgb(glow[0], glow[1], glow[2]);
    let mesh = library.prop(meshes, "sconce");
    let material = &library.thing;
    for (i, (tile, dir)) in floor.torches.iter().enumerate() {
        let at = tile.as_vec2() + 0.5 + dir.as_vec2() * 0.52;
        let high = masonry::height(&floor.map, *tile, *dir);
        let pos = Vec3::new(at.x, (high - 0.55).clamp(0.45, 1.6), at.y);
        let turn = Quat::from_rotation_y((dir.x as f32).atan2(dir.y as f32));
        commands.spawn((
            LevelPart,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            MeshTag::default(),
            NotShadowCaster,
            Transform::from_translation(pos).with_rotation(turn),
        ));
        let base = 95_000.0;
        commands.spawn((
            LevelPart,
            Torch { seed: i as f32 * 1.7, base },
            PointLight { color, intensity: base, range: 11.0, radius: 0.1, ..default() },
            Transform::from_translation(pos + Vec3::new(dir.x as f32 * 0.32, 0.65, dir.y as f32 * 0.32)),
        ));
    }
    commands.spawn((
        LevelPart,
        Lantern,
        PointLight {
            color: Color::srgb(1.0, 0.82, 0.62),
            intensity: 560_000.0,
            range: 17.0,
            radius: 0.2,
            shadow_maps_enabled: settings.quality != Quality::Low,
            contact_shadows_enabled: true,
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
    wicks: Query<(&Wick, &Transform)>,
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
            fx.glow(Particle::flame(p - Vec3::Y * 0.28));
        }
    }
    for (wick, at) in &wicks {
        let p = at.translation;
        if emit && p.xz().distance(hero) < 16.0 {
            let mut flame = Particle::flame(p);
            flame.size *= 0.42 * wick.0;
            flame.velocity *= 0.3;
            flame.scatter *= 0.15;
            flame.life *= 0.7;
            fx.glow(flame);
        }
    }
}

/// Spends shadows where they show.
fn favour(
    mut commands: Commands,
    session: Res<Session>,
    settings: Res<Settings>,
    mut torches: Query<(Entity, &mut PointLight, &Transform), With<Torch>>,
) {
    let hero = session.hero_pos();
    let mut near: Vec<(f32, Entity)> =
        torches.iter().map(|(e, _, t)| (t.translation.xz().distance_squared(hero), e)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(if settings.quality == Quality::High { BRIGHT_TORCHES } else { 0 });
    for (e, mut light, _) in &mut torches {
        let chosen = near.iter().any(|n| n.1 == e);
        if light.shadow_maps_enabled != chosen {
            light.shadow_maps_enabled = chosen;
            if chosen {
                commands.entity(e).insert(VolumetricLight);
            } else {
                commands.entity(e).remove::<VolumetricLight>();
            }
        }
    }
}

fn carry_lantern(session: Res<Session>, mut lantern: Query<&mut Transform, With<Lantern>>) {
    let p = session.hero_pos();
    for mut t in &mut lantern {
        t.translation = Vec3::new(p.x, 4.6, p.y + 1.7);
    }
}

fn ripple(time: Res<Time>, art: Res<Art>, mut materials: ResMut<Assets<StandardMaterial>>) {
    if let Some(mut m) = materials.get_mut(&art.water) {
        let t = time.elapsed_secs();
        m.uv_transform.translation = Vec2::new(t * 0.018 + (t * 0.3).sin() * 0.01, t * 0.011);
    }
}
