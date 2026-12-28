//! Player heroes: inputs, death and rescue, loot, levels and gear.

use crate::{
    components::*,
    events::{EventLog, Notice, SimEvent},
    motor::{Buttons, DREAD_MAX, HeroMotor, InputFrame, MotorEvent, MotorParams},
    sim::{Run, RunPhase},
    snapshot::EntityKind,
};
use bevy_ecs::prelude::*;
use das_rules::{
    ContentDb, Pcg32, TICK_DT, TICK_HZ,
    dice::{Edge, d20},
    effects::{Effect, Shape},
    items::{Item, Rarity, roll_item, roll_rarity},
    stats::{Stat, Stats},
};
use glam::Vec2;
use std::sync::Arc;

pub const BAG_SIZE: usize = 24;
const BASE_SPEED: f32 = 5.2;
/// Unused input time a client may save up, in ticks. Absorbs jitter while
/// keeping a sped-up client at the speed of everyone else.
const BUDGET_CAP: f32 = 12.0;
const DREAD_KILL: f32 = 4.0;
const DREAD_ELITE: f32 = 15.0;
const BLEED_OUT: f32 = 30.0;
const RESCUE_TIME: f32 = 2.5;
/// How close a hero must be to use something.
pub const REACH: f32 = 1.9;

/// Runs queued inputs through the motor. Each hero advances exactly one step
/// per input, so client prediction matches whatever the network does.
pub fn apply_inputs(
    db: Res<Db>,
    dungeon: Res<Dungeon>,
    mut run: ResMut<Run>,
    mut casts: ResMut<CastQueue>,
    mut log: ResMut<EventLog>,
    mut rng: ResMut<SimRng>,
    mut gains: ResMut<Gains>,
    mut echoes: ResMut<Echoes>,
    mut heroes: Query<(&mut Body, &mut Life, &mut Hero, &Fights, &Afflictions)>,
    mut events: Local<Vec<MotorEvent>>,
) {
    for (mut body, mut life, mut hero, fights, ails) in &mut heroes {
        let hero = &mut *hero;
        hero.budget = (hero.budget + 1.0).min(BUDGET_CAP);
        hero.params.disabled = !hero.standing() || ails.any(&db, |s| s.disables);
        hero.params.speed = BASE_SPEED * fights.0.stats.factor(Stat::MoveSpeed) * ails.speed(&db);
        hero.silence += 1;
        // One input a tick, two when a burst has queued up behind jitter.
        let mut steps = if hero.inputs.len() > 3 { 2 } else { 1 };
        while steps > 0 && hero.budget >= 1.0 {
            let input = match hero.inputs.pop_front() {
                Some(i) => {
                    hero.last_seq = i.seq;
                    hero.silence = 0;
                    i
                }
                // After a quarter second of silence the body still obeys physics.
                None if hero.silence > TICK_HZ / 4 => InputFrame { seq: hero.last_seq, ..Default::default() },
                None => break,
            };
            hero.budget -= 1.0;
            steps -= 1;
            events.clear();
            hero.motor.step(&input, &hero.params, &db, &dungeon.floor.map, &mut events);
            body.pos = hero.motor.pos;
            body.facing = hero.motor.facing;
            let fresh = input.buttons & !hero.last_buttons;
            hero.last_buttons = input.buttons;
            if fresh & Buttons::FLASK != 0 && hero.standing() {
                quaff(&db, hero, &life, &mut log);
            }
            if fresh & Buttons::INTERACT != 0 && hero.standing() {
                run.interactions.push(hero.player);
            }
            for e in &*events {
                match *e {
                    MotorEvent::Dodged => {
                        fights.0.trigger(
                            das_rules::effects::Trigger::Dodge,
                            body.pos,
                            body.pos,
                            0,
                            &mut rng.0,
                            &mut casts,
                            &mut gains,
                        );
                    }
                    MotorEvent::Fired { ability, aim, .. } => {
                        let cast = Cast {
                            by: fights.0.clone(),
                            ability,
                            pos: body.pos,
                            dir: hero.motor.facing,
                            aim: body.pos + aim,
                            depth: 0,
                        };
                        // A dash cannot repeat: there is only one body to throw.
                        let dash = matches!(db.ability(ability).shape, Shape::Dash { .. });
                        if !dash && rng.0.chance(fights.0.echo()) {
                            echoes.0.push((0.22, Cast { depth: 1, ..cast.clone() }));
                        }
                        casts.0.push(cast);
                    }
                    MotorEvent::Started { .. } => {}
                }
            }
        }
        if hero.healing > 0.0 && life.alive() {
            // Flasks pour over about a second.
            let sip = (life.max as f32 * db.tuning.flask_heal * TICK_DT / 0.9).min(hero.healing);
            hero.healing -= sip;
            hero.regen += sip;
        }
        hero.regen += fights.0.stats[Stat::Regen] as f32 * TICK_DT;
        let whole = hero.regen.floor();
        hero.regen -= whole;
        if hero.standing() {
            life.heal(whole as i32);
        }
    }
}

