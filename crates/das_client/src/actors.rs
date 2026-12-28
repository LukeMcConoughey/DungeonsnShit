//! Draws everything the server tells us about: heroes, monsters, projectiles,
//! loot and furniture.

use crate::{
    Screen,
    animate::{self, Motion, Moves, yaw_of},
    art::Art,
    fx::{self, Fx, Particle, ground},
    library::{Library, mesh},
    markers::{Cue, adorn, draw_zone},
    materials::{Condition, FigureMaterial},
    outfits::{self, Held, Outfit},
    palette, relics,
    session::{Content, GameEvent, Session},
    settings::{Quality, Settings},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{MeshTag, skinning::SkinnedMesh},
    prelude::*,
};
use das_rules::{
    ContentDb, Pcg32,
    content::SLOTS,
    effects::{DamageKind, Status},
    items::Rarity,
};
use das_sim::{EntityKind, Pose, SimEvent, events::HitGrade, snapshot::motor_pose};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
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
    /// Somebody in the Keeper's dungeon.
    Kept(das_keep::Kind, bool),
    /// Whoever rules the land above it.
    Lord(u8),
}

/// Everything shared by actors that look alike.
struct Rig {
    outfit: Outfit,
    moves: Moves,
    body: Handle<Mesh>,
    held: Vec<(Held, Handle<Mesh>)>,
    material: Handle<FigureMaterial>,
    /// Metres from floor to crown at scale 1.
    height: f32,
}

#[derive(Resource, Default)]
pub struct Stage {
    live: HashMap<u32, Entity>,
    rigs: HashMap<Look, Arc<Rig>>,
    /// Killed, but still in the slightly delayed view of the world.
    dead: HashMap<u32, f32>,
    hostile: Option<HashSet<u16>>,
}

#[derive(Component)]
pub struct Actor {
    rig: Arc<Rig>,
    joints: Vec<Entity>,
    /// Entities that carry the condition tag.
    skins: Vec<Entity>,
    blade: Option<(Entity, f32)>,
    motion: Motion,
    size: f32,
    flash: f32,
    condition: Condition,
    trail: VecDeque<(Vec3, Vec3)>,
    hot: LinearRgba,
}

/// Dead, falling, and soon to burn away.
#[derive(Component)]
pub struct Remains {
    age: f32,
    drift: Vec3,
    lasts: f32,
}

#[derive(Component)]
pub struct Thing {
    look: Look,
    age: f32,
    seed: f32,
    skins: Vec<Entity>,
    flash: f32,
}

/// A loose piece, tumbling.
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
        .add_systems(Update, (tumble, decay))
        .add_systems(PostUpdate, trails.after(TransformSystems::Propagate).before(fx::Submit))
        .add_systems(OnExit(Screen::Game), clear)
        .add_systems(OnExit(Screen::Keep), clear);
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
            .get_or_insert_with(|| (0..db.abilities.len() as u16).filter(|a| db.hostile(*a)).collect())
            .contains(&ability)
    }
}

/// Asset stores needed to build something new.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Workshop<'w> {
    pub library: ResMut<'w, Library>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    figures: ResMut<'w, Assets<FigureMaterial>>,
}

impl Workshop<'_> {
    fn rig(&mut self, outfit: Outfit) -> Rig {
        let moves = Moves::new(&mut self.library, &outfit.manner);
        let (body, height) = self.library.pack.figure(outfit.figure).map_or_else(
            || {
                error!("no figure called {}", outfit.figure);
                (Handle::default(), 2.0)
            },
            |f| (self.meshes.add(mesh(&f.shape.open())), f.height),
        );
        let held = outfit.held.iter().map(|h| (*h, self.library.prop(&mut self.meshes, h.prop))).collect();
        let material = self.figures.add(self.library.skin(outfit.rim, outfit.glow));
        Rig { outfit, moves, body, held, material, height }
    }
}

