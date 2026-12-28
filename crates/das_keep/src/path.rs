//! Finding the way, and finding the nearest thing worth going to.

use crate::{
    def::Trap,
    map::{AROUND, Dungeon, Ground, SIZE},
};
use glam::IVec2;
use std::{cmp::Reverse, collections::BinaryHeap};

/// Who is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Walker {
    /// Yours: only where it is open.
    Minion,
    /// Heroes: digs if there is no better way.
    Invader,
}

fn step_cost(d: &Dungeon, t: IVec2, who: Walker) -> Option<u32> {
    let c = d.get(t);
    match c.ground {
        // Doors open for whoever lives there.
        _ if c.trap == Some(Trap::Door) && who == Walker::Invader => Some(120),
        Ground::Water => Some(16),
        g if g.open() => Some(10),
        Ground::Earth | Ground::Gold if who == Walker::Invader => Some(70),
        Ground::Wall if who == Walker::Invader => Some(190),
        _ => None,
    }
}

/// The cheapest way from `from` to any tile that satisfies `want`, without the
/// first tile. `Some(empty)` means it is already there.
pub fn route(
    d: &Dungeon,
    from: IVec2,
    who: Walker,
    mut want: impl FnMut(IVec2) -> bool,
) -> Option<Vec<IVec2>> {
    let index = |t: IVec2| (t.y * SIZE + t.x) as usize;
    let inside = |t: IVec2| t.x >= 0 && t.y >= 0 && t.x < SIZE && t.y < SIZE;
    if !inside(from) {
        return None;
    }
    let mut best = vec![u32::MAX; (SIZE * SIZE) as usize];
    let mut back = vec![IVec2::NEG_ONE; (SIZE * SIZE) as usize];
    let mut open = BinaryHeap::new();
    best[index(from)] = 0;
    open.push(Reverse((0u32, from.x, from.y)));
    while let Some(Reverse((cost, x, y))) = open.pop() {
        let t = IVec2::new(x, y);
        if cost > best[index(t)] {
            continue;
        }
        if want(t) {
            let mut way = Vec::new();
            let mut at = t;
            while at != from {
                way.push(at);
                at = back[index(at)];
            }
            way.reverse();
            return Some(way);
        }
        for o in AROUND {
            let n = t + o;
            let Some(mut step) = step_cost(d, n, who) else { continue };
            if o.x != 0 && o.y != 0 {
                // No cutting corners.
                if !d.open(t + IVec2::new(o.x, 0)) || !d.open(t + IVec2::new(0, o.y)) || !d.open(n) {
                    continue;
                }
                step = step * 14 / 10;
            }
            let total = cost + step;
            if inside(n) && total < best[index(n)] {
                best[index(n)] = total;
                back[index(n)] = t;
                open.push(Reverse((total, n.x, n.y)));
            }
        }
    }
    None
}