fn quaff(db: &ContentDb, hero: &mut Hero, life: &Life, log: &mut EventLog) {
    if life.now >= life.max || hero.healing > 0.0 {
        return;
    }
    if hero.flasks == 0 {
        log.0.push(SimEvent::Notice { player: hero.player, notice: Notice::NoFlasks });
        return;
    }
    hero.flasks -= 1;
    hero.healing = life.max as f32 * db.tuning.flask_heal;
    log.0.push(SimEvent::Healed { player: hero.player, amount: hero.healing as i32 });
}

/// Removes the dead and hands out what they were worth.
pub fn reap(
    mut commands: Commands,
    db: Res<Db>,
    mut run: ResMut<Run>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<Ids>,
    mut casts: ResMut<CastQueue>,
    mut log: ResMut<EventLog>,
    dead: Query<
        (Entity, &NetId, &Body, &Life, &Fights, &Looks, Option<&Monster>, Option<&Volatile>),
        Without<Hero>,
    >,
    mut heroes: Query<(&mut Life, &mut Hero, &Fights)>,
) {
    for (e, id, body, life, fights, looks, monster, volatile) in &dead {
        if life.alive() {
            continue;
        }
        commands.entity(e).try_despawn();
        let demise = life.demise.as_ref();
        let kind = demise.map_or(das_rules::effects::DamageKind::Physical, |d| d.kind);
        log.0.push(SimEvent::Died {
            id: id.0,
            kind: looks.0,
            pos: body.pos,
            dir: demise.map_or(Vec2::ZERO, |d| d.dir),
            by: kind,
            elite: monster.is_some_and(|m| m.elite),
        });
        if let Some(v) = volatile {
            // The blast belongs to no side, but remembers who lit it.
            let culprit = demise.map(|d| &d.by);
            casts.0.push(Cast {
                by: Arc::new(Fighter {
                    net_id: culprit.map_or(0, |c| c.net_id),
                    player: culprit.and_then(|c| c.player),
                    ..Fighter::neutral(fights.0.might)
                }),
                ability: v.ability,
                pos: body.pos,
                dir: Vec2::Y,
                aim: body.pos,
                depth: 1,
            });
        }
        let Some(m) = monster else { continue };
        let def = &db.monsters[m.kind as usize];
        if let Some(a) = &def.on_death {
            casts.0.push(Cast {
                by: Arc::new(Fighter { entity: None, ..(*fights.0).clone() }),
                ability: a.id,
                pos: body.pos,
                dir: Vec2::Y,
                aim: body.pos,
                depth: 1,
            });
        }
        // Burned or shattered bodies cannot be raised.
        let intact = demise.is_none_or(|d| !d.frozen && d.kind != das_rules::effects::DamageKind::Fire);
        if def.corpse && intact && !m.hollow {
            commands.spawn((
                ids.issue(),
                Looks(EntityKind::Corpse(m.kind)),
                Body { facing: body.facing, ..Body::new(body.pos, body.radius) },
                Corpse { kind: m.kind, left: 14.0 },
            ));
        }
        if let Some(a) = m.title.checked_sub(1).and_then(|i| db.elites[i as usize].on_death.as_ref()) {
            casts.0.push(Cast {
                by: Arc::new(Fighter { entity: None, ..(*fights.0).clone() }),
                ability: a.id,
                pos: body.pos,
                dir: Vec2::Y,
                aim: body.pos,
                depth: 1,
            });
        }
        let boss = def.brain == das_rules::content::Brain::Boss;
        if boss {
            run.phase = RunPhase::Victory;
        }
        if m.hollow {
            continue;
        }
        let killer = demise.and_then(|d| d.by.player);
        let xp = def.xp * if m.elite { 3 } else { 1 };
        for (mut hero_life, mut hero, profile) in &mut heroes {
            if Some(hero.player) == killer {
                hero.tally.kills += 1;
                let fear = if boss || m.elite { DREAD_ELITE } else { DREAD_KILL };
                hero.motor.dread = (hero.motor.dread + fear).min(DREAD_MAX);
            }
            if !hero.connected {
                continue;
            }
            gain_xp(&db, &mut hero, &mut hero_life, profile, xp, &mut rng.0, &mut log);
            hero.flask_progress += if m.elite { 3 } else { 1 };
            if hero.flask_progress >= db.tuning.kills_per_flask {
                hero.flask_progress = 0;
                hero.flasks = (hero.flasks + 1).min(db.tuning.flask_charges);
            }
            let (count, luck) = match (boss, m.elite) {
                (true, _) => (4, 40),
                (_, true) => (1, 14),
                _ => (u32::from(rng.0.chance(0.055)), run.depth * 2),
            };
            for _ in 0..count {
                let rarity = roll_rarity(&mut rng.0, luck);
                drop_item(&mut commands, &db, &run, &mut rng.0, &mut ids, hero.player, body.pos, rarity);
            }
            let player = hero.player;
            let mut spill = |loot: Loot, looks: EntityKind, rng: &mut Pcg32| {
                spawn_pickup(&mut commands, &mut ids, player, body.pos, loot, looks, rng);
            };
            if rng.0.chance(if m.elite { 1.0 } else { 0.22 }) {
                let amount = rng.0.range(1, 3) as u32 + run.depth;
                spill(Loot::Embers(amount), EntityKind::Embers, &mut rng.0);
            }
            if rng.0.chance(if m.elite { 0.8 } else { 0.07 }) {
                spill(Loot::Health, EntityKind::HealthOrb, &mut rng.0);
            }
        }
    }
}

