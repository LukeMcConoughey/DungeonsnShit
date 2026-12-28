//! Prints a floor: `cargo run -p das_worldgen --example map -- <seed> <depth>`
fn main() {
    let mut args = std::env::args().skip(1).filter_map(|a| a.parse::<u64>().ok());
    let seed = args.next().unwrap_or(1);
    let depth = args.next().unwrap_or(1) as u32;
    match das_rules::ContentDb::embedded() {
        Ok(db) => print!("{}", das_worldgen::generate(&db.biomes[0], seed, depth).ascii()),
        Err(e) => eprintln!("{e}"),
    }
}
