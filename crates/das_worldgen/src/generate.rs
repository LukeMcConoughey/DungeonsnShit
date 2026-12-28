//! Floor generation.
//!
//! 1. Scatter rooms.
//! 2. Connect them with a spanning tree plus a few loops.
//! 3. Pick the two rooms furthest apart as start and exit.
//! 4. Give the rest a role by where they sit.
//! 5. Dress and populate them.
//!
//! Encounter budget rises along the route to the exit, with a quiet room now
//! and then to breathe.

use crate::{
    map::{Tile, TileMap, centre_of, tile_of},
    path::FlowField,
};
use das_rules::{
    Pcg32,
    content::{BiomeDef, HazardKind},
};
use glam::{IVec2, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomRole {
    Start,
    Exit,
    Combat,
    Elite,
    Treasure,
    Altar,
    /// Safe. Carries an inscription.
    Rest,
    Secret,
    Boss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub min: IVec2,
    pub size: IVec2,
    pub role: RoomRole,
    /// Walking distance from the start, in tiles.
    pub depth: u16,
}

impl Room {
    #[must_use]
    pub fn centre(&self) -> IVec2 {
        self.min + self.size / 2
    }

    #[must_use]
    pub fn contains(&self, t: IVec2) -> bool {
        t.cmpge(self.min).all() && t.cmplt(self.min + self.size).all()
    }

    fn gap(&self, other: &Self) -> i32 {
        let a = (self.min - (other.min + other.size)).max(other.min - (self.min + self.size));
        a.max_element()
    }
}

/// Something the simulation should spawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    Monster { kind: u16, pos: Vec2, elite: bool, pack: u16 },
    Boss { kind: u16, pos: Vec2 },
    Hazard { index: u16, pos: Vec2 },
    Chest { pos: Vec2, luck: u8 },
    Altar { pos: Vec2 },
    Inscription { index: u16, pos: Vec2 },
}

#[derive(Debug, Clone)]
pub struct Floor {
    pub map: TileMap,
    pub rooms: Vec<Room>,
    pub start: Vec2,
    pub exit: Vec2,
    pub placements: Vec<Placement>,
    /// Wall tiles that carry a torch, and the direction it faces.
    pub torches: Vec<(IVec2, IVec2)>,
    pub depth: u32,
}

/// Builds floor `depth` (1-based) of a run.
#[must_use]
pub fn generate(biome: &BiomeDef, seed: u64, depth: u32) -> Floor {
    let mut rng = Pcg32::new(seed, 0xD0_0000 + u64::from(depth));
    let boss_floor = depth >= biome.floors;
    let side = 58 + 5 * depth.min(8) as i32;
    let mut map = TileMap::new(side, side);
    let mut rooms = scatter_rooms(&mut rng, side, 9 + depth.min(6) as usize, boss_floor);
    for room in &rooms {
        carve_room(&mut map, &mut rng, room);
    }
    let links = connect(&mut rng, &rooms);
    let mut degree = vec![0u32; rooms.len()];
    for (a, b) in &links {
        carve_corridor(&mut map, &mut rng, rooms[*a].centre(), rooms[*b].centre());
        degree[*a] += 1;
        degree[*b] += 1;
    }

    let (start, exit) = pick_ends(&map, &rooms, boss_floor);
    let mut field = FlowField::default();
    field.compute(&map, rooms[start].centre(), u16::MAX - 1);
    for room in &mut rooms {
        room.depth = field.distance_at(&map, room.centre());
    }
    assign_roles(&mut rng, &mut rooms, &degree, start, exit, boss_floor);
    for room in &rooms {
        dress_room(&mut map, &mut rng, room);
    }
    add_secrets(&mut map, &mut rng, &mut rooms);

    let mut floor = Floor {
        start: centre_of(rooms[start].centre()),
        exit: centre_of(rooms[exit].centre()),
        placements: Vec::new(),
        torches: Vec::new(),
        map,
        rooms,
        depth,
    };
    populate(&mut floor, &mut rng, biome);
    place_torches(&mut floor, &mut rng);
    floor
}

