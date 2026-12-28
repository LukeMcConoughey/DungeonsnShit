//! Player preferences, saved as RON in the user's config folder.

use crate::{Screen, options::Options, palette::Vision};
use bevy::{
    audio::{GlobalVolume, Volume},
    prelude::*,
    window::PresentMode,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::RandomState,
    fs,
    hash::{BuildHasher, Hasher},
    path::PathBuf,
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
}

impl Action {
    pub const ALL: [Self; 14] = [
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
    ];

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
            } else if *b == bind {
                *b = old;
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (apply_settings.run_if(resource_changed::<Settings>), fit_interface, ease_off));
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
    if typical > SLOWEST {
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
    mut window: Query<&mut Window>,
    mut first: Local<bool>,
) {
    volume.volume = Volume::Linear(settings.volume);
    for mut w in &mut window {
        let mode = if settings.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        if w.present_mode != mode {
            w.present_mode = mode;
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
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let text = ron::to_string(&Settings::default()).expect("serializes");
        let back: Settings = ron::from_str(&text).expect("parses");
        assert_eq!(back.binds, Settings::default().binds);
    }
}
