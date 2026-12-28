//! Draws everything the server tells us about: heroes, monsters, projectiles,
//! loot and furniture. Animation is procedural and driven only by snapshots.

use crate::{
    Screen,
    art::{Art, Sculpt},
    fx::{self, Fx, Particle, ground},
    palette,
    rigs::{self, ARM_L, ARM_R, HEAD, JOINTS, LEG_L, LEG_R, Prop, Sketch, Style, TORSO},
    session::{Content, GameEvent, Session},
    settings::{Quality, Settings},
};
use bevy::{light::NotShadowCaster, prelude::*};
use das_rules::{
    ContentDb, Pcg32,
    content::{Figure, HazardKind},
    effects::{DamageKind, Shape, Status},
    items::Rarity,
};
use das_sim::{EntityKind, EntitySnap, Pose, SimEvent, snapshot::motor_pose};
use das_worldgen::TileMap;
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{FRAC_PI_2, PI, TAU},
};

/// Figures are drawn a little larger than life so they read from above.
const PRESENCE: f32 = 1.14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Look {
    Hero(u8),
    Monster(u16),
    Barrel(u16),
    Trap,
    Spikes,
    Chest,
    Altar,
    Stairs,
    Inscription,
    Corpse(u16),
    Item(Rarity),
    Embers,
    HealthOrb,
    Projectile(u16),
}

/// Painted, metal and glowing meshes, any of which may be missing.
#[derive(Clone, Default)]
struct Skins([Option<Handle<Mesh>>; 3]);

struct Rig {
    parts: Vec<(Vec3, Skins)>,
    style: Style,
    height: f32,
    stoop: f32,
}

