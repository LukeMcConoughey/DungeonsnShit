//! Monster decisions and movement.
//!
//! Every monster runs the same small state machine ([`Mood`]). Personality
//! comes from its [`Brain`], which only answers "where do I want to stand?".
//! Attacks always wind up in full view first, and the aim locks before the
//! blow lands, so a player who reads the tell can always get out of the way.

use crate::{
    combat,
    components::*,
    events::{EventLog, SimEvent},
    sim::{Run, spawn_monster},
    spatial::SpatialGrid,
};
use bevy_ecs::prelude::*;
use das_rules::{
    TICK_DT,
    content::Brain,
    effects::{Shape, Trigger},
    stats::Stat,
};
use das_worldgen::map::tile_of;
use glam::Vec2;

/// Aim follows the target for this share of the windup, then locks.
const AIM_SHARE: f32 = 0.55;
/// Seconds between the pulses of an elite's power.
const PULSE: f32 = 3.5;
const RAISE_TIME: f32 = 1.1;
/// Hits from range before a melee monster starts to sprint.
const PATIENCE: u8 = 4;

/// Keeps one flow field per hero fresh.
pub fn update_trails(
    mut trails: ResMut<Trails>,
    dungeon: Res<Dungeon>,
    heroes: Query<(Entity, &Body, &Hero)>,
    mut walls: Local<usize>,
) {
    let changed = *walls != dungeon.broken.len();
    *walls = dungeon.broken.len();
    trails.0.retain(|(e, _)| heroes.get(*e).is_ok_and(|(_, _, h)| targetable(h)));
    for (e, body, hero) in &heroes {
        if !targetable(hero) {
            continue;
        }
        let i = trails.0.iter().position(|(t, _)| *t == e).unwrap_or_else(|| {
            trails.0.push((e, das_worldgen::FlowField::default()));
            trails.0.len() - 1
        });
        let field = &mut trails.0[i].1;
        let tile = tile_of(body.pos);
        if changed || field.goal() != Some(tile) {
            field.compute(&dungeon.floor.map, tile, 45);
        }
    }
}

fn targetable(h: &Hero) -> bool {
    h.connected && h.standing()
}

/// Wakes sleepers that see a hero, hear a fight, or whose pack is up.
pub fn wake_monsters(
    db: Res<Db>,
    run: Res<Run>,
    dungeon: Res<Dungeon>,
    mut noise: ResMut<Noise>,
    mut log: ResMut<EventLog>,
    heroes: Query<(&Body, &Hero)>,
    mut monsters: Query<(Entity, &Body, &mut Monster), Without<Hero>>,
    mut packs: Local<Vec<u16>>,
) {
    packs.clear();
    for (e, body, mut m) in &mut monsters {
        if m.mood != Mood::Asleep {
            continue;
        }
        // A quarter of the sleepers look around each tick.
        let my_turn = (e.index_u32() + run.tick).is_multiple_of(4);
        let sight = db.monsters[m.kind as usize].sight;
        let seen = my_turn
            && heroes.iter().any(|(b, h)| {
                targetable(h) && b.pos.distance(body.pos) < sight && dungeon.floor.map.sees(body.pos, b.pos)
            });
        let heard =
            noise.0.iter().any(|(p, r)| p.distance(body.pos) < *r && dungeon.floor.map.sees(*p, body.pos));
        if seen || heard {
            m.mood = Mood::Hunting;
            packs.push(m.pack);
            log.0.push(SimEvent::Woke { pos: body.pos, kind: m.kind });
        }
    }
    noise.0.clear();
    if !packs.is_empty() {
        for (_, _, mut m) in &mut monsters {
            if m.mood == Mood::Asleep && packs.contains(&m.pack) {
                m.mood = Mood::Hunting;
            }
        }
    }
}

struct Prey {
    entity: Entity,
    pos: Vec2,
    radius: f32,
}

