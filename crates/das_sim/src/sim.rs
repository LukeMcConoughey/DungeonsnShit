//! [`Simulation`]: the only door into the game world.

use crate::{
    ai,
    components::*,
    events::{EventLog, Notice, SimEvent},
    heroes,
    motor::{HERO_RADIUS, HeroMotor, InputFrame},
    snapshot::{self, EntityKind, HeroSheet, Snapshot},
    spatial::SpatialGrid,
};
use bevy_ecs::{prelude::*, schedule::SingleThreadedExecutor};
use das_rules::{
    ContentDb, Pcg32, TICK_HZ,
    content::{Brain, HazardKind},
    items::{Item, Rarity, Slot, reroll_affixes},
    stats::{Stat, Stats},
};
use das_worldgen::{Floor, Placement, generate};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

/// Stable identity of a player across reconnects.
pub type PlayerId = u64;

/// Inputs queued beyond this are a flood, not jitter.
const MAX_QUEUED_INPUTS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunConfig {
    pub seed: u64,
    /// Index into the content's difficulty list.
    pub difficulty: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunPhase {
    #[default]
    Delving,
    Victory,
    Defeat,
}

/// State of the current descent.
#[derive(Resource, Debug)]
pub struct Run {
    pub config: RunConfig,
    pub phase: RunPhase,
    pub depth: u32,
    pub tick: u32,
    pub started: u32,
    pub descend: bool,
    pub interactions: Vec<PlayerId>,
    /// Display names by net id, to say who killed you.
    pub names: HashMap<u32, String>,
    pub last_killer: String,
    pub damage_taken: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    Equip(u32),
    Unequip(Slot),
    Salvage(u32),
    /// Breaks down everything in the bag up to and including a rarity.
    SalvageUpTo(Rarity),
    Reforge(u32),
    ChooseBoon(u8),
    /// Once a run is over: go again, as this archetype.
    NewRun {
        archetype: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunSummary {
    pub phase: RunPhase,
    pub depth: u32,
    pub seconds: u32,
    pub level: u32,
    pub kills: u32,
    pub items: u32,
    pub killer: String,
}

pub struct Simulation {
    pub(crate) world: World,
    schedule: Schedule,
}

impl Simulation {
    #[must_use]
    pub fn new(db: Arc<ContentDb>, config: RunConfig) -> Self {
        let mut world = World::new();
        let floor = generate(&db.biomes[0], config.seed, 1);
        world.insert_resource(Db(db));
        world.insert_resource(Dungeon { floor, broken: Vec::new() });
        world.insert_resource(SimRng(Pcg32::new(config.seed, 77)));
        world.init_resource::<Ids>();
        world.init_resource::<Trails>();
        world.init_resource::<CastQueue>();
        world.init_resource::<HitQueue>();
        world.init_resource::<Gains>();
        world.init_resource::<Echoes>();
        world.init_resource::<Noise>();
        world.init_resource::<EventLog>();
        world.init_resource::<SpatialGrid>();
        world.insert_resource(Run {
            config,
            phase: RunPhase::Delving,
            depth: 1,
            tick: 0,
            started: 0,
            descend: false,
            interactions: Vec::new(),
            names: HashMap::new(),
            last_killer: String::new(),
            damage_taken: 0,
        });
        let mut schedule = Schedule::default();
        // One thread keeps the outcome independent of scheduling.
        schedule.set_executor(SingleThreadedExecutor::new());
        schedule.add_systems(ai::systems());
        let mut sim = Self { world, schedule };
        sim.populate_floor();
        sim
    }

    /// Advances the world by one tick.
    pub fn step(&mut self) {
        self.world.resource_mut::<Run>().tick += 1;
        self.schedule.run(&mut self.world);
        heroes::interact(&mut self.world);
        if std::mem::take(&mut self.world.resource_mut::<Run>().descend) {
            let depth = self.run().depth + 1;
            self.enter_floor(depth);
        }
        self.world.clear_trackers();
    }

    pub fn add_player(&mut self, player: PlayerId, archetype: u16) {
        if self.set_connected(player, true) {
            return;
        }
        let db = self.db();
        let archetype = archetype.min(db.archetypes.len() as u16 - 1);
        let hero = self.fresh_hero(player, archetype, &db);
        let pos = hero.motor.pos;
        let id = self.world.resource_mut::<Ids>().issue();
        let (stats, effects) = heroes::derive(&db, &hero);
        let max = stats[Stat::MaxHealth];
        let entity = self.world.spawn_empty().id();
        self.world.entity_mut(entity).insert((
            id,
            Looks(EntityKind::Hero { archetype: archetype as u8, player }),
            Body::new(pos, HERO_RADIUS),
            Life::full(max),
            Afflictions::default(),
            Fights(Arc::new(Fighter {
                entity: Some(entity),
                net_id: id.0,
                player: Some(player),
                team: Team::Heroes,
                stats,
                might: 1.0,
                effects,
            })),
            hero,
        ));
    }

    fn fresh_hero(&mut self, player: PlayerId, archetype: u16, db: &ContentDb) -> Hero {
        let weapon_name = &db.archetypes[archetype as usize].weapon;
        let base = db.bases.iter().position(|b| b.id == *weapon_name).unwrap_or(0) as u16;
        let uid = self.world.resource_mut::<Ids>().issue().0;
        let weapon =
            Item { uid, base, level: 1, rarity: Rarity::Common, affixes: vec![], legendary: None, set: None };
        let start = self.floor().start;
        let mut heroes = self.world.query::<&Hero>();
        let n = heroes.iter(&self.world).filter(|h| h.player != player).count();
        heroes::new_hero(db, player, archetype, start + party_offset(n), weapon)
    }

    /// Marks a player as present or away. Heroes of absent players stay in the
    /// world but are ignored by monsters. Returns false for unknown players.
    pub fn set_connected(&mut self, player: PlayerId, connected: bool) -> bool {
        let Some(mut hero) = self.hero_mut(player) else { return false };
        hero.connected = connected;
        hero.inputs.clear();
        hero.last_seq = 0;
        hero.grace = 2.0;
        true
    }

    pub fn remove_player(&mut self, player: PlayerId) {
        let mut q = self.world.query::<(Entity, &Hero)>();
        let found = q.iter(&self.world).find(|(_, h)| h.player == player).map(|(e, _)| e);
        if let Some(e) = found {
            self.world.despawn(e);
        }
    }

    pub fn push_input(&mut self, player: PlayerId, input: InputFrame) {
        if let Some(mut hero) = self.hero_mut(player) {
            let newest = hero.inputs.back().map_or(hero.last_seq, |i| i.seq);
            if input.seq > newest && hero.inputs.len() < MAX_QUEUED_INPUTS {
                hero.inputs.push_back(input);
            }
        }
    }

    /// Carries out a menu action. Impossible requests are ignored: the client
    /// may be out of date, and a hostile one learns nothing.
    pub fn command(&mut self, player: PlayerId, command: Command) {
        let db = self.db();
        if let Command::NewRun { archetype } = command {
            if self.run().phase != RunPhase::Delving {
                self.new_run(player, archetype.min(db.archetypes.len() as u16 - 1));
            }
            return;
        }
        let mut notes = Vec::new();
        self.world.resource_scope(|world, mut rng: Mut<SimRng>| {
            let mut q = world.query::<&mut Hero>();
            let Some(mut hero) = q.iter_mut(world).find(|h| h.player == player) else { return };
            let hero = &mut *hero;
            let find = |bag: &[Item], uid: u32| bag.iter().position(|i| i.uid == uid);
            match command {
                Command::Equip(uid) => {
                    let Some(i) = find(&hero.bag, uid) else { return };
                    let item = hero.bag.remove(i);
                    notes.push(SimEvent::Equipped { player, base: item.base, legendary: item.legendary });
                    let slot = item.slot(&db);
                    if let Some(old) = hero.gear.slot_mut(slot).replace(item) {
                        hero.bag.insert(i, old);
                    }
                }
                Command::Unequip(slot) => {
                    if hero.bag.len() >= heroes::BAG_SIZE {
                        notes.push(SimEvent::Notice { player, notice: Notice::BagFull });
                        return;
                    }
                    let Some(item) = hero.gear.slot_mut(slot).take() else { return };
                    hero.bag.push(item);
                }
                Command::Salvage(uid) => {
                    let Some(i) = find(&hero.bag, uid) else { return };
                    hero.embers += hero.bag.remove(i).salvage_value();
                }
                Command::SalvageUpTo(rarity) => {
                    let embers = &mut hero.embers;
                    hero.bag.retain(|i| {
                        let keep = i.rarity > rarity;
                        *embers += if keep { 0 } else { i.salvage_value() };
                        keep
                    });
                }
                Command::Reforge(uid) => {
                    let cost = db.tuning.reforge_cost;
                    if hero.embers < cost {
                        notes.push(SimEvent::Notice { player, notice: Notice::NotEnoughEmbers });
                        return;
                    }
                    let worn = hero.gear.0.iter_mut().flatten();
                    let Some(item) = hero.bag.iter_mut().chain(worn).find(|i| i.uid == uid) else { return };
                    if item.rarity == Rarity::Common {
                        return;
                    }
                    hero.embers -= cost;
                    reroll_affixes(&db, &mut rng.0, item);
                }
                Command::ChooseBoon(choice) => {
                    let Some(offer) = hero.offers.front() else { return };
                    let Some(boon) = offer.get(choice as usize).copied() else { return };
                    hero.offers.pop_front();
                    match hero.boons.iter_mut().find(|(b, _)| *b == boon) {
                        Some((_, ranks)) => *ranks += 1,
                        None => hero.boons.push((boon, 1)),
                    }
                    notes.push(SimEvent::BoonChosen { player, boon });
                }
                Command::NewRun { .. } => {}
            }
            hero.touch();
        });
        self.world.resource_mut::<EventLog>().0.append(&mut notes);
    }

    fn new_run(&mut self, chooser: PlayerId, archetype: u16) {
        let db = self.db();
        let seed = {
            let rng = &mut self.world.resource_mut::<SimRng>().0;
            u64::from(rng.next_u32()) << 32 | u64::from(rng.next_u32())
        };
        let mut q = self.world.query::<(&Hero, &NetId)>();
        let players: Vec<(PlayerId, u16, bool)> = q
            .iter(&self.world)
            .map(|(h, _)| (h.player, if h.player == chooser { archetype } else { h.archetype }, h.connected))
            .collect();
        for (p, ..) in &players {
            self.remove_player(*p);
        }
        {
            let mut run = self.world.resource_mut::<Run>();
            run.config.seed = seed;
            run.phase = RunPhase::Delving;
            run.started = run.tick;
            run.last_killer.clear();
            run.damage_taken = 0;
        }
        self.enter_floor(1);
        for (p, a, connected) in players {
            if connected {
                self.add_player(p, a.min(db.archetypes.len() as u16 - 1));
            }
        }
    }

    /// Starts further down. For practice and testing.
    pub fn skip_to(&mut self, depth: u32) {
        let last = self.db().biomes[0].floors;
        self.enter_floor(depth.clamp(1, last));
    }

    fn enter_floor(&mut self, depth: u32) {
        let db = self.db();
        let mut q = self.world.query_filtered::<Entity, (With<NetId>, Without<Hero>)>();
        let old: Vec<Entity> = q.iter(&self.world).collect();
        for e in old {
            self.world.despawn(e);
        }
        let seed = self.run().config.seed;
        let floor = generate(&db.biomes[0], seed, depth);
        let start = floor.start;
        self.world.insert_resource(Dungeon { floor, broken: Vec::new() });
        self.world.insert_resource(Echoes::default());
        self.world.resource_mut::<Run>().depth = depth;
        self.world.resource_mut::<Run>().names.clear();
        self.world.resource_mut::<Trails>().0.clear();
        self.world.resource_mut::<CastQueue>().0.clear();
        self.world.resource_mut::<Noise>().0.clear();
        let mut heroes = self.world.query::<(&mut Hero, &mut Body, &mut Life, &mut Afflictions)>();
        for (n, (mut hero, mut body, mut life, mut ails)) in heroes.iter_mut(&mut self.world).enumerate() {
            let pos = start + party_offset(n);
            hero.motor = HeroMotor { focus: hero.motor.focus, dread: hero.motor.dread, ..HeroMotor::at(pos) };
            hero.saved_this_floor = false;
            if !hero.standing() || !life.alive() {
                heroes::revive(&mut hero, &mut life, &mut ails, 0.5);
            }
            hero.grace = 1.5;
            body.pos = pos;
        }
        self.world.resource_mut::<EventLog>().0.push(SimEvent::FloorEntered { depth });
        self.populate_floor();
    }

    fn populate_floor(&mut self) {
        let db = self.db();
        let biome = &db.biomes[0];
        let floor = self.floor().clone();
        let mut ids = std::mem::take(&mut *self.world.resource_mut::<Ids>());
        let run = self.world.remove_resource::<Run>();
        let Some(run) = run else { return };
        let mut commands = self.world.commands();
        let neutral = Fights(Arc::new(Fighter::neutral(floor_might(&db, run.depth))));
        if floor.depth < biome.floors {
            commands.spawn((
                ids.issue(),
                Looks(EntityKind::Stairs),
                Body::new(floor.exit, 1.0),
                Interactable::Stairs,
            ));
        }
        for p in &floor.placements {
            match *p {
                Placement::Monster { kind, pos, elite, pack } => {
                    spawn_monster(&mut commands, &db, &run, &mut ids, kind, pos, elite, false, pack);
                }
                Placement::Boss { kind, pos } => {
                    spawn_monster(&mut commands, &db, &run, &mut ids, kind, pos, false, false, u16::MAX);
                }
                Placement::Hazard { index, pos } => {
                    let def = &biome.hazards[index as usize];
                    let id = ids.issue();
                    match def.kind {
                        HazardKind::Barrel => commands.spawn((
                            id,
                            Looks(EntityKind::Barrel(index)),
                            Body::new(pos, 0.45),
                            Life::full(12),
                            Afflictions::default(),
                            neutral.clone(),
                            Volatile { ability: def.ability.id },
                        )),
                        HazardKind::Trap => commands.spawn((
                            id,
                            Looks(EntityKind::Trap(index)),
                            Body::new(pos, 0.7),
                            neutral.clone(),
                            Trap { ability: def.ability.id, rearm: 0.0 },
                        )),
                    };
                }
                Placement::Chest { pos, luck } => {
                    commands.spawn((
                        ids.issue(),
                        Looks(EntityKind::Chest),
                        Body::new(pos, 0.6),
                        Interactable::Chest { luck },
                    ));
                }
                Placement::Altar { pos } => {
                    commands.spawn((
                        ids.issue(),
                        Looks(EntityKind::Altar),
                        Body::new(pos, 0.8),
                        Interactable::Altar,
                    ));
                }
                Placement::Inscription { index, pos } => {
                    commands.spawn((ids.issue(), Looks(EntityKind::Inscription(index)), Body::new(pos, 0.6)));
                }
            }
        }
        self.world.flush();
        let mut named = self.world.query::<(&NetId, &Monster)>();
        let mut run = run;
        for (id, m) in named.iter(&self.world) {
            run.names.insert(id.0, db.monsters[m.kind as usize].name.clone());
        }
        self.world.insert_resource(run);
        self.world.insert_resource(ids);
    }

    #[must_use]
    pub fn db(&self) -> Arc<ContentDb> {
        self.world.resource::<Db>().0.clone()
    }

    #[must_use]
    pub fn run(&self) -> &Run {
        self.world.resource::<Run>()
    }

    #[must_use]
    pub fn floor(&self) -> &Floor {
        &self.world.resource::<Dungeon>().floor
    }

    #[must_use]
    pub fn broken_walls(&self) -> &[IVec2] {
        &self.world.resource::<Dungeon>().broken
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.world.resource_mut::<EventLog>().0)
    }

    /// What one player is allowed to see right now.
    pub fn snapshot_for(&mut self, player: PlayerId) -> Snapshot {
        snapshot::capture(&mut self.world, player)
    }

    /// Slow-changing character data, and the version it was taken at.
    pub fn sheet_for(&mut self, player: PlayerId) -> Option<(u32, HeroSheet)> {
        let mut q = self.world.query::<(&Hero, &Fights)>();
        q.iter(&self.world).find(|(h, _)| h.player == player).map(|(h, f)| {
            let sheet = HeroSheet {
                archetype: h.archetype,
                gear: h.gear.clone(),
                bag: h.bag.clone(),
                boons: h.boons.clone(),
                offer: h.offers.front().copied(),
                offers_waiting: h.offers.len() as u8,
                stats: f.0.stats.clone(),
            };
            (h.sheet_version, sheet)
        })
    }

    #[must_use]
    pub fn sheet_version(&mut self, player: PlayerId) -> Option<u32> {
        self.hero_mut(player).map(|h| h.sheet_version)
    }

    pub fn summary_for(&mut self, player: PlayerId) -> Option<RunSummary> {
        let run = self.run();
        let (phase, depth) = (run.phase, run.depth);
        let seconds = (run.tick - run.started) / TICK_HZ;
        let killer = run.last_killer.clone();
        self.hero_mut(player).map(|h| RunSummary {
            phase,
            depth,
            seconds,
            level: h.level,
            kills: h.tally.kills,
            items: h.tally.items,
            killer,
        })
    }

    fn hero_mut(&mut self, player: PlayerId) -> Option<Mut<'_, Hero>> {
        let mut q = self.world.query::<&mut Hero>();
        q.iter_mut(&mut self.world).find(|h| h.player == player)
    }

    /// Direct world access for tests and tools.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
}

fn party_offset(n: usize) -> Vec2 {
    if n == 0 { Vec2::ZERO } else { Vec2::from_angle(n as f32 * 1.57) * 1.1 }
}

fn floor_might(db: &ContentDb, depth: u32) -> f32 {
    1.0 + db.tuning.floor_damage_growth * (depth - 1) as f32
}

pub fn spawn_monster(
    commands: &mut Commands,
    db: &ContentDb,
    run: &Run,
    ids: &mut Ids,
    kind: u16,
    pos: Vec2,
    elite: bool,
    hollow: bool,
    pack: u16,
) {
    let def = &db.monsters[kind as usize];
    let difficulty = &db.tuning.difficulties[run.config.difficulty as usize % db.tuning.difficulties.len()];
    let growth = 1.0 + db.tuning.floor_health_growth * (run.depth - 1) as f32;
    let bulk = if elite { 1.8 } else { 1.0 } * if hollow { 0.6 } else { 1.0 };
    let max = (def.health as f32 * growth * bulk * difficulty.monster_health).max(1.0) as i32;
    let mut stats = Stats::default();
    stats[Stat::MaxHealth] = max;
    stats[Stat::Defence] = def.defence + run.depth as i32 - 1;
    stats[Stat::Accuracy] = def.accuracy + run.depth as i32 - 1;
    if elite {
        stats[Stat::Haste] = 15;
        stats[Stat::MoveSpeed] = 12;
    }
    let id = ids.issue();
    // The boss is quite special enough already.
    let title = if elite && def.brain != Brain::Boss { (id.0 as usize * 7) % db.elites.len() + 1 } else { 0 };
    let power = title.checked_sub(1).map(|i| &db.elites[i]);
    for (s, v) in power.iter().flat_map(|p| &p.stats) {
        stats[*s] += v;
    }
    let mut e = commands.spawn_empty();
    let entity = e.id();
    e.insert((
        id,
        Looks(EntityKind::Monster(kind)),
        Body::new(pos, def.radius * if elite { 1.15 } else { 1.0 }),
        Life::full(max),
        Afflictions::default(),
        Fights(Arc::new(Fighter {
            entity: Some(entity),
            net_id: id.0,
            player: None,
            team: Team::Monsters,
            stats,
            might: floor_might(db, run.depth) * difficulty.monster_damage * if elite { 1.25 } else { 1.0 },
            effects: power.map_or_else(Vec::new, |p| p.effects.clone()),
        })),
        Monster {
            kind,
            mood: if hollow { Mood::Recovering { left: 0.7 } } else { Mood::Asleep },
            // Staggered so a pack does not swing in unison.
            cooldowns: def
                .attacks
                .iter()
                .enumerate()
                .map(|(i, _)| 0.2 + (id.0 % 5) as f32 * 0.12 + i as f32)
                .collect(),
            pack,
            elite,
            title: title as u8,
            pulse: 1.5,
            poise: 0.0,
            steady: 0.0,
            hollow,
            target: None,
            aim: pos,
            flank: if id.0.is_multiple_of(2) { 1.0 } else { -1.0 },
            harried: 0,
            sprint: 0.0,
            raised: 0,
            stage: 0,
        },
    ));
}
