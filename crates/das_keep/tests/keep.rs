//! The rules, played from outside like the client does.

use das_keep::{
    Charter, Command, Event, Follower, Ground, Keep, KeepDef, Kind, Outcome, Plan, Room, Side, Spell, Trap,
    What,
    auto::Auto,
    map::{Dungeon, between, middle, square},
};
use glam::{IVec2, Vec2};
use std::sync::Arc;

fn keep(seed: u64) -> Keep {
    Keep::new(Arc::new(KeepDef::embedded().expect("content")), seed)
}

fn run(k: &mut Keep, seconds: f32) -> Vec<Event> {
    let until = k.time + seconds;
    let mut seen = Vec::new();
    while k.time < until && k.outcome == Outcome::Going {
        k.step();
        seen.extend(k.drain_events());
    }
    seen
}

/// A square of floor below the heart, given for nothing.
fn hall(k: &mut Keep, seconds: f32) -> (IVec2, IVec2) {
    let (a, b) = (k.map.heart + IVec2::new(-2, 3), k.map.heart + IVec2::new(2, 6));
    k.command(Command::Dig { from: a, to: b, on: true });
    run(k, seconds);
    (a, b)
}

#[test]
fn every_dungeon_can_be_won() {
    let def = KeepDef::embedded().expect("content");
    for (seed, land) in (0..180).zip(def.lands.iter().cycle()) {
        let d = Dungeon::generate(seed, def.seam_gold, &land.terrain);
        assert_eq!(d.gates.len(), land.terrain.gates as usize);
        assert_eq!(d.count(Ground::Heart), 9);
        assert_eq!(d.count(Ground::Portal), 9, "seed {seed}");
        assert_eq!(d.count(Ground::Gate), land.terrain.gates, "seed {seed}");
        let near = square(d.heart, 11).filter(|t| d.ground(*t) == Ground::Gold).count();
        assert!(near >= 8, "seed {seed} starts poor: {near}");
        // Flood through anything that can be walked or dug.
        let mut seen = vec![d.heart + IVec2::new(0, 2)];
        let mut at = 0;
        while at < seen.len() {
            for o in das_keep::map::SIDES {
                let t = seen[at] + o;
                let g = d.ground(t);
                if (g.open() || g.diggable()) && !seen.contains(&t) {
                    seen.push(t);
                }
            }
            at += 1;
        }
        assert!(seen.contains(&d.portal), "seed {seed}: no way to the portal");
        assert!(d.gates.iter().all(|g| seen.contains(g)), "seed {seed}: no way to a gate");
    }
}

#[test]
fn imps_dig_what_is_marked_claim_it_and_brick_it_up() {
    let mut k = keep(3);
    let (a, b) = hall(&mut k, 70.0);
    assert!(
        between(a, b).filter(|t| k.map.ground(*t).yours()).count() >= 16,
        "most of the hall should be dug and claimed"
    );
    run(&mut k, 60.0);
    assert!(k.map.count(Ground::Wall) > 5, "bare earth should be bricked up");
}

#[test]
fn gold_ends_up_in_the_treasury_and_none_is_lost() {
    let mut k = keep(5);
    let seams = |k: &Keep| {
        Dungeon::tiles().filter(|t| k.map.ground(*t) == Ground::Gold).map(|t| k.map.get(t).gold).sum::<u32>()
    };
    let before = k.gold();
    let whole = before + seams(&k);
    // Everything between the heart and the nearest seam.
    let gold = Dungeon::tiles()
        .filter(|t| k.map.ground(*t) == Ground::Gold)
        .min_by_key(|t| (*t - k.map.heart).length_squared())
        .expect("gold");
    k.command(Command::Dig { from: k.map.heart, to: gold, on: true });
    run(&mut k, 120.0);
    assert!(k.gold() > before, "nothing was mined");
    let carried: u32 = k.units.iter().map(|u| u.load).sum();
    assert_eq!(whole, k.gold() + seams(&k) + carried);
}

#[test]
fn rooms_cost_gold_and_need_floor() {
    let mut k = keep(3);
    let (a, b) = hall(&mut k, 80.0);
    let gold = k.gold();
    let (cost, n) = k.quote(Room::Lair, a, b);
    assert!(n > 0);
    k.command(Command::Build { room: Room::Lair, from: a, to: b });
    assert_eq!(k.gold(), gold - cost);
    assert_eq!(k.tiles_of(Room::Lair), n);
    k.command(Command::Sell { from: a, to: b });
    assert_eq!(k.tiles_of(Room::Lair), 0);
    assert_eq!(k.gold(), gold - cost + n * (cost / n / 2));
    // Not known yet, so not built.
    k.command(Command::Build { room: Room::Torture, from: a, to: b });
    assert_eq!(k.tiles_of(Room::Torture), 0);
}

