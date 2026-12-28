//! Developer tools: balance simulation, performance check, telemetry report.

mod balance;
mod telemetry;

use das_rules::ContentDb;
use std::{path::Path, process::ExitCode, sync::Arc};

const USAGE: &str = "das-tools <command>

  balance [runs] [--content DIR]   bots play full runs; reports win rate, killers, boons
  bench                            worst-case tick time with a full floor awake
  telemetry DIR                    summarise recorded play sessions
  check [--content DIR]            validate content files
  forge-art OUT                    sculpt every model and write the art file";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let content = args.iter().position(|a| a == "--content").and_then(|i| args.get(i + 1));
    let db = match content.map_or_else(ContentDb::embedded, |dir| ContentDb::load(Path::new(dir))) {
        Ok(db) => Arc::new(db),
        Err(e) => {
            eprintln!("content error: {e}");
            return ExitCode::FAILURE;
        }
    };
    match args.first().map(String::as_str) {
        Some("balance") => {
            let runs = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(24);
            balance::report(&db, runs);
        }
        Some("bench") => balance::bench(&db),
        Some("telemetry") => match args.get(1) {
            Some(dir) => {
                if let Err(e) = telemetry::report(Path::new(dir)) {
                    eprintln!("telemetry error: {e}");
                    return ExitCode::FAILURE;
                }
            }
            None => println!("{USAGE}"),
        },
        Some("forge-art") => match args.get(1) {
            Some(to) => {
                let pack = das_forge::forge();
                let faces: usize = pack.figures.iter().map(|f| f.shape.faces()).sum::<usize>()
                    + pack.props.iter().map(|p| p.shape.faces()).sum::<usize>();
                println!("{} figures, {} props, {faces} faces", pack.figures.len(), pack.props.len());
                if let Err(e) = std::fs::write(to, pack.encode()) {
                    eprintln!("could not write the art: {e}");
                    return ExitCode::FAILURE;
                }
            }
            None => println!("{USAGE}"),
        },
        Some("check") => println!(
            "content ok: {} abilities, {} monsters, {} boons, {} item bases, {} legendaries",
            db.abilities.len(),
            db.monsters.len(),
            db.boons.len(),
            db.bases.len(),
            db.legendaries.len()
        ),
        _ => println!("{USAGE}"),
    }
    ExitCode::SUCCESS
}
