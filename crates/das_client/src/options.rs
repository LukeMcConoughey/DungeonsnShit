//! Command line, content loading, and the scripted capture used for testing.

use crate::{Screen, session::Content};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use das_rules::{ContentDb, ContentError};
use std::{net::SocketAddr, path::PathBuf, sync::Arc};

pub const USAGE: &str = "dungeons [options]

  --connect ADDR      join a server right away (IP or IP:PORT)
  --class N           hero for --connect and --autoplay (0, 1 or 2)
  --seed N            play a specific dungeon
  --floor N           start solo and hosted games on this floor
  --content DIR       load content files from a folder
  --autoplay          let the built-in bot play
  --keeper            be the Keeper, instead of a hero
  --land N            with --keeper: which land, from 0 to 5
  --rigor N           with --keeper: how hard, from 0 to 2
  --skip SECONDS      with --keeper: how much the bot has already played
  --size WxH          window size
  --shots DIR T,T..   save a screenshot at each time in seconds, then quit
  --film DIR WHAT     save every frame and sound, for example frames=96,zoom=0.8/0.5,chase
  --slow N            run N times slower than life, to study effects
  --menu NAME         with --shots: open a menu (inventory, boons, settings, keys, lands, raid)";

#[derive(Resource, Debug, Clone, Default)]
pub struct Options {
    pub connect: Option<SocketAddr>,
    pub class: u16,
    pub seed: Option<u64>,
    pub floor: Option<u32>,
    pub content: Option<PathBuf>,
    pub autoplay: bool,
    pub keeper: bool,
    pub skip: f32,
    pub land: usize,
    pub rigor: Option<u8>,
    pub size: Option<(u32, u32)>,
    pub shots: Option<(PathBuf, Vec<f32>)>,
    pub film: Option<crate::film::Shoot>,
    pub menu: Option<String>,
    /// Runs the game this many times slower than life, to study effects.
    pub slow: Option<f32>,
}

pub fn parse() -> Result<Option<Options>, String> {
    let mut o = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        let bad = |v: &str| format!("{flag}: cannot understand '{v}'");
        match flag.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "--autoplay" => o.autoplay = true,
            "--keeper" => o.keeper = true,
            "--skip" => {
                let v = value()?;
                o.skip = v.parse().map_err(|_| bad(&v))?;
            }
            "--land" => {
                let v = value()?;
                o.land = v.parse().map_err(|_| bad(&v))?;
            }
            "--rigor" => {
                let v = value()?;
                o.rigor = Some(v.parse().ok().filter(|r| *r < 3).ok_or_else(|| bad(&v))?);
            }
            "--connect" => {
                let v = value()?;
                o.connect = Some(parse_address(&v).ok_or_else(|| bad(&v))?);
            }
            "--class" => {
                let v = value()?;
                o.class = v.parse().map_err(|_| bad(&v))?;
            }
            "--seed" => {
                let v = value()?;
                o.seed = Some(v.parse().map_err(|_| bad(&v))?);
            }
            "--floor" => {
                let v = value()?;
                o.floor = Some(v.parse().map_err(|_| bad(&v))?);
            }
            "--content" => o.content = Some(value()?.into()),
            "--menu" => o.menu = Some(value()?),
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or_else(|| bad(&v))?;
                o.size = Some((w.parse().map_err(|_| bad(&v))?, h.parse().map_err(|_| bad(&v))?));
            }
            "--slow" => {
                let v = value()?;
                o.slow = Some(v.parse().ok().filter(|n| *n >= 1.0).ok_or_else(|| bad(&v))?);
            }
            "--film" => {
                let dir = value()?;
                let v = value()?;
                o.film = Some(crate::film::Shoot::parse(dir.into(), &v).ok_or_else(|| bad(&v))?);
            }
            "--shots" => {
                let dir = value()?;
                let v = value()?;
                let times = v.split(',').map(str::parse).collect::<Result<_, _>>().map_err(|_| bad(&v))?;
                o.shots = Some((dir.into(), times));
            }
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    Ok(Some(o))
}

/// Accepts `1.2.3.4` and `1.2.3.4:7777`.
pub fn parse_address(text: &str) -> Option<SocketAddr> {
    let text = text.trim();
    text.parse().ok().or_else(|| Some(SocketAddr::new(text.parse().ok()?, das_net::DEFAULT_PORT)))
}

/// Uses `--content`, else a `content` folder beside the executable, else the
/// files built into it.
pub fn load_content(o: &Options) -> Result<Content, ContentError> {
    let db = match content_dir(o) {
        Some(d) => ContentDb::load(&d)?,
        None => ContentDb::embedded()?,
    };
    Ok(Content(Arc::new(db)))
}

/// Where to read content from, if not from the program itself.
pub fn content_dir(o: &Options) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("content")));
    o.content.clone().or(beside.filter(|p| p.is_dir()))
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, slow_down).add_systems(Update, take_shots);
}

fn slow_down(options: Res<Options>, mut time: ResMut<Time<Virtual>>) {
    if let Some(n) = options.slow {
        time.set_relative_speed(1.0 / n);
    }
}

fn take_shots(
    mut commands: Commands,
    options: Res<Options>,
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    mut started: Local<Option<f32>>,
    mut taken: Local<usize>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some((dir, times)) = &options.shots else { return };
    // The clock starts with the game, or at once when looking at the menu.
    let wants_game = options.autoplay || options.connect.is_some() || options.keeper;
    if wants_game && *screen.get() == Screen::Menu {
        return;
    }
    let t = time.elapsed_secs() - *started.get_or_insert(time.elapsed_secs());
    if let Some(at) = times.get(*taken) {
        if t >= *at {
            let path = dir.join(format!("shot-{:02}.png", *taken));
            *taken += 1;
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
    } else if times.last().is_some_and(|last| {
        // Slow machines take a while to write the last one down.
        let saved = (0..times.len()).all(|i| dir.join(format!("shot-{i:02}.png")).exists());
        t > last + if saved { 2.0 } else { 40.0 }
    }) {
        exit.write(AppExit::Success);
    }
}