fn scatter_rooms(rng: &mut Pcg32, side: i32, want: usize, boss_floor: bool) -> Vec<Room> {
    let mut rooms: Vec<Room> = Vec::new();
    let blank = |min, size| Room { min, size, role: RoomRole::Combat, depth: 0 };
    if boss_floor {
        // The arena goes in a corner, before anything can take the space.
        let size = IVec2::new(24, 20);
        let far = IVec2::splat(side) - size - 3;
        let corner =
            IVec2::new(if rng.chance(0.5) { 3 } else { far.x }, if rng.chance(0.5) { 3 } else { far.y });
        rooms.push(blank(corner, size));
    }
    // The gap shrinks as attempts fail, so a crowded floor still fills up.
    for attempt in 0..600 {
        if rooms.len() >= want {
            break;
        }
        let size = IVec2::new(rng.range(8, 15), rng.range(8, 13));
        let min = IVec2::new(rng.range(3, side - size.x - 3), rng.range(3, side - size.y - 3));
        let room = blank(min, size);
        let gap = if attempt < 300 { 5 } else { 3 };
        if rooms.iter().all(|r| r.gap(&room) >= gap) {
            rooms.push(room);
        }
    }
    rooms
}

fn carve_room(map: &mut TileMap, rng: &mut Pcg32, room: &Room) {
    let shape = rng.below(4);
    let (w, h) = (room.size.x, room.size.y);
    let cut = w.min(h) / 4;
    for y in 0..h {
        for x in 0..w {
            let (ex, ey) = (x.min(w - 1 - x), y.min(h - 1 - y));
            let open = match shape {
                // Octagon.
                1 => ex + ey >= cut,
                // Cross.
                2 => ex >= cut || ey >= cut,
                // Ellipse, in integers so every platform agrees.
                3 => {
                    let (dx, dy) = (2 * x + 1 - w, 2 * y + 1 - h);
                    dx * dx * h * h + dy * dy * w * w <= w * w * h * h
                }
                _ => true,
            };
            if open {
                map.set(room.min + IVec2::new(x, y), Tile::Floor);
            }
        }
    }
}

/// Minimum spanning tree over room centres, plus a couple of short loops so
/// the floor is not one long hallway and retreat is always an option.
fn connect(rng: &mut Pcg32, rooms: &[Room]) -> Vec<(usize, usize)> {
    let dist = |a: usize, b: usize| (rooms[a].centre() - rooms[b].centre()).length_squared();
    let mut linked = vec![0usize];
    let mut links = Vec::new();
    while linked.len() < rooms.len() {
        let best = (0..rooms.len())
            .filter(|i| !linked.contains(i))
            .flat_map(|i| linked.iter().map(move |j| (*j, i)))
            .min_by_key(|(a, b)| dist(*a, *b));
        let Some((a, b)) = best else { break };
        links.push((a, b));
        linked.push(b);
    }
    let mut spare: Vec<(usize, usize)> = (0..rooms.len())
        .flat_map(|a| (a + 1..rooms.len()).map(move |b| (a, b)))
        .filter(|(a, b)| !links.contains(&(*a, *b)) && !links.contains(&(*b, *a)))
        .collect();
    spare.sort_by_key(|(a, b)| dist(*a, *b));
    spare.truncate(4);
    rng.shuffle(&mut spare);
    links.extend(spare.into_iter().take(2));
    links
}

fn carve_corridor(map: &mut TileMap, rng: &mut Pcg32, a: IVec2, b: IVec2) {
    let corner = if rng.chance(0.5) { IVec2::new(b.x, a.y) } else { IVec2::new(a.x, b.y) };
    for (from, to) in [(a, corner), (corner, b)] {
        let step = (to - from).signum();
        let mut t = from;
        loop {
            for y in -1..=1 {
                for x in -1..=1 {
                    let p = t + IVec2::new(x, y);
                    if map.get(p) == Tile::Rock {
                        map.set(p, Tile::Floor);
                    }
                }
            }
            if t == to {
                break;
            }
            t += step;
        }
    }
}

