//! Bots play whole runs so tuning starts from numbers rather than hunches.

use das_rules::{ContentDb, TICK_HZ};
use das_sim::{
    RunConfig, RunPhase, SimEvent, Simulation,
    bot::{Bot, BotSkill},
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// A run longer than this means the bot is lost, which is a bug to look at.
const TIME_LIMIT: u32 = TICK_HZ * 60 * 25;

#[derive(Clone)]
struct Outcome {
    archetype: u16,
    skill: usize,
    won: bool,
    lost_bot: bool,
    depth: u32,
    level: u32,
    seconds: u32,
    killer: String,
    boons: Vec<u16>,
    reactions: u32,
    items: u32,
}

const SKILLS: [(&str, BotSkill); 3] =
    [("novice", BotSkill::NOVICE), ("average", BotSkill::AVERAGE), ("expert", BotSkill::EXPERT)];

fn play(db: &Arc<ContentDb>, archetype: u16, skill: usize, seed: u64) -> Outcome {
    let mut sim = Simulation::new(db.clone(), RunConfig { seed, difficulty: 1 });
    sim.add_player(1, archetype);
    let mut bot = Bot::new(SKILLS[skill].1, seed);
    let mut boons = Vec::new();
    let mut reactions = 0;
    loop {
        let snap = sim.snapshot_for(1);
        let input = bot.think(db, sim.floor(), &snap);
        sim.push_input(1, input);
        if snap.tick.is_multiple_of(20)
            && let Some((_, sheet)) = sim.sheet_for(1)
            && let Some(c) = bot.manage(db, &snap, &sheet)
        {
            sim.command(1, c);
        }
        sim.step();
        for e in sim.drain_events() {
            match e {
                SimEvent::BoonChosen { boon, .. } => boons.push(boon),
                SimEvent::Hit { reaction: Some(_), on_hero: false, .. } => reactions += 1,
                _ => {}
            }
        }
        let timeout = snap.tick > TIME_LIMIT;
        if timeout && std::env::var_os("DAS_TRACE").is_some() {
            let at = snap.me.as_ref().map_or(glam::Vec2::ZERO, |m| m.motor.pos);
            println!(
                "{seed} class {archetype} lost at {at} depth {}\n{}\n{:?}",
                snap.depth,
                sim.floor().ascii(),
                snap.entities
            );
        }
        if snap.phase != RunPhase::Delving || timeout {
            let s = sim.summary_for(1);
            return Outcome {
                archetype,
                skill,
                won: snap.phase == RunPhase::Victory,
                lost_bot: timeout,
                depth: snap.depth,
                level: s.as_ref().map_or(0, |s| s.level),
                seconds: snap.tick / TICK_HZ,
                killer: if timeout {
                    format!("(lost, seed {seed})")
                } else {
                    s.as_ref().map_or_else(String::new, |s| s.killer.clone())
                },
                boons,
                reactions,
                items: s.map_or(0, |s| s.items),
            };
        }
    }
}

pub fn report(db: &Arc<ContentDb>, runs: u64) {
    let jobs: Vec<(u16, usize, u64)> = (0..runs)
        .flat_map(|seed| {
            (0..db.archetypes.len() as u16)
                .flat_map(move |a| (0..SKILLS.len()).map(move |s| (a, s, seed + 1000)))
        })
        .collect();
    let next = AtomicU64::new(0);
    let results = Mutex::new(Vec::new());
    let start = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(|| {
                while let Some((a, s, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
                    let outcome = play(db, *a, *s, *seed);
                    if let Ok(mut r) = results.lock() {
                        r.push(outcome);
                    }
                }
            });
        }
    });
    let results = results.into_inner().unwrap_or_default();
    println!("{} runs in {:.1}s\n", results.len(), start.elapsed().as_secs_f32());
    println!(
        "{:<14}{:<9}{:>6}{:>8}{:>8}{:>8}{:>8}{:>10}",
        "class", "skill", "wins", "floor", "level", "min", "items", "reactions"
    );
    for (i, class) in db.archetypes.iter().enumerate() {
        for (s, (skill, _)) in SKILLS.iter().enumerate() {
            let r: Vec<&Outcome> =
                results.iter().filter(|r| r.archetype as usize == i && r.skill == s).collect();
            let n = r.len().max(1) as f32;
            let mean = |f: &dyn Fn(&Outcome) -> f32| r.iter().map(|o| f(o)).sum::<f32>() / n;
            println!(
                "{:<14}{:<9}{:>5.0}%{:>8.1}{:>8.1}{:>8.1}{:>8.1}{:>10.1}",
                class.name,
                skill,
                mean(&|o| f32::from(u8::from(o.won))) * 100.0,
                mean(&|o| o.depth as f32),
                mean(&|o| o.level as f32),
                mean(&|o| o.seconds as f32 / 60.0),
                mean(&|o| o.items as f32),
                mean(&|o| o.reactions as f32),
            );
        }
    }
    let mut killers: BTreeMap<&str, u32> = BTreeMap::new();
    for r in results.iter().filter(|r| !r.won) {
        *killers.entry(&r.killer).or_default() += 1;
    }
    let mut killers: Vec<_> = killers.into_iter().collect();
    killers.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!(
        "\nkilled by: {}",
        killers.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
    );
    let lost = results.iter().filter(|r| r.lost_bot).count();
    if lost > 0 {
        println!("bots that never finished: {lost}");
    }

    println!("\nboon                 taken  win rate");
    let base = results.iter().filter(|r| r.won).count() as f32 / results.len().max(1) as f32;
    let mut rows: Vec<(&str, usize, f32)> = db
        .boons
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let with: Vec<_> = results.iter().filter(|r| r.boons.contains(&(i as u16))).collect();
            let wins = with.iter().filter(|r| r.won).count() as f32;
            (b.name.as_str(), with.len(), wins / with.len().max(1) as f32)
        })
        .collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (name, n, rate) in rows {
        println!("{name:<20}{n:>6}{:>9.0}%", rate * 100.0);
    }
    println!(
        "(average over all runs {:.0}%; later boons skew high because survivors take more)",
        base * 100.0
    );
}

