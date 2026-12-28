//! Staged fights that pin down the rules the design depends on. Each empties
//! the first floor, puts exactly what it needs beside the hero, and plays.

use crate::{
    Command, EntityKind, InputFrame, SimEvent, Simulation,
    components::*,
    events::Notice,
    motor::Buttons,
    sim::{Run, RunConfig, RunPhase, spawn_monster},
};
use bevy_ecs::{prelude::*, world::CommandQueue};
use das_rules::{
    ContentDb, Pcg32, TICK_HZ,
    effects::Status,
    items::{Rarity, roll_item},
};
use glam::Vec2;
use std::sync::{Arc, LazyLock};

static DB: LazyLock<Arc<ContentDb>> =
    LazyLock::new(|| Arc::new(ContentDb::embedded().unwrap_or_else(|e| panic!("{e}"))));

const ME: u64 = 1;

struct Stage {
    sim: Simulation,
    seen: Vec<SimEvent>,
    seq: u32,
}

impl Stage {
    fn new(db: Arc<ContentDb>, seed: u64, class: u16) -> Self {
        let mut sim = Simulation::new(db, RunConfig { seed, difficulty: 1 });
        let mut q = sim.world.query_filtered::<Entity, With<NetId>>();
        let all: Vec<_> = q.iter(&sim.world).collect();
        for e in all {
            sim.world.despawn(e);
        }
        sim.add_player(ME, class);
        Self { sim, seen: Vec::new(), seq: 0 }
    }

    fn hero_pos(&mut self) -> Vec2 {
        self.hero(|h, _| h.motor.pos)
    }

    fn hero<T>(&mut self, f: impl FnOnce(&mut Hero, &mut Life) -> T) -> T {
        let mut q = self.sim.world.query::<(&mut Hero, &mut Life)>();
        let (mut h, mut l) = q.iter_mut(&mut self.sim.world).find(|(h, _)| h.player == ME).expect("hero");
        f(&mut h, &mut l)
    }

    fn monster(&mut self, id: &str, offset: Vec2, statuses: &[Status]) -> Entity {
        let db = self.sim.db();
        let kind = db.monsters.iter().position(|m| m.id == id).expect("known monster") as u16;
        let pos = self.hero_pos() + offset;
        let world = &mut self.sim.world;
        let mut queue = CommandQueue::default();
        world.resource_scope(|world, mut ids: Mut<Ids>| {
            let mut commands = Commands::new(&mut queue, world);
            spawn_monster(&mut commands, &db, world.resource::<Run>(), &mut ids, kind, pos, false, false, 0);
        });
        queue.apply(world);
        let mut q = world.query_filtered::<Entity, With<Monster>>();
        let e = q.iter(world).max_by_key(|e| world.get::<NetId>(*e).map(|n| n.0)).expect("spawned");
        for s in statuses {
            world.get_mut::<Afflictions>(e).expect("afflictions").left[*s as usize] = 9.0;
        }
        e
    }

    fn life(&self, e: Entity) -> Option<&Life> {
        self.sim.world.get::<Life>(e)
    }

    fn has(&self, e: Entity, s: Status) -> bool {
        self.sim.world.get::<Afflictions>(e).is_some_and(|a| a.has(s))
    }

    /// The hero casts an ability at a point, with no wind-up or cost.
    fn cast(&mut self, ability: &str, at: Vec2) {
        let ability = self.sim.db().ability_id(ability).expect("known ability");
        let pos = self.hero_pos();
        let mut q = self.sim.world.query_filtered::<&Fights, With<Hero>>();
        let by = q.iter(&self.sim.world).next().expect("fighter").0.clone();
        let cast = Cast { by, ability, pos, dir: (at - pos).normalize_or(Vec2::X), aim: at, depth: 0 };
        self.sim.world.resource_mut::<CastQueue>().0.push(cast);
    }

    fn run(&mut self, seconds: f32, movement: Vec2, buttons: u8) {
        for _ in 0..(seconds * TICK_HZ as f32) as u32 {
            self.seq += 1;
            self.sim.push_input(ME, InputFrame::new(self.seq, movement, Vec2::X * 3.0, buttons));
            self.sim.step();
            self.seen.extend(self.sim.drain_events());
        }
    }

    fn wait(&mut self, seconds: f32) {
        self.run(seconds, Vec2::ZERO, 0);
    }

    fn reaction_seen(&self, name: &str) -> bool {
        self.seen.iter().any(|e| match e {
            SimEvent::Hit { reaction: Some(r), .. } => DB.reactions[*r as usize].name == name,
            _ => false,
        })
    }
}

fn stage(class: u16) -> Stage {
    Stage::new(DB.clone(), 11, class)
}