pub fn drop_item(
    commands: &mut Commands,
    db: &ContentDb,
    run: &Run,
    rng: &mut Pcg32,
    ids: &mut Ids,
    owner: crate::sim::PlayerId,
    pos: Vec2,
    rarity: Rarity,
) {
    let id = ids.issue();
    let level = (run.depth * 3 - 2 + rng.below(3)).min(200) as u8;
    let item = roll_item(db, rng, id.0, level, rarity);
    spawn_pickup(commands, ids, owner, pos, Loot::Item(item), EntityKind::Item(rarity), rng);
}

fn spawn_pickup(
    commands: &mut Commands,
    ids: &mut Ids,
    owner: crate::sim::PlayerId,
    pos: Vec2,
    loot: Loot,
    looks: EntityKind,
    rng: &mut Pcg32,
) {
    // Scatter, but stay within arm's reach of where it fell.
    let offset = Vec2::from_angle(rng.range_f32(0.0, std::f32::consts::TAU)) * rng.range_f32(0.1, 0.7);
    commands.spawn((
        ids.issue(),
        Looks(looks),
        Body::new(pos + offset, 0.3),
        Pickup { owner, loot, age: 0.0 },
    ));
}

fn gain_xp(
    db: &ContentDb,
    hero: &mut Hero,
    life: &mut Life,
    profile: &Fights,
    xp: u32,
    rng: &mut Pcg32,
    log: &mut EventLog,
) {
    hero.xp += xp;
    while hero.xp >= xp_to_next(db, hero.level) {
        hero.xp -= xp_to_next(db, hero.level);
        hero.level += 1;
        let taken = |i: usize| hero.boons.iter().find(|(b, _)| *b as usize == i).map_or(0, |(_, r)| *r);
        let mut offer = [0u16; 3];
        for n in 0..3 {
            let weights = db.boons.iter().enumerate().map(|(i, b)| {
                let other = b.class_id.is_some_and(|c| c != hero.archetype);
                if other || taken(i) >= b.max_ranks || offer[..n].contains(&(i as u16)) {
                    0
                } else {
                    b.weight
                }
            });
            offer[n] = rng.weighted(weights).unwrap_or(n) as u16;
        }
        hero.offers.push_back(offer);
        hero.touch();
        // A level is also a breather.
        life.heal((profile.0.stats[Stat::MaxHealth] as f32 * 0.3) as i32);
        log.0.push(SimEvent::LevelUp { player: hero.player, level: hero.level });
    }
}