/// Reacts to blows and deaths.
fn notice(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    mut stage: ResMut<Stage>,
    mut shop: Workshop,
    mut actors: Query<&mut Actor>,
    mut things: Query<&mut Thing>,
    places: Query<&GlobalTransform>,
    gibs: Query<(), With<Gib>>,
    settings: Res<Settings>,
    time: Res<Time>,
) {
    for age in stage.dead.values_mut() {
        *age += time.delta_secs();
    }
    stage.dead.retain(|_, age| *age < 1.0);
    let mut room =
        if settings.quality == Quality::Low { 24 } else { 140usize }.saturating_sub(gibs.iter().count());
    for e in events.read() {
        match e {
            GameEvent::FloorReady => stage.dead.clear(),
            GameEvent::Sim(SimEvent::Hit { target, source, grade, .. }) => {
                let light = *grade == HitGrade::Tick;
                let heavy = *grade == HitGrade::Critical;
                if let Some(e) = stage.live.get(target) {
                    if let Ok(mut a) = actors.get_mut(*e) {
                        a.flash = if light { a.flash.max(0.25) } else { 1.0 };
                        if !light {
                            a.motion.struck(heavy);
                        }
                    } else if let Ok(mut t) = things.get_mut(*e) {
                        t.flash = 1.0;
                    }
                }
                // The one who swings feels it too.
                if heavy && let Some(mut a) = stage.live.get(source).and_then(|e| actors.get_mut(*e).ok()) {
                    a.motion.hold = a.motion.hold.max(0.07);
                }
            }
            GameEvent::Sim(SimEvent::Staggered { target, .. }) => {
                if let Some(mut a) = stage.live.get(target).and_then(|e| actors.get_mut(*e).ok()) {
                    a.flash = 1.0;
                    a.motion.struck(true);
                }
            }
            GameEvent::Sim(SimEvent::Executed { source, .. }) => {
                if let Some(mut a) = stage.live.get(source).and_then(|e| actors.get_mut(*e).ok()) {
                    a.motion.hold = a.motion.hold.max(0.13);
                }
            }
            GameEvent::Sim(SimEvent::Died { id, dir, by, .. }) => {
                stage.dead.insert(*id, 0.0);
                let Some(root) = stage.live.remove(id) else { continue };
                let Ok(mut actor) = actors.get_mut(root) else {
                    commands.entity(root).despawn();
                    continue;
                };
                let mut rng = Pcg32::new(u64::from(*id), 7);
                let shattered = actor.condition.chilled > 0.9;
                let blown = matches!(by, DamageKind::Fire) || shattered || rng.chance(0.3);
                actor.trail.clear();
                actor.flash = 0.6;
                let push = ground(*dir, 0.0);
                commands.entity(root).insert(Remains {
                    age: 0.0,
                    drift: push * if blown { 5.0 } else { 3.0 },
                    lasts: if blown && actor.rig.outfit.bony { 0.12 } else { 2.1 },
                });
                if !(blown && actor.rig.outfit.bony) {
                    continue;
                }
                // Blown to bits: real bones, thrown along the blow.
                let from = places.get(root).map_or(Vec3::ZERO, GlobalTransform::translation);
                for (i, name) in relics::BONES.iter().cycle().take(11).enumerate() {
                    if room == 0 {
                        break;
                    }
                    room -= 1;
                    let mut wild = |s: f32| rng.range_f32(-s, s);
                    let mesh = shop.library.prop(&mut shop.meshes, name);
                    let velocity = push * 4.5 + Vec3::new(wild(2.6), 4.2 + wild(1.8), wild(2.6));
                    let at = from + Vec3::new(wild(0.3), 0.4 + i as f32 * 0.12, wild(0.3));
                    commands.spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(shop.library.thing.clone()),
                        Condition { chilled: f32::from(u8::from(shattered)), ..default() }.tag(),
                        Transform::from_translation(at)
                            .with_rotation(Quat::from_rotation_y(wild(3.0)))
                            .with_scale(Vec3::splat(actor.size)),
                        Gib { velocity, spin: Vec3::new(wild(12.0), wild(12.0), wild(12.0)), age: 0.0 },
                    ));
                }
            }
            _ => {}
        }
    }
}

