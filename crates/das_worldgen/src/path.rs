//! Flow fields: one breadth-first search serves every monster chasing a hero.

use crate::map::{TileMap, centre_of, tile_of};
use glam::{IVec2, Vec2};
use std::collections::VecDeque;

const FAR: u16 = u16::MAX;
const NEIGHBOURS: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, 1),
    IVec2::new(-1, -1),
];

/// Distance, in tiles, from every tile to a goal. Buffers are reused.
#[derive(Debug, Clone, Default)]
pub struct FlowField {
    distance: Vec<u16>,
    queue: VecDeque<IVec2>,
    goal: Option<IVec2>,
}

impl FlowField {
    /// Rebuilds the field. Tiles further than `limit` steps stay unreachable.
    pub fn compute(&mut self, map: &TileMap, goal: IVec2, limit: u16) {
        self.distance.clear();
        self.distance.resize(map.len(), FAR);
        self.queue.clear();
        self.goal = Some(goal);
        let Some(i) = map.index(goal) else { return };
        self.distance[i] = 0;
        self.queue.push_back(goal);
        while let Some(t) = self.queue.pop_front() {
            let d = self.distance_at(map, t);
            if d >= limit {
                continue;
            }
            for n in &NEIGHBOURS[..4] {
                let p = t + *n;
                if let Some(i) = map.index(p)
                    && self.distance[i] == FAR
                    && map.walkable(p)
                {
                    self.distance[i] = d + 1;
                    self.queue.push_back(p);
                }
            }
        }
    }

    #[must_use]
    pub fn goal(&self) -> Option<IVec2> {
        self.goal
    }

    pub fn invalidate(&mut self) {
        self.goal = None;
    }

    #[must_use]
    pub fn distance_at(&self, map: &TileMap, t: IVec2) -> u16 {
        map.index(t).and_then(|i| self.distance.get(i).copied()).unwrap_or(FAR)
    }

    #[must_use]
    pub fn reachable(&self, map: &TileMap, t: IVec2) -> bool {
        self.distance_at(map, t) != FAR
    }

    /// Unit direction towards the goal, or `None` when there is no route.
    #[must_use]
    pub fn direction(&self, map: &TileMap, pos: Vec2) -> Option<Vec2> {
        let here = tile_of(pos);
        let current = self.distance_at(map, here);
        let mut best = None;
        let mut best_d = current;
        for n in NEIGHBOURS {
            // Diagonals only when both sides are open, so nobody snags a corner.
            if n.x != 0
                && n.y != 0
                && !(map.walkable(here + IVec2::new(n.x, 0)) && map.walkable(here + IVec2::new(0, n.y)))
            {
                continue;
            }
            let d = self.distance_at(map, here + n);
            if d < best_d {
                best_d = d;
                best = Some(here + n);
            }
        }
        best.map(|t| (centre_of(t) - pos).normalize_or_zero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Tile;

    #[test]
    fn routes_around_a_wall() {
        let mut map = TileMap::new(9, 9);
        for y in 1..8 {
            for x in 1..8 {
                map.set(IVec2::new(x, y), Tile::Floor);
            }
        }
        for y in 1..7 {
            map.set(IVec2::new(4, y), Tile::Rock);
        }
        let mut field = FlowField::default();
        let goal = IVec2::new(7, 1);
        field.compute(&map, goal, 200);
        let mut pos = Vec2::new(1.5, 1.5);
        for _ in 0..400 {
            if tile_of(pos) == goal {
                return;
            }
            let dir = field.direction(&map, pos).expect("route exists");
            pos = map.slide(pos, dir * 0.1, 0.4);
        }
        panic!("never arrived, stuck at {pos}");
    }
}