#[must_use]
pub fn xp_to_next(db: &ContentDb, level: u32) -> u32 {
    (db.tuning.xp_base as f32 * db.tuning.xp_growth.powi(level as i32 - 1)) as u32
}

/// Walking over loot picks it up. Loot drifts to you when it is close.
pub fn collect(
    mut commands: Commands,
    mut log: ResMut<EventLog>,
    mut pickups: Query<(Entity, &mut Body, &mut Pickup), Without<Hero>>,
    mut heroes: Query<(&Body, &mut Life, &mut Hero)>,
) {
    for (e, mut body, mut pickup) in &mut pickups {
        pickup.age += TICK_DT;
        // A beat on the ground first, so the drop is seen.
        if pickup.age < 0.45 {
            continue;
        }
        let Some((hero_body, mut life, mut hero)) =
            heroes.iter_mut().find(|(_, _, h)| h.player == pickup.owner)
        else {
            continue;
        };
        let to = hero_body.pos - body.pos;
        let dist = to.length();
        if dist > 2.6 || !hero.standing() {
            continue;
        }
        let wanted = match &pickup.loot {
            Loot::Item(_) => hero.bag.len() < BAG_SIZE,
            Loot::Embers(_) => true,
            Loot::Health => life.now < life.max,
        };
        if !wanted {
            if dist < 0.7 && matches!(pickup.loot, Loot::Item(_)) && pickup.age > 2.0 {
                pickup.age = 0.5;
                log.0.push(SimEvent::Notice { player: hero.player, notice: Notice::BagFull });
            }
            continue;
        }
        if dist > 0.7 {
            body.pos += to / dist * (9.0 * TICK_DT).min(dist);
            continue;
        }
        commands.entity(e).try_despawn();
        match &pickup.loot {
            Loot::Item(item) => {
                log.0.push(SimEvent::Looted { player: hero.player, rarity: item.rarity, item: item.uid });
                hero.bag.push(item.clone());
                hero.tally.items += 1;
                hero.sheet_version += 1;
            }
            Loot::Embers(n) => {
                hero.embers += n;
                log.0.push(SimEvent::Embers { player: hero.player, amount: *n });
            }
            Loot::Health => {
                let amount = life.max / 6;
                life.heal(amount);
                log.0.push(SimEvent::Healed { player: hero.player, amount });
            }
        }
    }
}

/// Death saves, bleeding out, and friends picking each other up.
pub fn tend_heroes(
    db: Res<Db>,
    mut run: ResMut<Run>,
    mut rng: ResMut<SimRng>,
    mut casts: ResMut<CastQueue>,
    mut log: ResMut<EventLog>,
    mut heroes: Query<(&Body, &mut Life, &mut Afflictions, &mut Hero)>,
) {
    let helpers: Vec<(crate::sim::PlayerId, Vec2)> = heroes
        .iter()
        .filter(|(_, l, _, h)| h.standing() && h.connected && l.alive())
        .map(|(b, _, _, h)| (h.player, b.pos))
        .collect();
    let mut standing = 0;
    let mut present = 0;
    for (body, mut life, mut ails, mut hero) in &mut heroes {
        hero.grace = (hero.grace - TICK_DT).max(0.0);
        hero.riposte = (hero.riposte - TICK_DT).max(0.0);
        if !hero.connected {
            continue;
        }
        present += 1;
        if let Some(left) = hero.downed {
            let helped = helpers.iter().any(|(p, pos)| *p != hero.player && pos.distance(body.pos) < 1.8);
            hero.rescue = if helped { hero.rescue + TICK_DT } else { (hero.rescue - TICK_DT).max(0.0) };
            hero.downed = Some(if helped { left } else { (left - TICK_DT).max(0.0) });
            if hero.rescue >= RESCUE_TIME {
                revive(&mut hero, &mut life, &mut ails, 0.4);
                log.0.push(SimEvent::Rescued { player: hero.player });
                standing += 1;
            }
            continue;
        }
        if life.alive() {
            standing += 1;
            continue;
        }
        let by = life
            .demise
            .as_ref()
            .and_then(|d| run.names.get(&d.by.net_id).cloned())
            .unwrap_or_else(|| "the dungeon itself".into());
        if db.tuning.modules.death_saves && !hero.saved_this_floor {
            hero.saved_this_floor = true;
            let needed = db.tuning.difficulties[run.config.difficulty as usize].death_save_dc;
            let roll = d20(&mut rng.0, Edge::Even);
            let saved = roll >= needed;
            log.0.push(SimEvent::DeathSave {
                player: hero.player,
                roll: roll as u8,
                needed: needed as u8,
                saved,
            });
            if saved {
                revive(&mut hero, &mut life, &mut ails, 0.4);
                // Knock the crowd back, or getting up means nothing.
                if let Some(quake) = db.ability_id("quake") {
                    casts.0.push(Cast {
                        by: Arc::new(Fighter { team: Team::Heroes, ..Fighter::neutral(1.0) }),
                        ability: quake,
                        pos: body.pos,
                        dir: Vec2::Y,
                        aim: body.pos,
                        depth: 2,
                    });
                }
                standing += 1;
                continue;
            }
        }
        hero.downed = Some(BLEED_OUT);
        hero.rescue = 0.0;
        life.now = 0;
        log.0.push(SimEvent::Downed { player: hero.player, by: by.clone() });
        run.last_killer = by;
    }
    if present > 0 && standing == 0 && run.phase == RunPhase::Delving {
        run.phase = RunPhase::Defeat;
    }
}