/// Plays out deaths, then dissolves what is left.
fn decay(
    mut commands: Commands,
    time: Res<Time>,
    library: Res<Library>,
    mut fx: ResMut<Fx>,
    mut dead: Query<(Entity, &mut Remains, &mut Actor, &mut Transform)>,
    mut joints: Query<&mut Transform, Without<Actor>>,
    mut tags: Query<&mut MeshTag>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut r, mut a, mut at) in &mut dead {
        r.age += dt;
        let a = &mut *a;
        at.translation += r.drift * dt;
        r.drift *= (-5.0 * dt).exp();
        let rig = a.rig.clone();
        animate::sample_death(&mut a.motion, &rig.moves, &library, r.age * 1.25, dt);
        animate::apply(&a.motion, &a.joints, &mut joints);
        a.flash = (a.flash - dt * 9.0).max(0.0);
        let gone = ((r.age - r.lasts) / 0.9).clamp(0.0, 1.0);
        a.condition.struck = a.flash;
        a.condition.dissolved = gone;
        // The fire goes out with them.
        a.condition.burning = (a.condition.burning - dt * 0.8).max(0.0);
        a.condition.chilled = (a.condition.chilled - dt * 0.8).max(0.0);
        let tag = a.condition.tag();
        for s in &a.skins {
            if let Ok(mut t) = tags.get_mut(*s) {
                t.set_if_neq(tag.clone());
            }
        }
        if gone > 0.0 && fx.chance(dt * 55.0) {
            let off = fx.random_in_disc(0.5);
            fx.glow(Particle {
                velocity: Vec3::Y * 1.4,
                scatter: 0.4,
                ..Particle::new(
                    at.translation + off + Vec3::Y * 0.25,
                    LinearRgba::new(5.0, 1.5, 0.25, 0.9),
                    0.06,
                    1.0,
                )
            });
        }
        if gone >= 1.0 {
            commands.entity(e).despawn();
        }
    }
}

fn tumble(
    mut commands: Commands,
    time: Res<Time>,
    mut gibs: Query<(Entity, &mut Gib, &mut Transform, &mut MeshTag)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut g, mut t, mut tag) in &mut gibs {
        g.age += dt;
        if g.age > 4.0 {
            commands.entity(e).despawn();
            continue;
        }
        if g.age > 3.0 {
            *tag = Condition { dissolved: g.age - 3.0, ..default() }.tag();
        }
        g.velocity.y -= 17.0 * dt;
        t.translation += g.velocity * dt;
        let spin = g.spin * dt;
        t.rotate(Quat::from_euler(EulerRot::XYZ, spin.x, spin.y, spin.z));
        if t.translation.y < 0.09 {
            t.translation.y = 0.09;
            g.velocity = Vec3::new(g.velocity.x * 0.62, -g.velocity.y * 0.36, g.velocity.z * 0.62);
            g.spin *= 0.6;
            if g.velocity.length_squared() < 0.5 {
                g.velocity = Vec3::ZERO;
                g.spin = Vec3::ZERO;
            }
        }
    }
}