pub fn think_and_move(
    mut commands: Commands,
    db: Res<Db>,
    dungeon: Res<Dungeon>,
    grid: Res<SpatialGrid>,
    trails: Res<Trails>,
    mut run: ResMut<Run>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<Ids>,
    mut casts: ResMut<CastQueue>,
    mut log: ResMut<EventLog>,
    mut gains: ResMut<Gains>,
    heroes: Query<(Entity, &Body, &Hero), Without<Monster>>,
    corpses: Query<(Entity, &Body, &Corpse), Without<Monster>>,
    zones: Query<(&Body, &Zone), Without<Monster>>,
    mut monsters: Query<
        (Entity, &mut Body, &mut Monster, &mut Life, &Afflictions, &Fights, Has<Charging>),
        Without<Hero>,
    >,
) {
    let map = &dungeon.floor.map;
    let prey: Vec<Prey> = heroes
        .iter()
        .filter(|(_, _, h)| targetable(h))
        .map(|(entity, b, _)| Prey { entity, pos: b.pos, radius: b.radius })
        .collect();
    // Ground that hurts or trips monsters. Clever ones walk around it.
    let danger: Vec<(Vec2, f32)> =
        zones.iter().filter(|(_, z)| z.by.team != Team::Monsters).map(|(b, z)| (b.pos, z.radius)).collect();
    let mut raised: Vec<Entity> = Vec::new();

    for (entity, mut body, mut m, mut life, ails, fights, charging) in &mut monsters {
        if !life.alive() {
            continue;
        }
        let def = &db.monsters[m.kind as usize];
        for c in &mut m.cooldowns {
            *c = (*c - TICK_DT).max(0.0);
        }
        m.sprint = (m.sprint - TICK_DT).max(0.0);
        m.steady = (m.steady - TICK_DT).max(0.0);
        m.poise = (m.poise - combat::poise_limit(&db, &m) * combat::COMPOSURE * TICK_DT).max(0.0);
        body.push *= (1.0 - 8.0 * TICK_DT).max(0.0);
        let shove = body.push * TICK_DT;
        if shove.length_squared() > 1e-7 {
            body.pos = map.slide(body.pos, shove, body.radius.min(0.48));
        }
        if m.mood == Mood::Asleep || charging {
            continue;
        }
        if ails.any(&db, |s| s.disables) {
            // Stuns interrupt. That is what they are for.
            if !matches!(m.mood, Mood::Fleeing { .. }) {
                m.mood = Mood::Hunting;
            }
            continue;
        }
        let Some(target) = choose_target(&prey, body.pos, m.target) else {
            m.mood = Mood::Hunting;
            m.target = None;
            continue;
        };
        m.target = Some(target.entity);
        let to = target.pos - body.pos;
        let gap = (to.length() - target.radius).max(0.0);
        let sees = map.sees(body.pos, target.pos);
        let boss = def.brain == Brain::Boss;
        let enraged = boss && life.fraction() < 0.5;
        let tempo = if enraged { 1.3 } else { 1.0 };

        if boss {
            boss_stages(
                &mut commands,
                &db,
                &mut run,
                &mut ids,
                &mut log,
                map,
                &mut rng.0,
                &mut m,
                &mut life,
                &body,
                target,
            );
        }

        m.pulse -= TICK_DT;
        if m.pulse <= 0.0 && sees {
            m.pulse = PULSE;
            fights.0.trigger(Trigger::Pulse, body.pos, target.pos, 0, &mut rng.0, &mut casts, &mut gains);
        }

        match m.mood {
            Mood::Winding { attack, left, total } => {
                let left = left - TICK_DT * tempo;
                if left > total * (1.0 - AIM_SHARE) {
                    m.aim = target.pos;
                    body.facing = turn(body.facing, to.normalize_or(body.facing), 9.0);
                }
                if left > 0.0 {
                    m.mood = Mood::Winding { attack, left, total };
                    continue;
                }
                let ability = db.ability(def.attacks[attack as usize].ability.id);
                let dir = body.facing;
                casts.0.push(Cast {
                    by: fights.0.clone(),
                    ability: def.attacks[attack as usize].ability.id,
                    pos: body.pos,
                    dir,
                    aim: m.aim,
                    depth: 0,
                });
                m.mood = Mood::Recovering { left: ability.recover };
                continue;
            }
            Mood::Recovering { left } => {
                m.mood = if left > 0.0 {
                    Mood::Recovering { left: left - TICK_DT * tempo }
                } else {
                    Mood::Hunting
                };
                continue;
            }
            Mood::Raising { left } => {
                if left > 0.0 {
                    m.mood = Mood::Raising { left: left - TICK_DT };
                    continue;
                }
                m.mood = Mood::Recovering { left: 0.6 };
                for (c, b, corpse) in
                    corpses.iter().filter(|(_, b, _)| b.pos.distance(body.pos) < 9.0).take(3)
                {
                    if raised.contains(&c) {
                        continue;
                    }
                    raised.push(c);
                    m.raised += 1;
                    commands.entity(c).try_despawn();
                    log.0.push(SimEvent::Raised { pos: b.pos });
                    spawn_monster(
                        &mut commands,
                        &db,
                        &run,
                        &mut ids,
                        corpse.kind,
                        b.pos,
                        false,
                        true,
                        m.pack,
                    );
                }
                continue;
            }
            Mood::Fleeing { left } => {
                m.mood = if left > 0.0 { Mood::Fleeing { left: left - TICK_DT } } else { Mood::Hunting };
            }
            Mood::Asleep | Mood::Hunting => {}
        }

        // Pick an attack: the first that is ready and in reach. Bosses mix.
        if sees && !matches!(m.mood, Mood::Fleeing { .. }) {
            let ready = |i: usize| {
                let a = &def.attacks[i];
                m.cooldowns[i] <= 0.0
                    && a.stage <= m.stage
                    && gap <= a.reach + body.radius
                    && gap >= a.min_reach
            };
            let choice = if boss {
                let open: Vec<usize> = (0..def.attacks.len()).filter(|i| ready(*i)).collect();
                rng.0.pick(&open).copied()
            } else {
                (0..def.attacks.len()).find(|i| ready(*i))
            };
            if let Some(i) = choice {
                let ability = db.ability(def.attacks[i].ability.id);
                let haste = fights.0.stats.factor(Stat::Haste);
                m.cooldowns[i] = ability.cooldown * rng.0.range_f32(0.9, 1.25) / tempo;
                let total = (ability.windup / haste).max(0.05);
                m.mood = Mood::Winding { attack: i as u8, left: total, total };
                m.aim = target.pos;
                continue;
            }
            if let Brain::Summoner { cap, .. } = def.brain
                && m.raised < cap
                && corpses.iter().any(|(_, b, _)| b.pos.distance(body.pos) < 9.0)
            {
                m.mood = Mood::Raising { left: RAISE_TIME };
                continue;
            }
        }

        if m.harried >= PATIENCE && matches!(def.brain, Brain::Bruiser | Brain::Swarmer) {
            m.harried = 0;
            m.sprint = 2.5;
        }

        let route = || {
            if sees && gap < 12.0 {
                return Some(to.normalize_or_zero());
            }
            trails.0.iter().find(|(e, _)| *e == target.entity).and_then(|(_, f)| f.direction(map, body.pos))
        };
        let side = m.flank.signum();
        let away = || {
            // Back off, but prefer open floor to a corner.
            let back = -to.normalize_or(Vec2::Y);
            [0.0f32, 0.7, -0.7, 1.4, -1.4]
                .iter()
                .map(|a| Vec2::from_angle(*a * side).rotate(back))
                .find(|d| !map.blocked(body.pos + *d * 1.4, body.radius))
        };
        let wish = if matches!(m.mood, Mood::Fleeing { .. }) {
            away()
        } else {
            match def.brain {
                Brain::Bruiser | Brain::Boss => (gap > 0.7).then(route).flatten(),
                Brain::Swarmer => {
                    if life.fraction() < 0.35 && rng.0.chance(0.012) {
                        m.mood = Mood::Fleeing { left: 1.6 };
                        away()
                    } else if gap > 0.6 {
                        // Curl in from one side so the pack surrounds you.
                        let bend = if sees && gap < 6.0 && gap > 1.4 { m.flank * 0.8 } else { 0.0 };
                        route().map(|d| Vec2::from_angle(bend).rotate(d))
                    } else {
                        None
                    }
                }
                Brain::Skirmisher { min, max } => {
                    if sees && gap < min {
                        away()
                    } else if !sees || gap > max {
                        route()
                    } else {
                        // Drift sideways to spoil the next shot.
                        Some(to.normalize_or_zero().perp() * m.flank.signum() * 0.45)
                    }
                }
                Brain::Summoner { keep, .. } => {
                    if sees && gap < keep {
                        away()
                    } else if !sees || gap > keep + 3.0 {
                        route()
                    } else {
                        None
                    }
                }
            }
        };

        let mut steer = wish.unwrap_or(Vec2::ZERO);
        if !matches!(def.brain, Brain::Bruiser | Brain::Boss) {
            for (p, r) in &danger {
                let off = body.pos + steer * 0.8 - *p;
                if off.length() < *r + 0.4 && body.pos.distance(*p) > *r {
                    // Skirt the edge, whichever way is closer to where it was going.
                    let side = off.normalize_or(Vec2::X).perp();
                    steer =
                        (side * side.dot(steer).signum() + off.normalize_or_zero() * 0.5).normalize_or_zero();
                }
            }
        }
        let mut crowd = Vec2::ZERO;
        for other in grid.within(body.pos, body.radius) {
            if other.entity == entity {
                continue;
            }
            let d = body.pos - other.pos;
            let overlap = body.radius + other.radius - d.length();
            crowd += d.normalize_or(Vec2::from_angle(entity.index_u32() as f32)) * overlap;
        }
        let quick = if m.sprint > 0.0 { 1.6 } else { 1.0 } * if enraged { 1.2 } else { 1.0 };
        let speed = def.speed * quick * ails.speed(&db) * fights.0.stats.factor(Stat::MoveSpeed);
        let delta = steer * speed * TICK_DT + crowd.clamp_length_max(0.6) * 0.16;
        if delta.length_squared() > 1e-8 {
            // Large monsters collide as a smaller circle so they fit corridors.
            body.pos = map.slide(body.pos, delta, body.radius.min(0.85));
        }
        let look = if sees || steer == Vec2::ZERO { to } else { steer };
        body.facing = turn(body.facing, look.normalize_or(body.facing), 7.0);
    }
}

