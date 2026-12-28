//! Casting, hits, statuses, reactions, projectiles and zones.
//!
//! Attacks travel through two queues. A [`Cast`] turns into geometry, geometry
//! turns into [`Hit`]s, and a hit can enqueue further casts (procs, reactions,
//! exploding barrels). Depth is tracked so chains always end.

use crate::{
    components::*,
    events::{EventLog, HitGrade, SimEvent},
    motor::{DREAD_MAX, FOCUS_MAX},
    sim::Run,
    snapshot::EntityKind,
    spatial::SpatialGrid,
};
use bevy_ecs::prelude::*;
use das_rules::{
    ContentDb, Pcg32, TICK_DT,
    dice::Edge,
    effects::{AbilityDef, DamageKind, Effect, Outcome, ProcAction, Shape, Status, Trigger},
    resolve::{self, Attack},
    stats::Stat,
};
use das_worldgen::{Tile, map::tile_of};
use glam::Vec2;
use std::sync::Arc;

/// Rounds of cast, hit, react within one tick. Anything left waits a tick.
const ROUNDS: usize = 4;
/// Procs and reactions deeper than this do not trigger more.
const MAX_DEPTH: u8 = 4;
const BASE_CRIT_POWER: f32 = 1.0;
/// What a finisher does to someone who cannot defend themselves.
const EXECUTION: f32 = 2.2;
/// Dread is the dungeon starting to be afraid of you.
const DREAD_EXECUTE: i32 = 7;
const DREAD_PERFECT: i32 = 7;
const RIPOSTE_TIME: f32 = 3.0;
const RIPOSTE_POWER: f32 = 1.25;
/// Poise regained per second, as a share of the limit.
pub const COMPOSURE: f32 = 0.09;

/// Punishment a monster takes before it staggers.
#[must_use]
pub fn poise_limit(db: &ContentDb, m: &Monster) -> f32 {
    db.monsters[m.kind as usize].poise * if m.elite { 1.6 } else { 1.0 }
}

/// Lets abilities that echo strike again.
pub fn release_echoes(mut echoes: ResMut<Echoes>, mut casts: ResMut<CastQueue>) {
    echoes.0.retain_mut(|(left, cast)| {
        *left -= TICK_DT;
        if *left <= 0.0 {
            casts.0.push(cast.clone());
        }
        *left > 0.0
    });
}

impl Fighter {
    #[must_use]
    pub fn neutral(might: f32) -> Self {
        Self {
            entity: None,
            net_id: 0,
            player: None,
            team: Team::Neutral,
            stats: das_rules::stats::Stats::default(),
            might,
            effects: Vec::new(),
        }
    }

    #[must_use]
    pub fn area(&self) -> f32 {
        let bonus: i32 = self.effects.iter().map(|e| if let Effect::Area(p) = e { *p } else { 0 }).sum();
        1.0 + bonus as f32 / 100.0
    }

    fn extra_projectiles(&self) -> u8 {
        self.effects.iter().map(|e| if let Effect::ExtraProjectiles(n) = e { *n } else { 0 }).sum()
    }

    /// Chance that an ability repeats itself.
    #[must_use]
    pub fn echo(&self) -> f32 {
        self.effects.iter().map(|e| if let Effect::Echo(p) = e { *p } else { 0.0 }).sum()
    }

    fn force(&self) -> f32 {
        let bonus: i32 = self.effects.iter().map(|e| if let Effect::Force(p) = e { *p } else { 0 }).sum();
        1.0 + bonus as f32 / 100.0
    }

    fn pierce(&self) -> u8 {
        self.effects.iter().map(|e| if let Effect::Pierce(n) = e { *n } else { 0 }).sum()
    }

    fn convert(&self, kind: DamageKind) -> DamageKind {
        if kind != DamageKind::Physical {
            return kind;
        }
        self.effects
            .iter()
            .find_map(|e| if let Effect::Convert(k) = e { Some(*k) } else { None })
            .unwrap_or(kind)
    }

    fn multiplier(&self, kind: DamageKind, target: &Afflictions) -> f32 {
        let versus: i32 = self
            .effects
            .iter()
            .map(|e| match e {
                Effect::Versus(s, p) if target.has(*s) => *p,
                _ => 0,
            })
            .sum();
        // Increases add together, so stacking one kind has diminishing worth
        // and mixing sources stays attractive.
        let increased = self.stats[Stat::Power] + self.stats[kind.power_stat()] + versus;
        self.might * (1.0 + increased as f32 / 100.0).max(0.1)
    }

