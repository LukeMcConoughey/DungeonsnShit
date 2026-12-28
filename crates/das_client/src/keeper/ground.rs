//! Earth, bricks, floors and furniture. Every tile is a few entities, and only
//! the tiles that change are made again.

use super::{Happening, Reign, TALL, centre, hand::Grasp, place, reigning, vary};
use crate::{
    Screen,
    actors::Workshop,
    art::{Art, Sculpt},
    fx::{Fx, Particle},
    materials::StoneMaterial,
    settings::{Quality, Settings},
};
use bevy::{light::NotShadowCaster, mesh::MeshTag, prelude::*};
use das_keep::{
    Event, Ground, Keep, Room, Trap,
    map::{AROUND, Dungeon, SIDES, square},
};
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{FRAC_PI_2, TAU},
};

/// Which entities show which tile.
#[derive(Resource, Default)]
struct Lay {
    parts: HashMap<IVec2, Vec<Entity>>,
    stale: HashSet<IVec2>,
    water: Handle<Mesh>,
    begun: bool,
}

/// Anything that burns, and how hard.
#[derive(Component)]
struct Flame(f32);

/// A light that wavers: its usual strength.
#[derive(Component)]
struct Waver {
    base: f32,
    rate: f32,
    seed: f32,
}

#[derive(Component)]
struct Beating;

#[derive(Component)]
struct Scurry {
    home: Vec3,
    seed: f32,
}

/// The parts of a trap that move.
#[derive(Component)]
struct Teeth(IVec2);

pub fn plugin(app: &mut App) {
    app.init_resource::<Lay>()
        .add_systems(Update, (relay, burn, beat, scurry, bite).chain().run_if(reigning))
        .add_systems(OnExit(Screen::Keep), clear);
}

fn clear(mut commands: Commands, mut lay: ResMut<Lay>) {
    for e in lay.parts.drain().flat_map(|p| p.1) {
        commands.entity(e).despawn();
    }
    *lay = Lay::default();
}

fn relay(
    mut commands: Commands,
    mut events: MessageReader<Happening>,
    reign: Res<Reign>,
    art: Res<Art>,
    settings: Res<Settings>,
    mut lay: ResMut<Lay>,
    mut shop: Workshop,
) {
    let lay = &mut *lay;
    if !lay.begun {
        lay.begun = true;
        lay.water = {
            let mut s = Sculpt::default();
            let c = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)];
            s.quad(c.map(|(x, z)| Vec3::new(x, 0.0, z)), c.map(|(x, z)| Vec2::new(x, z) * 0.31), [1.0; 4]);
            let mut mesh = s.build();
            if let Err(e) = mesh.generate_tangents() {
                warn!("water has no tangents: {e}");
            }
            shop.meshes.add(mesh)
        };
        lay.stale.extend(Dungeon::tiles());
        events.clear();
    }
    for Happening(e) in events.read() {
        if let Event::Changed(t) = e {
            lay.stale.insert(*t);
            // Whether a neighbour shows its sides depends on this one.
            lay.stale.extend(AROUND.iter().map(|d| *t + *d));
        }
    }
    for t in std::mem::take(&mut lay.stale) {
        for e in lay.parts.remove(&t).unwrap_or_default() {
            commands.entity(e).despawn();
        }
        let mut b = Builder {
            commands: &mut commands,
            shop: &mut shop,
            art: &art,
            water: &lay.water,
            quality: settings.quality,
            made: Vec::new(),
        };
        b.tile(&reign.keep, t);
        if !b.made.is_empty() {
            lay.parts.insert(t, b.made);
        }
    }
}

struct Builder<'a, 'w, 's, 'x> {
    commands: &'a mut Commands<'w, 's>,
    shop: &'a mut Workshop<'x>,
    art: &'a Art,
    water: &'a Handle<Mesh>,
    quality: Quality,
    made: Vec<Entity>,
}

fn quarter(t: IVec2, salt: u32) -> Quat {
    Quat::from_rotation_y((vary(t, salt) * 4.0).floor() * FRAC_PI_2)
}

/// One of several, always the same for the same tile.
fn pick<T: Copy>(t: IVec2, salt: u32, of: &[T]) -> T {
    of[((vary(t, salt) * of.len() as f32) as usize).min(of.len() - 1)]
}