#[test]
fn a_longer_charge_costs_more_and_does_more() {
    let hurt = |level: u8| {
        let mut k = keep(9);
        k.known.push(What::Spell(Spell::Bolt));
        k.mana = 1000.0;
        let at = middle(k.map.portal);
        for i in 0..5 {
            k.spawn(Kind::Warden, Side::Heroes, at + Vec2::from_angle(i as f32) * 0.8, 1);
        }
        let mana = k.mana;
        k.command(Command::Cast { spell: Spell::Bolt, level, at });
        let harm: f32 =
            k.units.iter().filter(|u| u.side == Side::Heroes).map(|u| u.max_health - u.health).sum();
        (mana - k.mana, harm)
    };
    let (one, two, three) = (hurt(1), hurt(2), hurt(3));
    assert!(one.0 < two.0 && two.0 < three.0, "{one:?} {two:?} {three:?}");
    assert!(one.1 < two.1 && two.1 < three.1, "{one:?} {two:?} {three:?}");
}

#[test]
fn a_charge_you_cannot_pay_for_does_nothing() {
    let mut k = keep(9);
    k.mana = 1.0;
    let imps = k.imps();
    let at = middle(k.map.heart + IVec2::new(0, 2));
    k.command(Command::Cast { spell: Spell::Imp, level: 3, at });
    assert_eq!(k.imps(), imps);
    assert!((k.mana - 1.0).abs() < 1e-6);
}

#[test]
fn the_hand_carries_and_drops_only_on_your_ground() {
    let mut k = keep(4);
    let id = k.units[0].id;
    k.command(Command::Grab(id));
    assert!(k.unit(id).is_some_and(das_keep::Unit::held));
    k.command(Command::Drop(middle(k.map.portal)));
    assert_eq!(k.hand, [id], "the portal is not yours");
    let at = middle(k.map.heart + IVec2::new(2, 0));
    k.command(Command::Drop(at));
    assert!(k.hand.is_empty());
    assert_eq!(k.unit(id).map(|u| u.pos), Some(at));
    // A whole handful at once, and nobody on top of anybody.
    let all: Vec<u32> = k.units.iter().map(|u| u.id).collect();
    for id in &all {
        k.command(Command::Grab(*id));
    }
    assert!(k.hand.len() > 2);
    k.command(Command::Empty(at));
    assert!(k.hand.is_empty());
    let there: Vec<_> = all.iter().filter_map(|id| k.unit(*id)).map(|u| u.pos).collect();
    assert!(there.iter().enumerate().all(|(i, a)| there[i + 1..].iter().all(|b| a != b)));
}

#[test]
fn a_minion_can_be_let_go_through_the_portal() {
    let mut k = keep(4);
    for _ in 0..200 {
        run(&mut k, 1.0);
        if k.map.portal_open() {
            break;
        }
        let (a, b) = (k.map.portal, k.map.heart);
        k.command(Command::Dig { from: a.min(b), to: a.max(b), on: true });
    }
    assert!(k.map.portal_open());
    let heart = middle(k.map.heart + IVec2::new(2, 0));
    let ours: Vec<u32> = (0..2).map(|_| k.spawn(Kind::Ghoul, Side::Keeper, heart, 1)).collect();
    for id in &ours {
        k.command(Command::Grab(*id));
    }
    // One at a time, in case it was a slip.
    k.command(Command::Empty(middle(k.map.portal)));
    assert_eq!(k.hand.len(), 1);
    run(&mut k, 1.0);
    assert_eq!(k.minions().filter(|u| ours.contains(&u.id)).count(), 1);
}

#[test]
fn no_two_libraries_are_the_same() {
    let orders: Vec<_> = (0..6).map(|s| keep(s).offer()).collect();
    assert!(orders.iter().any(|o| *o != orders[0]));
}