fn pick_ends(map: &TileMap, rooms: &[Room], boss_floor: bool) -> (usize, usize) {
    let mut field = FlowField::default();
    let mut furthest = |from: usize| {
        field.compute(map, rooms[from].centre(), u16::MAX - 1);
        (0..rooms.len()).max_by_key(|i| field.distance_at(map, rooms[*i].centre())).unwrap_or(from)
    };
    if boss_floor {
        return (furthest(0), 0);
    }
    let a = furthest(0);
    (a, furthest(a))
}

fn assign_roles(
    rng: &mut Pcg32,
    rooms: &mut [Room],
    degree: &[u32],
    start: usize,
    exit: usize,
    boss_floor: bool,
) {
    rooms[start].role = RoomRole::Start;
    rooms[exit].role = if boss_floor { RoomRole::Boss } else { RoomRole::Exit };
    let mut middle: Vec<usize> = (0..rooms.len()).filter(|i| *i != start && *i != exit).collect();
    middle.sort_by_key(|i| rooms[*i].depth);
    // Dead ends make good treasure rooms: the detour is the price.
    let treasure =
        middle.iter().rev().copied().find(|i| degree[*i] == 1).or_else(|| rng.pick(&middle).copied());
    let mut take = |role: RoomRole, pick: Option<usize>| {
        if let Some(i) = pick {
            rooms[i].role = role;
            middle.retain(|m| *m != i);
        }
        middle.clone()
    };
    let left = take(RoomRole::Treasure, treasure);
    let left = take(RoomRole::Elite, left.get(left.len() * 3 / 4).copied());
    let left = take(RoomRole::Altar, rng.pick(&left[left.len() / 3..]).copied());
    take(RoomRole::Rest, left.get(left.len() / 2).copied());
}

fn dress_room(map: &mut TileMap, rng: &mut Pcg32, room: &Room) {
    let centre = room.centre();
    // The middle stays clear: corridors, stairs and chests meet there.
    let clear = |t: IVec2| (t - centre).abs().max_element() > 2;
    match room.role {
        RoomRole::Boss => {
            for y in [4, room.size.y - 5] {
                for x in [4, 9, room.size.x - 10, room.size.x - 5] {
                    map.set(room.min + IVec2::new(x, y), Tile::Pillar);
                }
            }
            // A moat along both long walls: soaked heroes freeze.
            for x in 2..room.size.x - 2 {
                for y in [1, room.size.y - 2] {
                    wet(map, room.min + IVec2::new(x, y));
                }
            }
        }
        RoomRole::Start | RoomRole::Secret => {}
        _ => match rng.below(5) {
            0 | 1 if room.size.min_element() >= 9 => {
                for y in (2..room.size.y - 2).step_by(3) {
                    for x in (2..room.size.x - 2).step_by(4) {
                        let t = room.min + IVec2::new(x, y);
                        if clear(t) && ring_open(map, t) {
                            map.set(t, Tile::Pillar);
                        }
                    }
                }
            }
            2 => {
                // A pool that has crept in from one corner.
                let corner = room.min
                    + IVec2::new(
                        if rng.chance(0.5) { 1 } else { room.size.x - 2 },
                        if rng.chance(0.5) { 1 } else { room.size.y - 2 },
                    );
                let r = room.size.min_element() / 2 + 1;
                for y in -r..=r {
                    for x in -r..=r {
                        let edge = r * r - rng.range(0, r * 2);
                        if x * x + y * y <= edge && room.contains(corner + IVec2::new(x, y)) {
                            wet(map, corner + IVec2::new(x, y));
                        }
                    }
                }
            }
            3 => {
                // A drainage channel across the room.
                let y = room.min.y + rng.range(2, room.size.y - 3);
                for x in 0..room.size.x {
                    wet(map, IVec2::new(room.min.x + x, y));
                    wet(map, IVec2::new(room.min.x + x, y + 1));
                }
            }
            _ => {}
        },
    }
}

fn wet(map: &mut TileMap, t: IVec2) {
    if map.get(t) == Tile::Floor {
        map.set(t, Tile::Water);
    }
}

/// All eight neighbours walkable, so a pillar here cannot block a route.
fn ring_open(map: &TileMap, t: IVec2) -> bool {
    (-1..=1).all(|y| (-1..=1).all(|x| map.walkable(t + IVec2::new(x, y))))
}