#[derive(Resource, Default)]
struct Stage {
    live: HashMap<u32, Entity>,
    rigs: HashMap<Look, Rig>,
    props: HashMap<Look, Skins>,
    /// Killed, but still in the slightly delayed view of the world.
    dead: HashMap<u32, f32>,
    hostile: Option<HashSet<u16>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Finish {
    #[default]
    Natural,
    Flash,
    Ice,
}

#[derive(Component)]
struct Actor {
    joints: [Entity; JOINTS],
    /// Mesh entities whose material can be swapped, with the usual one.
    skins: Vec<(Entity, Handle<StandardMaterial>)>,
    style: Style,
    height: f32,
    stoop: f32,
    bony: bool,
    phase: f32,
    speed: f32,
    last: Vec2,
    yaw: f32,
    angles: [Vec3; JOINTS],
    drop: f32,
    roll: f32,
    flinch: f32,
    flash: f32,
    finish: Finish,
}

#[derive(Component)]
struct Thing {
    look: Look,
    age: f32,
    seed: f32,
}

/// A severed part, tumbling.
#[derive(Component)]
struct Gib {
    velocity: Vec3,
    spin: Vec3,
    age: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Stage>()
        .add_systems(
            Update,
            (notice, stage).chain().run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
        )
        .add_systems(Update, tumble)
        // Not on entering the state: the first entry comes before start-up systems.
        .add_systems(
            Update,
            (set_table.run_if(not(any_with_component::<Table>)), pose_table)
                .chain()
                .run_if(in_state(Screen::Menu)),
        )
        .add_systems(OnExit(Screen::Menu), clear_table)
        .add_systems(OnExit(Screen::Game), clear);
}

fn clear(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    all: Query<Entity, Or<(With<Actor>, With<Thing>, With<Gib>)>>,
) {
    for e in &all {
        commands.entity(e).despawn();
    }
    stage.live.clear();
    stage.dead.clear();
}

impl Stage {
    /// Whether an ability is one that hurts heroes.
    fn is_hostile(&mut self, db: &ContentDb, ability: u16) -> bool {
        self.hostile
            .get_or_insert_with(|| {
                let attacks = db.monsters.iter().flat_map(|m| {
                    m.attacks.iter().map(|a| a.ability.id).chain(m.on_death.as_ref().map(|a| a.id))
                });
                let hazards = db.biomes.iter().flat_map(|b| b.hazards.iter().map(|h| h.ability.id));
                attacks.chain(hazards).collect()
            })
            .contains(&ability)
    }
}

/// Reacts to blows and deaths.
fn notice(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    mut stage: ResMut<Stage>,
    mut actors: Query<&mut Actor>,
    transforms: Query<&GlobalTransform>,
    mut materials: Query<&mut MeshMaterial3d<StandardMaterial>>,
    gibs: Query<(), With<Gib>>,
    settings: Res<Settings>,
    time: Res<Time>,
) {
    for age in stage.dead.values_mut() {
        *age += time.delta_secs();
    }
    stage.dead.retain(|_, age| *age < 1.0);
    let mut room =
        if settings.quality == Quality::Low { 24 } else { 120usize }.saturating_sub(gibs.iter().count());
    for e in events.read() {
        match e {
            GameEvent::FloorReady => {
                stage.dead.clear();
            }
            GameEvent::Sim(SimEvent::Hit { target, grade, .. }) => {
                if let Some(mut a) = stage.live.get(target).and_then(|e| actors.get_mut(*e).ok()) {
                    let light = *grade == das_sim::events::HitGrade::Tick;
                    a.flash = if light { 0.0 } else { 0.07 };
                    a.flinch = if light { a.flinch } else { 1.0 };
                }
            }
            GameEvent::Sim(SimEvent::Died { id, dir, by, .. }) => {
                stage.dead.insert(*id, 0.0);
                let Some(root) = stage.live.remove(id) else { continue };
                let Ok(actor) = actors.get(root) else {
                    commands.entity(root).despawn();
                    continue;
                };
                if actor.finish == Finish::Flash {
                    // Remains should not keep glowing from the last blow.
                    for (e, natural) in &actor.skins {
                        if let Ok(mut m) = materials.get_mut(*e) {
                            m.0 = natural.clone();
                        }
                    }
                }
                let mut rng = Pcg32::new(u64::from(*id), 7);
                // Fire and shattering throw the pieces further.
                let force =
                    if matches!(by, DamageKind::Fire) || actor.finish == Finish::Ice { 6.5 } else { 3.6 };
                for joint in actor.joints {
                    let Ok(place) = transforms.get(joint) else { continue };
                    if room == 0 {
                        continue;
                    }
                    room -= 1;
                    let mut wild = |s: f32| rng.range_f32(-s, s);
                    let velocity =
                        ground(*dir, 0.0) * force + Vec3::new(wild(1.8), 3.2 + wild(1.4), wild(1.8));
                    let spin = Vec3::new(wild(9.0), wild(9.0), wild(9.0));
                    commands
                        .entity(joint)
                        .remove::<ChildOf>()
                        .insert((place.compute_transform(), Gib { velocity, spin, age: 0.0 }));
                }
                commands.entity(root).despawn();
            }
            _ => {}
        }
    }
}

fn tumble(mut commands: Commands, time: Res<Time>, mut gibs: Query<(Entity, &mut Gib, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut g, mut t) in &mut gibs {
        g.age += dt;
        if g.age > 2.6 {
            commands.entity(e).despawn();
            continue;
        }
        g.velocity.y -= 16.0 * dt;
        t.translation += g.velocity * dt;
        let spin = g.spin * dt;
        t.rotate(Quat::from_euler(EulerRot::XYZ, spin.x, spin.y, spin.z));
        // Settles, then sinks out of sight.
        let floor = 0.14 - (g.age - 1.7).max(0.0) * 0.6;
        if t.translation.y < floor {
            t.translation.y = floor;
            g.velocity = Vec3::new(g.velocity.x * 0.6, -g.velocity.y * 0.32, g.velocity.z * 0.6);
            g.spin *= 0.6;
            if g.age > 1.2 {
                g.velocity = Vec3::ZERO;
                g.spin = Vec3::ZERO;
            }
        }
    }
}

fn skins(meshes: &mut Assets<Mesh>, sculpts: [Sculpt; 3]) -> Skins {
    Skins(sculpts.map(|s| (!s.is_empty()).then(|| meshes.add(s.build()))))
}

fn look_of(kind: EntityKind) -> Option<Look> {
    Some(match kind {
        EntityKind::Hero { archetype, .. } => Look::Hero(archetype),
        EntityKind::Monster(k) => Look::Monster(k),
        EntityKind::Projectile(a) => Look::Projectile(a),
        EntityKind::Barrel(k) => Look::Barrel(k),
        EntityKind::Trap(_) => Look::Trap,
        EntityKind::Chest => Look::Chest,
        EntityKind::Altar => Look::Altar,
        EntityKind::Stairs => Look::Stairs,
        EntityKind::Inscription(_) => Look::Inscription,
        EntityKind::Corpse(k) => Look::Corpse(k),
        EntityKind::Item(r) => Look::Item(r),
        EntityKind::Embers => Look::Embers,
        EntityKind::HealthOrb => Look::HealthOrb,
        EntityKind::Zone(_) => return None,
    })
}

fn sketch(look: Look, db: &ContentDb) -> Option<Sketch> {
    match look {
        Look::Hero(c) => Some(rigs::hero(c, db.archetypes.get(c as usize).map_or([0.5; 3], |a| a.color))),
        Look::Monster(k) => db.monsters.get(k as usize).map(|m| rigs::monster(m.figure, m.color)),
        _ => None,
    }
}

fn prop(look: Look, db: &ContentDb) -> Prop {
    match look {
        Look::Barrel(k) => {
            let kind = db.biomes[0]
                .hazards
                .get(k as usize)
                .filter(|h| h.kind == HazardKind::Barrel)
                .and_then(|h| db.ability(h.ability.id).damage)
                .map_or(DamageKind::Fire, |d| d.kind);
            rigs::barrel(kind)
        }
        Look::Trap => rigs::trap(),
        Look::Spikes => rigs::spikes(),
        Look::Chest => rigs::chest(),
        Look::Altar => rigs::altar(),
        Look::Stairs => rigs::stairs(),
        Look::Inscription => rigs::inscription(),
        Look::Corpse(k) => rigs::corpse(db.monsters.get(k as usize).map_or([0.7; 3], |m| m.color)),
        Look::Item(r) => rigs::loot(palette::rarity(r)),
        Look::Embers => rigs::embers(),
        Look::HealthOrb => rigs::health_orb(),
        Look::Projectile(a) => {
            let def = db.ability(a);
            let radius = if let Shape::Projectile { radius, .. } = def.shape { radius } else { 0.3 };
            rigs::projectile(&def.id, def.damage.map_or(DamageKind::Physical, |d| d.kind), radius)
        }
        Look::Hero(_) | Look::Monster(_) => Prop::default(),
    }
}

/// Meshes for one part under `parent`.
fn dress(
    commands: &mut Commands,
    parent: Entity,
    skins: &Skins,
    art: &Art,
    out: &mut Vec<(Entity, Handle<StandardMaterial>)>,
) {
    for (i, mesh) in skins.0.iter().enumerate() {
        let Some(mesh) = mesh else { continue };
        let material = [&art.painted, &art.metal, &art.glow][i].clone();
        let mut e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), ChildOf(parent)));
        if i == 2 {
            e.insert(NotShadowCaster);
        } else {
            out.push((e.id(), material));
        }
    }
}

/// One entity as it should look this frame.
struct Cue {
    snap: EntitySnap,
    pos: Vec2,
    dir: Vec2,
    local: bool,
}