#[test]
fn helping_counts_and_whoever_ends_a_lord_is_known_for_it() {
    let mut k = keep(12);
    let at = middle(k.map.heart + IVec2::new(2, 0));
    let ours: Vec<u32> = (0..3).map(|_| k.spawn(Kind::Knight, Side::Keeper, at + glam::Vec2::X, 7)).collect();
    let lord = k.spawn(Kind::Lord, Side::Heroes, at, 1);
    run(&mut k, 40.0);
    assert!(k.unit(lord).is_none(), "three knights are enough for him");
    let named = ours.iter().filter_map(|id| k.unit(*id)).filter(|u| u.named).count();
    assert!(named >= 1, "nobody is known for it");
    assert!(ours.iter().filter_map(|id| k.unit(*id)).any(|u| u.helped > 0));
}

#[test]
fn heroes_dig_their_way_to_the_heart_and_can_win() {
    let mut k = keep(6);
    // Nobody home but the imps.
    let gate = middle(k.map.gates[0]);
    for _ in 0..4 {
        k.spawn(Kind::Warden, Side::Heroes, gate, 6);
    }
    run(&mut k, 400.0);
    assert_eq!(k.outcome, Outcome::Lost);
}

#[test]
fn the_same_orders_play_out_the_same_way() {
    let play = || {
        let mut k = keep(12);
        let mut auto = Auto::default();
        for _ in 0..6000 {
            for c in auto.think(&k) {
                k.command(c);
            }
            k.step();
        }
        k.units.iter().map(|u| (u.id, u.pos.x.to_bits(), u.health.to_bits())).collect::<Vec<_>>()
    };
    assert_eq!(play(), play());
}

#[test]
fn payday_takes_exactly_what_was_forecast() {
    let mut k = keep(3);
    let at = middle(k.map.heart + IVec2::new(0, 2));
    for (kind, level) in [(Kind::Ghoul, 1), (Kind::Knight, 4), (Kind::Archer, 7), (Kind::Skeleton, 3)] {
        k.spawn(kind, Side::Keeper, at, level);
    }
    let (gold, owed) = (k.gold(), k.wages());
    assert!(owed > 0);
    // Nothing else spends or earns: no orders, no imps.
    k.units.retain(|u| u.kind != Kind::Imp);
    let wait = k.payday + 0.2;
    run(&mut k, wait);
    assert_eq!(k.gold(), gold - owed);
}

#[test]
fn a_saved_dungeon_goes_on_as_if_nothing_had_happened() {
    let def = Arc::new(KeepDef::embedded().expect("content"));
    let mut a = Keep::found(
        def.clone(),
        Charter { land: 2, seed: 8, rigor: 1, boons: vec![0, 9], ..Charter::default() },
    );
    let mut auto = Auto::default();
    for _ in 0..5000 {
        for c in auto.think(&a) {
            a.command(c);
        }
        a.step();
    }
    a.drain_events();
    let mut b = Keep::restore(def, &a.save().expect("saves")).expect("loads");
    for _ in 0..2000 {
        a.step();
        b.step();
    }
    let look =
        |k: &Keep| k.units.iter().map(|u| (u.id, u.pos.x.to_bits(), u.health.to_bits())).collect::<Vec<_>>();
    assert_eq!(look(&a), look(&b));
    assert_eq!(a.gold(), b.gold());
}

/// A hoard with gold in it below the heart, and somebody with a plan at the gate.
fn visited(kind: Kind, plan: Plan, room: Room) -> (Keep, u32) {
    let mut k = keep(3);
    let (a, b) = hall(&mut k, 80.0);
    k.heart_gold = 9000;
    k.command(Command::Build { room, from: a, to: b });
    k.units.retain(|u| u.kind != Kind::Imp);
    let id = k.spawn(kind, Side::Heroes, middle(k.map.gates[0]), 3);
    k.units.last_mut().expect("somebody").plan = plan;
    (k, id)
}

#[test]
fn thieves_fill_a_sack_and_run_and_come_back() {
    let (mut k, _) = visited(Kind::Pilgrim, Plan::Loot, Room::Hoard);
    let t = Dungeon::tiles().find(|t| k.map.ground(*t) == Ground::Room(Room::Hoard)).expect("a hoard");
    k.fill(t, 500);
    let gold = k.gold();
    let seen = run(&mut k, 120.0);
    assert!(seen.iter().any(|e| matches!(e, Event::Robbed { .. })), "nothing was taken");
    assert!(seen.iter().any(|e| matches!(e, Event::Escaped { .. })), "nobody got away");
    assert_eq!(k.gold(), gold - 240);
}