    /// Queues every proc that answers `trigger`.
    pub fn trigger(
        self: &Arc<Self>,
        trigger: Trigger,
        own_pos: Vec2,
        target_pos: Vec2,
        depth: u8,
        rng: &mut Pcg32,
        casts: &mut CastQueue,
        gains: &mut Gains,
    ) {
        for e in &self.effects {
            let Effect::Proc { on, chance, action } = e else { continue };
            if *on != trigger || !rng.chance(*chance) {
                continue;
            }
            let mut cast = |ability: u16, pos: Vec2| {
                casts.0.push(Cast {
                    by: self.clone(),
                    ability,
                    pos,
                    dir: Vec2::X,
                    aim: pos,
                    depth: depth + 1,
                });
            };
            match action {
                ProcAction::CastOnSelf(a) => cast(a.id, own_pos),
                ProcAction::CastOnTarget(a) => cast(a.id, target_pos),
                ProcAction::Heal(n) => gains.owe(self.entity, *n, 0, 0),
                ProcAction::Focus(n) => gains.owe(self.entity, 0, *n, 0),
                ProcAction::Dread(n) => gains.owe(self.entity, 0, 0, *n),
            }
        }
    }
}

type Bodies<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static NetId,
        &'static mut Body,
        &'static mut Life,
        &'static mut Afflictions,
        &'static Fights,
        Option<&'static mut Hero>,
        Option<&'static mut Monster>,
    ),
>;

/// Turns queued casts and hits into effects until things settle.
pub fn resolve_combat(
    mut commands: Commands,
    db: Res<Db>,
    grid: Res<SpatialGrid>,
    mut run: ResMut<Run>,
    mut dungeon: ResMut<Dungeon>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<Ids>,
    mut casts: ResMut<CastQueue>,
    mut hits: ResMut<HitQueue>,
    mut gains: ResMut<Gains>,
    mut noise: ResMut<Noise>,
    mut log: ResMut<EventLog>,
    mut bodies: Bodies,
    zones: Query<(Entity, &Body, &Zone), Without<Life>>,
) {
    let mut ignited: Vec<Entity> = Vec::new();
    for _ in 0..ROUNDS {
        if casts.0.is_empty() && hits.0.is_empty() {
            break;
        }
        for cast in std::mem::take(&mut casts.0) {
            let ability = db.ability(cast.ability);
            perform(&mut commands, &cast, ability, &grid, &mut ids, &mut hits, &mut log, &mut dungeon);
            noise.0.push((cast.pos, if cast.depth > 0 { 9.0 } else { 6.0 }));
            // Fire sets light to oil on the ground.
            let burning = ability.damage.is_some_and(|d| cast.by.convert(d.kind) == DamageKind::Fire);
            if burning && let Shape::Nova { radius } | Shape::Arc { range: radius, .. } = ability.shape {
                for (e, body, zone) in &zones {
                    let near = body.pos.distance(cast.pos) < radius + zone.radius;
                    if zone.flammable && zone.delay <= 0.0 && near && !ignited.contains(&e) {
                        ignited.push(e);
                        commands.entity(e).try_despawn();
                        if let Some(id) = db.ability_id("conflagration") {
                            casts.0.push(Cast {
                                ability: id,
                                pos: body.pos,
                                aim: body.pos,
                                depth: cast.depth + 1,
                                ..cast.clone()
                            });
                        }
                    }
                }
            }
        }
        for hit in std::mem::take(&mut hits.0) {
            apply_hit(&hit, &db, &mut run, &mut rng.0, &mut casts, &mut gains, &mut log, &mut bodies);
        }
    }
    // Runaway chains are cut here rather than allowed to grow without bound.
    casts.0.retain(|c| c.depth <= MAX_DEPTH);
}

