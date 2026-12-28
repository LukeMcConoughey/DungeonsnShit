//! Player preferences, saved as RON in the user's config folder.

use crate::{Screen, options::Options, palette::Vision};
use bevy::{
    audio::{GlobalVolume, Volume},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, MonitorSelection, PresentMode, WindowMode},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::RandomState,
    fs,
    hash::{BuildHasher, Hasher},
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Primary,
    Secondary,
    Skill1,
    Skill2,
    Rite,
    Dodge,
    Flask,
    Interact,
    Inventory,
    Boons,
    /// From here on only a Keeper needs them.
    Halt,
    Faster,
    Slower,
    Heart,
    Alert,
    TurnLeft,
    TurnRight,
    Sell,
    Possess,
}

impl Action {
    pub const ALL: [Self; 23] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Primary,
        Self::Secondary,
        Self::Skill1,
        Self::Skill2,
        Self::Rite,
        Self::Dodge,
        Self::Flask,
        Self::Interact,
        Self::Inventory,
        Self::Boons,
        Self::Halt,
        Self::Faster,
        Self::Slower,
        Self::Heart,
        Self::Alert,
        Self::TurnLeft,
        Self::TurnRight,
        Self::Sell,
        Self::Possess,
    ];

    /// Whether only a Keeper needs it. Moving is for everybody.
    pub fn keeps(self) -> bool {
        self as u8 >= Self::Halt as u8
    }

    /// Whether two of them can never be meant at the same time.
    fn apart(self, other: Self) -> bool {
        let shared = |a: Self| (a as u8) < Self::Primary as u8;
        !shared(self) && !shared(other) && self.keeps() != other.keeps()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Up => "Move up",
            Self::Down => "Move down",
            Self::Left => "Move left",
            Self::Right => "Move right",
            Self::Primary => "Primary attack",
            Self::Secondary => "Secondary attack",
            Self::Skill1 => "First skill",
            Self::Skill2 => "Second skill",
            Self::Rite => "Rite",
            Self::Dodge => "Dodge",
            Self::Flask => "Drink flask",
            Self::Interact => "Interact",
            Self::Inventory => "Inventory",
            Self::Boons => "Choose boon",
            Self::Halt => "Stop time",
            Self::Faster => "Faster",
            Self::Slower => "Slower",
            Self::Heart => "Look at the heart",
            Self::Alert => "Look at the last alarm",
            Self::TurnLeft => "Turn left",
            Self::TurnRight => "Turn right",
            Self::Sell => "Sell",
            Self::Possess => "Possess a minion",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bind {
    Key(KeyCode),
    Mouse(MouseButton),
}

impl Bind {
    pub fn label(self) -> String {
        match self {
            Self::Mouse(MouseButton::Left) => "LMB".into(),
            Self::Mouse(MouseButton::Right) => "RMB".into(),
            Self::Mouse(MouseButton::Middle) => "MMB".into(),
            Self::Mouse(b) => format!("{b:?}"),
            Self::Key(k) => {
                let text = format!("{k:?}");
                let short = text.trim_start_matches("Key").trim_start_matches("Digit").to_owned();
                short.replace("Left", " L").replace("Right", " R").trim().to_owned()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub quality: Quality,
    /// The player chose the quality, so it is not ours to change.
    pub quality_chosen: bool,
    pub vision: Vision,
    /// 0 to 1.
    pub screen_shake: f32,
    pub ui_scale: f32,
    pub volume: f32,
    /// Drones and noises off. Half is as intended.
    pub ambience: f32,
    pub damage_numbers: bool,
    /// Left click moves and attacks, as in the classics.
    pub click_to_move: bool,
    pub vsync: bool,
    /// Without a frame round it, as large as the screen.
    pub borderless: bool,
    /// Frames a second at most. 0 is as many as there are.
    pub frame_cap: u32,
    pub shadows: bool,
    pub occlusion: bool,
    pub bloom: bool,
    /// Keeps the cursor inside the window.
    pub confine: bool,
    /// The view moves when the cursor touches the edge of the window.
    pub edge_scroll: bool,
    pub scroll_speed: f32,
    /// Advice for new Keepers.
    pub hints: bool,
    /// Which of it has been taken, a bit for each.
    pub hints_over: u16,
    /// Blows, spells and voices. Half is as intended.
    pub effects: f32,
    pub difficulty: u8,
    /// Writes anonymous play events to a local file. Never sent anywhere.
    pub telemetry: bool,
    pub tutorial_done: bool,
    pub last_address: String,
    /// Identifies this player to servers when reconnecting.
    pub token: u64,
    pub binds: Vec<(Action, Bind)>,
    pub best_floor: u32,
    pub victories: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: Quality::High,
            quality_chosen: false,
            vision: Vision::Standard,
            screen_shake: 0.7,
            ui_scale: 1.0,
            volume: 0.7,
            ambience: 0.5,
            damage_numbers: true,
            click_to_move: false,
            vsync: true,
            borderless: false,
            frame_cap: 0,
            shadows: true,
            occlusion: true,
            bloom: true,
            confine: false,
            edge_scroll: true,
            scroll_speed: 1.0,
            hints: true,
            hints_over: 0,
            effects: 0.5,
            difficulty: 1,
            telemetry: false,
            tutorial_done: false,
            last_address: "127.0.0.1".into(),
            token: RandomState::new().build_hasher().finish(),
            binds: default_binds(),
            best_floor: 0,
            victories: 0,
        }
    }
}

pub fn default_binds() -> Vec<(Action, Bind)> {
    use {Bind::*, KeyCode as K};
    vec![
        (Action::Up, Key(K::KeyW)),
        (Action::Down, Key(K::KeyS)),
        (Action::Left, Key(K::KeyA)),
        (Action::Right, Key(K::KeyD)),
        (Action::Primary, Mouse(MouseButton::Left)),
        (Action::Secondary, Mouse(MouseButton::Right)),
        (Action::Skill1, Key(K::KeyQ)),
        (Action::Skill2, Key(K::KeyE)),
        (Action::Rite, Key(K::KeyC)),
        (Action::Dodge, Key(K::Space)),
        (Action::Flask, Key(K::KeyR)),
        (Action::Interact, Key(K::KeyF)),
        (Action::Inventory, Key(K::KeyI)),
        (Action::Boons, Key(K::KeyB)),
        (Action::Halt, Key(K::Space)),
        (Action::Faster, Key(K::Period)),
        (Action::Slower, Key(K::Comma)),
        (Action::Heart, Key(K::KeyH)),
        (Action::Alert, Key(K::KeyV)),
        (Action::TurnLeft, Key(K::KeyQ)),
        (Action::TurnRight, Key(K::KeyE)),
        (Action::Sell, Key(K::KeyX)),
        (Action::Possess, Key(K::KeyF)),
    ]
}

/// `%APPDATA%` on Windows, the XDG or macOS equivalent elsewhere.
pub fn data_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("DungeonsAndShit")
}

impl Settings {
    pub fn load() -> Self {
        let path = data_dir().join("settings.ron");
        let mut s: Self = match fs::read_to_string(&path) {
            Ok(text) => ron::from_str(&text).unwrap_or_else(|e| {
                eprintln!("ignoring unreadable {}: {e}", path.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        // Actions added since the file was written get their default key.
        for (a, b) in default_binds() {
            if !s.binds.iter().any(|(x, _)| *x == a) {
                s.binds.push((a, b));
            }
        }
        s
    }

    fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let dir = data_dir();
        fs::create_dir_all(&dir)?;
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?;
        // Written aside first, so a crash cannot leave half a file.
        let temporary = dir.join("settings.ron.new");
        fs::write(&temporary, text)?;
        fs::rename(temporary, dir.join("settings.ron"))?;
        Ok(())
    }

    pub fn bind(&self, action: Action) -> Bind {
        self.binds.iter().find(|(a, _)| *a == action).map_or(Bind::Key(KeyCode::F24), |(_, b)| *b)
    }

    /// Assigns a key, swapping with whatever action used it before.
    pub fn rebind(&mut self, action: Action, bind: Bind) {
        let old = self.bind(action);
        for (a, b) in &mut self.binds {
            if *a == action {
                *b = bind;
            } else if *b == bind && !a.apart(action) {
                *b = old;
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (apply_settings.run_if(resource_changed::<Settings>), fit_interface, ease_off))
        .add_systems(Last, hold_back);
}

/// Waits out the rest of a frame when there is a limit.
fn hold_back(settings: Res<Settings>, mut last: Local<Option<Instant>>) {
    if settings.frame_cap > 0
        && let Some(was) = *last
    {
        let whole = Duration::from_secs_f64(1.0 / f64::from(settings.frame_cap));
        let left = whole.saturating_sub(was.elapsed());
        // Sleeping is only good to a millisecond or so.
        if left > Duration::from_micros(1500) {
            std::thread::sleep(left - Duration::from_micros(1500));
        }
        while was.elapsed() < whole {
            std::hint::spin_loop();
        }
    }
    *last = Some(Instant::now());
}

/// Steps the quality down when this machine cannot keep up with it. Only until
/// the player picks one, and never while someone is taking pictures.
fn ease_off(
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    options: Res<Options>,
    mut settings: ResMut<Settings>,
    mut seen: Local<(f32, u32)>,
) {
    /// Seconds to watch before judging, after a first second of loading.
    const WATCH: f32 = 4.0;
    const SLOWEST: f32 = 1.0 / 50.0;
    // Whoever asked for 30 frames a second is getting what they asked for.
    let slowest = if settings.frame_cap > 0 { SLOWEST.max(1.2 / settings.frame_cap as f32) } else { SLOWEST };
    if settings.quality_chosen || options.shots.is_some() || *screen.get() == Screen::Menu {
        *seen = (-1.0, 0);
        return;
    }
    let dt = time.delta_secs();
    // One long hitch is a hiccup, not a slow machine.
    seen.0 += dt.min(0.1);
    if seen.0 <= 0.0 {
        return;
    }
    seen.1 += 1;
    if seen.0 < WATCH {
        return;
    }
    let typical = seen.0 / seen.1 as f32;
    *seen = (-1.0, 0);
    if typical > slowest {
        let next = match settings.quality {
            Quality::High => Quality::Medium,
            _ => Quality::Low,
        };
        if settings.quality != next {
            info!(
                "{:.0} ms a frame is too slow, so graphics quality is now {}",
                typical * 1000.0,
                next.label()
            );
            settings.quality = next;
        }
    }
}

/// The interface is laid out for a window 900 high and grows with it.
fn fit_interface(settings: Res<Settings>, window: Query<&Window>, mut scale: ResMut<UiScale>) {
    let height = window.iter().next().map_or(900.0, Window::height);
    let wanted = settings.ui_scale * (height / 900.0).clamp(0.5, 3.0);
    if (scale.0 - wanted).abs() > 0.001 {
        scale.0 = wanted;
    }
}

fn apply_settings(
    settings: Res<Settings>,
    mut volume: ResMut<GlobalVolume>,
    mut window: Query<(&mut Window, &mut CursorOptions)>,
    mut first: Local<bool>,
) {
    volume.volume = Volume::Linear(settings.volume);
    for (mut w, mut cursor) in &mut window {
        let grab = if settings.confine { CursorGrabMode::Confined } else { CursorGrabMode::None };
        if cursor.grab_mode != grab {
            cursor.grab_mode = grab;
        }
        let mode = if settings.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        if w.present_mode != mode {
            w.present_mode = mode;
        }
        let shape = if settings.borderless {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        if w.mode != shape {
            w.mode = shape;
        }
    }
    // The first change is the load itself.
    if std::mem::replace(&mut *first, true)
        && let Err(e) = settings.save()
    {
        warn!("could not save settings: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebinding_swaps_instead_of_doubling_up() {
        let mut s = Settings::default();
        s.rebind(Action::Dodge, Bind::Key(KeyCode::KeyQ));
        assert_eq!(s.bind(Action::Dodge), Bind::Key(KeyCode::KeyQ));
        assert_eq!(s.bind(Action::Skill1), Bind::Key(KeyCode::Space));
        // A Keeper stops time with the key a hero dodges with.
        assert_eq!(s.bind(Action::Halt), Bind::Key(KeyCode::Space));
        s.rebind(Action::Halt, Bind::Key(KeyCode::KeyW));
        assert_eq!(s.bind(Action::Up), Bind::Key(KeyCode::Space));
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let text = ron::to_string(&Settings::default()).expect("serializes");
        let back: Settings = ron::from_str(&text).expect("parses");
        assert_eq!(back.binds, Settings::default().binds);
    }
}