/// Four heroes in the thick of it with every monster on the floor awake.
pub fn bench(db: &Arc<ContentDb>) {
    let mut sim = Simulation::new(db.clone(), RunConfig { seed: 7, difficulty: 0 });
    for p in 0..4 {
        sim.add_player(p, (p % 3) as u16);
    }
    let world = sim.world_mut();
    let mut q = world.query::<&mut das_sim::components::Monster>();
    let mut monsters = 0;
    for mut m in q.iter_mut(world) {
        m.mood = das_sim::components::Mood::Hunting;
        monsters += 1;
    }
    let mut bots: Vec<Bot> = (0..4).map(|p| Bot::new(BotSkill::EXPERT, p)).collect();
    let mut times = Vec::new();
    let mut snaps = Vec::new();
    for _ in 0..TICK_HZ * 40 {
        for (p, bot) in bots.iter_mut().enumerate() {
            let t = Instant::now();
            let snap = sim.snapshot_for(p as u64);
            snaps.push(t.elapsed());
            let input = bot.think(db, sim.floor(), &snap);
            sim.push_input(p as u64, input);
        }
        let t = Instant::now();
        sim.step();
        times.push(t.elapsed());
        sim.drain_events();
    }
    let show = |name: &str, times: &mut Vec<Duration>| {
        times.sort();
        let at = |p: f32| times[((times.len() - 1) as f32 * p) as usize].as_secs_f64() * 1e6;
        println!("{name:<22} median {:>7.1}us   p99 {:>7.1}us   worst {:>7.1}us", at(0.5), at(0.99), at(1.0));
    };
    println!("4 heroes, {monsters} monsters awake, {} ticks", times.len());
    show("tick", &mut times);
    show("snapshot per player", &mut snaps);
    println!("budget per tick        {:.0}us", 1e6 / f64::from(TICK_HZ));
}