fn stage(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    content: Res<Content>,
    settings: Res<Settings>,
    art: Res<Art>,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut actors: Query<(&mut Actor, &mut Transform)>,
    mut joints: Query<&mut Transform, Without<Actor>>,
    mut things: Query<&mut Thing>,
    mut materials: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let db = &*content.0;
    let me = session.me();
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let mut cues = Vec::new();
    session.client.interpolated(|e, pos, dir| cues.push(Cue { snap: *e, pos, dir, local: false }));
    if let Some(me) = me
        && session.client.predictor.ready()
    {
        // The local hero is drawn from prediction, not from the past.
        let p = &session.client.predictor;
        let (pose, progress) = motor_pose(&p.motor, &p.params, me.downed.is_none() && me.health > 0, db);
        for c in cues.iter_mut().filter(|c| c.snap.id == me.id) {
            c.pos = p.display_pos();
            c.dir = p.motor.facing;
            c.snap.pose = pose;
            c.snap.progress = progress;
            c.local = true;
        }
    }

    let mut seen = HashSet::with_capacity(cues.len());
    for cue in &cues {
        let snap = &cue.snap;
        if stage.dead.contains_key(&snap.id) {
            continue;
        }
        seen.insert(snap.id);
        if let EntityKind::Zone(ability) = snap.kind {
            draw_zone(&mut fx, &mut stage, db, cue, &settings, now, dt);
            if db.ability(ability).id != "spike_trap" {
                continue;
            }
        }
        let look = look_of(snap.kind).unwrap_or(Look::Spikes);
        let known = stage.live.get(&snap.id).copied();
        if let Some(entity) = known {
            if let Ok((mut actor, mut root)) = actors.get_mut(entity) {
                let abilities = ability_of(cue, &session, db);
                animate(&mut actor, &mut root, &mut joints, cue, abilities, db, now, dt);
                refinish(&mut actor, snap, &art, &mut materials);
                adorn(&mut fx, &actor, cue, abilities, db, session.floor().map(|f| &f.map), &settings, dt);
            } else if let (Ok(mut thing), Ok(mut at)) = (things.get_mut(entity), joints.get_mut(entity)) {
                thing.age += dt;
                place_thing(&mut fx, &thing, &mut at, cue, db, dt);
            }
            continue;
        }
        let entity = if let Some(s) = (!stage.rigs.contains_key(&look)).then(|| sketch(look, db)).flatten() {
            let parts = s
                .parts
                .map(|p| (p.at, skins(&mut meshes, [p.painted, p.metal, p.glow])))
                .into_iter()
                .collect();
            stage.rigs.insert(look, Rig { parts, style: s.style, height: s.height, stoop: s.stoop });
            spawn_actor(&mut commands, &stage.rigs[&look], &art, cue, look, db)
        } else if let Some(rig) = stage.rigs.get(&look) {
            spawn_actor(&mut commands, rig, &art, cue, look, db)
        } else {
            let skins = stage.props.entry(look).or_insert_with(|| {
                let p = prop(look, db);
                skins(&mut meshes, [p.painted, p.metal, p.glow])
            });
            spawn_thing(&mut commands, skins, &art, cue, look, db, settings.quality)
        };
        stage.live.insert(snap.id, entity);
    }
    stage.live.retain(|id, e| {
        let keep = seen.contains(id);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
}

fn yaw_of(dir: Vec2) -> f32 {
    dir.x.atan2(dir.y)
}

fn spawn_actor(
    commands: &mut Commands,
    rig: &Rig,
    art: &Art,
    cue: &Cue,
    look: Look,
    db: &ContentDb,
) -> Entity {
    let (scale, bony) = match look {
        Look::Monster(k) => {
            let m = &db.monsters[k as usize];
            // Elites are bigger to the server, so they are bigger here too.
            let grown = (cue.snap.radius() / m.radius).clamp(1.0, 1.6);
            (m.scale * grown * PRESENCE, matches!(m.figure, Figure::Skeleton | Figure::Archer | Figure::King))
        }
        _ => (PRESENCE, false),
    };
    let yaw = yaw_of(cue.dir);
    let root = commands
        .spawn((
            Transform::from_translation(ground(cue.pos, 0.0))
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .id();
    let mut joints = [Entity::PLACEHOLDER; JOINTS];
    let mut skins = Vec::new();
    for (i, (at, meshes)) in rig.parts.iter().enumerate() {
        let parent = if matches!(i, HEAD | ARM_R | ARM_L) { joints[TORSO] } else { root };
        joints[i] =
            commands.spawn((Transform::from_translation(*at), Visibility::default(), ChildOf(parent))).id();
        dress(commands, joints[i], meshes, art, &mut skins);
    }
    commands.entity(root).insert(Actor {
        joints,
        skins,
        style: rig.style,
        height: rig.height * scale,
        stoop: rig.stoop,
        bony,
        phase: cue.snap.id as f32,
        speed: 0.0,
        last: cue.pos,
        yaw,
        angles: [Vec3::ZERO; JOINTS],
        drop: 0.0,
        roll: 0.0,
        flinch: 0.0,
        flash: 0.0,
        finish: Finish::Natural,
    });
    root
}

fn spawn_thing(
    commands: &mut Commands,
    skins: &Skins,
    art: &Art,
    cue: &Cue,
    look: Look,
    db: &ContentDb,
    quality: Quality,
) -> Entity {
    let yaw = match look {
        // Furniture faces the camera; only things that fly have a heading.
        Look::Projectile(_) => yaw_of(cue.dir),
        Look::Corpse(_) | Look::Barrel(_) => cue.snap.id as f32 * 1.7,
        _ => 0.0,
    };
    let root = commands
        .spawn((
            Thing { look, age: 0.0, seed: cue.snap.id as f32 * 0.7 },
            Transform::from_translation(ground(cue.pos, 0.0)).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .id();
    dress(commands, root, skins, art, &mut Vec::new());
    let glow = match look {
        Look::Projectile(a) => db
            .ability(a)
            .damage
            .filter(|d| d.kind != DamageKind::Physical)
            .map(|d| (palette::damage(d.kind), 60_000.0, 0.9)),
        Look::Altar => Some((LinearRgba::rgb(1.0, 0.16, 0.1), 130_000.0, 1.5)),
        Look::Stairs => Some((LinearRgba::rgb(0.3, 0.75, 1.0), 260_000.0, 1.9)),
        Look::Chest => Some((LinearRgba::rgb(1.0, 0.66, 0.2), 60_000.0, 1.1)),
        Look::Item(r) if r >= Rarity::Rare => Some((palette::rarity(r).to_linear(), 50_000.0, 0.8)),
        _ => None,
    };
    if let Some((color, intensity, height)) = glow.filter(|_| quality != Quality::Low) {
        commands.spawn((
            PointLight { color: Color::LinearRgba(color), intensity, range: 8.0, ..default() },
            Transform::from_xyz(0.0, height, 0.3),
            ChildOf(root),
        ));
    }
    root
}

/// The shape of what an actor is winding up, and which ability it is.
fn ability_of(cue: &Cue, session: &Session, db: &ContentDb) -> Option<u16> {
    let slot = match cue.snap.pose {
        Pose::Winding(s) | Pose::Recovering(s) => s as usize,
        _ => return None,
    };
    match cue.snap.kind {
        EntityKind::Monster(k) => db.monsters[k as usize].attacks.get(slot).map(|a| a.ability.id),
        EntityKind::Hero { archetype, .. } if !cue.local => {
            db.archetypes[archetype as usize].abilities.get(slot).map(|a| a.id)
        }
        _ => session.client.predictor.params.abilities.get(slot).copied(),
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn animate<F: bevy::ecs::query::QueryFilter>(
    a: &mut Actor,
    root: &mut Transform,
    joints: &mut Query<&mut Transform, F>,
    cue: &Cue,
    ability: Option<u16>,
    db: &ContentDb,
    now: f32,
    dt: f32,
) {
    let snap = &cue.snap;
    let moved = cue.pos.distance(a.last);
    a.last = cue.pos;
    a.flash = (a.flash - dt).max(0.0);
    a.flinch = (a.flinch - dt * 6.0).max(0.0);
    root.translation = ground(cue.pos, 0.0);
    if snap.has(Status::Frozen) {
        return;
    }
    let speed = if moved > 2.0 { 0.0 } else { moved / dt.max(1e-4) };
    a.speed += (speed - a.speed) * (1.0 - (-14.0 * dt).exp());
    let size = root.scale.x;
    a.phase += a.speed * dt * 2.5 / size;
    let walk = (a.speed / 3.2).clamp(0.0, 1.0);
    let swing = a.phase.sin() * 0.8 * walk;
    let breath = (now * 1.9 + snap.id as f32).sin();
    let t = f32::from(snap.progress) / 255.0;

    // Resting pose with a walk cycle laid over it.
    let mut g = [Vec3::ZERO; JOINTS];
    let mut drop = -(a.phase.cos().abs() * 0.07 * walk) + breath * 0.008;
    g[TORSO] = Vec3::new(a.stoop + 0.13 * walk + breath * 0.02, a.phase.sin() * 0.12 * walk, 0.0);
    g[HEAD] = Vec3::new(
        -a.stoop * 0.8 - 0.08 * walk,
        (now * 0.6 + snap.id as f32).sin() * 0.12 * (1.0 - walk),
        0.0,
    );
    g[LEG_R].x = swing;
    g[LEG_L].x = -swing;
    let (right, left) = match a.style {
        Style::Melee => (-0.45, -0.35),
        Style::Bow => (-0.5, -0.95),
        Style::Caster => (-1.25, -0.4),
        Style::Beast => (-0.55, -0.55),
        Style::Bulk => (-0.2, -0.2),
    };
    let loose = if a.style == Style::Caster { 0.2 } else { 0.55 };
    g[ARM_R] = Vec3::new(right - a.stoop - swing * loose, 0.0, -0.12);
    g[ARM_L] = Vec3::new(left - a.stoop + swing * 0.55, 0.0, 0.12);
    let mut rate = 16.0;
    let mut pitch = 0.0;
    let mut rolling = false;

    let shape = ability.map(|id| db.ability(id).shape);
    match snap.pose {
        Pose::Winding(_) => {
            rate = 22.0;
            let e = smooth(t);
            match (a.style, shape) {
                (_, Some(Shape::Dash { .. })) => {
                    // Crouch and coil.
                    drop += 0.28 * e;
                    g[TORSO].x += 0.55 * e;
                    g[TORSO].y = -0.35 * e;
                    g[LEG_R].x = 0.7 * e;
                    g[LEG_L].x = -0.8 * e;
                    g[ARM_R].x += 1.0 * e;
                    g[ARM_L].x += 0.9 * e;
                }
                (Style::Caster, _) => {
                    g[ARM_R].x = -1.25 - 0.75 * e;
                    g[ARM_L].x = -0.4 - 1.5 * e;
                    g[TORSO].x -= 0.18 * e;
                    g[TORSO].y = -0.35 * e;
                }
                (Style::Bow, _) => {
                    g[TORSO].y = -0.55;
                    g[ARM_L] = Vec3::new(-1.52, 0.45, 0.1);
                    g[ARM_R] = Vec3::new(-1.35, 0.35 - 0.8 * e, 0.0);
                }
                (Style::Bulk, _) => {
                    g[TORSO].x = -0.45 * e;
                    g[HEAD].x = -0.5 * e;
                    g[ARM_R].z = -1.1 * e;
                    g[ARM_L].z = 1.1 * e;
                }
                (_, Some(Shape::Nova { .. } | Shape::Projectile { .. } | Shape::Zone { .. })) => {
                    g[ARM_R].x = -0.4 - 2.4 * e;
                    g[ARM_L].x = -0.4 - 2.4 * e;
                    g[TORSO].x = -0.3 * e;
                    drop -= 0.06 * e;
                }
                (Style::Beast, _) => {
                    g[ARM_R].x = -a.stoop - 0.6 - 2.0 * e;
                    g[ARM_L].x = -a.stoop - 0.6 - 0.6 * e;
                    g[TORSO].y = -0.6 * e;
                    g[TORSO].x -= 0.4 * e;
                }
                (_, Some(Shape::Arc { degrees, .. })) if degrees > 100.0 => {
                    g[TORSO].y = -1.15 * e;
                    g[ARM_R] = Vec3::new(-0.35, -0.5 * e, -0.75 * e);
                    g[LEG_R].x = 0.35 * e;
                    g[LEG_L].x = -0.35 * e;
                }
                _ => {
                    g[ARM_R].x = -0.45 - 2.3 * e;
                    g[TORSO].y = -0.6 * e;
                    g[TORSO].x -= 0.22 * e;
                    g[LEG_R].x = 0.3 * e;
                    g[LEG_L].x = -0.3 * e;
                }
            }
        }
        Pose::Recovering(_) => {
            rate = 34.0;
            // The follow-through, held briefly before easing back to rest.
            let e = 1.0 - smooth(((t - 0.55) / 0.45).clamp(0.0, 1.0));
            match (a.style, shape) {
                (Style::Caster, _) => {
                    g[ARM_R].x = -1.25 + 0.75 * e;
                    g[ARM_L].x = -0.4 - 1.1 * e;
                    g[TORSO].x += 0.22 * e;
                    g[TORSO].y = 0.3 * e;
                }
                (Style::Bow, _) => {
                    g[TORSO].y = -0.6 * e;
                    g[ARM_L] = Vec3::new(-0.95 - 0.45 * e, 0.45 * e, 0.1);
                    g[ARM_R] = Vec3::new(-0.5 - 0.9 * e, -0.9 * e, 0.0);
                }
                (Style::Bulk, _) => {
                    g[TORSO].x = 0.55 * e;
                    g[HEAD].x = -0.3 * e;
                }
                (_, Some(Shape::Arc { degrees, .. })) if degrees > 100.0 && a.style == Style::Melee => {
                    g[TORSO].y = 1.15 * e;
                    g[TORSO].x += 0.2 * e;
                    g[ARM_R] = Vec3::new(-0.45, 0.6 * e, -0.4 * e);
                }
                _ => {
                    g[ARM_R].x = -a.stoop - 0.45 + 0.1 * e;
                    if a.style == Style::Beast || matches!(shape, Some(Shape::Nova { .. })) {
                        g[ARM_L].x = -a.stoop - 0.3;
                    }
                    g[TORSO].y = 0.6 * e;
                    g[TORSO].x += 0.4 * e;
                    drop += 0.1 * e;
                }
            }
        }
        Pose::Charging => {
            rate = 26.0;
            g[TORSO].x = if a.style == Style::Beast { 1.35 } else { 0.65 };
            g[HEAD].x = -0.5;
            g[ARM_R].x = if a.style == Style::Beast { -2.9 } else { 0.7 };
            g[ARM_L] = Vec3::new(if a.style == Style::Beast { -2.9 } else { -1.3 }, 0.0, -0.3);
            g[LEG_R].x = 0.9;
            g[LEG_L].x = -0.9;
        }
        Pose::Raising => {
            g[ARM_R].x = -2.2;
            g[ARM_L].x = -2.6;
            g[TORSO].x = -0.25 + breath * 0.1;
        }
        Pose::Dodging => {
            rate = 30.0;
            rolling = true;
            g[TORSO].x = 1.0;
            g[HEAD].x = 0.6;
            g[LEG_R].x = -1.6;
            g[LEG_L].x = -1.5;
            g[ARM_R].x = -1.4;
            g[ARM_L].x = -1.4;
        }
        Pose::Asleep => {
            drop = if a.style == Style::Beast { 0.42 } else { 0.68 };
            g[LEG_R] = Vec3::new(-1.45, 0.0, -0.2);
            g[LEG_L] = Vec3::new(-1.45, 0.0, 0.2);
            g[TORSO] = Vec3::new(0.35 + a.stoop * 0.4 + breath * 0.03, 0.0, 0.12);
            g[HEAD].x = 0.65;
            g[ARM_R].x = -0.35;
            g[ARM_L].x = -0.35;
        }
        Pose::Downed => {
            pitch = -FRAC_PI_2;
            g = [Vec3::ZERO; JOINTS];
            g[ARM_L].z = 0.8;
            g[ARM_R].z = -0.6;
            g[LEG_L].z = 0.2;
        }
        Pose::Idle | Pose::Arming | Pose::Live => {}
    }
    g[TORSO].x -= a.flinch * 0.45;
    g[HEAD].x -= a.flinch * 0.35;
    if snap.has(Status::Stunned) {
        g[TORSO].z += (now * 4.0).sin() * 0.16;
        g[HEAD].x += 0.4;
    }

    let k = 1.0 - (-rate * dt).exp();
    a.drop += (drop - a.drop) * k;
    for (i, joint) in a.joints.iter().enumerate() {
        a.angles[i] = a.angles[i].lerp(g[i], k);
        if let Ok(mut t) = joints.get_mut(*joint) {
            let v = a.angles[i];
            t.rotation = Quat::from_euler(EulerRot::YXZ, v.y, v.x, v.z);
        }
    }

    let goal = yaw_of(cue.dir);
    let turn = (goal - a.yaw + PI).rem_euclid(TAU) - PI;
    a.yaw += turn * (1.0 - (-20.0 * dt).exp());
    a.roll = if rolling { a.roll + dt * TAU / 0.32 } else { 0.0 };
    let spin = pitch + a.roll.min(TAU);
    root.rotation = Quat::from_rotation_y(a.yaw) * Quat::from_rotation_x(spin);
    // Tumble about the waist instead of the feet.
    let waist = Vec3::Y * 0.7 * size;
    let sunk = if pitch != 0.0 { 0.48 } else { a.drop };
    root.translation += waist - root.rotation * waist - Vec3::Y * sunk * size;
}

/// Swaps materials for hit flashes and ice.
fn refinish(
    a: &mut Actor,
    snap: &EntitySnap,
    art: &Art,
    materials: &mut Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let finish = if a.flash > 0.0 {
        Finish::Flash
    } else if snap.has(Status::Frozen) {
        Finish::Ice
    } else {
        Finish::Natural
    };
    if finish == a.finish {
        return;
    }
    a.finish = finish;
    for (e, natural) in &a.skins {
        if let Ok(mut m) = materials.get_mut(*e) {
            m.0 = match finish {
                Finish::Natural => natural.clone(),
                Finish::Flash => art.flash.clone(),
                Finish::Ice => art.ice.clone(),
            };
        }
    }
}

/// Shadow, telegraph, health bar and status effects around an actor.
fn adorn(
    fx: &mut Fx,
    a: &Actor,
    cue: &Cue,
    ability: Option<u16>,
    db: &ContentDb,
    map: Option<&TileMap>,
    settings: &Settings,
    dt: f32,
) {
    let snap = &cue.snap;
    let r = snap.radius();
    let feet = ground(cue.pos, 0.035);
    let black = LinearRgba::new(0.0, 0.0, 0.0, 0.55);
    fx.ground.ring(feet, 0.0, r * 1.7, black, black.with_alpha(0.0));
    if snap.status != 0 {
        fx::status_particles(fx, snap.status, ground(cue.pos, 0.0), a.height, dt * 22.0);
    }
    match snap.kind {
        EntityKind::Hero { archetype, .. } => {
            let color = if cue.local {
                settings.vision.friendly()
            } else {
                let c = db.archetypes[archetype as usize].color;
                LinearRgba::rgb(c[0], c[1], c[2])
            };
            let soft = color.with_alpha(0.0);
            fx.ground.ring(ground(cue.pos, 0.045), r * 1.35, r * 1.6, soft, color.with_alpha(0.55));
            // A tick showing exactly where attacks will go.
            let side = cue.dir.perp() * 0.13;
            let tip = cue.pos + cue.dir * (r * 1.6 + 0.3);
            let base = cue.pos + cue.dir * (r * 1.6 + 0.05);
            let c = color.with_alpha(0.7);
            fx.ground.quad(
                [
                    ground(base - side, 0.045),
                    ground(base + side, 0.045),
                    ground(tip, 0.045),
                    ground(tip, 0.045),
                ],
                [c; 4],
            );
        }
        EntityKind::Monster(k) => {
            if matches!(snap.pose, Pose::Winding(_))
                && let Some(id) = ability
            {
                let t = f32::from(snap.progress) / 255.0;
                telegraph(fx, db.ability(id).shape, cue.pos, cue.dir, r, t, settings.vision.hostile(), map);
            }
            if snap.elite {
                let c = LinearRgba::rgb(1.0, 0.62, 0.15);
                fx.ground.ring(
                    ground(cue.pos, 0.045),
                    r * 1.4,
                    r * 1.75,
                    c.with_alpha(0.0),
                    c.with_alpha(0.8),
                );
                if fx.chance(dt * 14.0) {
                    let off = fx.random_in_disc(r * 1.3);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.3,
                        ..Particle::new(feet + off, LinearRgba::new(3.0, 1.6, 0.3, 0.7), 0.1, 1.1)
                    });
                }
            }
            let boss = matches!(db.monsters[k as usize].figure, Figure::King);
            if !boss && snap.health < 255 && snap.health > 0 {
                let width = if snap.elite { 0.75 } else { 0.48 };
                let fill = f32::from(snap.health) / 255.0;
                bar(fx, ground(cue.pos, a.height + 0.45), width, fill, settings.vision.health().to_linear());
            }
            if a.bony && snap.pose == Pose::Asleep {
                // Sleeping soldiers seep, so an ambush is never a surprise twice.
                if fx.chance(dt * 2.0) {
                    fx.glow(Particle {
                        velocity: Vec3::Y * 0.4,
                        ..Particle::new(ground(cue.pos, 0.5), LinearRgba::new(0.2, 0.8, 1.4, 0.4), 0.12, 1.4)
                    });
                }
            }
        }
        _ => {}
    }
}

fn bar(fx: &mut Fx, at: Vec3, half: f32, fill: f32, color: LinearRgba) {
    let (r, u) = (fx.right, fx.up * 0.055);
    let mut rect = |from: f32, to: f32, grow: f32, c: LinearRgba| {
        let (a, b) = (at + r * (from - grow), at + r * (to + grow));
        let u = u * (1.0 + grow * 9.0);
        fx.overlay.quad([a + u, b + u, b - u, a - u], [c; 4]);
    };
    rect(-half, half, 0.035, LinearRgba::new(0.0, 0.0, 0.0, 0.8));
    rect(-half, -half + half * 2.0 * fill, 0.0, color * 1.5);
}

/// Shows where a blow will land and how soon. Fills up as the time runs out.
fn telegraph(
    fx: &mut Fx,
    shape: Shape,
    pos: Vec2,
    dir: Vec2,
    radius: f32,
    t: f32,
    color: LinearRgba,
    map: Option<&TileMap>,
) {
    let c = |a: f32| color.with_alpha(a);
    let at = ground(pos, 0.05);
    let over = ground(pos, 0.055);
    match shape {
        Shape::Arc { range, degrees } => {
            let half = degrees.to_radians() * 0.5;
            fx.ground.sector(at, dir, half, 0.0, range, c(0.10), c(0.30));
            fx.ground.sector(over, dir, half, 0.0, range * t, c(0.18), c(0.55));
            fx.ground.sector(over, dir, half, range - 0.06, range, c(0.9), c(0.9));
        }
        Shape::Nova { radius } => {
            fx.ground.ring(at, 0.0, radius, c(0.08), c(0.30));
            fx.ground.ring(over, 0.0, radius * t, c(0.15), c(0.5));
            fx.ground.ring(over, radius - 0.07, radius, c(0.9), c(0.9));
        }
        Shape::Dash { distance, width } => {
            let end = ground(pos + dir * distance, 0.05);
            fx.ground.strip(at, end, width, c(0.15), c(0.28));
            fx.ground.strip(over, over + ground(dir * distance * t, 0.0), width, c(0.2), c(0.5));
        }
        Shape::Projectile { range, spread, .. } if spread < 300.0 => {
            let mut reach = range.min(9.0);
            // Stop at the first wall, as the shot will.
            if let Some(tile) = map.and_then(|m| m.raycast(pos, pos + dir * reach)) {
                reach = (tile.as_vec2() + 0.5).distance(pos) - 0.4;
            }
            fx.ground.strip(
                at + ground(dir * radius, 0.0),
                at + ground(dir * reach, 0.0),
                0.09 + 0.12 * t,
                c(0.55 * t),
                c(0.0),
            );
        }
        Shape::Projectile { .. } => {
            fx.ground.ring(over, radius * 1.4, radius * 1.4 + 1.2 * t, c(0.6), c(0.0));
        }
        Shape::Zone { .. } => {
            fx.ground.ring(over, radius * 1.1, radius * 1.1 + 0.5 * t, c(0.6), c(0.0));
        }
    }
}

fn draw_zone(
    fx: &mut Fx,
    stage: &mut Stage,
    db: &ContentDb,
    cue: &Cue,
    settings: &Settings,
    now: f32,
    dt: f32,
) {
    let EntityKind::Zone(id) = cue.snap.kind else { return };
    let def = db.ability(id);
    let r = cue.snap.radius();
    let hostile = stage.is_hostile(db, id);
    let side = if hostile { settings.vision.hostile() } else { settings.vision.friendly() };
    let at = ground(cue.pos, 0.05);
    let over = ground(cue.pos, 0.056);
    if cue.snap.pose == Pose::Arming {
        // Your own spells need less shouting about.
        let k = if hostile { 1.0 } else { 0.35 };
        let t = f32::from(cue.snap.progress) / 255.0;
        fx.ground.ring(at, 0.0, r, side.with_alpha(0.08 * k), side.with_alpha(0.30 * k));
        fx.ground.ring(over, 0.0, r * t, side.with_alpha(0.12 * k), side.with_alpha(0.5 * k));
        fx.ground.ring(over, r - 0.07, r, side.with_alpha(0.9), side.with_alpha(0.9));
        return;
    }
    let oily = def.damage.is_none() && def.inflicts.iter().any(|i| i.status == Status::Oiled);
    if oily {
        let c = LinearRgba::new(0.012, 0.009, 0.006, 0.93);
        fx.ground.ring(at, 0.0, r * 0.86, c, c);
        fx.ground.ring(at, r * 0.86, r, c, c.with_alpha(0.0));
        let sheen = LinearRgba::new(0.35, 0.2, 0.5, 0.10);
        fx.ground.ring(over, r * 0.3, r * 0.6 + (now * 1.3).sin() * 0.1, sheen, sheen.with_alpha(0.0));
        fx.ground.ring(over, r - 0.06, r, side.with_alpha(0.5), side.with_alpha(0.5));
        return;
    }
    let kind = def.damage.map_or(DamageKind::Venom, |d| d.kind);
    let c = palette::damage(kind);
    fx.ground.ring(at, 0.0, r, c.with_alpha(0.05), c.with_alpha(0.17));
    fx.ground.ring(over, r - 0.07, r, side.with_alpha(0.85), side.with_alpha(0.85));
    let busy = dt * r * r * 3.2;
    for _ in 0..4 {
        if !fx.chance(busy) {
            continue;
        }
        let off = fx.random_in_disc(r * 0.92);
        let p = ground(cue.pos, 0.15) + off;
        match kind {
            DamageKind::Venom => {
                fx.smoke(Particle::puff(p, 0.4, LinearRgba::new(0.14, 0.34, 0.05, 0.34), 0.6));
                fx.glow(Particle {
                    velocity: Vec3::Y * 0.9,
                    ..Particle::new(p, LinearRgba::new(0.4, 1.2, 0.15, 0.6), 0.09, 1.1)
                });
            }
            DamageKind::Fire => fx.glow(Particle { size: 0.38, ..Particle::flame(p) }),
            DamageKind::Cold => {
                fx.smoke(Particle::puff(p, 0.4, LinearRgba::new(0.20, 0.34, 0.5, 0.26), 0.6));
                fx.glow(Particle {
                    velocity: Vec3::Y * 1.4,
                    ..Particle::new(p, LinearRgba::new(0.5, 1.3, 2.4, 0.7), 0.1, 0.8)
                });
            }
            DamageKind::Storm => fx.glow(Particle { scatter: 2.0, ..Particle::new(p, c * 3.0, 0.1, 0.25) }),
            DamageKind::Physical => {}
        }
    }
}

fn place_thing(fx: &mut Fx, thing: &Thing, at: &mut Transform, cue: &Cue, db: &ContentDb, dt: f32) {
    let base = ground(cue.pos, 0.0);
    at.translation = base;
    let t = thing.age;
    let wave = (t * 2.2 + thing.seed).sin();
    match thing.look {
        Look::Projectile(id) => {
            at.translation.y = 0.85;
            at.rotation = Quat::from_rotation_y(yaw_of(cue.dir));
            let def = db.ability(id);
            let kind = def.damage.map_or(DamageKind::Physical, |d| d.kind);
            let c = palette::damage(kind);
            let p = at.translation;
            let tail = p - ground(cue.dir, 0.0) * 0.9;
            // A streak reads as speed even at low frame rates.
            let side = ground(cue.dir.perp(), 0.0) * cue.snap.radius() * 0.45;
            let hot = (c * 1.7).with_alpha(0.55);
            let cold = c.with_alpha(0.0);
            fx.light.quad([p - side, p + side, tail, tail], [hot, hot, cold, cold]);
            if kind == DamageKind::Fire {
                for _ in 0..2 {
                    if fx.chance(dt * 70.0) {
                        fx.glow(Particle { size: cue.snap.radius() * 0.8, life: 0.35, ..Particle::flame(p) });
                    }
                }
            } else if kind != DamageKind::Physical && fx.chance(dt * 60.0) {
                fx.glow(Particle { scatter: 0.6, ..Particle::new(p, (c * 2.0).with_alpha(0.7), 0.14, 0.4) });
            }
        }
        Look::Item(r) => {
            // Bounces out of the corpse, then hovers.
            let hop = (1.0 - t / 0.45).clamp(0.0, 1.0);
            at.translation.y = 0.3 + (hop * (1.0 - hop) * 4.0) * 0.9 + wave * 0.05;
            at.rotation = Quat::from_rotation_y(t * 1.4);
            let c = palette::rarity(r).to_linear();
            let tall = [0.9, 1.7, 3.2, 4.6, 6.5][r as usize];
            let half = fx.right * (0.05 + tall * 0.012);
            let top = base + Vec3::Y * tall;
            let glow = (c * 1.5).with_alpha(0.6);
            fx.light.quad(
                [base - half, base + half, top + half, top - half],
                [glow, glow, c.with_alpha(0.0), c.with_alpha(0.0)],
            );
            fx.light.ring(ground(cue.pos, 0.06), 0.0, 0.55, (c * 0.8).with_alpha(0.5), c.with_alpha(0.0));
            if r >= Rarity::Rare && fx.chance(dt * 12.0) {
                let off = fx.random_in_disc(0.35);
                fx.glow(Particle {
                    velocity: Vec3::Y * 1.6,
                    ..Particle::new(base + off, (c * 2.5).with_alpha(0.8), 0.08, 1.2)
                });
            }
        }
        Look::Embers | Look::HealthOrb => {
            at.translation.y = 0.35 + wave * 0.06;
            at.rotation = Quat::from_rotation_y(t * 2.0);
            let c = if thing.look == Look::Embers {
                LinearRgba::rgb(1.0, 0.5, 0.12)
            } else {
                LinearRgba::rgb(1.0, 0.08, 0.1)
            };
            fx.light.ring(ground(cue.pos, 0.06), 0.0, 0.5, c.with_alpha(0.45), c.with_alpha(0.0));
        }
        Look::Spikes => {
            // Out of the floor in the last moment of the warning.
            let p = f32::from(cue.snap.progress) / 255.0;
            at.translation.y = if cue.snap.pose == Pose::Live {
                0.0
            } else {
                -1.1 + ((p - 0.85) / 0.15).clamp(0.0, 1.0) * 1.1
            };
        }
        Look::Stairs => {
            for _ in 0..2 {
                if fx.chance(dt * 18.0) {
                    let off = fx.random_in_disc(0.8);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.1,
                        ..Particle::new(base + off, LinearRgba::new(0.5, 1.7, 2.8, 0.6), 0.09, 1.8)
                    });
                }
            }
        }
        Look::Altar => {
            if fx.chance(dt * 10.0) {
                let off = fx.random_in_disc(0.3);
                fx.smoke(Particle {
                    velocity: Vec3::Y * 0.7,
                    gravity: 0.0,
                    ..Particle::puff(
                        base + Vec3::Y * 0.95 + off,
                        0.15,
                        LinearRgba::new(0.35, 0.02, 0.02, 0.4),
                        0.2,
                    )
                });
            }
        }
        Look::Barrel(_) if cue.snap.status != 0 => {
            fx::status_particles(fx, cue.snap.status, base, 0.9, dt * 20.0);
        }
        _ => {}
    }
    if matches!(thing.look, Look::Barrel(_) | Look::Chest | Look::Altar | Look::Inscription) {
        let black = LinearRgba::new(0.0, 0.0, 0.0, 0.6);
        fx.ground.ring(ground(cue.pos, 0.03), 0.0, cue.snap.radius() * 1.7, black, black.with_alpha(0.0));
    }
}

/// Belongs to the scene behind the title.
#[derive(Component)]
struct Table;

#[derive(Component)]
struct Spotlight;

/// Which class a title-screen hero is, and where they stand.
#[derive(Component)]
struct Recruit(u16);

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
        size: 6,
    };
    Cue { snap, pos, dir: Vec2::new(-x * 0.1, 1.0).normalize(), local: false }
}

fn set_table(
    mut commands: Commands,
    art: Res<Art>,
    content: Res<Content>,
    mut stage: ResMut<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let db = &*content.0;
    for class in 0..db.archetypes.len() as u16 {
        let look = Look::Hero(class as u8);
        let Some(s) = sketch(look, db) else { continue };
        let parts =
            s.parts.map(|p| (p.at, skins(&mut meshes, [p.painted, p.metal, p.glow]))).into_iter().collect();
        stage.rigs.insert(look, Rig { parts, style: s.style, height: s.height, stoop: s.stoop });
        let e = spawn_actor(&mut commands, &stage.rigs[&look], &art, &recruit_cue(class, false), look, db);
        commands.entity(e).insert((Table, Recruit(class)));
    }
    let plane = |corners: [Vec3; 4], size: Vec2, per_metre: f32| {
        let mut s = Sculpt::default();
        let (u, v) = (size.x * per_metre, size.y * per_metre);
        s.quad(corners, [Vec2::new(0.0, v), Vec2::new(u, v), Vec2::new(u, 0.0), Vec2::ZERO], [1.0; 4]);
        let mut mesh = s.build();
        if let Err(e) = mesh.generate_tangents() {
            warn!("backdrop has no tangents: {e}");
        }
        mesh
    };
    let (w, back) = (11.0, -2.3);
    let floor =
        [Vec3::new(-w, 0.0, 6.0), Vec3::new(w, 0.0, 6.0), Vec3::new(w, 0.0, back), Vec3::new(-w, 0.0, back)];
    let wall = [
        Vec3::new(-w, 0.0, back),
        Vec3::new(w, 0.0, back),
        Vec3::new(w, 5.5, back),
        Vec3::new(-w, 5.5, back),
    ];
    commands.spawn((
        Table,
        Mesh3d(meshes.add(plane(floor, Vec2::new(w * 2.0, 8.3), 0.25))),
        MeshMaterial3d(art.floor.clone()),
    ));
    commands.spawn((
        Table,
        Mesh3d(meshes.add(plane(wall, Vec2::new(w * 2.0, 5.5), 0.36))),
        MeshMaterial3d(art.wall.clone()),
    ));
    for x in [-3.9, 3.9] {
        commands.spawn((
            Table,
            PointLight { color: Color::srgb(1.0, 0.5, 0.2), intensity: 130_000.0, range: 12.0, ..default() },
            Transform::from_xyz(x, 2.3, back + 0.8),
        ));
    }
    commands.spawn((
        Table,
        Spotlight,
        PointLight {
            color: Color::srgb(1.0, 0.86, 0.68),
            intensity: 420_000.0,
            range: 12.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(0.0, 3.4, 3.4),
    ));
}

fn pose_table(
    time: Res<Time>,
    content: Res<Content>,
    menu: Res<crate::menus::Menu>,
    mut fx: ResMut<Fx>,
    mut recruits: Query<(&Recruit, &mut Actor, &mut Transform), Without<Spotlight>>,
    mut joints: Query<&mut Transform, (Without<Actor>, Without<Spotlight>)>,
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
        animate(&mut actor, &mut root, &mut joints, &cue, None, &content, time.elapsed_secs(), dt);
        if menu.class == r.0 {
            for mut s in &mut spot {
                s.translation.x += (at.x * 0.8 - s.translation.x) * ease;
            }
        }
    }
    for x in [-3.9, 3.9] {
        if fx.chance(dt * 40.0) {
            fx.glow(Particle::flame(Vec3::new(x, 1.8, -1.9)));
        }
    }
}

fn clear_table(mut commands: Commands, table: Query<Entity, With<Table>>) {
    for e in &table {
        commands.entity(e).despawn();
    }
}