#[test]
fn fire_sets_off_oil_and_catches_the_neighbours() {
    let mut s = stage(1);
    let oiled = s.monster("tomb_knight", Vec2::new(3.0, 0.0), &[Status::Oiled]);
    let beside = s.monster("tomb_knight", Vec2::new(3.0, 1.6), &[]);
    let at = s.hero_pos() + Vec2::new(3.0, 0.0);
    s.cast("ember", at);
    s.wait(0.6);
    assert!(s.reaction_seen("Conflagration"));
    assert!(!s.has(oiled, Status::Oiled), "the oil burns away");
    assert!(s.life(beside).is_some_and(|l| l.now < l.max), "the blast reaches the next one");
}

#[test]
fn chilling_twice_freezes_and_a_blow_shatters() {
    let mut s = stage(0);
    let e = s.monster("skeleton", Vec2::new(1.2, 0.0), &[Status::Chilled]);
    let at = s.hero_pos() + Vec2::X;
    s.cast("winters_oath", at);
    s.wait(0.05);
    // The ring may already have killed it; if not, it must now be ice.
    if s.life(e).is_some_and(Life::alive) {
        assert!(s.has(e, Status::Frozen));
        s.cast("cleave", at);
        s.wait(0.1);
        assert!(s.reaction_seen("Shatter"));
    }
    assert!(s.reaction_seen("Deep Freeze"));
}

#[test]
fn storm_leaps_between_the_soaked() {
    let mut s = stage(1);
    let wet = [Status::Soaked];
    s.monster("tomb_knight", Vec2::new(4.0, 0.0), &wet);
    let far = s.monster("tomb_knight", Vec2::new(4.0, 3.6), &wet);
    let at = s.hero_pos() + Vec2::new(4.0, -1.5);
    s.cast("stormcall", at);
    s.wait(0.8);
    assert!(s.reaction_seen("Conduct"));
    assert!(s.life(far).is_some_and(|l| l.now < l.max), "out of the strike's reach, but not the arc's");
}

#[test]
fn dodging_passes_through_a_blow_that_standing_still_does_not() {
    let hurt = |dodge: bool| {
        let mut s = stage(0);
        s.hero(|h, l| {
            h.grace = 0.0;
            l.max = 100_000;
            l.now = l.max;
        });
        s.monster("tomb_knight", Vec2::new(1.8, 0.0), &[]);
        let mut worst = 0;
        for _ in 0..(6 * TICK_HZ) {
            // Dodge towards the attacker, just before the blow lands.
            let mut q = s.sim.world.query::<&Monster>();
            let landing =
                q.iter(&s.sim.world).any(|m| matches!(m.mood, Mood::Winding { left, .. } if left < 0.12));
            let buttons = if dodge && landing { Buttons::DODGE } else { 0 };
            s.run(1.01 / TICK_HZ as f32, Vec2::ZERO, buttons);
            worst = s.hero(|_, l| l.max - l.now).max(worst);
        }
        let evaded = s.seen.iter().any(|e| matches!(e, SimEvent::Evaded { .. }));
        (worst, evaded)
    };
    let (standing, _) = hurt(false);
    let (dodging, evaded) = hurt(true);
    assert!(standing > 0);
    assert!(evaded, "a timed dodge is recognised");
    assert!(dodging < standing);
}

#[test]
fn a_lethal_blow_asks_for_one_death_save_per_floor() {
    let (mut saved, mut lost) = (0, 0);
    for seed in 0..40 {
        let mut s = Stage::new(DB.clone(), seed, 0);
        s.hero(|_, l| l.now = 0);
        s.wait(0.1);
        let (roll, needed, ok) = s
            .seen
            .iter()
            .find_map(|e| match e {
                SimEvent::DeathSave { roll, needed, saved, .. } => Some((*roll, *needed, *saved)),
                _ => None,
            })
            .expect("rolled");
        assert_eq!(ok, roll >= needed);
        if !ok {
            lost += 1;
            assert_eq!(s.sim.run().phase, RunPhase::Defeat);
            continue;
        }
        saved += 1;
        assert!(s.hero(|_, l| l.alive()));
        s.seen.clear();
        s.hero(|_, l| l.now = 0);
        s.wait(0.1);
        assert!(!s.seen.iter().any(|e| matches!(e, SimEvent::DeathSave { .. })), "only one chance");
        assert_eq!(s.sim.run().phase, RunPhase::Defeat);
    }
    assert!(saved > 5 && lost > 5, "a DC of 10 should go both ways: {saved} to {lost}");
}

#[test]
fn death_saves_can_be_switched_off() {
    let mut db = (**DB).clone();
    db.tuning.modules.death_saves = false;
    let mut s = Stage::new(Arc::new(db), 3, 0);
    s.hero(|_, l| l.now = 0);
    s.wait(0.1);
    assert!(!s.seen.iter().any(|e| matches!(e, SimEvent::DeathSave { .. })));
    assert_eq!(s.sim.run().phase, RunPhase::Defeat);
}