fn perform(
    commands: &mut Commands,
    cast: &Cast,
    ability: &AbilityDef,
    grid: &SpatialGrid,
    ids: &mut Ids,
    hits: &mut HitQueue,
    log: &mut EventLog,
    dungeon: &mut Dungeon,
) {
    let area = cast.by.area();
    log.0.push(SimEvent::Cast {
        source: if cast.depth == 0 { cast.by.net_id } else { 0 },
        ability: cast.ability,
        pos: cast.pos,
        dir: cast.dir,
        area,
    });
    let strike = |target: Entity, dir: Vec2| Hit {
        by: cast.by.clone(),
        target,
        ability: cast.ability,
        dir,
        depth: cast.depth,
    };
    match ability.shape {
        Shape::Arc { range, degrees } => {
            let range = range * area;
            let half = (degrees.to_radians() * 0.5).cos();
            for e in grid.within(cast.pos, range) {
                let to = e.pos - cast.pos;
                // Anything touching the attacker is hit whatever the angle.
                let close = to.length() < e.radius + 0.45;
                if Some(e.entity) != cast.by.entity
                    && (close || to.normalize_or_zero().dot(cast.dir) >= half)
                    && dungeon.floor.map.sees(cast.pos, e.pos)
                {
                    hits.0.push(strike(e.entity, cast.dir));
                }
            }
            if cast.by.team == Team::Heroes {
                smash_walls(dungeon, cast.pos + cast.dir * range.min(1.6), 0.9, log);
            }
        }
        Shape::Nova { radius } => {
            let radius = radius * area;
            for e in grid.within(cast.pos, radius) {
                if Some(e.entity) != cast.by.entity && dungeon.floor.map.sees(cast.pos, e.pos) {
                    hits.0.push(strike(e.entity, (e.pos - cast.pos).normalize_or(Vec2::Y)));
                }
            }
            if cast.by.team != Team::Monsters {
                smash_walls(dungeon, cast.pos, radius, log);
            }
        }
        Shape::Projectile { speed, radius, range, count, spread, pierce, blast } => {
            let count = count + cast.by.extra_projectiles();
            // Extra projectiles widen a single shot into a narrow fan.
            let spread = if count > 1 && spread == 0.0 { 9.0 * f32::from(count - 1) } else { spread };
            for i in 0..count {
                let t = if spread >= 360.0 {
                    f32::from(i) / f32::from(count) * 360.0
                } else if count > 1 {
                    (f32::from(i) / f32::from(count - 1) - 0.5) * spread
                } else {
                    0.0
                };
                let dir = Vec2::from_angle(t.to_radians()).rotate(cast.dir);
                let mut body = Body::new(cast.pos + dir * 0.5, radius);
                body.facing = dir;
                commands.spawn((
                    ids.issue(),
                    Looks(EntityKind::Projectile(cast.ability)),
                    body,
                    Projectile {
                        ability: cast.ability,
                        by: cast.by.clone(),
                        velocity: dir * speed,
                        left: range,
                        pierce: pierce + cast.by.pierce(),
                        blast: blast * area,
                        depth: cast.depth,
                        struck: Vec::new(),
                    },
                ));
            }
        }
        Shape::Dash { distance, width } => {
            if let Some(owner) = cast.by.entity {
                commands.entity(owner).try_insert(Charging {
                    ability: cast.ability,
                    width: width * area,
                    dir: cast.dir,
                    left: distance,
                    struck: Vec::new(),
                });
            }
        }
        Shape::Fissure { count, step, radius, delay, gap, lanes, fan, duration } => {
            for lane in 0..lanes {
                let turn = match lanes {
                    1 => 0.0,
                    // A full circle must not lay its first and last line on top of each other.
                    n if fan >= 360.0 => f32::from(lane) / f32::from(n) * 360.0,
                    n => (f32::from(lane) / f32::from(n - 1) - 0.5) * fan,
                };
                let dir = Vec2::from_angle(turn.to_radians()).rotate(cast.dir);
                for i in 0..count {
                    let pos = cast.pos + dir * step * f32::from(i + 1);
                    if dungeon.floor.map.raycast(cast.pos, pos).is_some() {
                        break;
                    }
                    let delay = delay + gap * f32::from(i);
                    commands.spawn((
                        ids.issue(),
                        Looks(EntityKind::Zone(cast.ability)),
                        Body::new(pos, radius * area),
                        Zone {
                            ability: cast.ability,
                            by: cast.by.clone(),
                            radius: radius * area,
                            delay,
                            delay_total: delay,
                            left: duration,
                            every: 0.5,
                            next: 0.0,
                            depth: cast.depth,
                            flammable: false,
                        },
                    ));
                }
            }
        }
        Shape::Zone { range, radius, delay, duration, every } => {
            let mut pos = cast.pos + (cast.aim - cast.pos).clamp_length_max(range);
            // Never lands inside or beyond a wall.
            if let Some(wall) = dungeon.floor.map.raycast(cast.pos, pos) {
                let dir = (pos - cast.pos).normalize_or_zero();
                let reach = (wall.as_vec2() + Vec2::splat(0.5)).distance(cast.pos) - 1.2;
                pos = cast.pos + dir * reach.max(0.0);
            }
            commands.spawn((
                ids.issue(),
                Looks(EntityKind::Zone(cast.ability)),
                Body::new(pos, radius * area),
                Zone {
                    ability: cast.ability,
                    by: cast.by.clone(),
                    radius: radius * area,
                    delay,
                    delay_total: delay,
                    left: duration,
                    every,
                    next: 0.0,
                    depth: cast.depth,
                    flammable: ability.inflicts.iter().any(|i| i.status == Status::Oiled),
                },
            ));
        }
    }
}

