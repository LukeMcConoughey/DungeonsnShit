//! Lays pictures out on one sheet, those whose name has some words in it:
//! `stills OUT.ppm [CELL] [WORD ...]`.

use das_forge::stills::all;
use std::io::Write;

fn main() -> std::io::Result<()> {
    const ACROSS: usize = 8;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cell: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(112);
    let words = args.get(2..).unwrap_or(&[]);
    let mut pictures = all();
    pictures.retain(|p| words.is_empty() || words.iter().any(|w| p.name.contains(w.as_str())));
    let (w, h) = (ACROSS * cell, pictures.len().div_ceil(ACROSS) * cell);
    let mut sheet = vec![0u8; w * h * 3];
    for (i, p) in pictures.iter().enumerate() {
        println!("{i} {}", p.name);
        let (x, y) = (i % ACROSS * cell, i / ACROSS * cell);
        let size = usize::from(p.size);
        for row in 0..cell {
            for column in 0..cell {
                let from = (row * size / cell * size + column * size / cell) * 3;
                let to = ((y + row) * w + x + column) * 3;
                sheet[to..to + 3].copy_from_slice(&p.rgb[from..from + 3]);
            }
        }
    }
    let Some(out) = args.first() else { return Ok(()) };
    let mut f = std::fs::File::create(out)?;
    writeln!(f, "P6 {w} {h} 255")?;
    f.write_all(&sheet)
}
