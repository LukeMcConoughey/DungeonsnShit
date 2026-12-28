//! Plays whole games and prints how each went.
use das_keep::{KeepDef, auto::play};
use std::sync::Arc;

fn main() {
    let n = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(8);
    // With a second argument the Keeper casts nothing.
    let idle = std::env::args().nth(2).is_some();
    let def = Arc::new(KeepDef::embedded().expect("content"));
    let games: Vec<_> = (0..n)
        .map(|seed| {
            let def = def.clone();
            std::thread::spawn(move || play(def, seed, 2400.0, idle))
        })
        .collect();
    let mut won = 0;
    for (seed, g) in games.into_iter().enumerate() {
        let r = g.join().expect("game");
        won += u32::from(r.won);
        println!(
            "{seed:>3} {} {:>5.1} min  wave {}  kills {:>2}  minions {:>2}  gold {:>5}  heart {:>5.0}  learned {}",
            if r.won { "won " } else { "lost" },
            r.minutes,
            r.wave,
            r.kills,
            r.minions,
            r.gold,
            r.heart,
            r.learned
        );
    }
    println!("{won} of {n} won");
}