pub fn revive(hero: &mut Hero, life: &mut Life, ails: &mut Afflictions, share: f32) {
    hero.downed = None;
    hero.rescue = 0.0;
    hero.grace = 2.0;
    life.demise = None;
    life.now = ((life.max as f32 * share) as i32).max(1);
    *ails = Afflictions::default();
}

/// Rebuilds the combat profile after a level, boon or gear change.
pub fn refresh_profiles(db: Res<Db>, mut heroes: Query<(&mut Life, &mut Hero, &mut Fights)>) {
    for (mut life, mut hero, mut fights) in &mut heroes {
        if !hero.stale {
            continue;
        }
        hero.stale = false;
        let (stats, effects) = derive(&db, &hero);
        let own = db.archetypes[hero.archetype as usize].abilities.each_ref().map(|a| a.id);
        hero.params.abilities = own.map(|id| {
            // The latest choice wins when two boons want the same ability.
            let swap = |e: &Effect| match e {
                Effect::Swap(from, to) if from.id == id => Some(to.id),
                _ => None,
            };
            effects.iter().rev().find_map(swap).unwrap_or(id)
        });
        hero.params.haste = stats.factor(Stat::Haste);
        hero.params.recovery = stats.factor(Stat::Recovery);
        let gained = stats[Stat::MaxHealth] - life.max;
        life.max = stats[Stat::MaxHealth].max(1);
        if life.alive() {
            // Extra health arrives filled. Losing some never kills.
            life.now = (life.now + gained.max(0)).clamp(1, life.max);
        }
        let old = &fights.0;
        fights.0 = Arc::new(Fighter { stats, effects, ..(**old).clone() });
    }
}

#[must_use]
pub fn derive(db: &ContentDb, hero: &Hero) -> (Stats, Vec<Effect>) {
    let class = &db.archetypes[hero.archetype as usize];
    let mut stats = Stats::default();
    for (s, v) in &class.stats {
        stats[*s] += v;
    }
    for (s, v) in &class.stats_per_level {
        stats[*s] += v * (hero.level as i32 - 1);
    }
    for item in hero.gear.iter() {
        for (s, v) in item.stats(db) {
            stats[s] += v;
        }
    }
    let boons = hero
        .boons
        .iter()
        .flat_map(|(b, ranks)| (0..*ranks).flat_map(move |_| db.boons[*b as usize].effects.iter()));
    let mut effects = Vec::new();
    for e in class.gift.effects.iter().chain(hero.gear.effects(db)).chain(boons) {
        if let Effect::Stat(s, v) = e {
            stats[*s] += v;
        } else {
            effects.push(e.clone());
        }
    }
    (stats, effects)
}