#[test]
fn ashcallers_burn_the_library() {
    let (mut k, _) = visited(Kind::Ashcaller, Plan::Burn, Room::Library);
    let shelves = k.tiles_of(Room::Library);
    let seen = run(&mut k, 120.0);
    assert!(k.tiles_of(Room::Library) < shelves);
    assert!(seen.iter().any(|e| matches!(e, Event::Ruined(_))));
}

#[test]
fn a_door_stops_heroes_for_a_while_and_minions_not_at_all() {
    let mut k = keep(3);
    k.known.push(What::Trap(Trap::Door));
    // A passage one tile wide.
    let (a, b) = (k.map.heart + IVec2::new(0, 3), k.map.heart + IVec2::new(0, 8));
    k.command(Command::Dig { from: a, to: b, on: true });
    run(&mut k, 60.0);
    let at = a + IVec2::new(0, 2);
    assert_eq!(k.map.ground(at), Ground::Floor);
    k.command(Command::Lay { trap: Trap::Door, at });
    assert_eq!(k.map.get(at).trap, Some(Trap::Door));
    k.command(Command::Lay { trap: Trap::Door, at: k.map.heart + IVec2::new(2, 2) });
    assert_eq!(k.map.get(k.map.heart + IVec2::new(2, 2)).trap, None, "that is no doorway");
    k.units.retain(|u| u.kind != Kind::Imp);
    k.spawn(Kind::Warden, Side::Heroes, middle(b), 1);
    let seen = run(&mut k, 60.0);
    let broke = seen.contains(&Event::Ruined(at));
    assert!(broke, "a warden gets through a door in the end");
}

#[test]
fn what_is_studied_can_be_chosen_and_crafts_do_something() {
    let mut k = keep(1);
    let offer = k.offer();
    assert_eq!(offer.len(), 3);
    k.command(Command::Study(offer[2]));
    assert_eq!(k.topic, Some(offer[2]));
    // Spells that need another first are not on offer until then.
    assert!(!offer.contains(&What::Spell(Spell::Hellmouth)));
    let mut forks = 0;
    while !k.offer().is_empty() {
        if k.topic.is_none() {
            // It never decides what is to be given up.
            forks += 1;
            assert!(!k.offer().iter().any(|w| k.forsaken(*w)));
            k.command(Command::Study(k.offer()[0]));
        }
        k.study = 1000.0;
        k.step();
    }
    assert!(forks > 0, "the Library asks before it rules something out");
    // Everything was either learned or given up for something that was.
    let given_up = k.def.research.iter().filter(|r| !k.knows(r.what)).count();
    assert!(k.def.research.iter().all(|r| k.knows(r.what) != k.forsaken(r.what)));
    assert_eq!(given_up, 5);
    assert!(k.knows(What::Craft(0)) && k.gifts.dig > 1.2, "{:?}", k.gifts);
}

#[test]
fn nobody_stands_inside_anybody_else_in_a_fight() {
    let mut k = keep(9);
    let at = middle(k.map.heart + IVec2::new(0, 2));
    for i in 0..5 {
        k.spawn(Kind::Knight, Side::Keeper, at + Vec2::X * i as f32 * 0.01, 5);
        k.spawn(Kind::Warden, Side::Heroes, at + Vec2::new(0.1, i as f32 * 0.01), 5);
    }
    run(&mut k, 4.0);
    let mut close = 0;
    let mut pairs = 0;
    for a in k.units.iter().filter(|u| u.kind != Kind::Imp) {
        for b in k.units.iter().filter(|u| u.id > a.id && u.kind != Kind::Imp) {
            pairs += 1;
            close += u32::from(a.pos.distance(b.pos) < 0.45);
        }
    }
    assert!(close * 12 < pairs, "{close} of {pairs} pairs overlap");
}

#[test]
fn a_lord_has_three_acts() {
    let def = Arc::new(KeepDef::embedded().expect("content"));
    for land in 0..5 {
        let mut k = Keep::found(def.clone(), Charter { land, seed: 4, rigor: 1, ..Charter::default() });
        let id = k.spawn(Kind::Lord, Side::Heroes, middle(k.map.gates[0]), 5);
        let mut acts = 0;
        for share in [0.6, 0.3] {
            let u = k.units.iter_mut().find(|u| u.id == id).expect("the lord");
            u.health = u.max_health * share;
            acts += run(&mut k, 1.0).iter().filter(|e| matches!(e, Event::Spoke { .. })).count();
        }
        assert_eq!(acts, 2, "land {land}");
    }
}