impl Builder<'_, '_, '_, '_> {
    /// Ground and furniture that never moves.
    fn slab(&mut self, name: &'static str, at: Transform, material: &Handle<StoneMaterial>) -> Entity {
        let mesh = self.shop.library.slab(&mut self.shop.meshes, name);
        let e = self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone()), at)).id();
        self.made.push(e);
        e
    }

    fn set(&mut self, name: &'static str, at: Vec3, turn: Quat, scale: f32) -> Entity {
        let yard = self.shop.library.yard.clone();
        self.slab(
            name,
            Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(scale)),
            &yard,
        )
    }

    /// Something that moves.
    fn thing(&mut self, name: &'static str, at: Transform) -> Entity {
        let mesh = self.shop.library.prop(&mut self.shop.meshes, name);
        let e = self
            .commands
            .spawn((Mesh3d(mesh), MeshMaterial3d(self.shop.library.thing.clone()), MeshTag::default(), at))
            .id();
        self.made.push(e);
        e
    }

    fn light(&mut self, at: Vec3, color: Color, power: f32, range: f32, rate: f32) -> Entity {
        let e = self
            .commands
            .spawn((
                PointLight { color, intensity: power, range, radius: 0.1, ..default() },
                Transform::from_translation(at),
                Waver { base: power, rate, seed: at.x * 1.7 + at.z * 0.9 },
            ))
            .id();
        self.made.push(e);
        e
    }

    fn flame(&mut self, at: Vec3, size: f32) {
        let e = self.commands.spawn((Flame(size), Transform::from_translation(at))).id();
        self.made.push(e);
    }

    fn tile(&mut self, k: &Keep, t: IVec2) {
        let cell = k.map.get(t);
        let at = centre(t, 0.0);
        let turn = quarter(t, 3);
        let shows = AROUND.iter().any(|d| !k.map.ground(t + *d).solid());
        match cell.ground {
            Ground::Earth | Ground::Gold | Ground::Crag | Ground::Wall => {
                let name = match (cell.ground, shows) {
                    (Ground::Earth, true) => pick(t, 1, &["earth_a", "earth_b", "earth_c"]),
                    (Ground::Earth, false) => pick(t, 1, &["earth_lid_a", "earth_lid_b", "earth_lid_c"]),
                    (Ground::Gold, true) => pick(t, 1, &["gold_a", "gold_b"]),
                    (Ground::Gold, false) => pick(t, 1, &["gold_lid_a", "gold_lid_b"]),
                    (Ground::Crag, true) => pick(t, 1, &["crag_a", "crag_b"]),
                    (Ground::Crag, false) => pick(t, 1, &["crag_lid_a", "crag_lid_b"]),
                    _ => pick(t, 1, &["brick_a", "brick_b", "brick_b", "brick_c", "brick_c"]),
                };
                let library = &self.shop.library;
                let material = if cell.marked { library.marked.clone() } else { library.yard.clone() };
                self.slab(name, Transform::from_translation(at).with_rotation(turn), &material);
                if cell.ground == Ground::Wall {
                    self.torches(k, t);
                }
            }
            Ground::Path => {
                self.set(pick(t, 1, &["dug_a", "dug_b"]), at, turn, 1.0);
            }
            Ground::Floor => {
                self.set(pick(t, 1, &["claimed_a", "claimed_b"]), at, turn, 1.0);
            }
            Ground::Water => {
                self.set("pool", at, turn, 1.0);
                let e = self
                    .commands
                    .spawn((
                        Mesh3d(self.water.clone()),
                        MeshMaterial3d(self.art.water.clone()),
                        NotShadowCaster,
                        Transform::from_translation(at - Vec3::Y * 0.03),
                    ))
                    .id();
                self.made.push(e);
            }
            Ground::Lava => {
                self.set("molten", at, turn, 1.0);
                if (t.x + t.y * 2) % 3 == 0 {
                    self.light(at + Vec3::Y * 0.9, Color::srgb(1.0, 0.36, 0.08), 210_000.0, 9.0, 0.6);
                }
            }
            Ground::Heart => {
                self.set("claimed_a", at, Quat::IDENTITY, 1.0);
                if t == k.map.heart {
                    self.set("plinth", at, Quat::IDENTITY, 1.0);
                    let e = self.thing("great_heart", Transform::from_translation(at + Vec3::Y * 1.55));
                    self.commands.entity(e).insert(Beating);
                    let e =
                        self.light(at + Vec3::Y * 3.6, Color::srgb(1.0, 0.20, 0.10), 330_000.0, 14.0, 0.0);
                    self.commands.entity(e).insert(Beating);
                }
            }
            Ground::Portal => {
                if t == k.map.portal {
                    self.set("portal", at + Vec3::Y * 0.30, Quat::IDENTITY, 1.0);
                    self.light(at + Vec3::Y * 1.9, Color::srgb(0.56, 0.26, 1.0), 520_000.0, 13.0, 1.4);
                } else {
                    self.set("dug_a", at, turn, 1.0);
                }
            }
            Ground::Gate => {
                self.set("dug_b", at, turn, 1.0);
                let to = (k.map.heart - t).as_vec2();
                self.set("way_in", at, Quat::from_rotation_y(to.x.atan2(to.y)), 1.0);
                self.light(at + Vec3::Y * 2.2, Color::srgb(0.62, 0.80, 1.0), 330_000.0, 11.0, 0.2);
            }
            Ground::Room(r) => self.furnish(k, t, r),
        }
        if let Some(trap) = cell.trap {
            match trap {
                Trap::Spikes => {
                    let e =
                        self.thing("spikes", Transform::from_translation(at).with_scale(Vec3::splat(1.35)));
                    self.commands.entity(e).insert(Teeth(t));
                }
                Trap::Vent => {
                    self.set("vent", at, turn, 1.0);
                    self.light(at + Vec3::Y * 0.8, Color::srgb(1.0, 0.42, 0.10), 60_000.0, 5.0, 2.0);
                }
                Trap::Boulder => {
                    self.set("boulder", at + Vec3::Y * 0.72, turn, 1.0);
                }
            }
        }
    }

    /// Torches on whichever faces of a wall look on to something of yours.
    fn torches(&mut self, k: &Keep, t: IVec2) {
        for (i, d) in SIDES.into_iter().enumerate() {
            let along = if d.x == 0 { t.x } else { t.y };
            if !k.map.ground(t + d).yours() || (along + i as i32) % 3 != 0 {
                continue;
            }
            let out = Vec3::new(d.x as f32, 0.0, d.y as f32);
            let at = centre(t, 1.35) + out * 1.02;
            let turn = Quat::from_rotation_y((d.x as f32).atan2(d.y as f32));
            let e = self.thing(
                "sconce",
                Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(1.25)),
            );
            self.commands.entity(e).insert(NotShadowCaster);
            let tip = at + out * 0.34 + Vec3::Y * 0.55;
            self.flame(tip, 0.72);
            self.light(tip + out * 0.35 + Vec3::Y * 0.35, Color::srgb(1.0, 0.66, 0.34), 150_000.0, 10.0, 9.0);
        }
    }

    fn furnish(&mut self, k: &Keep, t: IVec2, room: Room) {
        let at = centre(t, 0.0);
        let turn = quarter(t, 3);
        let same = |d: IVec2| k.map.ground(t + d) == Ground::Room(room);
        let spin = Quat::from_rotation_y(vary(t, 7) * TAU);
        let floor = match room {
            Room::Hoard => "floor_vault",
            Room::Lair => "floor_straw",
            Room::Larder => "floor_planks",
            Room::Training => "floor_sand",
            Room::Library => "floor_chequer",
            Room::Graveyard => "floor_grave",
            Room::Torture => "floor_drain",
            Room::Guard => "floor_guard",
        };
        self.set(floor, at, if room == Room::Library { Quat::IDENTITY } else { turn }, 1.0);
        let corner = (t.x + t.y * 2).rem_euclid(5);
        match room {
            Room::Hoard => {
                let gold = k.map.get(t).gold;
                let full = gold as f32 / k.def.hoard_per_tile as f32;
                if full > 0.45 {
                    self.set("hoard_large", at, spin, 0.75 + full * 0.55);
                } else if gold > 0 {
                    self.set("hoard_small", at, spin, 0.75 + full * 1.2);
                }
            }
            Room::Lair => {
                self.set("nest", at, Quat::from_rotation_y(vary(t, 7) * 0.8 - 0.4), 0.96);
            }
            Room::Larder => {
                if corner == 0 {
                    self.set("larder", at + Vec3::new(-0.45, 0.0, -0.45), spin, 1.2);
                }
                if k.map.get(t).work >= 1.0 {
                    for i in 0..2 {
                        let e =
                            self.thing("rat", Transform::from_translation(at).with_scale(Vec3::splat(1.25)));
                        self.commands.entity(e).insert(Scurry { home: at, seed: vary(t, 11 + i) * 40.0 });
                    }
                }
            }
            Room::Training => {
                let look = Quat::from_rotation_y(vary(t, 7) * 1.2 - 0.6);
                self.set("dummy", at + Vec3::new(-0.5, 0.0, -0.55), look, 0.95);
            }
            Room::Library => {
                if !same(IVec2::NEG_Y) || t.y.rem_euclid(2) == 0 {
                    self.set("bookcase", at - Vec3::Z * 0.70, Quat::IDENTITY, 1.0);
                }
                if corner < 2 {
                    self.set("lectern", at + Vec3::new(0.45, 0.0, 0.30), Quat::from_rotation_y(0.4), 1.0);
                }
                if corner == 3 {
                    self.set("candelabrum", at + Vec3::new(-0.6, 0.0, 0.5), spin, 1.1);
                    self.light(at + Vec3::Y * 1.9, Color::srgb(1.0, 0.72, 0.38), 60_000.0, 6.0, 7.0);
                }
            }
            Room::Graveyard => {
                let stone = pick(t, 5, &["headstone", "headstone", "grave_cross", "tomb_open"]);
                let look = Quat::from_rotation_y(vary(t, 7) * 0.5 - 0.25);
                self.set(stone, at - Vec3::Z * 0.55, look, 1.15);
                if corner == 2 {
                    self.light(at + Vec3::Y * 0.9, Color::srgb(0.42, 0.95, 0.45), 45_000.0, 6.0, 0.8);
                }
            }
            Room::Torture => {
                let tool = pick(t, 5, &["rack", "stocks", "gibbet", "rack"]);
                self.set(tool, at + Vec3::new(0.0, 0.0, -0.25), turn, 1.05);
                if corner == 1 {
                    self.set("brazier", at + Vec3::new(0.7, 0.0, 0.7), spin, 1.0);
                    self.flame(at + Vec3::new(0.7, 0.95, 0.7), 0.8);
                    self.light(
                        at + Vec3::new(0.7, 1.6, 0.7),
                        Color::srgb(1.0, 0.30, 0.10),
                        90_000.0,
                        7.0,
                        8.0,
                    );
                }
            }
            Room::Guard => {
                if corner == 0 || !AROUND.iter().any(|d| same(*d)) {
                    self.set("brazier", at, spin, 1.3);
                    self.flame(at + Vec3::Y * 1.2, 1.2);
                    self.light(at + Vec3::Y * 2.0, Color::srgb(1.0, 0.50, 0.18), 160_000.0, 10.0, 8.0);
                } else if corner == 3 {
                    self.set("crates", at + Vec3::new(-0.4, 0.0, -0.4), turn, 1.0);
                }
            }
        }
        if self.quality != Quality::Low && !same(IVec2::Y) && vary(t, 13) > 0.6 {
            self.set("web", at + Vec3::new(-0.55, 0.0, -0.55), Quat::IDENTITY, 1.0);
        }
    }
}