fn add_secrets(map: &mut TileMap, rng: &mut Pcg32, rooms: &mut Vec<Room>) {
    const SIZE: i32 = 5;
    for _ in 0..200 {
        if rooms.iter().filter(|r| r.role == RoomRole::Secret).count() >= 2 {
            return;
        }
        let Some(host) = rng.pick(rooms) else { return };
        if host.role == RoomRole::Secret || host.role == RoomRole::Boss {
            continue;
        }
        let dir = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y][rng.below(4) as usize];
        // Walk outwards from the room centre until rock, then look for space.
        let mut door = host.centre();
        while map.get(door) != Tile::Rock && map.contains(door) {
            door += dir;
        }
        let centre = door + dir * (SIZE / 2 + 1);
        let half = SIZE / 2 + 1;
        let side = IVec2::new(dir.y, dir.x);
        let free = (-half..=half).all(|a| {
            (0..=SIZE + 1).all(|b| {
                let t = door + side * a + dir * b;
                map.contains(t) && map.get(t) == Tile::Rock
            })
        });
        if !free || !map.walkable(door - dir) {
            continue;
        }
        let depth = host.depth;
        let min = centre - IVec2::splat(SIZE / 2);
        // The rock may be a rounded corner of a room that is there already.
        let new = Room { min, size: IVec2::splat(SIZE), role: RoomRole::Secret, depth };
        if rooms.iter().any(|r| r.gap(&new) < 0) {
            continue;
        }
        for y in 0..SIZE {
            for x in 0..SIZE {
                map.set(min + IVec2::new(x, y), Tile::Floor);
            }
        }
        map.set(door, Tile::Cracked);
        rooms.push(new);
    }
}

fn populate(floor: &mut Floor, rng: &mut Pcg32, biome: &BiomeDef) {
    let deepest = floor.rooms.iter().map(|r| r.depth).max().unwrap_or(1).max(1);
    let mut pack = 0u16;
    let mut words: Vec<u16> = (0..biome.inscriptions.len() as u16).collect();
    rng.shuffle(&mut words);
    let mut taken: Vec<Vec2> = vec![floor.start, floor.exit];

    for room in floor.rooms.clone() {
        let centre = centre_of(room.centre());
        let mut budget = 0;
        match room.role {
            RoomRole::Start | RoomRole::Rest => {
                if let Some(index) = words.pop()
                    && let Some(pos) = free_spot(&floor.map, rng, &room, &taken, 1.2)
                {
                    taken.push(pos);
                    floor.placements.push(Placement::Inscription { index, pos });
                }
            }
            RoomRole::Boss => {
                floor.placements.push(Placement::Boss { kind: biome.boss_id, pos: centre });
            }
            RoomRole::Treasure | RoomRole::Secret => {
                let secret = room.role == RoomRole::Secret;
                taken.push(centre);
                floor.placements.push(Placement::Chest { pos: centre, luck: if secret { 24 } else { 14 } });
                budget = if secret { 0 } else { 5 };
            }
            RoomRole::Altar => {
                taken.push(centre);
                floor.placements.push(Placement::Altar { pos: centre });
                budget = 3;
            }
            RoomRole::Elite => {
                if let Some(kind) = rng.pick(&biome.elite_ids) {
                    floor.placements.push(Placement::Monster { kind: *kind, pos: centre, elite: true, pack });
                    taken.push(centre);
                }
                budget = 3;
            }
            RoomRole::Combat | RoomRole::Exit => {
                let progress = u32::from(room.depth) * 5 / u32::from(deepest);
                budget = 4 + progress + floor.depth;
            }
        }

        while budget > 0 {
            let depth = floor.depth;
            let weights = biome
                .packs
                .iter()
                .map(|p| if p.min_floor <= depth && p.cost <= budget + 1 { p.weight } else { 0 });
            let Some(i) = rng.weighted(weights) else { break };
            let def = &biome.packs[i];
            budget = budget.saturating_sub(def.cost.max(1));
            let Some(home) = free_spot(&floor.map, rng, &room, &taken, 1.0) else { break };
            for (kind, count) in &def.resolved {
                for _ in 0..*count {
                    if let Some(pos) = near(&floor.map, rng, home, &taken) {
                        taken.push(pos);
                        // One in twenty is a named elite, so any fight can surprise.
                        let elite = rng.chance(0.05);
                        floor.placements.push(Placement::Monster { kind: *kind, pos, elite, pack });
                    }
                }
            }
            pack += 1;
        }

        if matches!(room.role, RoomRole::Start | RoomRole::Secret) {
            continue;
        }
        let hazards = if room.role == RoomRole::Boss { 4 } else { rng.range(1, 4) };
        for _ in 0..hazards {
            let Some(i) = rng.weighted(biome.hazards.iter().map(|h| h.weight)) else { break };
            let gap = if biome.hazards[i].kind == HazardKind::Trap { 1.5 } else { 1.0 };
            if let Some(pos) = free_spot(&floor.map, rng, &room, &taken, gap) {
                taken.push(pos);
                floor.placements.push(Placement::Hazard { index: i as u16, pos });
            }
        }
    }
}