/// Light drawn along the path of a moving blade.
fn trails(
    time: Res<Time>,
    mut fx: ResMut<Fx>,
    mut actors: Query<&mut Actor, Without<Remains>>,
    places: Query<&GlobalTransform>,
) {
    if time.delta_secs() == 0.0 {
        return;
    }
    fx.light.brush(fx::Style::Slash, 3.0);
    for mut a in &mut actors {
        let Some((blade, tip)) = a.blade else { continue };
        if a.motion.edge > 0.05
            && let Ok(at) = places.get(blade)
        {
            let point = |y: f32| at.transform_point(Vec3::Y * y);
            a.trail.push_front((point(tip * 0.35), point(tip)));
        } else {
            a.trail.pop_back();
            a.trail.pop_back();
        }
        a.trail.truncate(14);
        let n = a.trail.len() as f32;
        for i in 1..a.trail.len() {
            let ((a0, a1), (b0, b1)) = (a.trail[i - 1], a.trail[i]);
            let u = |i: usize| 1.0 - i as f32 / n;
            fx.light.ribbon([a0, a1, b1, b0], [u(i - 1), u(i)], a.hot.with_alpha(0.45));
        }
    }
    fx.light.brush(fx::Style::Flat, 0.0);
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

fn outfit(look: Look, db: &ContentDb) -> Option<Outfit> {
    match look {
        Look::Hero(c) => Some(outfits::hero(c)),
        Look::Monster(k) => db.monsters.get(k as usize).map(|m| outfits::monster(m.figure)),
        _ => None,
    }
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
    mut shop: Workshop,
    mut actors: Query<(&mut Actor, &mut Transform)>,
    mut joints: Query<&mut Transform, Without<Actor>>,
    mut things: Query<&mut Thing>,
    mut tags: Query<&mut MeshTag>,
) {
    let db = &*content.0;
    let me = session.me();
    let dt = time.delta_secs().min(0.05);
    let mut cues = Vec::new();
    session
        .client
        .interpolated(|e, pos, dir| cues.push(Cue { snap: *e, pos, dir, local: false, keen: false }));
    if let Some(me) = me
        && session.client.predictor.ready()
    {
        // The local hero is drawn from prediction, not from the past.
        let p = &session.client.predictor;
        let (pose, progress) = motor_pose(&p.motor, me.downed.is_none() && me.health > 0, db);
        for c in cues.iter_mut().filter(|c| c.snap.id == me.id) {
            c.pos = p.display_pos();
            c.dir = p.motor.facing;
            c.snap.pose = pose;
            c.snap.progress = progress;
            c.local = true;
            c.keen = me.riposte > 0.0;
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
            let hostile = stage.is_hostile(db, ability);
            draw_zone(&mut fx, hostile, db, cue, &settings, dt);
            if db.ability(ability).id != "spike_trap" {
                continue;
            }
        }
        let look = look_of(snap.kind).unwrap_or(Look::Spikes);
        if let Some(entity) = stage.live.get(&snap.id).copied() {
            if let Ok((mut actor, mut root)) = actors.get_mut(entity) {
                let a = &mut *actor;
                let ability = ability_of(cue, &session, db);
                let rig = a.rig.clone();
                let slow = !matches!(look, Look::Hero(_));
                *root = animate::animate(&mut a.motion, &rig.moves, &shop.library, cue, slow, a.size, dt);
                animate::apply(&a.motion, &a.joints, &mut joints);
                if let Some(d) = ability.and_then(|id| db.ability(id).damage) {
                    let c = palette::damage(d.kind);
                    a.hot = if slow { LinearRgba::rgb(1.1, 0.30, 0.13) } else { c * 1.3 };
                }
                refinish(a, cue, dt, &mut tags);
                adorn(
                    &mut fx,
                    rig.height * a.size,
                    rig.outfit.bony,
                    cue,
                    ability,
                    db,
                    session.floor().map(|f| &f.map),
                    &settings,
                    dt,
                );
            } else if let (Ok(mut thing), Ok(mut at)) = (things.get_mut(entity), joints.get_mut(entity)) {
                thing.age += dt;
                place_thing(&mut fx, &thing, &mut at, cue, db, dt);
                if thing.flash > 0.0 {
                    thing.flash = (thing.flash - dt * 8.0).max(0.0);
                    let tag = Condition { struck: thing.flash, ..default() }.tag();
                    for s in &thing.skins {
                        if let Ok(mut t) = tags.get_mut(*s) {
                            t.set_if_neq(tag.clone());
                        }
                    }
                }
            }
            continue;
        }
        let entity = match stage.rigs.get(&look).cloned() {
            Some(rig) => spawn_actor(&mut commands, rig, &shop.library, cue, look, db),
            None => match outfit(look, db) {
                Some(outfit) => {
                    let rig = Arc::new(shop.rig(outfit));
                    stage.rigs.insert(look, rig.clone());
                    spawn_actor(&mut commands, rig, &shop.library, cue, look, db)
                }
                None => spawn_thing(&mut commands, &mut shop, &art, cue, look, db, settings.quality),
            },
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

fn spawn_actor(
    commands: &mut Commands,
    rig: Arc<Rig>,
    library: &Library,
    cue: &Cue,
    look: Look,
    db: &ContentDb,
) -> Entity {
    let grown = match look {
        Look::Monster(k) => {
            let m = &db.monsters[k as usize];
            // Elites are bigger to the server, so they are bigger here too.
            m.scale * (cue.snap.radius() / m.radius).clamp(1.0, 1.6)
        }
        _ => 1.0,
    };
    let size = rig.outfit.scale * grown;
    let yaw = yaw_of(cue.dir);
    let root = commands
        .spawn((
            Transform::from_translation(ground(cue.pos, 0.0))
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(size)),
            Visibility::default(),
        ))
        .id();
    let rest = &library.rest;
    let mut joints: Vec<Entity> = Vec::with_capacity(library.pack.joints.len());
    for (i, joint) in library.pack.joints.iter().enumerate() {
        let parent = joint.parent.map_or(root, |p| joints[usize::from(p)]);
        joints.push(
            commands
                .spawn((
                    Transform::from_translation(rest.slides[i]).with_rotation(rest.turns[i]),
                    Visibility::default(),
                    ChildOf(parent),
                ))
                .id(),
        );
    }
    let mut skins = vec![
        commands
            .spawn((
                Mesh3d(rig.body.clone()),
                MeshMaterial3d(rig.material.clone()),
                MeshTag::default(),
                SkinnedMesh { inverse_bindposes: library.binds.clone(), joints: joints.clone() },
                // The mesh's own bounds say nothing about where its bones are.
                NoFrustumCulling,
                ChildOf(root),
            ))
            .id(),
    ];
    let mut blade = None;
    for (held, mesh) in &rig.held {
        let hand = joints[if held.right { library.hand_r } else { library.hand_l }];
        let e = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(rig.material.clone()),
                MeshTag::default(),
                Transform::from_translation(held.at).with_scale(Vec3::splat(held.scale)),
                ChildOf(hand),
            ))
            .id();
        if held.tip > 0.6 {
            blade = Some((e, held.tip));
        }
        skins.push(e);
    }
    commands.entity(root).insert(Actor {
        joints,
        skins,
        blade,
        motion: Motion::new(rest, cue.pos, yaw, cue.snap.id),
        size,
        flash: 0.0,
        condition: Condition::default(),
        trail: VecDeque::new(),
        hot: LinearRgba::rgb(1.0, 0.95, 0.88),
        rig,
    });
    root
}

fn spawn_thing(
    commands: &mut Commands,
    shop: &mut Workshop,
    art: &Art,
    cue: &Cue,
    look: Look,
    db: &ContentDb,
    quality: Quality,
) -> Entity {
    let seed = cue.snap.id;
    let yaw = match look {
        // Furniture faces the camera; only things that fly have a heading.
        Look::Projectile(_) => yaw_of(cue.dir),
        Look::Corpse(_) | Look::Barrel(_) => seed as f32 * 1.7,
        _ => 0.0,
    };
    let root = commands
        .spawn((
            Transform::from_translation(ground(cue.pos, 0.0)).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .id();
    let mut skins = Vec::new();
    for piece in relics::pieces(look, db) {
        let mesh = shop.library.prop(&mut shop.meshes, piece.prop);
        skins.push(
            commands
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(shop.library.thing.clone()),
                    MeshTag::default(),
                    piece.at,
                    ChildOf(root),
                ))
                .id(),
        );
    }
    let made = relics::made(look, db);
    if !made.is_empty() {
        commands.spawn((
            Mesh3d(shop.meshes.add(made.build())),
            MeshMaterial3d(art.glow.clone()),
            NotShadowCaster,
            ChildOf(root),
        ));
    }
    let glow = match look {
        Look::Projectile(a) => db
            .ability(a)
            .damage
            .filter(|d| d.kind != DamageKind::Physical)
            .map(|d| (palette::damage(d.kind), 90_000.0, 0.9)),
        Look::Altar => Some((LinearRgba::rgb(1.0, 0.22, 0.1), 130_000.0, 1.5)),
        Look::Stairs => Some((LinearRgba::rgb(0.40, 0.72, 0.66), 300_000.0, 1.6)),
        Look::Chest => Some((LinearRgba::rgb(1.0, 0.66, 0.2), 60_000.0, 1.1)),
        Look::Item(r) if r >= Rarity::Rare => Some((palette::rarity(r).to_linear(), 60_000.0, 0.8)),
        _ => None,
    };
    if let Some((color, intensity, height)) = glow.filter(|_| quality != Quality::Low) {
        commands.spawn((
            PointLight { color: Color::LinearRgba(color), intensity, range: 8.0, ..default() },
            Transform::from_xyz(0.0, height, 0.3),
            ChildOf(root),
        ));
    }
    commands.entity(root).insert(Thing { look, age: 0.0, seed: seed as f32 * 0.7, skins, flash: 0.0 });
    root
}

/// The ability an actor is winding up or recovering from.
fn ability_of(cue: &Cue, session: &Session, db: &ContentDb) -> Option<u16> {
    let slot = match cue.snap.pose {
        Pose::Winding(s) | Pose::Recovering(s) => s as usize,
        _ => return None,
    };
    match cue.snap.kind {
        EntityKind::Monster(k) => db.monsters[k as usize].attacks.get(slot).map(|a| a.ability.id),
        EntityKind::Hero { archetype, .. } => {
            let first = if cue.local {
                session.client.predictor.params.abilities[slot % SLOTS]
            } else {
                // What boons an ally has is not sent. The plain ability looks close enough.
                db.archetypes[archetype as usize].abilities[slot % SLOTS].id
            };
            Some(db.combo(first, (slot / SLOTS) as u8))
        }
        _ => None,
    }
}

/// Eases an actor's surface towards its condition.
fn refinish(a: &mut Actor, cue: &Cue, dt: f32, tags: &mut Query<&mut MeshTag>) {
    let snap = &cue.snap;
    a.flash = (a.flash - dt * 10.0).max(0.0);
    let cold = if snap.has(Status::Frozen) {
        1.0
    } else if snap.has(Status::Chilled) {
        0.45
    } else {
        0.0
    };
    let c = &mut a.condition;
    let ease = 1.0 - (-9.0 * dt).exp();
    c.struck = a.flash;
    c.chilled += (cold - c.chilled) * ease;
    c.burning += (f32::from(u8::from(snap.has(Status::Burning))) - c.burning) * ease;
    let tag = c.tag();
    for s in &a.skins {
        if let Ok(mut t) = tags.get_mut(*s) {
            t.set_if_neq(tag.clone());
        }
    }
}

pub fn place_thing(fx: &mut Fx, thing: &Thing, at: &mut Transform, cue: &Cue, db: &ContentDb, dt: f32) {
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
            if kind != DamageKind::Physical {
                let r = cue.snap.radius();
                let c = (c * 1.7).with_alpha(0.9);
                fx.comet(p, ground(cue.dir, 0.0), r * 1.35, c, thing.seed * 10.0);
            }
            let tail = p - ground(cue.dir, 0.0) * 0.9;
            // A streak reads as speed even at low frame rates.
            let side = ground(cue.dir.perp(), 0.0) * cue.snap.radius() * 0.45;
            let hot = (c * if kind == DamageKind::Physical { 0.30 } else { 1.2 }).with_alpha(0.5);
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
            // Bounces out of the corpse, then lies where it fell.
            let hop = (1.0 - t / 0.45).clamp(0.0, 1.0);
            at.translation.y = 0.02 + (hop * (1.0 - hop) * 4.0) * 0.9;
            at.rotation = Quat::from_rotation_y(thing.seed * 5.0 + hop * 4.0);
            let c = palette::rarity(r).to_linear();
            let tall = [0.9, 1.7, 3.2, 4.6, 6.5][r as usize];
            let half = fx.right * (0.05 + tall * 0.012);
            let top = base + Vec3::Y * tall;
            let glow = (c * 0.7).with_alpha(0.5);
            fx.light.quad(
                [base - half, base + half, top + half, top - half],
                [glow, glow, c.with_alpha(0.0), c.with_alpha(0.0)],
            );
            if r > Rarity::Common {
                let pool = (c * 0.14).with_alpha(0.5);
                fx.light.ring(ground(cue.pos, 0.06), 0.0, 0.55, pool, c.with_alpha(0.0));
            }
            if r >= Rarity::Rare && fx.chance(dt * 12.0) {
                let off = fx.random_in_disc(0.35);
                fx.glow(Particle {
                    velocity: Vec3::Y * 1.6,
                    ..Particle::new(base + off, (c * 2.5).with_alpha(0.8), 0.08, 1.2)
                });
            }
        }
        Look::Embers | Look::HealthOrb => {
            let heart = thing.look == Look::HealthOrb;
            at.rotation = Quat::from_rotation_y(thing.seed * 3.0 + if heart { t * 0.7 } else { 0.0 });
            let c = if heart {
                // It beats: twice, then a rest.
                let beat = (t * 1.25).fract();
                let kick =
                    (-((beat - 0.10) * 16.0).powi(2)).exp() + 0.6 * (-((beat - 0.30) * 16.0).powi(2)).exp();
                at.translation.y = 0.42 + wave * 0.04;
                at.scale = Vec3::splat(1.25 + kick * 0.22);
                LinearRgba::rgb(0.40, 0.012, 0.012) * (0.6 + kick)
            } else {
                if fx.chance(dt * 5.0) {
                    let off = fx.random_in_disc(0.12);
                    let hot = LinearRgba::new(2.6, 0.6, 0.08, 0.9);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 0.9,
                        ..Particle::new(base + off, hot, 0.03, 0.9)
                    });
                }
                LinearRgba::rgb(0.40, 0.10, 0.02)
            };
            fx.light.ring(ground(cue.pos, 0.06), 0.0, 0.5, c.with_alpha(0.25), c.with_alpha(0.0));
        }
        Look::Spikes => {
            // Out of the floor in the last moment of the warning.
            let p = f32::from(cue.snap.progress) / 255.0;
            at.translation.y = if cue.snap.pose == Pose::Live {
                0.0
            } else {
                -0.8 + ((p - 0.85) / 0.15).clamp(0.0, 1.0) * 0.8
            };
        }
        Look::Stairs => {
            for _ in 0..2 {
                if fx.chance(dt * 18.0) {
                    let off = fx.random_in_disc(0.8);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.1,
                        ..Particle::new(base + off, LinearRgba::new(0.5, 1.0, 0.95, 0.5), 0.05, 1.8)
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

/// Puts a hero on the title screen.
pub fn spawn_recruit(
    commands: &mut Commands,
    stage: &mut Stage,
    shop: &mut Workshop,
    db: &ContentDb,
    class: u8,
    cue: &Cue,
) -> Entity {
    let look = Look::Hero(class);
    let rig = stage.rigs.entry(look).or_insert_with(|| Arc::new(shop.rig(outfits::hero(class)))).clone();
    spawn_actor(commands, rig, &shop.library, cue, look, db)
}

/// Puts somebody in the Keeper's dungeon.
pub fn spawn_kept(
    commands: &mut Commands,
    stage: &mut Stage,
    shop: &mut Workshop,
    db: &ContentDb,
    kind: das_keep::Kind,
    foe: bool,
    land: usize,
    cue: &Cue,
) -> Entity {
    let lord = kind == das_keep::Kind::Lord;
    // Eight and up are those who changed sides.
    let look = if lord { Look::Lord(land as u8 + if foe { 0 } else { 8 }) } else { Look::Kept(kind, foe) };
    let rig = stage
        .rigs
        .entry(look)
        .or_insert_with(|| {
            let mut o = if lord { outfits::lord(land) } else { outfits::kept(kind) };
            if lord && !foe {
                o.scale *= 0.84;
            }
            // Daylight still clings to those who came down from it, and the
            // heart's to those who live by it. It is how one tells them apart.
            o.rim = if foe {
                LinearRgba::new(0.30, 0.56, 1.0, 1.15)
            } else if kind == das_keep::Kind::Imp {
                LinearRgba::new(1.0, 0.42, 0.18, 0.55)
            } else {
                LinearRgba::new(1.35, 0.42, 0.14, 1.1)
            };
            Arc::new(shop.rig(o))
        })
        .clone();
    spawn_actor(commands, rig, &shop.library, cue, look, db)
}

impl Actor {
    /// A blow lands on it.
    pub fn strike(&mut self, heavy: bool) {
        self.flash = self.flash.max(if heavy { 0.8 } else { 0.28 });
        self.motion.struck(heavy);
    }

    pub fn height(&self) -> f32 {
        self.rig.height * self.size
    }

    /// Shows what has happened to it.
    pub fn finish(&mut self, cue: &Cue, dt: f32, tags: &mut Query<&mut MeshTag>) {
        refinish(self, cue, dt, tags);
    }
}

impl Remains {
    /// Falls, and lies there for as long as it is told to.
    pub fn new(drift: Vec3, lasts: f32) -> Self {
        Self { age: 0.0, drift, lasts }
    }

    /// Burns away now.
    pub fn end(&mut self) {
        self.lasts = self.lasts.min(self.age);
    }
}

/// Animates a hero who is not in a game.
pub fn pose_recruit<F: bevy::ecs::query::QueryFilter>(
    a: &mut Actor,
    root: &mut Transform,
    library: &Library,
    joints: &mut Query<&mut Transform, F>,
    cue: &Cue,
    dt: f32,
) {
    let rig = a.rig.clone();
    *root = animate::animate(&mut a.motion, &rig.moves, library, cue, true, a.size, dt);
    animate::apply(&a.motion, &a.joints, joints);
}