/// The boss calls for guards at two thirds and one third health.
fn boss_stages(
    commands: &mut Commands,
    db: &Db,
    run: &mut Run,
    ids: &mut Ids,
    log: &mut EventLog,
    map: &das_worldgen::TileMap,
    rng: &mut das_rules::Pcg32,
    m: &mut Monster,
    life: &mut Life,
    body: &Body,
    target: &Prey,
) {
    let due = match life.fraction() {
        f if f < 0.33 => 2,
        f if f < 0.66 => 1,
        _ => 0,
    };
    if m.stage >= due {
        return;
    }
    m.stage += 1;
    log.0.push(SimEvent::BossStage { stage: m.stage });
    // Each phase opens with the attack it unlocks, so it is seen at least once.
    let attacks = &db.monsters[m.kind as usize].attacks;
    if let Some(i) = attacks.iter().position(|a| a.stage == m.stage) {
        let total = db.ability(attacks[i].ability.id).windup * 1.3;
        m.mood = Mood::Winding { attack: i as u8, left: total, total };
        m.aim = target.pos;
    }
    let Some(guard) = db.monster_id(if m.stage == 1 { "skeleton" } else { "ghoul" }) else { return };
    for _ in 0..(2 + 2 * m.stage) {
        let dir = Vec2::from_angle(rng.range_f32(0.0, std::f32::consts::TAU));
        let pos = body.pos + dir * rng.range_f32(3.0, 6.0);
        if map.blocked(pos, 0.5) || pos.distance(target.pos) < 2.5 {
            continue;
        }
        log.0.push(SimEvent::Raised { pos });
        spawn_monster(commands, db, run, ids, guard, pos, false, true, m.pack);
    }
}

