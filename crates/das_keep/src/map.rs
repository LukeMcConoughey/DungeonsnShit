//! The ground: what each tile is, and a new dungeon to start in.

use crate::def::{Room, Terrain, Trap};
use das_rules::Pcg32;
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

pub const SIZE: i32 = 48;
pub const SIDES: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
pub const AROUND: [IVec2; 8] = [
    IVec2::X,
    IVec2::NEG_X,
    IVec2::Y,
    IVec2::NEG_Y,
    IVec2::ONE,
    IVec2::NEG_ONE,
    IVec2::new(1, -1),
    IVec2::new(-1, 1),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ground {
    /// Nothing gets through this.
    Crag,
    Earth,
    Gold,
    /// Earth that imps have bricked up.
    Wall,
    /// Dug, but nobody's.
    Path,
    /// Yours.
    Floor,
    Water,
    Lava,
    Room(Room),
    /// The nine tiles under the heart.
    Heart,
    Portal,
    /// Where heroes come from.
    Gate,
}

impl Ground {
    #[must_use]
    pub fn solid(self) -> bool {
        matches!(self, Self::Crag | Self::Earth | Self::Gold | Self::Wall | Self::Heart)
    }

    #[must_use]
    pub fn diggable(self) -> bool {
        matches!(self, Self::Earth | Self::Gold | Self::Wall)
    }

    /// Feet can be put here by anyone.
    #[must_use]
    pub fn open(self) -> bool {
        !self.solid() && self != Self::Lava
    }

    #[must_use]
    pub fn yours(self) -> bool {
        matches!(self, Self::Floor | Self::Room(_) | Self::Heart)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub ground: Ground,
    /// The Keeper wants it dug.
    pub marked: bool,
    /// Blows left before it gives way, or progress of whatever is being done to it.
    pub work: f32,
    /// In the seam, or lying in the hoard.
    pub gold: u32,
    /// For a door, `work` is what is left of it.
    pub trap: Option<Trap>,
    /// Until the trap can go off again.
    pub rest: f32,
}

impl Cell {
    pub(crate) fn new(ground: Ground) -> Self {
        Self { ground, marked: false, work: toughness(ground), gold: 0, trap: None, rest: 0.0 }
    }
}

/// Seconds of digging for one imp.
#[must_use]
pub fn toughness(g: Ground) -> f32 {
    match g {
        Ground::Earth => 2.6,
        Ground::Gold => 6.0,
        Ground::Wall => 9.0,
        _ => 0.0,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dungeon {
    cells: Vec<Cell>,
    /// Middle of the heart.
    pub heart: IVec2,
    /// Middle of the portal.
    pub portal: IVec2,
    pub gates: Vec<IVec2>,
}

#[must_use]
pub fn tile(p: Vec2) -> IVec2 {
    p.floor().as_ivec2()
}

#[must_use]
pub fn middle(t: IVec2) -> Vec2 {
    t.as_vec2() + 0.5
}

/// Tiles of a square around a middle.
pub fn square(c: IVec2, r: i32) -> impl Iterator<Item = IVec2> {
    (-r..=r).flat_map(move |y| (-r..=r).map(move |x| c + IVec2::new(x, y)))
}

/// Tiles of the rectangle between two corners, in any order.
pub fn between(a: IVec2, b: IVec2) -> impl Iterator<Item = IVec2> {
    let (lo, hi) = (a.min(b).max(IVec2::ZERO), a.max(b).min(IVec2::splat(SIZE - 1)));
    (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| IVec2::new(x, y)))
}

impl Dungeon {
    fn index(t: IVec2) -> Option<usize> {
        (t.x >= 0 && t.y >= 0 && t.x < SIZE && t.y < SIZE).then(|| (t.y * SIZE + t.x) as usize)
    }

    /// Everything past the edge is crag.
    #[must_use]
    pub fn get(&self, t: IVec2) -> Cell {
        Self::index(t).map_or(Cell::new(Ground::Crag), |i| self.cells[i])
    }

    #[must_use]
    pub fn ground(&self, t: IVec2) -> Ground {
        self.get(t).ground
    }

    pub(crate) fn cell(&mut self, t: IVec2) -> Option<&mut Cell> {
        Self::index(t).map(|i| &mut self.cells[i])
    }

    pub(crate) fn put(&mut self, t: IVec2, g: Ground) {
        if let Some(c) = self.cell(t) {
            *c = Cell::new(g);
        }
    }

    #[must_use]
    pub fn open(&self, t: IVec2) -> bool {
        self.ground(t).open()
    }

    pub fn tiles() -> impl Iterator<Item = IVec2> {
        between(IVec2::ZERO, IVec2::splat(SIZE - 1))
    }

    #[must_use]
    pub fn count(&self, g: Ground) -> u32 {
        self.cells.iter().filter(|c| c.ground == g).count() as u32
    }

    #[must_use]
    pub fn claimed(&self) -> u32 {
        self.cells.iter().filter(|c| c.ground.yours()).count() as u32
    }

    /// Whether the way between two points is open.
    #[must_use]
    pub fn sees(&self, a: Vec2, b: Vec2) -> bool {
        let steps = (a.distance(b) * 4.0).ceil().max(1.0);
        (1..steps as i32).all(|i| {
            let c = self.get(tile(a.lerp(b, i as f32 / steps)));
            (!c.ground.solid() || c.ground == Ground::Heart) && c.trap != Some(Trap::Door)
        })
    }

    /// Whether a door would shut anything there: something solid on two opposite sides.
    #[must_use]
    pub fn doorway(&self, t: IVec2) -> bool {
        let shut = |d: IVec2| self.ground(t + d).solid() && self.ground(t - d).solid();
        shut(IVec2::X) != shut(IVec2::Y)
    }

    /// Whether the portal touches ground that is yours.
    #[must_use]
    pub fn portal_open(&self) -> bool {
        square(self.portal, 2).any(|t| matches!(self.ground(t), Ground::Floor | Ground::Room(_)))
    }

    #[must_use]
    pub fn generate(seed: u64, seam: u32, of: &Terrain) -> Self {
        let mut rng = Pcg32::new(seed, 41);
        let mut d = Self {
            cells: vec![Cell::new(Ground::Earth); (SIZE * SIZE) as usize],
            heart: IVec2::splat(SIZE / 2) + IVec2::new(rng.below(7) as i32 - 3, rng.below(7) as i32 - 3),
            portal: IVec2::ZERO,
            gates: Vec::new(),
        };
        let from_heart = |t: IVec2, d: &Self| t.as_vec2().distance(d.heart.as_vec2());
        // An uneven rim of crag, and a few lumps of it to dig around.
        for t in Self::tiles() {
            let edge = t.min(IVec2::splat(SIZE - 1) - t).min_element();
            if edge < 2 || (edge < 4 && rng.chance(0.45)) {
                d.put(t, Ground::Crag);
            }
        }
        let blob = |d: &mut Self, rng: &mut Pcg32, g: Ground, near: f32, far: f32, size: u32| {
            for _ in 0..60 {
                let c = IVec2::new(rng.below(SIZE as u32) as i32, rng.below(SIZE as u32) as i32);
                let gap = from_heart(c, d);
                if gap < near || gap > far || d.ground(c) != Ground::Earth {
                    continue;
                }
                let mut spots = vec![c];
                for _ in 0..size * 3 {
                    let s = spots[rng.below(spots.len() as u32) as usize] + SIDES[rng.below(4) as usize];
                    if spots.len() as u32 >= size {
                        break;
                    }
                    if d.ground(s) == Ground::Earth && from_heart(s, d) > 4.5 && !spots.contains(&s) {
                        spots.push(s);
                    }
                }
                for s in spots {
                    d.put(s, g);
                }
                return Some(c);
            }
            None
        };
        for _ in 0..of.crag {
            blob(&mut d, &mut rng, Ground::Crag, 11.0, 26.0, 9);
        }
        for _ in 0..of.water {
            blob(&mut d, &mut rng, Ground::Water, 9.0, 20.0, 13);
        }
        for _ in 0..of.lava {
            blob(&mut d, &mut rng, Ground::Lava, 10.0, 22.0, 11);
        }
        // Two seams close by, so that nobody starts poor.
        for (near, far, size) in [(5.0, 8.0, 7), (6.0, 10.0, 7)] {
            blob(&mut d, &mut rng, Ground::Gold, near, far, size);
        }
        if square(d.heart, 11).filter(|t| d.ground(*t) == Ground::Gold).count() < 10 {
            blob(&mut d, &mut rng, Ground::Gold, 5.0, 11.0, 7);
        }
        for _ in 0..of.seams {
            blob(&mut d, &mut rng, Ground::Gold, 9.0, 26.0, 8);
        }
        // The heart, and room to walk round it.
        for t in square(d.heart, 2) {
            d.put(t, Ground::Floor);
        }
        for t in square(d.heart, 1) {
            d.put(t, Ground::Heart);
        }
        let toward = |a: f32, r: f32| d.heart + (Vec2::from_angle(a) * r).round().as_ivec2();
        let turn = rng.range_f32(0.0, std::f32::consts::TAU);
        let portal = toward(turn, 11.0);
        let gates = [2.2, -2.2, std::f32::consts::PI].map(|a| toward(turn + a, 17.0));
        d.portal = portal.clamp(IVec2::splat(6), IVec2::splat(SIZE - 7));
        for t in square(d.portal, 2) {
            d.put(t, Ground::Path);
        }
        for t in square(d.portal, 1) {
            d.put(t, Ground::Portal);
        }
        for g in gates.into_iter().take(of.gates as usize) {
            let g = g.clamp(IVec2::splat(5), IVec2::splat(SIZE - 6));
            for t in square(g, 2) {
                if (t - g).abs().element_sum() < 4 {
                    d.put(t, Ground::Path);
                }
            }
            d.put(g, Ground::Gate);
            d.gates.push(g);
        }
        for c in &mut d.cells {
            if c.ground == Ground::Gold {
                c.gold = seam;
            }
        }
        // Nothing worth reaching may be shut in by crag, water or fire.
        let ends: Vec<IVec2> = d.gates.iter().copied().chain([d.portal]).collect();
        for end in ends {
            d.tunnel(end);
        }
        d
    }

    /// Turns anything an imp could not dig, on a straight line to the heart, into earth.
    fn tunnel(&mut self, from: IVec2) {
        let (a, b) = (middle(from), middle(self.heart));
        let steps = (a.distance(b) * 3.0) as i32;
        for i in 0..steps {
            let t = tile(a.lerp(b, i as f32 / steps as f32));
            for t in [t, t + IVec2::X, t + IVec2::Y] {
                if matches!(self.ground(t), Ground::Crag | Ground::Lava | Ground::Water)
                    && t.min(IVec2::splat(SIZE - 1) - t).min_element() >= 2
                {
                    self.put(t, Ground::Earth);
                }
            }
        }
    }
}