fn smash_walls(dungeon: &mut Dungeon, pos: Vec2, radius: f32, log: &mut EventLog) {
    let (lo, hi) = (tile_of(pos - Vec2::splat(radius)), tile_of(pos + Vec2::splat(radius)));
    for y in lo.y..=hi.y {
        for x in lo.x..=hi.x {
            let tile = glam::IVec2::new(x, y);
            if dungeon.floor.map.get(tile) == Tile::Cracked {
                dungeon.floor.map.set(tile, Tile::Floor);
                dungeon.broken.push(tile);
                log.0.push(SimEvent::WallBroken { tile });
            }
        }
    }
}

fn apply_hit(
    hit: &Hit,
    db: &ContentDb,
    run: &mut Run,
    rng: &mut Pcg32,
    casts: &mut CastQueue,
    gains: &mut Gains,
    log: &mut EventLog,
    bodies: &mut Bodies,
) {
    let rules = db.tuning.modules;
    let ability = db.ability(hit.ability);
    let attacker = hit.by.entity.and_then(|e| bodies.get(e).ok());
    let source_pos = attacker.as_ref().map(|a| a.2.pos);
    let hindered = attacker.as_ref().is_some_and(|a| a.4.any(db, |s| s.hinders));
    let riposte = hit.depth == 0
        && ability.damage.is_some()
        && attacker.as_ref().is_some_and(|a| a.6.is_some_and(|h| h.riposte > 0.0));

    let Ok((entity, id, mut body, mut life, mut ails, fights, mut hero, mut monster)) =
        bodies.get_mut(hit.target)
    else {
        return;
    };
    let target = fights.0.clone();
    if !life.alive() || !hit.by.team.harms(target.team, rules.friendly_fire) {
        return;
    }
    if let Some(h) = &mut hero
        && (h.motor.evading() || h.grace > 0.0 || !h.standing() || !h.connected)
    {
        if h.motor.evading() {
            log.0.push(SimEvent::Evaded { target: id.0, pos: body.pos });
            // Only a deliberate blow counts. Rolling through a puddle is not art.
            if hit.depth == 0 && hit.by.team == Team::Monsters && h.motor.sharp() && h.riposte <= 0.0 {
                h.riposte = RIPOSTE_TIME;
                h.motor.dodge_cooldown = 0.0;
                h.motor.focus = (h.motor.focus + 20.0).min(FOCUS_MAX);
                h.motor.dread = (h.motor.dread + DREAD_PERFECT as f32).min(DREAD_MAX);
                log.0.push(SimEvent::Perfect { target: id.0, pos: body.pos });
                let from = source_pos.unwrap_or(body.pos);
                target.trigger(Trigger::Perfect, body.pos, from, 0, rng, casts, gains);
            }
        }
        return;
    }
    let is_hero = hero.is_some();
    let def = monster.as_ref().map(|m| &db.monsters[m.kind as usize]);
    let frozen = ails.has(Status::Frozen);
    let origin = source_pos.unwrap_or(body.pos);

    if let Some(damage) = ability.damage {
        let kind = hit.by.convert(damage.kind);
        let mut multiplier = hit.by.multiplier(kind, &ails) * def.map_or(1.0, |d| d.resist(kind));
        let exposed = ails.any(db, |s| s.exposes);
        let reaction = db.reactions.iter().position(|r| ails.has(r.status) && r.hit_by == kind);
        if let Some(r) = reaction.map(|i| &db.reactions[i]) {
            if r.consumes {
                ails.clear(r.status);
            }
            match &r.outcome {
                Outcome::Amplify(m) => multiplier *= m,
                Outcome::Become(s) => afflict(&mut ails, *s, 1.0, 1.0, &hit.by, def, db),
                Outcome::Cast(a) if hit.depth < MAX_DEPTH => casts.0.push(Cast {
                    by: hit.by.clone(),
                    ability: a.id,
                    pos: body.pos,
                    dir: hit.dir,
                    aim: body.pos,
                    depth: hit.depth + 1,
                }),
                Outcome::Cast(_) => {}
            }
        }
        let executed = ability.finisher && ails.has(Status::Staggered) && hit.by.team == Team::Heroes;
        if executed {
            multiplier *= EXECUTION;
            ails.clear(Status::Staggered);
            log.0.push(SimEvent::Executed { source: hit.by.net_id, pos: body.pos, dir: hit.dir });
            hit.by.trigger(Trigger::Execute, origin, body.pos, hit.depth, rng, casts, gains);
            gains.owe(hit.by.entity, 0, 20, DREAD_EXECUTE);
        }
        if riposte {
            multiplier *= RIPOSTE_POWER;
        }
        let attack = Attack {
            accuracy: hit.by.stats[Stat::Accuracy],
            defence: target.stats[Stat::Defence],
            edge: if rules.advantage { Edge::from_flags(exposed, hindered) } else { Edge::Even },
            crit_range: hit.by.stats[Stat::CritRange],
            certain: riposte,
            crit_power: (BASE_CRIT_POWER + hit.by.stats[Stat::CritPower] as f32 / 100.0).max(0.5),
            multiplier,
            allow_graze: rules.graze && hit.by.team != Team::Neutral,
            allow_crit: hit.by.team == Team::Heroes
                || (hit.by.team == Team::Monsters && rules.monster_criticals),
        };
        let result = resolve::resolve(&attack, damage.dice, rng);
        life.now -= result.damage;
        if is_hero {
            run.damage_taken += result.damage as u64;
        }
        log.0.push(SimEvent::Hit {
            target: id.0,
            source: hit.by.net_id,
            pos: body.pos,
            dir: hit.dir,
            amount: result.damage,
            grade: match result.outcome {
                resolve::Outcome::Graze => HitGrade::Graze,
                resolve::Outcome::Hit => HitGrade::Solid,
                resolve::Outcome::Critical => HitGrade::Critical,
            },
            kind,
            reaction: reaction.map(|i| i as u8),
            on_hero: is_hero,
        });
        if hit.depth == 0 {
            hit.by.trigger(Trigger::Hit, origin, body.pos, 0, rng, casts, gains);
            if result.outcome == resolve::Outcome::Critical {
                hit.by.trigger(Trigger::Crit, origin, body.pos, 0, rng, casts, gains);
            }
            if target.team != Team::Neutral {
                let focus = (-ability.cost).max(0) as f32 * hit.by.stats.factor(Stat::FocusGain);
                gains.owe(hit.by.entity, hit.by.stats[Stat::LifeOnHit], focus as i32, 0);
            }
        }
        if is_hero || hit.depth == 0 {
            target.trigger(Trigger::Hurt, body.pos, origin, hit.depth.max(1), rng, casts, gains);
        }
        if let Some(m) = &mut monster {
            if m.mood == Mood::Asleep {
                m.mood = Mood::Hunting;
            }
            if hit.by.team == Team::Heroes && origin.distance(body.pos) > 5.0 {
                m.harried = m.harried.saturating_add(1);
            }
        }
        if let (Some(m), Some(def), true) = (&mut monster, def, life.alive())
            && m.steady <= 0.0
            && !executed
        {
            m.poise += ability.force
                * hit.by.force()
                * match result.outcome {
                    resolve::Outcome::Graze => 0.6,
                    resolve::Outcome::Hit => 1.0,
                    resolve::Outcome::Critical => 1.5,
                };
            if m.poise >= poise_limit(db, m) {
                m.poise = 0.0;
                m.steady = if m.elite || def.poise > 100.0 { 6.0 } else { 3.0 };
                afflict(&mut ails, Status::Staggered, 1.0, 1.0, &hit.by, Some(def), db);
                log.0.push(SimEvent::Staggered { target: id.0, pos: body.pos });
            }
        }
        if life.now <= 0 {
            life.demise = Some(Demise { by: hit.by.clone(), kind, dir: hit.dir, frozen });
            hit.by.trigger(Trigger::Kill, origin, body.pos, hit.depth, rng, casts, gains);
        }
    }

    if life.alive() {
        for i in &ability.inflicts {
            if rng.chance(i.chance) {
                let length = hit.by.stats.factor(Stat::Affliction);
                afflict(&mut ails, i.status, length, hit.by.might, &hit.by, def, db);
            }
        }
    }
    if ability.knockback != 0.0 {
        let weight = def.map_or(1.0, |d| (d.radius / 0.42).powi(2))
            * if entity_is_static(def, is_hero) { 1e6 } else { 1.0 };
        let push = if ability.knockback > 0.0 {
            hit.dir * ability.knockback * 1.6 / weight
        } else {
            // A drag brings its victim close, however far away it stood.
            let gap = (origin.distance(body.pos) - 1.2).max(0.0);
            hit.dir * gap * ability.knockback * 9.0 / weight
        };
        body.push += push;
        if let Some(h) = &mut hero {
            h.motor.push += push;
        }
    }

    if riposte
        && let Some(e) = hit.by.entity
        && let Ok((.., Some(mut h), _)) = bodies.get_mut(e)
    {
        // One swing may strike several, so it is spent only once the tick ends.
        h.riposte = h.riposte.min(TICK_DT * 0.5);
    }

    // Thorns answer melee only.
    let thorns = target.stats[Stat::Thorns];
    if thorns > 0
        && hit.depth == 0
        && matches!(ability.shape, Shape::Arc { .. } | Shape::Dash { .. })
        && let Some(e) = hit.by.entity
        && let Ok((_, id, body, mut life, ..)) = bodies.get_mut(e)
        && life.alive()
        && entity != e
    {
        life.now -= thorns;
        if life.now <= 0 {
            life.demise =
                Some(Demise { by: target, kind: DamageKind::Physical, dir: -hit.dir, frozen: false });
        }
        log.0.push(SimEvent::Hit {
            target: id.0,
            source: 0,
            pos: body.pos,
            dir: -hit.dir,
            amount: thorns,
            grade: HitGrade::Tick,
            kind: DamageKind::Physical,
            reaction: None,
            on_hero: false,
        });
    }
}