fn free_spot(map: &TileMap, rng: &mut Pcg32, room: &Room, taken: &[Vec2], gap: f32) -> Option<Vec2> {
    (0..40).find_map(|_| {
        let t = room.min + IVec2::new(rng.range(1, room.size.x - 2), rng.range(1, room.size.y - 2));
        let pos = centre_of(t);
        (ring_open(map, t) && taken.iter().all(|p| p.distance(pos) >= gap)).then_some(pos)
    })
}

fn near(map: &TileMap, rng: &mut Pcg32, home: Vec2, taken: &[Vec2]) -> Option<Vec2> {
    (0..30).find_map(|i| {
        let r = 1 + i / 8;
        let pos = home + IVec2::new(rng.range(-r, r), rng.range(-r, r)).as_vec2();
        (ring_open(map, tile_of(pos)) && map.sees(home, pos) && taken.iter().all(|p| p.distance(pos) >= 0.9))
            .then_some(pos)
    })
}

fn place_torches(floor: &mut Floor, rng: &mut Pcg32) {
    // Only walls the camera can see the face of: those north and west of floor.
    let mut spots: Vec<(IVec2, IVec2)> = floor
        .map
        .iter()
        .filter(|(_, t)| *t == Tile::Rock)
        .flat_map(|(p, _)| [(p, IVec2::Y), (p, IVec2::X)])
        .filter(|(p, d)| {
            let side = IVec2::new(d.y, d.x);
            [-1, 0, 1].iter().all(|s| {
                floor.map.walkable(*p + *d + side * *s) && floor.map.get(*p + side * *s) == Tile::Rock
            })
        })
        .collect();
    rng.shuffle(&mut spots);
    for (p, d) in spots {
        if floor.torches.iter().all(|(q, _)| (*q - p).length_squared() >= 49) {
            floor.torches.push((p, d));
        }
    }
    floor.torches.sort_by_key(|(p, _)| (p.y, p.x));
}

impl Floor {
    /// Compared by client and server to catch a mismatch immediately.
    #[must_use]
    pub fn checksum(&self) -> u64 {
        use std::hash::Hasher;
        let mut h = das_rules::content::Fnv(0xcbf2_9ce4_8422_2325);
        for (_, t) in self.map.iter() {
            h.write(&[t as u8]);
        }
        h.write(&(self.placements.len() as u32).to_le_bytes());
        h.finish()
    }

    #[must_use]
    pub fn room_at(&self, pos: Vec2) -> Option<usize> {
        let t = tile_of(pos);
        self.rooms.iter().position(|r| r.contains(t))
    }