#[test]
fn a_downed_hero_is_raised_by_a_friend_standing_near() {
    let mut s = stage(0);
    s.sim.add_player(2, 1);
    s.hero(|h, l| {
        h.saved_this_floor = true;
        l.now = 0;
    });
    s.wait(0.1);
    assert!(s.hero(|h, _| !h.standing()));
    assert_eq!(s.sim.run().phase, RunPhase::Delving, "the run goes on while anyone stands");
    let pos = s.hero_pos();
    let mut q = s.sim.world.query::<(&mut Hero, &mut Body)>();
    for (mut h, mut b) in q.iter_mut(&mut s.sim.world) {
        if h.player == 2 {
            h.motor.pos = pos + Vec2::X * 0.9;
            b.pos = h.motor.pos;
        }
    }
    s.wait(5.0);
    assert!(s.hero(|h, l| h.standing() && l.alive()));
}

#[test]
fn a_chest_pays_every_hero_and_nobody_sees_anothers_share() {
    let mut s = stage(0);
    s.sim.add_player(2, 1);
    let pos = s.hero_pos();
    let id = s.sim.world.resource_mut::<Ids>().issue();
    s.sim.world.spawn((
        id,
        Looks(EntityKind::Chest),
        Body::new(pos + Vec2::Y, 0.6),
        Interactable::Chest { luck: 50 },
    ));
    s.run(0.05, Vec2::ZERO, Buttons::INTERACT);
    let mut q = s.sim.world.query::<&Pickup>();
    let owned = |p| q.iter(&s.sim.world).filter(|x| x.owner == p).count();
    let shares: Vec<usize> = [ME, 2].map(owned).into();
    assert!(shares.iter().all(|n| *n > 0), "{shares:?}");
    let items = |snap: crate::Snapshot| {
        snap.entities.iter().filter(|e| matches!(e.kind, EntityKind::Item(_))).count()
    };
    let (mine, theirs) = (items(s.sim.snapshot_for(ME)), items(s.sim.snapshot_for(2)));
    assert_eq!(vec![mine, theirs], shares);
}

#[test]
fn stairs_wait_for_the_whole_party() {
    let mut s = stage(0);
    s.sim.add_player(2, 0);
    let pos = s.hero_pos();
    let id = s.sim.world.resource_mut::<Ids>().issue();
    s.sim.world.spawn((id, Looks(EntityKind::Stairs), Body::new(pos + Vec2::Y, 0.9), Interactable::Stairs));
    let place = |s: &mut Stage, to: Vec2| {
        let mut q = s.sim.world.query::<(&mut Hero, &mut Body)>();
        for (mut h, mut b) in q.iter_mut(&mut s.sim.world).filter(|(h, _)| h.player == 2) {
            h.motor.pos = to;
            b.pos = to;
        }
        s.wait(0.05);
    };
    let far = s.sim.floor().exit;
    place(&mut s, far);
    s.run(0.05, Vec2::ZERO, Buttons::INTERACT);
    assert!(s.seen.iter().any(|e| matches!(e, SimEvent::Notice { notice: Notice::GatherParty, .. })));
    assert_eq!(s.sim.run().depth, 1);
    place(&mut s, pos);
    s.run(0.05, Vec2::ZERO, Buttons::INTERACT);
    assert_eq!(s.sim.run().depth, 2);
}

#[test]
fn gear_changes_the_hero_and_reforging_costs_embers() {
    let mut s = stage(0);
    let mut rng = Pcg32::new(5, 5);
    let item = roll_item(&DB, &mut rng, 9_999, 5, Rarity::Rare);
    let slot = item.slot(&DB);
    s.hero(|h, _| h.bag.push(item.clone()));
    let before = s.sim.sheet_for(ME).expect("sheet").1.stats;
    s.sim.command(ME, Command::Equip(9_999));
    s.wait(0.05);
    let sheet = s.sim.sheet_for(ME).expect("sheet").1;
    assert_eq!(sheet.gear.get(slot).map(|i| i.uid), Some(9_999));
    assert_ne!(sheet.stats, before);

    s.sim.command(ME, Command::Reforge(9_999));
    s.wait(0.05);
    assert!(s.seen.iter().any(|e| matches!(e, SimEvent::Notice { notice: Notice::NotEnoughEmbers, .. })));
    s.hero(|h, _| h.embers = 25);
    s.sim.command(ME, Command::Reforge(9_999));
    assert_eq!(s.hero(|h, _| h.embers), 25 - DB.tuning.reforge_cost);

    // Asking for things that do not exist changes nothing.
    for c in
        [Command::Equip(1), Command::Salvage(77), Command::ChooseBoon(9), Command::NewRun { archetype: 2 }]
    {
        s.sim.command(ME, c);
    }
    assert_eq!(s.hero(|h, _| h.embers), 25 - DB.tuning.reforge_cost);
    assert_eq!(s.sim.run().depth, 1);
}