/// Barrels have no monster definition and are not heroes: they stay put.
fn entity_is_static(def: Option<&das_rules::content::MonsterDef>, is_hero: bool) -> bool {
    def.is_none() && !is_hero
}

fn afflict(
    ails: &mut Afflictions,
    status: Status,
    length: f32,
    potency: f32,
    by: &Arc<Fighter>,
    def: Option<&das_rules::content::MonsterDef>,
    db: &ContentDb,
) {
    if def.is_some_and(|d| d.immune.contains(&status)) {
        return;
    }
    // Water and fire do not share a body.
    match status {
        Status::Burning if ails.has(Status::Soaked) => {
            ails.clear(Status::Soaked);
            return;
        }
        Status::Soaked => ails.clear(Status::Burning),
        _ => {}
    }
    let i = status as usize;
    ails.left[i] = ails.left[i].max(db.status(status).duration * length);
    let power = by.stats.factor(Stat::Power) * potency;
    ails.potency[i] = if ails.has(status) { ails.potency[i].max(power) } else { power };
    ails.culprit = Some(by.clone());
}

/// Damage over time, expiry, and standing in water.
pub fn tick_afflictions(
    db: Res<Db>,
    dungeon: Res<Dungeon>,
    mut rng: ResMut<SimRng>,
    mut casts: ResMut<CastQueue>,
    mut gains: ResMut<Gains>,
    mut log: ResMut<EventLog>,
    mut bodies: Query<(&NetId, &Body, &mut Life, &mut Afflictions, Option<&Hero>, Option<&Monster>)>,
) {
    for (id, body, mut life, mut ails, hero, monster) in &mut bodies {
        if !life.alive() {
            continue;
        }
        if (hero.is_some() || monster.is_some()) && dungeon.floor.map.at(body.pos) == Tile::Water {
            ails.clear(Status::Burning);
            ails.left[Status::Soaked as usize] = db.status(Status::Soaked).duration;
        }
        let mut rate = 0.0;
        let mut worst = (0.0, DamageKind::Physical);
        for s in Status::ALL {
            let i = s as usize;
            if ails.left[i] <= 0.0 {
                continue;
            }
            ails.left[i] -= TICK_DT;
            let dps = db.status(s).dps * ails.potency[i];
            rate += dps;
            if dps > worst.0 {
                let kind = match s {
                    Status::Burning => DamageKind::Fire,
                    Status::Poisoned => DamageKind::Venom,
                    _ => DamageKind::Physical,
                };
                worst = (dps, kind);
            }
        }
        if rate <= 0.0 || hero.is_some_and(|h| h.grace > 0.0 || !h.standing()) {
            continue;
        }
        ails.residue += rate * TICK_DT;
        // Two numbers a second reads better than sixty.
        if ails.residue < rate * 0.5 {
            continue;
        }
        let amount = ails.residue.round() as i32;
        ails.residue = 0.0;
        if amount <= 0 {
            continue;
        }
        life.now -= amount;
        log.0.push(SimEvent::Hit {
            target: id.0,
            source: 0,
            pos: body.pos,
            dir: Vec2::ZERO,
            amount,
            grade: HitGrade::Tick,
            kind: worst.1,
            reaction: None,
            on_hero: hero.is_some(),
        });
        if life.now <= 0
            && let Some(by) = ails.culprit.clone()
        {
            by.trigger(Trigger::Kill, body.pos, body.pos, 1, &mut rng.0, &mut casts, &mut gains);
            life.demise = Some(Demise { by, kind: worst.1, dir: Vec2::ZERO, frozen: false });
        }
    }
}