#[test]
fn a_possessed_minion_goes_where_it_is_told() {
    let mut k = keep(2);
    let at = middle(k.map.heart + IVec2::new(-2, 2));
    let id = k.spawn(Kind::Ghoul, Side::Keeper, at, 1);
    k.command(Command::Possess(Some(id)));
    assert_eq!(k.ridden, Some(id));
    for _ in 0..40 {
        k.command(Command::Drive { dir: Vec2::X, strike: false });
        k.step();
    }
    let pos = k.unit(id).expect("it").pos;
    assert!(pos.x > at.x + 2.0, "{at} to {pos}");
    assert!(k.map.open(das_keep::map::tile(pos)), "it walked into a wall");
    k.command(Command::Possess(None));
    assert_eq!(k.ridden, None);
}

#[test]
fn inviting_them_early_pays() {
    let mut k = keep(2);
    let (gold, pays) = (k.gold(), k.haste_pays());
    assert!(pays > 0);
    k.command(Command::Hasten);
    assert_eq!(k.gold(), (gold + pays).min(k.def.heart_gold));
    run(&mut k, 7.0);
    assert_eq!(k.wave, 1);
}

#[test]
fn gold_that_the_heart_cannot_hold_goes_to_the_hoard() {
    let mut k = keep(4);
    let (a, _) = hall(&mut k, 40.0);
    k.command(Command::Build { room: Room::Hoard, from: a, to: a + IVec2::ONE });
    run(&mut k, 0.1);
    let full = k.def.heart_gold;
    k.heart_gold = full;
    let before = k.gold();
    let pays = k.haste_pays();
    k.command(Command::Hasten);
    run(&mut k, 0.1);
    assert!(k.gold() >= before + pays, "{} of {}", k.gold() - before, pays);
}

#[test]
fn a_lord_dies_on_stage_and_comes_back_as_himself() {
    let def = Arc::new(KeepDef::embedded().expect("content"));
    let osric = Follower::turned(&def.lands[4].lord.name, 4);
    let charter = Charter { seed: 3, rigor: 1, retinue: vec![osric], ..Charter::default() };
    let mut k = Keep::found(def, charter);
    let him = k.units.iter().find(|u| u.lord == Some(4)).expect("came along").id;
    assert_eq!(k.called(him), "Osric the Unburied");
    // Somebody to fight, right beside him.
    let at = k.unit(him).expect("alive").pos + Vec2::X * 1.2;
    let foe = k.spawn(Kind::Warden, Side::Heroes, at, 9);
    let mut knelt = false;
    for _ in 0..600 {
        k.step();
        knelt |= k.unit(foe).is_some_and(|u| matches!(u.doing, das_keep::Doing::Reel { left } if left > 1.5));
    }
    assert!(knelt, "nobody knelt");

    // The last attack: he falls, and there is time to watch it.
    k.wave = k.land().waves.len();
    k.units.retain(|u| u.side == Side::Keeper);
    let lord = k.spawn(Kind::Lord, Side::Heroes, middle(k.map.heart) + Vec2::Y * 2.4, 1);
    k.units.iter_mut().find(|u| u.id == lord).expect("there").health = 1.0;
    k.command(Command::Cast { spell: Spell::Bolt, level: 1, at: middle(k.map.heart) + Vec2::Y * 2.4 });
    let seen = run(&mut k, 30.0);
    assert!(seen.iter().any(|e| matches!(e, Event::Spoke { act: 3, .. })), "no last words");
    assert_eq!(k.outcome, Outcome::Won);
    assert!(k.finale.is_some_and(|f| f <= 0.0));
    assert!(k.tale(3).iter().any(|d| d.weight >= 6), "the story leaves him out");
}

#[test]
fn some_things_cannot_both_be_learned() {
    let mut k = keep(5);
    k.known.push(What::Craft(1));
    assert!(k.forsaken(What::Craft(2)));
    assert!(!k.forsaken(What::Craft(3)));
    for r in k.def.clone().research.iter().filter(|r| r.what != What::Craft(2)) {
        if !k.knows(r.what) {
            k.known.push(r.what);
        }
    }
    assert!(k.offer().is_empty(), "{:?}", k.offer());
}