fn burn(
    time: Res<Time>,
    grasp: Res<Grasp>,
    mut fx: ResMut<Fx>,
    flames: Query<(&Flame, &Transform)>,
    mut lights: Query<(&Waver, &mut PointLight), Without<Beating>>,
    reign: Res<Reign>,
    mut spark: Local<f32>,
) {
    let t = time.elapsed_secs();
    for (w, mut l) in &mut lights {
        let n = (t * w.rate + w.seed).sin() * 0.5 + (t * w.rate * 2.6 + w.seed * 3.1).sin() * 0.3;
        l.intensity = w.base * (1.0 + n * 0.14);
    }
    *spark += time.delta_secs() * 24.0;
    if *spark < 1.0 {
        return;
    }
    *spark = spark.fract();
    let eye = place(grasp.focus, 0.0);
    for (f, at) in &flames {
        let p = at.translation;
        if p.distance(eye) < 34.0 {
            let mut flame = Particle::flame(p);
            flame.size *= f.0;
            flame.velocity *= f.0;
            fx.glow(flame);
        }
    }
    // Gold winks, lava spits, and the portal breathes out.
    let map = &reign.keep.map;
    for _ in 0..7 {
        let off = fx.random_in_disc(15.0);
        let t = (grasp.focus + Vec2::new(off.x, off.z)).floor().as_ivec2();
        let near = centre(t, 0.0) + fx.random_in_disc(0.9);
        match map.ground(t) {
            Ground::Gold => {
                fx.glow(Particle::glint(near.with_y(TALL + 0.12), LinearRgba::new(3.4, 2.4, 0.8, 0.9), 0.10))
            }
            Ground::Room(Room::Hoard) if map.get(t).gold > 0 => {
                fx.glow(Particle::glint(near.with_y(0.55), LinearRgba::new(3.4, 2.4, 0.8, 0.9), 0.09));
            }
            Ground::Water => {
                fx.glow(Particle::glint(near.with_y(0.0), LinearRgba::new(0.35, 0.65, 0.85, 0.5), 0.16))
            }
            Ground::Lava => fx.glow(Particle {
                velocity: Vec3::Y * 2.2,
                ..Particle::spark(near, Vec3::Y * 2.0, 0.8, LinearRgba::new(3.5, 0.9, 0.1, 1.0))
            }),
            _ => {}
        }
    }
    // Daylight does not like it down here, and leaks in anyway.
    for g in &map.gates {
        let off = fx.random_in_disc(0.7);
        let inward = (map.heart - *g).as_vec2().normalize_or(Vec2::Y);
        fx.glow(Particle {
            velocity: Vec3::new(inward.x, 0.15, inward.y) * 1.4,
            drag: 0.5,
            ..Particle::new(centre(*g, 1.0) + off, LinearRgba::new(0.7, 1.1, 1.6, 0.6), 0.06, 1.8)
        });
    }
    let ring = fx.random_in_disc(1.7);
    fx.glow(Particle {
        velocity: Vec3::Y * 1.3,
        drag: 0.4,
        ..Particle::new(centre(map.portal, 0.5) + ring, LinearRgba::new(0.7, 0.25, 2.0, 0.8), 0.07, 1.6)
    });
}