#[test]
fn the_same_seed_and_inputs_replay_exactly() {
    let play = || {
        let mut sim = Simulation::new(DB.clone(), RunConfig { seed: 77, difficulty: 2 });
        sim.add_player(ME, 1);
        for seq in 1..900 {
            let angle = seq as f32 * 0.02;
            let input =
                InputFrame::new(seq, Vec2::from_angle(angle), Vec2::from_angle(angle * 3.0) * 5.0, 0b1111);
            sim.push_input(ME, input);
            sim.step();
        }
        (sim.drain_events(), sim.snapshot_for(ME))
    };
    assert_eq!(play(), play());
}

/// Wears a tomb knight down until its poise gives.
fn stagger(s: &mut Stage) -> Entity {
    let knight = s.monster("tomb_knight", Vec2::new(1.6, 0.0), &[]);
    s.sim.world.get_mut::<Life>(knight).expect("alive").now = 5000;
    s.sim.world.get_mut::<Life>(knight).expect("alive").max = 5000;
    for _ in 0..40 {
        if s.has(knight, Status::Staggered) {
            break;
        }
        let at = s.hero_pos() + Vec2::X;
        s.cast("backhand", at);
        s.wait(0.05);
    }
    assert!(s.has(knight, Status::Staggered), "enough blows break anyone's poise");
    knight
}

#[test]
fn a_finisher_executes_the_staggered_and_only_once() {
    let mut s = stage(0);
    let knight = stagger(&mut s);
    let executions = |s: &Stage| s.seen.iter().filter(|e| matches!(e, SimEvent::Executed { .. })).count();
    assert_eq!(executions(&s), 0, "ordinary blows do not execute");
    let at = s.hero_pos() + Vec2::X;
    s.cast("hewing_blow", at);
    s.wait(0.05);
    assert_eq!(executions(&s), 1);
    assert!(!s.has(knight, Status::Staggered));
    s.cast("hewing_blow", at);
    s.wait(0.05);
    assert_eq!(executions(&s), 1);
    assert!(!s.has(knight, Status::Staggered), "it cannot be staggered again straight away");
}

#[test]
fn a_perfect_dodge_makes_the_next_blow_a_certain_critical() {
    let mut perfect = false;
    // The blow has to land in the first moments of the dodge.
    for lead in 4..20 {
        let mut s = stage(0);
        s.hero(|h, l| {
            h.grace = 0.0;
            l.max = 100_000;
            l.now = l.max;
        });
        let knight = s.monster("tomb_knight", Vec2::new(1.8, 0.0), &[]);
        for _ in 0..(4 * TICK_HZ) {
            let near = s.sim.world.get::<Monster>(knight).is_some_and(|m| match m.mood {
                Mood::Winding { left, .. } => left < lead as f32 / 60.0,
                _ => false,
            });
            s.run(1.0 / 60.0, if near { Vec2::X } else { Vec2::ZERO }, if near { Buttons::DODGE } else { 0 });
            if s.seen.iter().any(|e| matches!(e, SimEvent::Perfect { .. })) {
                perfect = true;
                break;
            }
        }
        if !perfect {
            continue;
        }
        assert!(s.hero(|h, _| h.riposte) > 0.0);
        s.seen.clear();
        let at = s.sim.world.get::<Body>(knight).expect("alive").pos;
        s.cast("cleave", at);
        s.wait(0.05);
        assert!(
            s.seen
                .iter()
                .any(|e| matches!(e, SimEvent::Hit { grade: crate::events::HitGrade::Critical, .. }))
        );
        assert!(s.hero(|h, _| h.riposte) <= 0.0, "spent");
        break;
    }
    assert!(perfect, "no dodge slipped the blow");
}

#[test]
fn a_boon_can_replace_an_ability() {
    let mut s = stage(0);
    let boon = DB.boons.iter().position(|b| b.id == "earthsplitter").expect("known boon") as u16;
    s.hero(|h, _| h.boons.push((boon, 1)));
    let mut q = s.sim.world.query::<&mut Hero>();
    q.iter_mut(&mut s.sim.world).for_each(|mut h| h.stale = true);
    s.wait(0.05);
    let split = DB.ability_id("earthsplitter").expect("known ability");
    assert_eq!(s.hero(|h, _| h.params.abilities[1]), split);
    // The crack reaches further than any swing.
    let far = s.monster("tomb_knight", Vec2::new(6.5, 0.0), &[]);
    let at = s.hero_pos() + Vec2::X * 6.0;
    s.cast("earthsplitter", at);
    s.wait(0.7);
    assert!(s.life(far).is_some_and(|l| l.now < l.max));
}
