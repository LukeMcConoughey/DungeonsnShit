//! Films the game one frame at a time, however slow the machine is.
//!
//! `--film DIR key=value,...` steps the clock by exactly one frame for every
//! picture it saves, and writes down each sound as it starts, so that both can be
//! put together afterwards without anything being out of time.

use crate::{
    Screen,
    keeper::{Reign, hand::Grasp},
    options::Options,
};
use bevy::{
    audio::PlaybackMode,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::{
    collections::HashSet,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};

/// What to film, and how the camera moves while it does.
#[derive(Debug, Clone)]
pub struct Shoot {
    pub dir: PathBuf,
    pub frames: u32,
    pub rate: f32,
    /// Everything on the screen that is not the dungeon stays.
    pub hud: bool,
    /// Follows the nearest hero rather than looking at the heart.
    pub chase: bool,
    /// Leaves the camera to the game.
    pub free: bool,
    /// From the heart, in tiles.
    pub off: [Vec2; 2],
    pub zoom: [f32; 2],
    pub yaw: [f32; 2],
    /// From looking down at a dungeon to standing in it.
    pub low: [f32; 2],
}

impl Shoot {
    pub fn parse(dir: PathBuf, text: &str) -> Option<Self> {
        let mut s = Self {
            dir,
            frames: 96,
            rate: 24.0,
            hud: false,
            chase: false,
            free: false,
            off: [Vec2::ZERO; 2],
            zoom: [0.8; 2],
            yaw: [0.0; 2],
            low: [0.0; 2],
        };
        for part in text.split(',') {
            match part.split_once('=') {
                None if part == "hud" => s.hud = true,
                None if part == "chase" => s.chase = true,
                None if part == "free" => s.free = true,
                Some((key, value)) => {
                    let v: Vec<f32> = value.split('/').map(str::parse).collect::<Result<_, _>>().ok()?;
                    let (a, b) = (*v.first()?, *v.last()?);
                    match key {
                        "frames" => s.frames = a as u32,
                        "rate" => s.rate = a.max(1.0),
                        "x" => (s.off[0].x, s.off[1].x) = (a, b),
                        "y" => (s.off[0].y, s.off[1].y) = (a, b),
                        "zoom" => s.zoom = [a, b],
                        "yaw" => s.yaw = [a, b],
                        "low" => s.low = [a, b],
                        _ => return None,
                    }
                }
                None => return None,
            }
        }
        Some(s)
    }
}

/// Frames that pass before the first picture.
const LEAD: u32 = 10;

/// How long the clock then stands still, in real time, while everything arrives.
const WAIT: Duration = Duration::from_secs(9);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, clapper.run_if(filming))
        .add_systems(Update, (steer.after(crate::keeper::hand::Steering), listen).run_if(filming))
        .add_systems(PostUpdate, (strip.before(bevy::ui::UiSystems::Prepare), roll).run_if(filming));
}

fn filming(options: Res<Options>) -> bool {
    options.film.is_some()
}

fn clapper(options: Res<Options>, mut clock: ResMut<TimeUpdateStrategy>) {
    if let Some(s) = &options.film {
        *clock = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / s.rate));
    }
}

fn roll(
    mut commands: Commands,
    options: Res<Options>,
    screen: Res<State<Screen>>,
    mut reel: Local<u32>,
    mut held: Local<Option<Instant>>,
    mut clock: ResMut<TimeUpdateStrategy>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(s) = &options.film else { return };
    if options.keeper && *screen.get() == Screen::Menu {
        return;
    }
    let path = |i: u32| s.dir.join(format!("{i:05}.png"));
    if *reel == LEAD && held.get_or_insert_with(Instant::now).elapsed() < WAIT {
        *clock = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
        return;
    }
    *clock = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / s.rate));
    if *reel >= LEAD && *reel < LEAD + s.frames {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path(*reel - LEAD)));
    }
    *reel += 1;
    let over = reel.saturating_sub(LEAD + s.frames);
    if over > 4 && (over > 60 || path(s.frames - 1).exists()) {
        exit.write(AppExit::Success);
    }
}

fn steer(
    options: Res<Options>,
    reign: Option<Res<Reign>>,
    grasp: Option<ResMut<Grasp>>,
    time: Res<Time<Real>>,
    mut at: Local<u32>,
    mut led: Local<Option<Vec2>>,
) {
    let (Some(s), Some(reign), Some(mut grasp)) = (&options.film, reign, grasp) else { return };
    if s.free {
        return;
    }
    let t = (at.saturating_sub(LEAD) as f32 / s.frames as f32).clamp(0.0, 1.0);
    *at += u32::from(time.delta_secs() > 0.0);
    // Starts and stops gently.
    let t = t * 0.7 + t * t * (3.0 - 2.0 * t) * 0.3;
    let heart = reign.keep.map.heart.as_vec2() + 0.5;
    let subject =
        reign.keep.invaders().min_by(|a, b| a.pos.distance(heart).total_cmp(&b.pos.distance(heart)));
    let goal = if s.chase { subject.map_or(led.unwrap_or(heart), |u| u.pos) } else { heart };
    let led = led.get_or_insert(goal);
    *led = led.lerp(goal, 0.06);
    let mix = |v: [f32; 2]| v[0] + (v[1] - v[0]) * t;
    grasp.bare = !s.hud;
    grasp.film(*led + s.off[0].lerp(s.off[1], t), mix(s.yaw), mix(s.zoom), mix(s.low));
}

fn strip(options: Res<Options>, mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>) {
    if options.film.as_ref().is_some_and(|s| !s.hud) {
        for mut v in &mut roots {
            v.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Writes down what is played, when and how loud, with a copy of each sound.
fn listen(
    options: Res<Options>,
    time: Res<Time<Real>>,
    store: Res<Assets<AudioSource>>,
    started: Query<(&AudioPlayer, &PlaybackSettings), Added<AudioPlayer>>,
    mut known: Local<HashSet<AssetId<AudioSource>>>,
    mut lines: Local<Option<std::fs::File>>,
    mut first: Local<Option<f32>>,
    screen: Res<State<Screen>>,
) {
    let Some(s) = &options.film else { return };
    let zero = if options.keeper && *screen.get() == Screen::Menu { None } else { Some(time.elapsed_secs()) };
    let begun = first.is_none() && zero.is_some();
    *first = first.or(zero);
    if lines.is_none() {
        *lines = std::fs::File::create(s.dir.join("sounds.txt")).ok();
    }
    let Some(file) = lines.as_mut() else { return };
    if begun && writeln!(file, "start {:.4}", time.elapsed_secs() + LEAD as f32 / s.rate).is_err() {
        warn!("the sound of the film cannot be written");
    }
    for (player, how) in &started {
        let id = player.0.id();
        let name = format!("{id:?}").chars().filter(char::is_ascii_digit).collect::<String>();
        if known.insert(id)
            && let Some(a) = store.get(id)
            && let Err(e) = std::fs::write(s.dir.join(format!("s{name}.wav")), &a.bytes)
        {
            warn!("a sound of the film cannot be written: {e}");
        }
        let looped = u8::from(matches!(how.mode, PlaybackMode::Loop));
        let line = format!(
            "{:.4} s{name}.wav {:.4} {:.4} {looped}",
            time.elapsed_secs(),
            how.volume.to_linear(),
            how.speed
        );
        if let Err(e) = writeln!(file, "{line}") {
            warn!("the sound of the film cannot be written: {e}");
        }
    }
}