/// The heart beats, faster when there is less of it.
fn beat(
    time: Res<Time>,
    reign: Res<Reign>,
    mut hearts: Query<&mut Transform, (With<Beating>, Without<PointLight>)>,
    mut lights: Query<(&Waver, &mut PointLight), With<Beating>>,
    mut phase: Local<f32>,
) {
    let k = &reign.keep;
    let share = (k.heart / k.def.heart_health).clamp(0.0, 1.0);
    let rate = if k.alarm > 0.0 { 2.1 } else { 0.85 + (1.0 - share) * 0.7 };
    *phase = (*phase + time.delta_secs() * rate).fract();
    // Two thumps close together, then rest.
    let thump = |at: f32| (-((*phase - at) * 13.0).powi(2)).exp();
    let squeeze = thump(0.18) + thump(0.42) * 0.65;
    for mut t in &mut hearts {
        t.scale = Vec3::new(1.0 + squeeze * 0.10, 1.0 - squeeze * 0.05, 1.0 + squeeze * 0.10);
    }
    for (w, mut l) in &mut lights {
        l.intensity = w.base * (0.55 + squeeze * 0.85) * (0.4 + share * 0.6);
    }
}

fn scurry(time: Res<Time>, mut rats: Query<(&Scurry, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (r, mut at) in &mut rats {
        // Stops and starts, like anything small.
        let go = t * 0.55 + r.seed + (t * 1.3 + r.seed).sin() * 0.7;
        let spot =
            |g: f32| Vec3::new((g * 1.7 + r.seed).sin() + (g * 0.9).cos() * 0.4, 0.0, (g * 1.3).cos()) * 0.60;
        let (here, soon) = (spot(go), spot(go + 0.05));
        let d = soon - here;
        at.translation = r.home + here;
        if d.length_squared() > 1e-6 {
            at.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
        }
    }
}

/// Spikes wait just under the floor, and come up in a hurry.
fn bite(time: Res<Time>, reign: Res<Reign>, mut teeth: Query<(&Teeth, &mut Transform)>) {
    let k = &reign.keep;
    let rest = k.def.trap(Trap::Spikes).rest;
    for (t, mut at) in &mut teeth {
        let left = k.map.get(t.0).rest;
        // Out for the first second of the rest.
        let out = left > rest - 1.0 && left > 0.0;
        let goal = if out { 0.0 } else { -0.62 };
        let pace = if out { 40.0 } else { 4.0 };
        at.translation.y += (goal - at.translation.y) * (1.0 - (-pace * time.delta_secs()).exp());
    }
}

/// Everything a flat outline on a tile needs: how high its top is.
pub fn top(k: &Keep, t: IVec2) -> f32 {
    match k.map.ground(t) {
        Ground::Crag => 2.9,
        g if g.solid() && !square(k.map.heart, 1).any(|h| h == t) => TALL + 0.12,
        _ => 0.08,
    }
}
