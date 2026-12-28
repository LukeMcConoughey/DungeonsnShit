//! Draws models to a PPM: `cargo run --release -p das_forge --example look -- out.ppm size name[@clip:seconds] ...`

use das_forge::{cast, look, models};
use glam::Vec3;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let size: usize = args[1].parse().unwrap_or(500);
    let views = [0.35f32, -0.9, 3.5];
    let mut rows = Vec::new();
    for want in &args[2..] {
        let (name, clip) = want.split_once('@').map_or((want.as_str(), None), |(a, b)| (a, Some(b)));
        let found: Vec<_> = models().into_iter().filter(|m| m.name == name).collect();
        for (m, mut shape) in cast(found) {
            eprintln!("{}: {} faces", m.name, shape.indices.len() / 3);
            if let Some((clip, at)) = clip.and_then(|c| c.split_once(':')) {
                look::pose(&mut shape, clip, at.parse().unwrap_or(0.0));
            }
            let lo = shape.positions.iter().fold(Vec3::INFINITY, |a, p| a.min(Vec3::from(*p)));
            let hi = shape.positions.iter().fold(Vec3::NEG_INFINITY, |a, p| a.max(Vec3::from(*p)));
            let span = (hi - lo).length().min((hi - lo).max_element() * 1.12);
            let pitch = if clip.is_some() { 0.45 } else { 0.2 };
            rows.push(views.map(|y| look::draw(&shape, y, pitch, size, (lo + hi) * 0.5, span)));
        }
    }
    let mut out = format!("P6 {} {} 255\n", size * 3, size * rows.len()).into_bytes();
    for r in &rows {
        for y in 0..size {
            for v in r {
                out.extend(&v[y * size * 3..(y + 1) * size * 3]);
            }
        }
    }
    std::fs::write(&args[0], out)
}
