//! Prints how one game goes, minute by minute, and the dungeon at the end.
use das_keep::{Ground, Keep, KeepDef, Outcome, Room, Side, auto::Auto, map::SIZE};
use glam::IVec2;
use std::{collections::BTreeMap, sync::Arc};

fn main() {
    let mut args = std::env::args().skip(1).filter_map(|a| a.parse::<u64>().ok());
    let (seed, seconds) = (args.next().unwrap_or(0), args.next().unwrap_or(1300) as f32);
    let mut k = Keep::new(Arc::new(KeepDef::embedded().expect("content")), seed);
    let mut auto = Auto::default();
    let mut minute = 0;
    while k.outcome == Outcome::Going && k.time < seconds {
        for c in auto.think(&k) {
            k.command(c);
        }
        k.step();
        k.drain_events();
        if (k.time / 60.0) as u32 > minute {
            minute += 1;
            let mut who: BTreeMap<String, usize> = BTreeMap::new();
            for u in &k.units {
                let side = if u.side == Side::Heroes { "!" } else { "" };
                *who.entry(format!("{side}{:?}{}", u.kind, u.level)).or_default() += 1;
            }
            println!(
                "{minute:>2}m gold {} mana {:.0}+{:.1} heart {:.0} wave {} learned {} {who:?}",
                k.gold(),
                k.mana,
                k.income(),
                k.heart,
                k.wave,
                k.known.len()
            );
        }
    }
    for y in 0..SIZE {
        let line: String = (0..SIZE)
            .map(|x| match k.map.ground(IVec2::new(x, y)) {
                Ground::Crag => '#',
                Ground::Earth => '.',
                Ground::Gold => '$',
                Ground::Wall => '+',
                Ground::Path => ' ',
                Ground::Floor => '_',
                Ground::Water => '~',
                Ground::Lava => '!',
                Ground::Heart => 'H',
                Ground::Portal => 'P',
                Ground::Gate => 'G',
                Ground::Room(r) => match r {
                    Room::Hoard => 'h',
                    Room::Lair => 'l',
                    Room::Larder => 'f',
                    Room::Training => 't',
                    Room::Library => 'b',
                    Room::Graveyard => 'g',
                    Room::Torture => 'r',
                    Room::Guard => 'u',
                },
            })
            .collect();
        println!("{line}");
    }
}
