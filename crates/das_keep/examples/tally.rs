//! Plays whole games and prints how each went: `tally GAMES LAND RIGOR [idle]`.
use das_keep::{Charter, KeepDef, auto::play};
use std::sync::Arc;

fn main() {
    let arg = |i: usize| std::env::args().nth(i).and_then(|a| a.parse::<u64>().ok());
    let (n, land, rigor) = (arg(1).unwrap_or(8), arg(2).unwrap_or(0) as usize, arg(3).unwrap_or(1) as u8);
    // With a fourth argument the Keeper casts nothing.
    let idle = std::env::args().nth(4).is_some();
    let def = Arc::new(KeepDef::embedded().expect("content"));
    // A Keeper gets one boon for every land before this one.
    let boons: Vec<usize> = [10, 8, 9, 4, 6].into_iter().take(land.min(4)).collect();
    let games: Vec<_> = (0..n)
        .map(|seed| {
            let def = def.clone();
            let charter = Charter { land, seed, rigor, boons: boons.clone(), captives: Vec::new() };
            std::thread::spawn(move || play(def, charter, 2400.0, idle))
        })
        .collect();
    let mut won = 0;
    for (seed, g) in games.into_iter().enumerate() {
        let r = g.join().expect("game");
        won += u32::from(r.won);
        println!(
            "{seed:>3} {} {:>5.1} min  wave {}  kills {:>2}  minions {:>2}  gold {:>5}  heart {:>5.0}  learned {:>2}  away {}",
            if r.won { "won " } else { "lost" },
            r.minutes,
            r.wave,
            r.kills,
            r.minions,
            r.gold,
            r.heart,
            r.learned,
            r.escaped
        );
    }
    println!("land {land} rigor {rigor}: {won} of {n} won");
}