fn choose_target(prey: &[Prey], from: Vec2, current: Option<Entity>) -> Option<&Prey> {
    // Stick with the current target unless another is clearly closer.
    prey.iter().min_by(|a, b| {
        let score = |p: &Prey| p.pos.distance(from) * if Some(p.entity) == current { 0.7 } else { 1.0 };
        score(a).total_cmp(&score(b))
    })
}

/// Rotates `from` towards `to` at `rate` radians per second.
fn turn(from: Vec2, to: Vec2, rate: f32) -> Vec2 {
    let angle = from.angle_to(to);
    let step = rate * TICK_DT;
    if angle.abs() <= step || !angle.is_finite() {
        to
    } else {
        Vec2::from_angle(step * angle.signum()).rotate(from).normalize_or(to)
    }
}

/// How far an attack reaches, for telegraphs and bots.
#[must_use]
pub fn threat_radius(shape: Shape) -> f32 {
    match shape {
        Shape::Arc { range, .. } => range,
        Shape::Nova { radius } | Shape::Zone { radius, .. } => radius,
        Shape::Dash { distance, .. } => distance,
        Shape::Projectile { range, .. } => range,
        Shape::Fissure { count, step, radius, .. } => f32::from(count) * step + radius,
    }
}

/// Bodies fade, so a necromancer has to be quick.
pub fn rot_corpses(mut commands: Commands, mut corpses: Query<(Entity, &mut Corpse)>) {
    for (e, mut c) in &mut corpses {
        c.left -= TICK_DT;
        if c.left <= 0.0 {
            commands.entity(e).try_despawn();
        }
    }
}

/// The per-tick order. Movement first, then consequences.
pub fn systems() -> bevy_ecs::schedule::ScheduleConfigs<bevy_ecs::system::ScheduleSystem> {
    (
        crate::heroes::apply_inputs,
        combat::rebuild_grid,
        update_trails,
        wake_monsters,
        think_and_move,
        combat::run_charges,
        combat::spring_traps,
        combat::release_echoes,
        combat::move_projectiles,
        combat::tick_zones,
        combat::resolve_combat,
        combat::tick_afflictions,
        combat::apply_gains,
        crate::heroes::reap,
        crate::heroes::collect,
        crate::heroes::tend_heroes,
        crate::heroes::refresh_profiles,
        rot_corpses,
    )
        .chain()
}