pub fn move_projectiles(
    mut commands: Commands,
    db: Res<Db>,
    grid: Res<SpatialGrid>,
    mut dungeon: ResMut<Dungeon>,
    mut hits: ResMut<HitQueue>,
    mut log: ResMut<EventLog>,
    mut shots: Query<(Entity, &mut Body, &mut Projectile)>,
    zones: Query<(Entity, &Body, &Zone), Without<Projectile>>,
    mut casts: ResMut<CastQueue>,
) {
    let friendly_fire = db.tuning.modules.friendly_fire;
    for (e, mut body, mut shot) in &mut shots {
        let step = shot.velocity * TICK_DT;
        let from = body.pos;
        body.pos += step;
        shot.left -= step.length();
        let mut done = shot.left <= 0.0;
        if let Some(tile) = dungeon.floor.map.raycast(from, body.pos) {
            done = true;
            if shot.by.team == Team::Heroes && dungeon.floor.map.get(tile) == Tile::Cracked {
                smash_walls(&mut dungeon, tile.as_vec2() + Vec2::splat(0.5), 0.1, &mut log);
            }
            body.pos = from;
        }
        let dir = shot.velocity.normalize_or_zero();
        for t in grid.within(body.pos, body.radius) {
            if Some(t.entity) == shot.by.entity
                || !shot.by.team.harms(t.team, friendly_fire)
                || shot.struck.contains(&t.entity)
            {
                continue;
            }
            shot.struck.push(t.entity);
            if shot.blast <= 0.0 {
                hits.0.push(Hit {
                    by: shot.by.clone(),
                    target: t.entity,
                    ability: shot.ability,
                    dir,
                    depth: shot.depth,
                });
            }
            if shot.pierce == 0 || shot.blast > 0.0 {
                done = true;
                break;
            }
            shot.pierce -= 1;
        }
        // A burning shot over spilled oil goes off early.
        let fiery =
            db.ability(shot.ability).damage.is_some_and(|d| shot.by.convert(d.kind) == DamageKind::Fire);
        if fiery {
            for (z, zone_body, zone) in &zones {
                if zone.flammable && zone.delay <= 0.0 && zone_body.pos.distance(body.pos) < zone.radius * 0.8
                {
                    commands.entity(z).try_despawn();
                    done = true;
                    if let Some(id) = db.ability_id("conflagration") {
                        casts.0.push(Cast {
                            by: shot.by.clone(),
                            ability: id,
                            pos: zone_body.pos,
                            dir,
                            aim: zone_body.pos,
                            depth: shot.depth + 1,
                        });
                    }
                }
            }
        }
        if done {
            log.0.push(SimEvent::Impact { ability: shot.ability, pos: body.pos, blast: shot.blast });
            if shot.blast > 0.0 {
                for t in grid.within(body.pos, shot.blast) {
                    if Some(t.entity) != shot.by.entity && dungeon.floor.map.sees(body.pos, t.pos) {
                        hits.0.push(Hit {
                            by: shot.by.clone(),
                            target: t.entity,
                            ability: shot.ability,
                            dir: (t.pos - body.pos).normalize_or(dir),
                            depth: shot.depth,
                        });
                    }
                }
            }
            commands.entity(e).try_despawn();
        }
    }
}

