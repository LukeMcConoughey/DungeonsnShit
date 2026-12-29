//! Earth, bricks, floors and furniture. Every tile is a few entities, and only
//! the tiles that change are made again.

use super::{Happening, Reign, TALL, centre, hand::Grasp, place, reigning, vary};
use crate::{
    Screen,
    actors::Workshop,
    art::Sculpt,
    fx::{Fx, Particle, Style},
    materials::StoneMaterial,
    settings::{Quality, Settings},
};
use bevy::{light::NotShadowCaster, mesh::MeshTag, prelude::*};
use das_keep::{
    Doing, Event, Ground, Keep, Kind, Room, Side, Trap, Unit,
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
    /// What each tile was when it was last built.
    was: HashMap<IVec2, (Ground, bool, Option<Trap>)>,
    /// The middle of every room that is large enough to have one.
    thrones: HashMap<IVec2, Room>,
}

/// Walls that step aside for a moment, and how far each has got.
#[derive(Resource, Default)]
pub struct Sunk(HashMap<IVec2, f32>);

impl Sunk {
    pub fn contains(&self, t: IVec2) -> bool {
        self.0.get(&t).is_some_and(|s| *s > 0.4)
    }
}

/// Goes down with the wall it belongs to: its usual height and stretch.
#[derive(Component)]
struct Sinks(f32, f32);

/// A door, which opens for whoever lives here.
#[derive(Component)]
struct Leaf(IVec2);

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
        .init_resource::<Sunk>()
        .add_systems(Update, (relay, part, burn, beat, scurry, bite, swing).chain().run_if(reigning))
        .add_systems(OnExit(Screen::Keep), clear);
}

fn clear(mut commands: Commands, mut lay: ResMut<Lay>, mut sunk: ResMut<Sunk>) {
    for e in lay.parts.drain().flat_map(|p| p.1) {
        commands.entity(e).despawn();
    }
    *lay = Lay::default();
    sunk.0.clear();
}

fn relay(
    mut commands: Commands,
    mut events: MessageReader<Happening>,
    reign: Res<Reign>,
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
            // The stone shader knows this kind of matter as water.
            s.quad(c.map(|(x, z)| Vec3::new(x, 0.0, z)), [Vec2::new(8.95, 1.0); 4], [1.0; 4]);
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
            let c = reign.keep.map.get(*t);
            let now = (c.ground, c.marked, c.trap);
            lay.stale.insert(*t);
            // Whether a neighbour shows its sides depends on this one, but not
            // on how much gold is lying here.
            if lay.was.insert(*t, now) != Some(now) {
                lay.stale.extend(AROUND.iter().map(|d| *t + *d));
            }
        }
    }
    if lay.stale.is_empty() {
        return;
    }
    let thrones = thrones(&reign.keep);
    for (t, r) in &thrones {
        if lay.thrones.get(t) != Some(r) {
            lay.stale.insert(*t);
        }
    }
    let gone: Vec<IVec2> = lay.thrones.keys().filter(|t| !thrones.contains_key(t)).copied().collect();
    lay.stale.extend(gone);
    lay.thrones = thrones;
    for t in std::mem::take(&mut lay.stale) {
        for e in lay.parts.remove(&t).unwrap_or_default() {
            commands.entity(e).despawn();
        }
        let mut b = Builder {
            commands: &mut commands,
            shop: &mut shop,
            water: &lay.water,
            thrones: &lay.thrones,
            quality: settings.quality,
            made: Vec::new(),
        };
        b.tile(&reign.keep, t);
        if !b.made.is_empty() {
            lay.parts.insert(t, b.made);
        }
    }
}

/// The middle of each room, where a tile has the same room all round it.
fn thrones(k: &Keep) -> HashMap<IVec2, Room> {
    let mut seen = HashSet::new();
    let mut out = HashMap::new();
    for t in Dungeon::tiles() {
        let Ground::Room(room) = k.map.ground(t) else { continue };
        if !seen.insert(t) {
            continue;
        }
        let mut all = vec![t];
        let mut next = 0;
        while let Some(at) = all.get(next).copied() {
            next += 1;
            for d in SIDES {
                if k.map.ground(at + d) == Ground::Room(room) && seen.insert(at + d) {
                    all.push(at + d);
                }
            }
        }
        let middle = all.iter().fold(Vec2::ZERO, |s, t| s + t.as_vec2()) / all.len() as f32;
        let whole = |t: &&IVec2| AROUND.iter().all(|d| k.map.ground(**t + *d) == Ground::Room(room));
        let far = |t: &IVec2| t.as_vec2().distance_squared(middle);
        if let Some(t) = all.iter().filter(whole).min_by(|a, b| far(a).total_cmp(&far(b))) {
            out.insert(*t, room);
        }
    }
    out
}

