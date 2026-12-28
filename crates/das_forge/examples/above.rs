//! Draws props as the Keeper sees them, in a grid:
//! `cargo run --release -p das_forge --example above -- out.ppm size columns name ...`

use das_forge::{cast, look, models};
use glam::Vec3;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let size: usize = args[1].parse().unwrap_or(300);
    let columns: usize = args[2].parse().unwrap_or(6);
    let wanted = &args[3..];
    let mut found: Vec<_> = models().into_iter().filter(|m| wanted.contains(&m.name)).collect();
    found.sort_by_key(|m| wanted.iter().position(|w| *w == m.name));
    let cells: Vec<Vec<u8>> = cast(found)
        .iter()
        .map(|(m, shape)| {
            eprintln!("{}: {} faces", m.name, shape.indices.len() / 3);
            let lo = shape.positions.iter().fold(Vec3::INFINITY, |a, p| a.min(Vec3::from(*p)));
            let hi = shape.positions.iter().fold(Vec3::NEG_INFINITY, |a, p| a.max(Vec3::from(*p)));
            look::draw(shape, 0.5, 0.75, size, (lo + hi) * 0.5, (hi - lo).length() * 0.92)
        })
        .collect();
    let rows = cells.len().div_ceil(columns);
    let mut out = format!("P6 {} {} 255\n", size * columns, size * rows).into_bytes();
    for y in 0..rows * size {
        for x in 0..columns {
            match cells.get(y / size * columns + x) {
                Some(c) => out.extend(&c[y % size * size * 3..(y % size + 1) * size * 3]),
                None => out.extend(vec![22; size * 3]),
            }
        }
    }
    std::fs::write(&args[0], out)
}
