//! Headless dedicated server. One process hosts one party.

use das_net::{DEFAULT_PORT, GameServer};
use das_rules::{ContentDb, TICK_DT};
use das_sim::RunConfig;
use std::{
    collections::hash_map::RandomState,
    error::Error,
    hash::{BuildHasher, Hasher},
    path::PathBuf,
    str::FromStr,
    sync::Arc,
    time::{Duration, Instant},
};

const USAGE: &str = "dungeons-server [--port N] [--seed N] [--difficulty 0-2] [--content DIR]";

struct Options {
    port: u16,
    seed: u64,
    difficulty: u8,
    content: Option<PathBuf>,
}

fn parse() -> Result<Option<Options>, String> {
    let mut options = Options {
        port: DEFAULT_PORT,
        seed: RandomState::new().build_hasher().finish(),
        difficulty: 1,
        content: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--help" || flag == "-h" {
            return Ok(None);
        }
        let value = args.next().ok_or(format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--port" => options.port = number(&flag, &value)?,
            "--seed" => options.seed = number(&flag, &value)?,
            "--difficulty" => options.difficulty = number(&flag, &value)?,
            "--content" => options.content = Some(value.into()),
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    Ok(Some(options))
}

fn number<T: FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("{flag}: '{value}' is not a valid number"))
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = match parse() {
        Ok(Some(o)) => o,
        Ok(None) => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(e) => return Err(format!("{e}\n{USAGE}").into()),
    };
    let db = Arc::new(match &options.content {
        Some(dir) => ContentDb::load(dir)?,
        None => ContentDb::embedded()?,
    });
    if usize::from(options.difficulty) >= db.tuning.difficulties.len() {
        return Err("difficulty is out of range".into());
    }
    let mut server = GameServer::new(db, RunConfig { seed: options.seed, difficulty: options.difficulty });
    let addr = server.listen(options.port)?;
    println!("listening on {addr}, seed {}", options.seed);

    let tick = Duration::from_secs_f32(TICK_DT);
    let mut last = Instant::now();
    let mut players = 0;
    loop {
        let now = Instant::now();
        server.update(now - last);
        last = now;
        if server.player_count() != players {
            players = server.player_count();
            println!("players: {players}");
        }
        std::thread::sleep(tick.saturating_sub(now.elapsed()) / 2);
    }
}