struct Builder<'a, 'w, 's, 'x> {
    commands: &'a mut Commands<'w, 's>,
    shop: &'a mut Workshop<'x>,
    water: &'a Handle<Mesh>,
    thrones: &'a HashMap<IVec2, Room>,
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
                let home = cell.ground == Ground::Wall || AROUND.iter().any(|d| k.map.ground(t + *d).yours());
                let material = if cell.marked {
                    library.marked.clone()
                } else if home || cell.ground == Ground::Gold {
                    library.yard.clone()
                } else {
                    library.wild.clone()
                };
                self.slab(name, Transform::from_translation(at).with_rotation(turn), &material);
                if cell.ground == Ground::Wall {
                    self.torches(k, t);
                    // What stood here before you did is still up there.
                    if vary(t, 37) < if k.charter.land == 4 { 0.16 } else { 0.07 } {
                        self.relic(k.charter.land, t);
                    }
                }
                if cell.ground == Ground::Earth && !home && !cell.marked && vary(t, 23) < 0.10 {
                    self.relic(k.charter.land, t);
                }
                for e in &self.made {
                    self.commands.entity(*e).insert(Sinks(0.0, 0.0));
                }
            }
            Ground::Path => {
                let wild = self.shop.library.wild.clone();
                let at = Transform::from_translation(at).with_rotation(turn);
                self.slab(pick(t, 1, &["dug_a", "dug_b"]), at, &wild);
            }
            Ground::Floor => {
                self.set(pick(t, 1, &["claimed_a", "claimed_b"]), at, turn, 1.0);
            }
            Ground::Water => {
                self.set("pool", at, turn, 1.0);
                let yard = self.shop.library.yard.clone();
                let e = self
                    .commands
                    .spawn((
                        Mesh3d(self.water.clone()),
                        MeshMaterial3d(yard),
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
                        self.light(at + Vec3::Y * 3.6, Color::srgb(1.0, 0.20, 0.10), 210_000.0, 14.0, 0.0);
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
                Trap::Door => {
                    let turn = if k.map.ground(t + IVec2::X).solid() { 0.0 } else { FRAC_PI_2 };
                    let e = self.thing(
                        "keep_door",
                        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)),
                    );
                    self.commands.entity(e).insert(Leaf(t));
                }
                Trap::Boulder => {
                    self.set("boulder", at + Vec3::Y * 0.72, turn, 1.0);
                }
            }
        }
    }

    /// What the people above have lost, buried or hidden down here.
    fn relic(&mut self, land: usize, t: IVec2) {
        let (name, size, high) = pick(t, 29, relics(land));
        let turn = Quat::from_rotation_y(vary(t, 31) * TAU);
        let at = centre(t, TALL);
        self.set(name, at, turn, size);
        if high > 0.0 {
            self.flame(at + Vec3::Y * high, 0.6);
        }
    }

    /// Torches on whichever faces of a wall look on to something of yours.
    fn torches(&mut self, k: &Keep, t: IVec2) {
        let air = super::air::of(k.charter.land);
        for (i, d) in SIDES.into_iter().enumerate() {
            let along = if d.x == 0 { t.x } else { t.y };
            if !k.map.ground(t + d).yours() || (along + i as i32) % air.gap != 0 {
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
            self.light(tip + out * 0.35 + Vec3::Y * 0.35, air.torch, 150_000.0, 10.0, 9.0);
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
        // Every room has a light of its own, so one can tell them apart from the other end.
        let middle = self.thrones.get(&t) == Some(&room);
        if middle || (t.x.rem_euclid(3) == 1 && t.y.rem_euclid(3) == 1) {
            let (color, power) = match room {
                Room::Hoard => (Color::srgb(1.0, 0.74, 0.26), 120_000.0),
                Room::Lair => (Color::srgb(1.0, 0.52, 0.26), 60_000.0),
                Room::Larder => (Color::srgb(0.80, 0.92, 0.30), 80_000.0),
                Room::Training => (Color::srgb(1.0, 0.58, 0.24), 110_000.0),
                Room::Library => (Color::srgb(0.56, 0.36, 1.0), 200_000.0),
                Room::Graveyard => (Color::srgb(0.28, 1.0, 0.46), 130_000.0),
                Room::Torture => (Color::srgb(1.0, 0.10, 0.06), 190_000.0),
                Room::Guard => (Color::srgb(1.0, 0.36, 0.12), 120_000.0),
            };
            let (high, more) = if middle { (3.0, 1.7) } else { (2.3, 1.0) };
            self.light(at + Vec3::Y * high, color, power * more, 9.0, 0.7);
        }
        if middle {
            let name = match room {
                Room::Hoard => "great_idol",
                Room::Lair => "great_den",
                Room::Larder => "great_cauldron",
                Room::Training => "great_gauntlet",
                Room::Library => "great_orrery",
                Room::Graveyard => "great_effigy",
                Room::Torture => "great_maiden",
                Room::Guard => "great_drum",
            };
            self.set(name, at, Quat::from_rotation_y(vary(t, 7) * 0.6 - 0.3), 1.15);
            if room == Room::Larder && k.map.get(t).work >= 1.0 {
                let e = self.thing("rat", Transform::from_translation(at).with_scale(Vec3::splat(1.25)));
                self.commands.entity(e).insert(Scurry { home: at + Vec3::Z, seed: vary(t, 11) * 40.0 });
            }
            return;
        }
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
                }
            }
            Room::Graveyard => {
                let stone = pick(t, 5, &["headstone", "headstone", "grave_cross", "tomb_open"]);
                let look = Quat::from_rotation_y(vary(t, 7) * 0.5 - 0.25);
                self.set(stone, at - Vec3::Z * 0.55, look, 1.15);
            }
            Room::Torture => {
                let tool = pick(t, 5, &["rack", "stocks", "gibbet", "rack"]);
                self.set(tool, at + Vec3::new(0.0, 0.0, -0.25), turn, 1.05);
                if corner == 1 {
                    self.set("brazier", at + Vec3::new(0.7, 0.0, 0.7), spin, 1.0);
                    self.flame(at + Vec3::new(0.7, 0.95, 0.7), 0.8);
                }
            }
            Room::Guard => {
                if corner == 0 || !AROUND.iter().any(|d| same(*d)) {
                    self.set("brazier", at, spin, 1.3);
                    self.flame(at + Vec3::Y * 1.2, 1.2);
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

/// Walls between the camera and a fight go down until it is over.
fn part(
    time: Res<Time<Real>>,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    lay: Res<Lay>,
    mut sunk: ResMut<Sunk>,
    mut parts: Query<(&mut Transform, &mut Sinks)>,
) {
    /// How much of a wall stays, so that one still sees where it is.
    const LEFT: f32 = 0.17;
    let k = &reign.keep;
    let back = grasp.back();
    let side = back.perp();
    let fight = |u: &&Unit| {
        u.side == Side::Heroes
            || k.ridden == Some(u.id)
            || (u.kind != Kind::Imp && matches!(u.doing, Doing::Swing { .. } | Doing::Rest { .. }))
    };
    let mut down = HashSet::new();
    for u in k.units.iter().filter(fight).filter(|u| u.pos.distance(grasp.focus) < 17.0) {
        let far = if k.ridden == Some(u.id) { 5 } else { 2 };
        for i in 1..=far {
            for s in [-0.45, 0.0, 0.45] {
                let t = (u.pos + back * i as f32 * 0.75 + side * s).floor().as_ivec2();
                if k.map.ground(t).solid() && k.map.ground(t) != Ground::Heart {
                    down.insert(t);
                }
            }
        }
    }
    for t in &down {
        sunk.0.entry(*t).or_insert(0.0);
    }
    let dt = time.delta_secs().min(0.05);
    sunk.0.retain(|t, s| {
        let goal = f32::from(u8::from(down.contains(t)));
        // Down in a hurry, up when it is sure.
        *s += (goal - *s) * (1.0 - (-dt * if goal > 0.5 { 9.0 } else { 2.2 }).exp());
        let left = 1.0 - *s * (1.0 - LEFT);
        for e in lay.parts.get(t).into_iter().flatten() {
            let Ok((mut at, mut usual)) = parts.get_mut(*e) else { continue };
            if usual.1 == 0.0 {
                *usual = Sinks(at.translation.y, at.scale.y);
            }
            at.translation.y = usual.0 * left;
            at.scale.y = usual.1 * left;
        }
        goal > 0.5 || *s > 0.004
    });
}

/// Doors go up for whoever lives here, and come down behind them.
fn swing(time: Res<Time>, reign: Res<Reign>, mut leaves: Query<(&Leaf, &mut Transform)>) {
    for (l, mut at) in &mut leaves {
        let near = |u: &Unit| u.side == Side::Keeper && u.pos.distance(l.0.as_vec2() + 0.5) < 0.95;
        let goal = if reign.keep.units.iter().any(near) { 1.75 } else { 0.0 };
        let pace = if goal > 0.0 { 9.0 } else { 5.0 };
        at.translation.y += (goal - at.translation.y) * (1.0 - (-pace * time.delta_secs()).exp());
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
    let air = super::air::of(reign.keep.charter.land);
    for (f, at) in &flames {
        let p = at.translation;
        if p.distance(eye) < 34.0 {
            let mut flame = Particle::flame(p);
            flame.size *= f.0;
            flame.velocity *= f.0;
            flame.color = air.flame;
            fx.glow(flame);
        }
    }
    // The Parish drips, and it has not stopped snowing ash in Cinderwick.
    let off = fx.random_in_disc(12.0);
    let spot = grasp.focus + Vec2::new(off.x, off.z);
    let at = place(spot, 0.0);
    match reign.keep.charter.land {
        1 if !reign.keep.map.ground(spot.floor().as_ivec2()).solid() => {
            fx.ring(at.with_y(0.06), 0.42, LinearRgba::new(0.10, 0.16, 0.15, 0.5), 0.7)
        }
        2 => {
            for _ in 0..3 {
                let from = eye + fx.random_in_disc(22.0) + Vec3::Y * 6.0;
                fx.smoke(Particle {
                    velocity: Vec3::new(0.35, -0.85, 0.15),
                    scatter: 0.3,
                    ..Particle::new(from, LinearRgba::new(0.34, 0.31, 0.29, 0.75), 0.045, 7.0)
                });
            }
            fx.glow(Particle {
                velocity: Vec3::new(0.4, 0.7, 0.2),
                scatter: 0.4,
                ..Particle::new(at.with_y(0.4), LinearRgba::new(2.6, 0.55, 0.08, 0.9), 0.045, 3.0)
            });
        }
        _ => {}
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
    fx.light.brush(Style::Well, 0.0);
    fx.light.patch(centre(map.portal, 0.36), 1.97, 0.0, LinearRgba::new(0.95, 0.30, 2.1, 1.0));
    fx.light.brush(Style::Flat, 0.0);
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
    let share = (k.heart / k.heart_full).clamp(0.0, 1.0);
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

/// The name, how large, and how high up it burns, if it does.
fn relics(land: usize) -> &'static [(&'static str, f32, f32)] {
    match land {
        1 => &[
            ("headstone", 1.2, 0.0),
            ("grave_cross", 1.2, 0.0),
            ("bell", 1.0, 0.0),
            ("tomb_effigy", 0.7, 0.0),
        ],
        2 => &[("brazier", 1.0, 1.0), ("stake", 1.0, 0.0), ("stocks", 0.9, 0.0), ("coals", 1.2, 0.0)],
        3 => &[("gibbet", 0.8, 0.0), ("bone_heap", 1.0, 0.0), ("stocks", 0.9, 0.0), ("stake", 1.0, 0.0)],
        4 => &[("candelabrum", 1.0, 1.5), ("altar", 0.8, 0.0), ("candelabrum", 1.0, 1.5), ("bank", 0.9, 0.0)],
        5 => {
            &[("bone_heap", 1.0, 0.0), ("gibbet", 0.8, 0.0), ("tomb_open", 0.7, 0.0), ("headstone", 1.2, 0.0)]
        }
        _ => {
            &[("grave_cross", 1.1, 0.0), ("bone_heap", 0.8, 0.0), ("boulder", 0.7, 0.0), ("stake", 1.0, 0.0)]
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_relic_was_sculpted() {
        let pack = das_art::Pack::decode(crate::library::PACK).expect("a pack");
        for land in 0..6 {
            for (name, ..) in relics(land) {
                assert!(pack.prop(name).is_some(), "nobody made a {name}");
            }
        }
    }
}