#[must_use]
pub fn new_hero(
    db: &ContentDb,
    player: crate::sim::PlayerId,
    archetype: u16,
    pos: Vec2,
    weapon: Item,
) -> Hero {
    let class = &db.archetypes[archetype as usize];
    let mut gear = das_rules::items::Equipment::default();
    *gear.slot_mut(das_rules::items::Slot::Weapon) = Some(weapon);
    Hero {
        player,
        archetype,
        motor: HeroMotor::at(pos),
        params: MotorParams {
            speed: BASE_SPEED,
            haste: 1.0,
            recovery: 1.0,
            abilities: class.abilities.each_ref().map(|a| a.id),
            disabled: false,
        },
        inputs: std::collections::VecDeque::new(),
        budget: 1.0,
        last_seq: 0,
        last_buttons: 0,
        silence: 0,
        connected: true,
        level: 1,
        xp: 0,
        gear,
        bag: Vec::new(),
        boons: Vec::new(),
        offers: std::collections::VecDeque::new(),
        embers: 0,
        flasks: db.tuning.flask_charges,
        flask_progress: 0,
        healing: 0.0,
        regen: 0.0,
        saved_this_floor: false,
        downed: None,
        rescue: 0.0,
        riposte: 0.0,
        grace: 1.5,
        tally: HeroTally::default(),
        sheet_version: 1,
        stale: true,
    }
}

/// Chests, altars and stairs.
pub fn interact(world: &mut World) {
    let wanting = std::mem::take(&mut world.resource_mut::<Run>().interactions);
    for player in wanting {
        let mut heroes = world.query::<(&Hero, &Body, &Life)>();
        let Some((pos, health, max)) =
            heroes.iter(world).find(|(h, ..)| h.player == player).map(|(_, b, l)| (b.pos, l.now, l.max))
        else {
            continue;
        };
        let mut things = world.query::<(Entity, &NetId, &Body, &Interactable)>();
        let Some((e, id, at, what)) = things
            .iter(world)
            .filter(|(_, _, b, _)| b.pos.distance(pos) < REACH)
            .min_by(|a, b| a.2.pos.distance(pos).total_cmp(&b.2.pos.distance(pos)))
            .map(|(e, id, b, i)| (e, id.0, b.pos, *i))
        else {
            continue;
        };
        match what {
            Interactable::Stairs => {
                let gathered = heroes
                    .iter(world)
                    .all(|(h, b, _)| !h.connected || !h.standing() || b.pos.distance(at) < 7.0);
                if gathered {
                    world.resource_mut::<Run>().descend = true;
                } else {
                    let notice = SimEvent::Notice { player, notice: Notice::GatherParty };
                    world.resource_mut::<EventLog>().0.push(notice);
                }
            }
            Interactable::Chest { luck } => {
                let extra = world.resource_mut::<SimRng>().0.chance(0.35);
                open(world, e, id, at, u32::from(luck), 1 + u32::from(extra));
            }
            Interactable::Altar => {
                let price = (max as f32 * world.resource::<Db>().tuning.altar_blood_price) as i32;
                if health <= price {
                    let notice = SimEvent::Notice { player, notice: Notice::TooWeakForAltar };
                    world.resource_mut::<EventLog>().0.push(notice);
                    continue;
                }
                let mut lives = world.query::<(&Hero, &mut Life)>();
                for (h, mut l) in lives.iter_mut(world) {
                    if h.player == player {
                        l.now -= price;
                    }
                }
                open(world, e, id, at, 60, 1);
            }
        }
    }
}

/// Spawns loot for every connected hero and removes the container.
fn open(world: &mut World, entity: Entity, id: u32, pos: Vec2, luck: u32, count: u32) {
    let mut heroes = world.query::<&Hero>();
    let owners: Vec<_> = heroes.iter(world).filter(|h| h.connected).map(|h| h.player).collect();
    let db = world.resource::<Db>().clone();
    let depth = world.resource::<Run>().depth;
    world.resource_mut::<EventLog>().0.push(SimEvent::Opened { id, pos });
    world.despawn(entity);
    for owner in owners {
        for _ in 0..count {
            let uid = world.resource_mut::<Ids>().issue();
            let net = world.resource_mut::<Ids>().issue();
            let rng = &mut world.resource_mut::<SimRng>().0;
            // A chest is worth the detour: never plain.
            let rarity = roll_rarity(rng, luck).max(if luck > 50 { Rarity::Rare } else { Rarity::Magic });
            let level = (depth * 3 - 1 + rng.below(3)).min(200) as u8;
            let offset =
                Vec2::from_angle(rng.range_f32(0.0, std::f32::consts::TAU)) * rng.range_f32(0.6, 1.1);
            let item = roll_item(&db, rng, uid.0, level, rarity);
            world.spawn((
                net,
                Looks(EntityKind::Item(rarity)),
                Body::new(pos + offset, 0.3),
                Pickup { owner, loot: Loot::Item(item), age: 0.0 },
            ));
        }
    }
}
