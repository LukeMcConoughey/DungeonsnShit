//! Being the Keeper: the dungeon seen from its own ceiling.
//!
//! The rules are in `das_keep`, which steps twenty times a second and knows
//! nothing about any of this. Here is everything one sees and touches: the
//! ground, whoever lives on it, the hand, and the panel at the bottom.

mod folk;
mod ground;
pub mod hand;
pub mod panel;
mod spectacle;

use crate::{
    Screen,
    menus::Panel,
    options::{self, Options},
    session::Leave,
};
use bevy::prelude::*;
use das_keep::{DT, Event, Keep, KeepDef, Outcome, auto::Auto};
use std::{
    collections::HashMap,
    hash::{BuildHasher, Hasher},
    sync::Arc,
};

/// Metres to a tile.
pub const TILE: f32 = 2.0;
/// How high a block of earth stands.
pub const TALL: f32 = 2.1;

/// Where a point of the dungeon is in the world.
pub fn place(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x * TILE, y, p.y * TILE)
}

pub fn centre(t: IVec2, y: f32) -> Vec3 {
    place(t.as_vec2() + 0.5, y)
}

/// Starts a new dungeon.
#[derive(Message, Debug, Clone, Copy)]
pub struct Enthrone;

/// Something the rules reported.
#[derive(Message, Debug, Clone)]
pub struct Happening(pub Event);

/// The game in progress.
#[derive(Resource)]
pub struct Reign {
    pub keep: Keep,
    auto: Option<Auto>,
    /// Real time not yet played.
    owed: f32,
    /// Where everybody was a step ago, so that they can be drawn between steps.
    before: HashMap<u32, Vec2>,
    /// How far from that step to this one.
    pub blend: f32,
    pub paused: bool,
}

impl Reign {
    /// Where to draw somebody.
    pub fn at(&self, id: u32, now: Vec2) -> Vec2 {
        match self.before.get(&id) {
            // Whoever moved further than anybody can walk was put there.
            Some(was) if was.distance(now) < 0.8 => was.lerp(now, self.blend),
            _ => now,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_message::<Enthrone>()
        .add_message::<Happening>()
        .add_systems(Startup, start_from_options)
        .add_systems(PreUpdate, reign.run_if(resource_exists::<Reign>))
        .add_systems(Update, (enthrone, abdicate, hold_breath));
    app.add_plugins((ground::plugin, folk::plugin, hand::plugin, spectacle::plugin, panel::plugin));
}

/// Systems that need a dungeon to look at.
pub fn reigning(screen: Res<State<Screen>>, reign: Option<Res<Reign>>) -> bool {
    *screen.get() == Screen::Keep && reign.is_some()
}

fn start_from_options(options: Res<Options>, mut start: MessageWriter<Enthrone>) {
    if options.keeper {
        start.write(Enthrone);
    }
}

fn enthrone(
    mut commands: Commands,
    mut starts: MessageReader<Enthrone>,
    options: Res<Options>,
    mut next: ResMut<NextState<Screen>>,
    mut leaves: MessageWriter<Leave>,
    mut happened: MessageWriter<Happening>,
    screen: Res<State<Screen>>,
    mut again: Local<bool>,
    mut asked: Local<bool>,
) {
    // A second game has to clear the first away, which takes a frame at the title.
    if starts.read().last().is_some() {
        *again = true;
    }
    if !*again {
        return;
    }
    if *screen.get() != Screen::Menu {
        if !std::mem::replace(&mut *asked, true) {
            leaves.write(Leave(None));
        }
        return;
    }
    *asked = false;
    *again = false;
    let def = match options::content_dir(&options).map_or_else(KeepDef::embedded, |d| KeepDef::load(&d)) {
        Ok(d) => Arc::new(d),
        Err(e) => {
            leaves.write(Leave(Some(format!("Could not start: {e}"))));
            return;
        }
    };
    let seed = options
        .seed
        .unwrap_or_else(|| std::collections::hash_map::RandomState::new().build_hasher().finish());
    let mut keep = Keep::new(def, seed);
    let mut auto = options.autoplay.then(Auto::default);
    if let Some(a) = &mut auto {
        while keep.time < options.skip && keep.outcome == Outcome::Going {
            for c in a.think(&keep) {
                keep.command(c);
            }
            keep.step();
            keep.drain_events();
        }
    }
    for e in keep.drain_events() {
        happened.write(Happening(e));
    }
    commands.insert_resource(Reign {
        keep,
        auto,
        owed: 0.0,
        before: HashMap::new(),
        blend: 1.0,
        paused: false,
    });
    next.set(Screen::Keep);
}

fn abdicate(mut commands: Commands, mut leaves: MessageReader<Leave>, reign: Option<Res<Reign>>) {
    if leaves.read().last().is_some() && reign.is_some() {
        commands.remove_resource::<Reign>();
    }
}

/// Nothing happens while something is being read.
fn hold_breath(reign: Option<ResMut<Reign>>, panel: Res<Panel>) {
    if let Some(mut r) = reign {
        let paused = !matches!(*panel, Panel::None | Panel::Reckoning);
        if r.paused != paused {
            r.paused = paused;
        }
    }
}

fn reign(time: Res<Time>, mut reign: ResMut<Reign>, mut happened: MessageWriter<Happening>) {
    let r = &mut *reign;
    if !r.paused {
        // A long hitch is forgiven instead of caught up with.
        r.owed = (r.owed + time.delta_secs()).min(DT * 5.0);
    }
    while r.owed >= DT {
        r.owed -= DT;
        r.before.clear();
        r.before.extend(r.keep.units.iter().map(|u| (u.id, u.pos)));
        if let Some(a) = &mut r.auto {
            for c in a.think(&r.keep) {
                r.keep.command(c);
            }
        }
        r.keep.step();
    }
    r.blend = r.owed / DT;
    for e in r.keep.drain_events() {
        happened.write(Happening(e));
    }
}

/// Repeatable chance, 0 to 1, for a tile.
fn vary(t: IVec2, salt: u32) -> f32 {
    let mut h = (t.x as u32).wrapping_mul(374_761_393)
        ^ (t.y as u32).wrapping_mul(668_265_263)
        ^ salt.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65536.0
}
