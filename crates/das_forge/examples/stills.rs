//! Lays every picture out on one sheet: `stills OUT.ppm`.

use das_forge::stills::{SIZE, all};
use std::io::Write;

const ACROSS: usize = 10;

fn main() -> std::io::Result<()> {
    let pictures = all();
    let rows = pictures.len().div_ceil(ACROSS);
    let (w, h) = (ACROSS * SIZE, rows * SIZE);
    let mut sheet = vec![0u8; w * h * 3];
    for (i, p) in pictures.iter().enumerate() {
        println!("{i} {}", p.name);
        let (x, y) = (i % ACROSS * SIZE, i / ACROSS * SIZE);
        for (row, line) in p.rgb.chunks(SIZE * 3).enumerate() {
            let at = ((y + row) * w + x) * 3;
            sheet[at..at + line.len()].copy_from_slice(line);
        }
    }
    let Some(out) = std::env::args().nth(1) else { return Ok(()) };
    let mut f = std::fs::File::create(out)?;
    writeln!(f, "P6 {w} {h} 255")?;
    f.write_all(&sheet)
}