pub fn tick_zones(
    mut commands: Commands,
    grid: Res<SpatialGrid>,
    dungeon: Res<Dungeon>,
    mut hits: ResMut<HitQueue>,
    mut log: ResMut<EventLog>,
    mut zones: Query<(Entity, &Body, &mut Zone)>,
) {
    for (e, body, mut zone) in &mut zones {
        if zone.delay > 0.0 {
            zone.delay -= TICK_DT;
            if zone.delay > 0.0 {
                continue;
            }
            log.0.push(SimEvent::Impact { ability: zone.ability, pos: body.pos, blast: zone.radius });
        }
        zone.next -= TICK_DT;
        if zone.next <= 0.0 {
            zone.next += zone.every;
            for t in grid.within(body.pos, zone.radius) {
                // Your own neutral hazards spare nobody; your spells spare you.
                if Some(t.entity) != zone.by.entity && dungeon.floor.map.sees(body.pos, t.pos) {
                    hits.0.push(Hit {
                        by: zone.by.clone(),
                        target: t.entity,
                        ability: zone.ability,
                        dir: (t.pos - body.pos).normalize_or(Vec2::Y),
                        depth: zone.depth.max(u8::from(zone.left > 0.0)),
                    });
                }
            }
        }
        zone.left -= TICK_DT;
        if zone.left <= 0.0 {
            commands.entity(e).try_despawn();
        }
    }
}

