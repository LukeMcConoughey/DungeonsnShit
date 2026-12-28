//! Uniform grid over everything that can be hit. Rebuilt each tick with a
//! counting sort into reused buffers, so steady state allocates nothing.

use crate::components::Team;
use bevy_ecs::prelude::*;
use glam::Vec2;

const CELL: f32 = 2.0;
/// The largest body radius. Queries grow by this much.
const MAX_RADIUS: f32 = 1.0;

#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub entity: Entity,
    pub pos: Vec2,
    pub radius: f32,
    pub team: Team,
}

#[derive(Resource, Default)]
pub struct SpatialGrid {
    width: usize,
    height: usize,
    starts: Vec<u32>,
    entries: Vec<Entry>,
    scratch: Vec<Entry>,
}

impl SpatialGrid {
    pub fn rebuild(&mut self, map_size: (i32, i32), items: impl Iterator<Item = Entry>) {
        self.width = (map_size.0 as f32 / CELL).ceil() as usize + 1;
        self.height = (map_size.1 as f32 / CELL).ceil() as usize + 1;
        self.scratch.clear();
        self.scratch.extend(items);
        self.starts.clear();
        self.starts.resize(self.width * self.height + 1, 0);
        for e in &self.scratch {
            let c = self.cell(e.pos);
            self.starts[c + 1] += 1;
        }
        for i in 1..self.starts.len() {
            self.starts[i] += self.starts[i - 1];
        }
        self.entries.clear();
        self.entries.extend_from_slice(&self.scratch);
        let mut cursor = std::mem::take(&mut self.starts);
        for e in &self.scratch {
            let c = self.cell(e.pos);
            self.entries[cursor[c] as usize] = *e;
            cursor[c] += 1;
        }
        // Each cursor now sits at the start of the next cell: shift back.
        cursor.rotate_right(1);
        cursor[0] = 0;
        self.starts = cursor;
    }

    fn cell(&self, pos: Vec2) -> usize {
        let x = ((pos.x / CELL).max(0.0) as usize).min(self.width - 1);
        let y = ((pos.y / CELL).max(0.0) as usize).min(self.height - 1);
        y * self.width + x
    }

    /// Entries whose body overlaps the circle.
    pub fn within(&self, pos: Vec2, radius: f32) -> impl Iterator<Item = &Entry> {
        let reach = radius + MAX_RADIUS;
        let clamp = |v: f32, max: usize| ((v / CELL).max(0.0) as usize).min(max.saturating_sub(1));
        let (x0, x1) = (clamp(pos.x - reach, self.width), clamp(pos.x + reach, self.width));
        let (y0, y1) = (clamp(pos.y - reach, self.height), clamp(pos.y + reach, self.height));
        (y0..=y1)
            .filter(|_| !self.entries.is_empty())
            .flat_map(move |y| {
                let row = y * self.width;
                let (a, b) = (self.starts[row + x0] as usize, self.starts[row + x1 + 1] as usize);
                &self.entries[a..b]
            })
            .filter(move |e| e.pos.distance_squared(pos) <= (radius + e.radius) * (radius + e.radius))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn matches_brute_force(points in prop::collection::vec((0.0f32..60.0, 0.0f32..60.0, 0.2f32..1.0), 0..120),
                               q in (0.0f32..60.0, 0.0f32..60.0, 0.1f32..12.0)) {
            let mut world = World::new();
            let entries: Vec<Entry> = points.iter().map(|(x, y, r)| Entry {
                entity: world.spawn_empty().id(), pos: Vec2::new(*x, *y), radius: *r, team: Team::Monsters,
            }).collect();
            let mut grid = SpatialGrid::default();
            grid.rebuild((60, 60), entries.iter().copied());
            let centre = Vec2::new(q.0, q.1);
            let mut got: Vec<Entity> = grid.within(centre, q.2).map(|e| e.entity).collect();
            let mut want: Vec<Entity> = entries.iter()
                .filter(|e| e.pos.distance_squared(centre) <= (q.2 + e.radius) * (q.2 + e.radius))
                .map(|e| e.entity).collect();
            got.sort();
            want.sort();
            prop_assert_eq!(got, want);
        }
    }
}
