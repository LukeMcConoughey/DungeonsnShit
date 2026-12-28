//! When each Lord falls, for whoever wants to be there: LAND FROM_SEED TO_SEED.

use das_keep::{Charter, Event, Keep, KeepDef, Outcome, auto::Auto};
use std::sync::Arc;

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let [land, from, to] = a[..] else { return println!("LAND FROM TO") };
    let def = Arc::new(KeepDef::embedded().expect("content"));
    for seed in from..to {
        let charter = Charter { land: land as usize, seed, rigor: 1, ..Charter::default() };
        let (mut k, mut auto) = (Keep::found(def.clone(), charter), Auto::default());
        while k.outcome == Outcome::Going && k.time < 2400.0 {
            for c in auto.think(&k) {
                k.command(c);
            }
            k.step();
            for e in k.drain_events() {
                if let Event::Spoke { act, .. } = e {
                    println!("seed {seed}: act {act} at {:.1}", k.time);
                }
            }
        }
        println!("seed {seed}: {:?} at {:.1}, racked {}", k.outcome, k.time, k.racked);
    }
}
