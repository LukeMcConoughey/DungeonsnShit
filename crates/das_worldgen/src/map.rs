//! Tile grid with circle collision and line of sight. One tile is one metre.

use glam::{IVec2, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Tile {
    #[default]
    Rock,
    Floor,
    /// Shallow water. Walkable, soaks anyone in it.
    Water,
    /// Free-standing column inside a room.
    Pillar,
    /// Hides a secret room. Breaks when struck.
    Cracked,
}

impl Tile {
    #[must_use]
    pub fn walkable(self) -> bool {
        matches!(self, Self::Floor | Self::Water)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMap {
    pub width: i32,
    pub height: i32,
    tiles: Vec<Tile>,
}

impl TileMap {
    #[must_use]
    pub fn new(width: i32, height: i32) -> Self {
        Self { width, height, tiles: vec![Tile::Rock; (width * height) as usize] }
    }

    #[must_use]
    pub fn contains(&self, p: IVec2) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height
    }

    #[must_use]
    pub fn index(&self, p: IVec2) -> Option<usize> {
        self.contains(p).then(|| (p.y * self.width + p.x) as usize)
    }

    /// Everything outside the map is rock.
    #[must_use]
    pub fn get(&self, p: IVec2) -> Tile {
        self.index(p).map_or(Tile::Rock, |i| self.tiles[i])
    }

    pub fn set(&mut self, p: IVec2, tile: Tile) {
        if let Some(i) = self.index(p) {
            self.tiles[i] = tile;
        }
    }

    #[must_use]
    pub fn walkable(&self, p: IVec2) -> bool {
        self.get(p).walkable()
    }

    #[must_use]
    pub fn at(&self, pos: Vec2) -> Tile {
        self.get(tile_of(pos))
    }

    pub fn iter(&self) -> impl Iterator<Item = (IVec2, Tile)> + '_ {
        let w = self.width;
        self.tiles.iter().enumerate().map(move |(i, t)| (IVec2::new(i as i32 % w, i as i32 / w), *t))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Moves a circle, sliding along whatever it touches.
    #[must_use]
    pub fn slide(&self, from: Vec2, delta: Vec2, radius: f32) -> Vec2 {
        // Steps shorter than the radius cannot tunnel through a tile.
        let steps = (delta.length() / (radius * 0.8)).ceil().clamp(1.0, 512.0);
        let step = delta / steps;
        let mut pos = from;
        for _ in 0..steps as u32 {
            pos = self.push_out(pos + step, radius);
        }
        pos
    }

    fn push_out(&self, mut pos: Vec2, radius: f32) -> Vec2 {
        // Two passes settle inside corners.
        for _ in 0..2 {
            let lo = tile_of(pos - Vec2::splat(radius));
            let hi = tile_of(pos + Vec2::splat(radius));
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let t = IVec2::new(x, y);
                    if self.walkable(t) {
                        continue;
                    }
                    let min = t.as_vec2();
                    let nearest = pos.clamp(min, min + Vec2::ONE);
                    let away = pos - nearest;
                    let dist = away.length();
                    if dist >= radius {
                        continue;
                    }
                    if dist > 1e-4 {
                        pos = nearest + away * (radius / dist);
                    } else {
                        // Centre is inside the tile: leave by the nearest open side.
                        let c = pos - (min + Vec2::splat(0.5));
                        let axis = if c.x.abs() > c.y.abs() {
                            Vec2::new(c.x.signum(), 0.0)
                        } else {
                            Vec2::new(0.0, c.y.signum())
                        };
                        pos = min + Vec2::splat(0.5) + axis * (0.5 + radius);
                    }
                }
            }
        }
        pos
    }

    #[must_use]
    pub fn blocked(&self, pos: Vec2, radius: f32) -> bool {
        let lo = tile_of(pos - Vec2::splat(radius));
        let hi = tile_of(pos + Vec2::splat(radius));
        (lo.y..=hi.y).any(|y| {
            (lo.x..=hi.x).any(|x| {
                let t = IVec2::new(x, y);
                !self.walkable(t)
                    && pos.distance_squared(pos.clamp(t.as_vec2(), t.as_vec2() + Vec2::ONE)) < radius * radius
            })
        })
    }

    /// First solid tile on the segment, if any (grid traversal).
    #[must_use]
    pub fn raycast(&self, from: Vec2, to: Vec2) -> Option<IVec2> {
        let mut tile = tile_of(from);
        let end = tile_of(to);
        let dir = to - from;
        let step = IVec2::new(dir.x.signum() as i32, dir.y.signum() as i32);
        let inv = Vec2::new(1.0 / dir.x.abs().max(1e-6), 1.0 / dir.y.abs().max(1e-6));
        let frac = from - tile.as_vec2();
        let mut next = Vec2::new(
            if dir.x > 0.0 { 1.0 - frac.x } else { frac.x } * inv.x,
            if dir.y > 0.0 { 1.0 - frac.y } else { frac.y } * inv.y,
        );
        for _ in 0..(self.width + self.height) {
            if !self.walkable(tile) {
                return Some(tile);
            }
            if tile == end || next.min_element() > 1.0 {
                return None;
            }
            if next.x < next.y {
                tile.x += step.x;
                next.x += inv.x;
            } else {
                tile.y += step.y;
                next.y += inv.y;
            }
        }
        None
    }

    #[must_use]
    pub fn sees(&self, from: Vec2, to: Vec2) -> bool {
        self.raycast(from, to).is_none()
    }
}

#[must_use]
pub fn tile_of(pos: Vec2) -> IVec2 {
    pos.floor().as_ivec2()
}

#[must_use]
pub fn centre_of(tile: IVec2) -> Vec2 {
    tile.as_vec2() + Vec2::splat(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn room() -> TileMap {
        let mut m = TileMap::new(12, 12);
        for y in 1..11 {
            for x in 1..11 {
                m.set(IVec2::new(x, y), Tile::Floor);
            }
        }
        m.set(IVec2::new(5, 5), Tile::Pillar);
        m
    }

    #[test]
    fn slides_along_walls() {
        let m = room();
        let p = m.slide(Vec2::new(2.0, 1.5), Vec2::new(1.0, -1.0), 0.4);
        assert!(p.x > 2.9 && (p.y - 1.4).abs() < 1e-3, "{p}");
    }

    #[test]
    fn pillar_blocks_sight() {
        let m = room();
        assert!(!m.sees(Vec2::new(3.5, 5.5), Vec2::new(8.5, 5.5)));
        assert!(m.sees(Vec2::new(3.5, 3.5), Vec2::new(8.5, 3.5)));
        assert_eq!(m.raycast(Vec2::new(3.5, 5.5), Vec2::new(8.5, 5.5)), Some(IVec2::new(5, 5)));
    }

    proptest! {
        #[test]
        fn never_ends_inside_a_wall(x in 2.0f32..4.0, y in 2.0f32..10.0, dx in -20.0f32..20.0, dy in -20.0f32..20.0) {
            let m = room();
            let p = m.slide(Vec2::new(x, y), Vec2::new(dx, dy), 0.4);
            prop_assert!(!m.blocked(p, 0.39), "ended at {}", p);
        }
    }
}