/// Damage along a charge. Hero motion comes from the motor, monster motion
/// from here.
pub fn run_charges(
    mut commands: Commands,
    grid: Res<SpatialGrid>,
    dungeon: Res<Dungeon>,
    mut hits: ResMut<HitQueue>,
    mut chargers: Query<(Entity, &mut Body, &Fights, &mut Charging, &Life, &Afflictions, Option<&Hero>)>,
    db: Res<Db>,
) {
    for (e, mut body, fights, mut charge, life, ails, hero) in &mut chargers {
        if let Some(h) = hero {
            charge.left = if h.motor.dash.is_some() { 1.0 } else { 0.0 };
        } else {
            let speed = 13.0 * TICK_DT;
            let next = dungeon.floor.map.slide(body.pos, charge.dir * speed, body.radius);
            // Running into a wall ends it.
            charge.left -= if next.distance(body.pos) < speed * 0.4 { 99.0 } else { speed };
            body.pos = next;
        }
        for t in grid.within(body.pos, charge.width) {
            if t.entity != e && !charge.struck.contains(&t.entity) {
                charge.struck.push(t.entity);
                let side = (t.pos - body.pos).normalize_or(charge.dir);
                hits.0.push(Hit {
                    by: fights.0.clone(),
                    target: t.entity,
                    ability: charge.ability,
                    dir: (charge.dir + side).normalize_or(charge.dir),
                    depth: 0,
                });
            }
        }
        if charge.left <= 0.0 || !life.alive() || (hero.is_none() && ails.any(&db, |s| s.disables)) {
            commands.entity(e).try_remove::<Charging>();
        }
    }
}

/// Pays out healing and focus from procs and on-hit effects.
pub fn apply_gains(
    mut gains: ResMut<Gains>,
    mut heroes: Query<(&mut Life, &mut Hero)>,
    mut log: ResMut<EventLog>,
) {
    for Gain { who: e, health: heal, focus, dread } in gains.0.drain(..) {
        if let Ok((mut life, mut hero)) = heroes.get_mut(e) {
            hero.motor.focus = (hero.motor.focus + focus as f32).min(FOCUS_MAX);
            hero.motor.dread = (hero.motor.dread + dread as f32).min(DREAD_MAX);
            life.heal(heal);
            if heal >= 5 {
                log.0.push(SimEvent::Healed { player: hero.player, amount: heal });
            }
        }
    }
}

pub fn rebuild_grid(
    mut grid: ResMut<SpatialGrid>,
    dungeon: Res<Dungeon>,
    bodies: Query<(Entity, &Body, &Fights, &Life)>,
) {
    let size = (dungeon.floor.map.width, dungeon.floor.map.height);
    grid.rebuild(
        size,
        bodies.iter().filter(|(.., life)| life.alive()).map(|(entity, body, fights, _)| {
            crate::spatial::Entry { entity, pos: body.pos, radius: body.radius, team: fights.0.team }
        }),
    );
}

pub fn spring_traps(
    db: Res<Db>,
    grid: Res<SpatialGrid>,
    mut casts: ResMut<CastQueue>,
    mut traps: Query<(&Body, &Fights, &mut Trap)>,
) {
    for (body, fights, mut trap) in &mut traps {
        trap.rearm = (trap.rearm - TICK_DT).max(0.0);
        if trap.rearm <= 0.0 && grid.within(body.pos, 0.3).any(|e| e.team != Team::Neutral) {
            trap.rearm = 3.5;
            debug_assert!((trap.ability as usize) < db.abilities.len());
            casts.0.push(Cast {
                by: fights.0.clone(),
                ability: trap.ability,
                pos: body.pos,
                dir: Vec2::Y,
                aim: body.pos,
                depth: 0,
            });
        }
    }
}