    /// Plain-text map for tools, tests and bug reports.
    #[must_use]
    pub fn ascii(&self) -> String {
        let mut grid: Vec<Vec<char>> =
            (0..self.map.height).map(|_| Vec::with_capacity(self.map.width as usize)).collect();
        for (p, t) in self.map.iter() {
            grid[p.y as usize].push(match t {
                Tile::Rock => ' ',
                Tile::Floor => '.',
                Tile::Water => '~',
                Tile::Pillar => 'O',
                Tile::Cracked => '%',
            });
        }
        let mut put = |pos: Vec2, c| grid[pos.y as usize][pos.x as usize] = c;
        for p in &self.placements {
            match *p {
                Placement::Monster { pos, elite, .. } => put(pos, if elite { 'M' } else { 'm' }),
                Placement::Boss { pos, .. } => put(pos, 'B'),
                Placement::Hazard { pos, .. } => put(pos, '^'),
                Placement::Chest { pos, .. } => put(pos, '$'),
                Placement::Altar { pos } => put(pos, '+'),
                Placement::Inscription { pos, .. } => put(pos, '?'),
            }
        }
        put(self.start, '@');
        if !self.placements.iter().any(|p| matches!(p, Placement::Boss { .. })) {
            put(self.exit, '>');
        }
        grid.into_iter().map(|r| r.into_iter().collect::<String>() + "\n").collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_rules::ContentDb;
    use proptest::prelude::*;
    use std::sync::LazyLock;

    static DB: LazyLock<ContentDb> =
        LazyLock::new(|| ContentDb::embedded().unwrap_or_else(|e| panic!("{e}")));

    #[test]
    fn layout_is_frozen_for_a_known_seed() {
        let a = generate(&DB.biomes[0], 1234, 1);
        let b = generate(&DB.biomes[0], 1234, 1);
        assert_eq!(a.checksum(), b.checksum());
        assert_ne!(a.checksum(), generate(&DB.biomes[0], 1235, 1).checksum());
    }

    #[test]
    fn secrets_stay_out_of_other_rooms() {
        // The first seed once put one in the rounded corner of the last vault.
        for seed in (4_121_288_413_061_057_486..).take(60) {
            let floor = generate(&DB.biomes[0], seed, 3);
            for s in floor.rooms.iter().filter(|r| r.role == RoomRole::Secret) {
                let others = floor.rooms.iter().filter(|r| r.min != s.min);
                assert!(others.into_iter().all(|r| r.gap(s) >= 0), "seed {seed}");
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(150))]
        #[test]
        fn every_floor_is_completable(seed: u64, depth in 1u32..=3) {
            let floor = generate(&DB.biomes[0], seed, depth);
            let mut field = FlowField::default();
            field.compute(&floor.map, tile_of(floor.start), u16::MAX - 1);
            prop_assert!(field.reachable(&floor.map, tile_of(floor.exit)), "exit unreachable\n{}", floor.ascii());
            prop_assert!(floor.rooms.len() >= 7, "only {} rooms", floor.rooms.len());
            for p in &floor.placements {
                let pos = match *p {
                    Placement::Monster { pos, .. } | Placement::Boss { pos, .. } | Placement::Hazard { pos, .. }
                    | Placement::Altar { pos } | Placement::Inscription { pos, .. } => pos,
                    Placement::Chest { pos, .. } => {
                        let i = floor.room_at(pos).expect("chests are in rooms");
                        if floor.rooms[i].role == RoomRole::Secret { continue; }
                        pos
                    }
                };
                prop_assert!(field.reachable(&floor.map, tile_of(pos)), "{p:?} unreachable\n{}", floor.ascii());
            }
            // Secrets open up once their wall is broken.
            let mut opened = floor.map.clone();
            for (t, tile) in floor.map.iter() {
                if tile == Tile::Cracked { opened.set(t, Tile::Floor); }
            }
            field.compute(&opened, tile_of(floor.start), u16::MAX - 1);
            for r in floor.rooms.iter().filter(|r| r.role == RoomRole::Secret) {
                prop_assert!(field.reachable(&opened, r.centre()));
            }
            // Nothing hostile is waiting on top of the player.
            for p in &floor.placements {
                if let Placement::Monster { pos, .. } = p {
                    prop_assert!(pos.distance(floor.start) > 5.0, "monster at spawn");
                }
            }
        }
    }

    #[test]
    fn rooms_have_one_exit_and_one_start() {
        for seed in 0..40 {
            let f = generate(&DB.biomes[0], seed, 1);
            let count = |role| f.rooms.iter().filter(|r| r.role == role).count();
            assert_eq!((count(RoomRole::Start), count(RoomRole::Exit)), (1, 1), "seed {seed}");
            assert_eq!(count(RoomRole::Treasure), 1);
        }
    }
}
