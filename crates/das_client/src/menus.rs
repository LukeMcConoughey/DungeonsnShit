//! Every full-screen panel: title, pause, settings, inventory, boons, results.
//!
//! A panel is rebuilt from scratch whenever something it shows changes. That
//! is far simpler than patching, and panels are small.

use crate::{
    Screen,
    art::Art,
    icons::Emblems,
    icons::picture,
    keeper::{
        Enthrone, Reign, Rules,
        campaign::Campaign,
        hand::{Grasp, Tool},
        panel::{Tab, boon_still},
    },
    library::Library,
    options::{self, Options},
    palette,
    session::{Content, GameEvent, Leave, Session, Start},
    settings::{Action, Bind, Quality, Settings, default_binds},
    telemetry::Diary,
    widgets::{
        BAD, BONE, BRASS, Chosen, DIM, GOLD, GOOD, INK, INK_LIGHT, Pressed, button, label, panel, pressable,
        stack,
    },
};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::MouseWheel,
    },
    picking::hover::Hovered,
    prelude::*,
    text::LineHeight,
};
use das_keep::{KeepDef, Kind, Sentence, What};
use das_rules::{
    ContentDb,
    content::{ArchetypeDef, RITE},
    effects::{Damage, Effect, Shape},
    items::{Item, Rarity, Slot},
    stats::Stat,
};
use das_sim::{Command as GameCommand, HeroSheet, RunPhase};

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Panel {
    #[default]
    None,
    Title,
    /// Which land to dig under.
    Lands,
    /// Who to be, for those who would rather come in from above.
    Raid,
    Pause,
    Settings,
    Keys,
    Inventory,
    Boons,
    Summary,
    /// The end of a Keeper's dungeon. The keeper draws it.
    Reckoning,
    /// Free text for the local play diary.
    Feedback,
}

/// Everything a button can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Class(u16),
    Difficulty(u8),
    /// Look at one of the lands, or dig under it.
    Land(usize),
    Begin(usize),
    /// The same land once more.
    Again,
    /// The dungeon that was left in a land.
    Resume(usize),
    /// Let somebody come along to the next land. Past the end is nobody.
    Bring(u8),
    /// What becomes of a Lord on the rack.
    Fate(das_keep::world::Sentence),
    /// What the Library works on.
    Study(What),
    /// Do not wait for the next attack.
    Hasten,
    /// Stop time, or let it go on.
    Halt,
    Speed(u8),
    Judge(u32, Sentence),
    /// Look at a tile.
    Look(Option<IVec2>),
    /// Look at whatever is worst.
    Alarm,
    /// No more of this hint.
    Hush,
    /// Open one of the Keeper's sets of cards.
    Tab(Tab),
    /// Take up one of the Keeper's tools, or put it down.
    Tool(Tool),
    /// Pick up one of the Keeper's minions.
    Fetch(Kind),
    Solo,
    Host,
    Join,
    EditAddress,
    Open(Panel),
    Back,
    Quit,
    Leave,
    NewRun(u16),
    Quality,
    Vision,
    Shake,
    Scale,
    Volume,
    Ambience,
    Numbers,
    ClickToMove,
    Vsync,
    Window,
    FrameCap,
    Shadows,
    Occlusion,
    Bloom,
    Confine,
    EdgeScroll,
    ScrollSpeed,
    Effects,
    Hints,
    Telemetry,
    ReplayTutorial,
    Rebind(Action),
    ResetKeys,
    Bag(u32),
    Worn(Slot),
    SalvageUpTo(Rarity),
    Boon(u8),
    SendFeedback,
}

#[derive(Resource, Default)]
pub struct Menu {
    pub class: u16,
    /// Set to rebuild the open panel.
    dirty: bool,
    /// Asked once already whether something may be lost.
    sure: bool,
    notice: Option<String>,
    /// Text being typed, when a field has focus.
    typing: Option<String>,
    rebinding: Option<Action>,
    /// Where Back goes from settings.
    from: Panel,
    hovered: Option<u32>,
    opened: bool,
}

#[derive(Component)]
struct PanelRoot;

#[derive(Component)]
struct Details;

/// Shows an item's details when the cursor is over it.
#[derive(Component)]
struct Shows(Item);

pub fn plugin(app: &mut App) {
    app.init_resource::<Panel>()
        .init_resource::<Menu>()
        .init_resource::<Views>()
        .add_systems(PostStartup, hang)
        .add_systems(OnEnter(Screen::Menu), |mut p: ResMut<Panel>| *p = Panel::Title)
        .add_systems(OnEnter(Screen::Game), |mut p: ResMut<Panel>| *p = Panel::None)
        .add_systems(OnEnter(Screen::Keep), |mut p: ResMut<Panel>| *p = Panel::None)
        .add_systems(
            Update,
            (open_from_options, keys, typing, act, watch, rebuild, inspect, scroll, pause).chain(),
        );
}

/// `--menu` opens a panel for screenshots.
fn open_from_options(
    options: Res<Options>,
    session: Option<Res<Session>>,
    mut menu: ResMut<Menu>,
    mut panel: ResMut<Panel>,
    time: Res<Time>,
) {
    if menu.opened {
        return;
    }
    let sheet = session.as_ref().and_then(|s| s.client.sheet.as_ref());
    let ready = match options.menu.as_deref() {
        Some("boons") => sheet.is_some_and(|s| s.offer.is_some()),
        Some("inventory") if options.autoplay => sheet.is_some_and(|s| !s.bag.is_empty()),
        _ => !options.autoplay || (sheet.is_some() && time.elapsed_secs() > 6.0),
    };
    let wanted = match options.menu.as_deref() {
        Some("inventory") => Panel::Inventory,
        Some("boons") => Panel::Boons,
        Some("settings") => Panel::Settings,
        Some("keys") => Panel::Keys,
        Some("pause") => Panel::Pause,
        Some("lands") => Panel::Lands,
        Some("raid") => Panel::Raid,
        _ => return,
    };
    if ready {
        menu.opened = true;
        *panel = wanted;
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    screen: Res<State<Screen>>,
    mut settings: ResMut<Settings>,
    session: Option<ResMut<Session>>,
    mut grasp: ResMut<Grasp>,
    mut menu: ResMut<Menu>,
    mut panel: ResMut<Panel>,
    shown: Query<(&Hovered, &Shows)>,
) {
    if let Some(action) = menu.rebinding {
        let key = keys.get_just_pressed().next().map(|k| Bind::Key(*k));
        let button = mouse.get_just_pressed().next().map(|b| Bind::Mouse(*b));
        match key.or(button) {
            Some(Bind::Key(KeyCode::Escape)) => menu.rebinding = None,
            Some(b) => {
                settings.rebind(action, b);
                menu.rebinding = None;
            }
            None => return,
        }
        menu.dirty = true;
        return;
    }
    if menu.typing.is_some() {
        return;
    }
    let escape = keys.just_pressed(KeyCode::Escape);
    if *screen.get() == Screen::Menu {
        if escape && *panel != Panel::Title {
            *panel = Panel::Title;
        }
        return;
    }
    if *screen.get() == Screen::Keep {
        if escape {
            *panel = match *panel {
                // It puts down first what is in the hand.
                Panel::None if grasp.tool != Tool::Bare || grasp.scene > 0.0 => {
                    grasp.tool = Tool::Bare;
                    Panel::None
                }
                Panel::None => Panel::Pause,
                Panel::Settings | Panel::Keys => menu.from,
                Panel::Reckoning => Panel::Reckoning,
                _ => Panel::None,
            };
        }
        return;
    }
    let Some(mut session) = session else { return };
    let tapped = |a: Action| match settings.bind(a) {
        Bind::Key(k) => keys.just_pressed(k),
        Bind::Mouse(m) => mouse.just_pressed(m),
    };
    if escape {
        *panel = match *panel {
            Panel::None => Panel::Pause,
            Panel::Settings | Panel::Keys => menu.from,
            Panel::Summary => Panel::Summary,
            _ => Panel::None,
        };
    } else if tapped(Action::Inventory) {
        *panel = match *panel {
            Panel::None | Panel::Boons => Panel::Inventory,
            Panel::Inventory => Panel::None,
            p => p,
        };
    } else if tapped(Action::Boons) {
        let offered = session.client.sheet.as_ref().is_some_and(|s| s.offer.is_some());
        *panel = match *panel {
            Panel::None | Panel::Inventory if offered => Panel::Boons,
            Panel::Boons => Panel::None,
            p => p,
        };
    } else if keys.just_pressed(KeyCode::F8) && *panel == Panel::None {
        menu.typing = Some(String::new());
        *panel = Panel::Feedback;
    }
    if *panel == Panel::Boons {
        for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().enumerate() {
            if keys.just_pressed(k) {
                session.command(GameCommand::ChooseBoon(i as u8));
            }
        }
    }
    if *panel == Panel::Inventory
        && keys.just_pressed(KeyCode::KeyT)
        && let Some((_, item)) = shown.iter().find(|(h, _)| h.get())
    {
        session.command(GameCommand::Reforge(item.0.uid));
    }
}

/// A one-line text field, for addresses and feedback.
fn typing(
    mut presses: MessageReader<KeyboardInput>,
    mut menu: ResMut<Menu>,
    mut panel: ResMut<Panel>,
    mut settings: ResMut<Settings>,
    mut diary: ResMut<Diary>,
) {
    let menu = &mut *menu;
    let Some(text) = &mut menu.typing else {
        presses.clear();
        return;
    };
    let feedback = *panel == Panel::Feedback;
    let limit = if feedback { 280 } else { 45 };
    let mut finished = false;
    for p in presses.read().filter(|p| p.state == ButtonState::Pressed) {
        match &p.logical_key {
            Key::Character(c) if text.len() < limit => {
                // An address needs nothing beyond these, so typos cannot sneak in.
                let fits =
                    |c: &char| feedback && !c.is_control() || c.is_ascii_hexdigit() || ".:[]".contains(*c);
                text.extend(c.chars().filter(fits));
            }
            Key::Space if feedback => text.push(' '),
            Key::Backspace => {
                text.pop();
            }
            Key::Enter => finished = true,
            Key::Escape => {
                finished = true;
                if feedback {
                    text.clear();
                }
            }
            _ => continue,
        }
        menu.dirty = true;
    }
    if finished {
        let text = menu.typing.take().unwrap_or_default();
        if feedback {
            diary.feedback(&text);
            *panel = Panel::None;
        } else {
            settings.last_address = text;
        }
    }
}

/// Steps to the next value in a list, wrapping round.
fn next<T: PartialEq + Copy>(all: &[T], now: T, back: bool) -> T {
    let i = all.iter().position(|v| *v == now).unwrap_or(0);
    all[(i + if back { all.len() - 1 } else { 1 }) % all.len()]
}

/// Cycles a 0 to `top` slider in tenths.
fn notch(v: f32, low: f32, top: f32, back: bool) -> f32 {
    let v = ((v * 10.0).round() + if back { -1.0 } else { 1.0 }) / 10.0;
    if v > top + 0.01 {
        low
    } else if v < low - 0.01 {
        top
    } else {
        v
    }
}

/// Frames a second that one can settle for.
const CAPS: [u32; 6] = [0, 30, 60, 120, 144, 240];

fn act(
    mut pressed: MessageReader<Pressed>,
    mut menu: ResMut<Menu>,
    mut panel: ResMut<Panel>,
    mut settings: ResMut<Settings>,
    mut start: MessageWriter<Start>,
    mut enthrone: MessageWriter<Enthrone>,
    mut campaign: ResMut<Campaign>,
    mut leave: MessageWriter<Leave>,
    mut exit: MessageWriter<AppExit>,
    mut diary: ResMut<Diary>,
    mut session: Option<ResMut<Session>>,
) {
    for Pressed { act, alternate } in pressed.read().cloned() {
        menu.dirty = true;
        if !matches!(act, Act::Begin(_) | Act::Again) {
            menu.sure = false;
        }
        let back = alternate;
        // Clicking anywhere else accepts what was typed.
        if *panel == Panel::Raid
            && let Some(text) = menu.typing.take()
        {
            settings.last_address = text;
        }
        let mut send = |c: GameCommand| {
            if let Some(s) = &mut session {
                s.command(c);
            }
        };
        match act {
            Act::Class(c) => menu.class = c,
            Act::Land(l) => campaign.chosen = l,
            Act::Begin(l) if campaign.left(l).is_some() && !std::mem::take(&mut menu.sure) => {
                // There is something to lose, so it asks once.
                menu.sure = true;
            }
            Act::Again if *panel == Panel::Pause && !std::mem::take(&mut menu.sure) => menu.sure = true,
            Act::Begin(l) => {
                menu.notice = None;
                enthrone.write(Enthrone::Land(l));
            }
            Act::Again => {
                enthrone.write(Enthrone::Again);
            }
            Act::Resume(l) => {
                menu.notice = None;
                enthrone.write(Enthrone::Resume(l));
            }
            // The Keeper's panel sees to these.
            Act::Tab(_)
            | Act::Tool(_)
            | Act::Fetch(_)
            | Act::Study(_)
            | Act::Bring(_)
            | Act::Fate(_)
            | Act::Hasten
            | Act::Halt
            | Act::Speed(_)
            | Act::Judge(..)
            | Act::Look(_)
            | Act::Alarm
            | Act::Hush => {}
            Act::Difficulty(d) => settings.difficulty = d,
            Act::Solo => {
                menu.notice = None;
                start.write(Start::Solo { class: menu.class });
            }
            Act::Host => {
                menu.notice = None;
                start.write(Start::Host { class: menu.class });
            }
            Act::Join => match options::parse_address(&settings.last_address) {
                Some(address) => {
                    menu.notice = Some("Connecting...".into());
                    start.write(Start::Join { class: menu.class, address });
                }
                None => menu.notice = Some("That is not an address. Try something like 192.168.1.20".into()),
            },
            Act::EditAddress => menu.typing = Some(settings.last_address.clone()),
            Act::Open(p) => {
                if matches!(*panel, Panel::Title | Panel::Pause | Panel::Reckoning) {
                    menu.from = *panel;
                }
                *panel = p;
            }
            Act::Back => {
                *panel = match *panel {
                    Panel::Keys => Panel::Settings,
                    Panel::Settings => menu.from,
                    Panel::Lands | Panel::Raid => Panel::Title,
                    _ => Panel::None,
                }
            }
            Act::Quit => {
                exit.write(AppExit::Success);
            }
            Act::Leave => {
                leave.write(Leave(None));
            }
            Act::NewRun(archetype) => send(GameCommand::NewRun { archetype }),
            Act::Quality => {
                settings.quality = next(&Quality::ALL, settings.quality, back);
                settings.quality_chosen = true;
            }
            Act::Vision => settings.vision = next(&palette::Vision::ALL, settings.vision, back),
            Act::Shake => settings.screen_shake = notch(settings.screen_shake, 0.0, 1.0, back),
            Act::Scale => settings.ui_scale = notch(settings.ui_scale, 0.7, 1.6, back),
            Act::Volume => settings.volume = notch(settings.volume, 0.0, 1.0, back),
            Act::Ambience => settings.ambience = notch(settings.ambience, 0.0, 1.0, back),
            Act::Numbers => settings.damage_numbers ^= true,
            Act::ClickToMove => settings.click_to_move ^= true,
            Act::Vsync => settings.vsync ^= true,
            Act::Window => settings.borderless ^= true,
            Act::FrameCap => settings.frame_cap = next(&CAPS, settings.frame_cap, back),
            Act::Shadows => settings.shadows ^= true,
            Act::Occlusion => settings.occlusion ^= true,
            Act::Bloom => settings.bloom ^= true,
            Act::Confine => settings.confine ^= true,
            Act::EdgeScroll => settings.edge_scroll ^= true,
            Act::ScrollSpeed => settings.scroll_speed = notch(settings.scroll_speed, 0.4, 2.0, back),
            Act::Effects => settings.effects = notch(settings.effects, 0.0, 1.0, back),
            Act::Hints => settings.hints ^= true,
            Act::Telemetry => settings.telemetry ^= true,
            Act::ReplayTutorial => (settings.tutorial_done, settings.hints_over) = (false, 0),
            Act::Rebind(a) => menu.rebinding = Some(a),
            Act::ResetKeys => settings.binds = default_binds(),
            Act::Bag(uid) => {
                send(if alternate { GameCommand::Salvage(uid) } else { GameCommand::Equip(uid) })
            }
            Act::Worn(slot) => send(GameCommand::Unequip(slot)),
            Act::SalvageUpTo(r) => send(GameCommand::SalvageUpTo(r)),
            Act::Boon(i) => send(GameCommand::ChooseBoon(i)),
            Act::SendFeedback => {
                let text = menu.typing.take().unwrap_or_default();
                diary.feedback(&text);
                *panel = Panel::None;
            }
        }
    }
}

/// Opens and refreshes panels in response to the game.
fn watch(
    mut events: MessageReader<GameEvent>,
    mut leaves: MessageReader<Leave>,
    session: Option<Res<Session>>,
    mut settings: ResMut<Settings>,
    mut menu: ResMut<Menu>,
    mut panel: ResMut<Panel>,
) {
    for l in leaves.read() {
        menu.notice.clone_from(&l.0);
        menu.dirty = true;
    }
    for e in events.read() {
        match e {
            GameEvent::SheetChanged => {
                menu.dirty = true;
                let offered =
                    session.as_ref().and_then(|s| s.client.sheet.as_ref()).is_some_and(|s| s.offer.is_some());
                if *panel == Panel::Boons && !offered {
                    *panel = Panel::None;
                }
            }
            GameEvent::RunOver(r) => {
                *panel = Panel::Summary;
                settings.best_floor = settings.best_floor.max(r.depth);
                settings.victories += u32::from(r.phase == RunPhase::Victory);
            }
            GameEvent::FloorReady if *panel == Panel::Summary => *panel = Panel::None,
            _ => {}
        }
    }
}

/// A solo dungeon waits while you read. A shared one does not.
fn pause(session: Option<ResMut<Session>>, panel: Res<Panel>) {
    if let Some(mut s) = session {
        let paused = s.is_solo() && !matches!(*panel, Panel::None | Panel::Summary);
        if s.paused != paused {
            s.paused = paused;
        }
    }
}

fn scroll(mut wheel: MessageReader<MouseWheel>, mut areas: Query<(&mut ScrollPosition, &ComputedNode)>) {
    let delta: f32 = wheel.read().map(|w| if w.y.abs() > 8.0 { w.y } else { w.y * 40.0 }).sum();
    if delta == 0.0 {
        return;
    }
    for (mut at, node) in &mut areas {
        let room = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor();
        at.y = (at.y - delta).clamp(0.0, room);
    }
}

fn rebuild(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    panel: Res<Panel>,
    art: Res<Art>,
    content: Res<Content>,
    settings: Res<Settings>,
    session: Option<Res<Session>>,
    reign: Option<Res<Reign>>,
    emblems: Res<Emblems>,
    campaign: Res<Campaign>,
    rules: Res<Rules>,
    views: Res<Views>,
    roots: Query<Entity, With<PanelRoot>>,
    mut shown: Local<Panel>,
) {
    if *shown == *panel && !menu.dirty {
        return;
    }
    *shown = *panel;
    menu.dirty = false;
    menu.hovered = None;
    for e in &roots {
        commands.entity(e).despawn();
    }
    if matches!(*panel, Panel::None | Panel::Reckoning) {
        return;
    }
    let titled = matches!(*panel, Panel::Title | Panel::Lands | Panel::Raid);
    let mut root = commands.spawn((
        PanelRoot,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(20),
    ));
    if !titled {
        root.insert(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)));
    }
    let art = &*art;
    let sheet = session.as_ref().and_then(|s| s.client.sheet.as_ref());
    root.with_children(|p| match (*panel, sheet) {
        (Panel::Title, _) => title(p, art, &settings, &menu, &campaign, &rules.0),
        (Panel::Lands, _) => lands(p, art, &content, &settings, &campaign, &rules.0, (&views, menu.sure)),
        (Panel::Raid, _) => raid(p, art, &content, &settings, &menu, &emblems),
        (Panel::Pause, _) => pause_panel(p, art, session.as_deref(), reign.is_some(), menu.sure),
        (Panel::Settings, _) => settings_panel(p, art, &settings),
        (Panel::Keys, _) => keys_panel(p, art, &settings, &menu),
        (Panel::Inventory, Some(sheet)) => {
            let embers = session.as_ref().and_then(|s| s.me()).map_or(0, |m| m.embers);
            inventory(p, art, &emblems, &content, sheet, embers);
        }
        (Panel::Boons, Some(sheet)) => boons(p, art, &content, sheet, &emblems),
        (Panel::Summary, _) => {
            if let Some(s) = &session {
                summary(p, art, &content, s);
            }
        }
        (Panel::Feedback, _) => feedback(p, art, &menu),
        _ => {}
    });
}

/// Pictures of the lands, their Lords, and what one takes away from them.
#[derive(Resource, Default)]
struct Views {
    lands: Vec<Handle<Image>>,
    lords: Vec<Handle<Image>>,
    boons: Vec<Handle<Image>>,
}

fn hang(
    mut views: ResMut<Views>,
    rules: Res<Rules>,
    library: Res<Library>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut all = |n: usize, f: &dyn Fn(usize) -> String| -> Vec<_> {
        (0..n).map(|i| images.add(picture(&library.pack, &f(i)))).collect()
    };
    views.lands = all(rules.0.lands.len(), &|i| format!("land/{i}"));
    views.lords = all(rules.0.lands.len(), &|i| format!("lord/{i}"));
    views.boons = all(rules.0.boons.len(), &|i| boon_still(i).to_owned());
}

fn title(
    p: &mut ChildSpawnerCommands,
    art: &Art,
    settings: &Settings,
    menu: &Menu,
    campaign: &Campaign,
    rules: &KeepDef,
) {
    let whole = Node {
        width: percent(100),
        height: percent(100),
        padding: UiRect::axes(px(84), px(70)),
        justify_content: JustifyContent::Center,
        ..stack(FlexDirection::Column, 8.0)
    };
    let shade = LinearGradient::new(
        LinearGradient::TO_RIGHT,
        vec![
            ColorStop::new(Color::BLACK.with_alpha(0.88), percent(0)),
            ColorStop::new(Color::BLACK.with_alpha(0.0), percent(52)),
        ],
    );
    p.spawn((whole, BackgroundGradient::from(shade), Pickable::IGNORE)).with_children(|p| {
        p.spawn((
            label(&art.display_font, "Dungeons\nand Shit", 104.0, GOLD),
            LineHeight::RelativeToFont(0.88),
        ));
        p.spawn(label(&art.text_font, "Somebody has to live down here.", 24.0, BONE));
        p.spawn(Node { height: px(22), ..default() });
        let mut entry = |text: String, note: String, act: Act, first: bool| {
            let node = Node {
                width: px(430),
                padding: UiRect::axes(px(20), px(if first { 13 } else { 9 })),
                ..stack(FlexDirection::Column, 1.0)
            };
            let mut e = p.spawn(pressable(act, node));
            if first {
                e.insert(Chosen);
            }
            e.with_children(|p| {
                let size = if first { 33.0 } else { 24.0 };
                p.spawn(label(&art.display_font, text, size, if first { GOLD } else { BONE }));
                if !note.is_empty() {
                    p.spawn(label(&art.text_font, note, 16.0, DIM));
                }
            });
        };
        let going = campaign.waiting.iter().find(|w| w.land < rules.lands.len());
        if let Some(w) = going {
            let note = format!(
                "{}, attack {}, {} minutes in",
                rules.lands[w.land].name,
                w.wave + 1,
                (w.time / 60.0).ceil()
            );
            entry("Go on digging".into(), note, Act::Resume(w.land), true);
        }
        let fallen = campaign.won.iter().filter(|l| !rules.lands[**l].endless).count();
        let note = match fallen {
            0 => "Five lands, five Lords, one heart".to_owned(),
            5 => "Every land is yours. Take them again".into(),
            n => format!("{n} of 5 lands are yours"),
        };
        entry("Be the Keeper".into(), note, Act::Open(Panel::Lands), going.is_none());
        entry("Raid as a hero".into(), "Alone, or up to four of you".into(), Act::Open(Panel::Raid), false);
        entry("Settings".into(), String::new(), Act::Open(Panel::Settings), false);
        entry("Quit".into(), String::new(), Act::Quit, false);
        let line = menu.notice.clone().unwrap_or_else(|| match (campaign.longest, settings.victories) {
            (0, 0) => String::new(),
            (0, v) => format!("Kings unmade: {v}"),
            (l, _) => format!("Attacks survived in the Long Night: {l}"),
        });
        p.spawn(label(&art.text_font, line, 17.0, if menu.notice.is_some() { BAD } else { DIM }));
        p.spawn(label(
            &art.text_font,
            concat!("Version ", env!("CARGO_PKG_VERSION")),
            14.0,
            DIM.with_alpha(0.6),
        ));
    });
}

/// The map of what is up there.
fn lands(
    p: &mut ChildSpawnerCommands,
    art: &Art,
    db: &ContentDb,
    settings: &Settings,
    campaign: &Campaign,
    rules: &KeepDef,
    (views, sure): (&Views, bool),
) {
    let picture = |p: &mut ChildSpawnerCommands, h: &Handle<Image>, size: f32, tint: Color| {
        p.spawn((
            Node { width: px(size), height: px(size), flex_shrink: 0.0, border: px(1).into(), ..default() },
            BorderColor::all(BRASS),
            ImageNode::new(h.clone()).with_color(tint),
            Pickable::IGNORE,
        ));
    };
    let chosen = campaign.chosen.min(rules.lands.len() - 1);
    p.spawn(panel(Node { width: px(1330), max_width: percent(98), ..stack(FlexDirection::Column, 16.0) }))
        .with_children(|p| {
            heading(p, art, "Which land is yours next?");
            p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
                for (i, land) in rules.lands.iter().enumerate() {
                    let open = campaign.open(rules, i);
                    let node = Node {
                        width: px(206),
                        padding: px(8).into(),
                        align_items: AlignItems::Center,
                        ..stack(FlexDirection::Column, 5.0)
                    };
                    let mut e = p.spawn(pressable(Act::Land(i), node));
                    if i == chosen {
                        e.insert(Chosen);
                    }
                    e.with_children(|p| {
                        let tint = if open { Color::WHITE } else { Color::srgb(0.20, 0.20, 0.23) };
                        picture(p, &views.lands[i], 188.0, tint);
                        let color = if open { GOLD } else { DIM };
                        p.spawn(label(&art.display_font, &land.name, 20.0, color));
                        let state = match (campaign.won.contains(&i), open) {
                            (true, _) => ("Yours", GOOD),
                            (_, true) if land.endless => ("It does not end", BONE),
                            (_, true) => ("Waiting", BONE),
                            _ => ("Out of reach", DIM),
                        };
                        p.spawn(label(&art.text_font, state.0, 15.0, state.1));
                    });
                }
            });
            let land = &rules.lands[chosen];
            p.spawn(stack(FlexDirection::Row, 22.0)).with_children(|p| {
                picture(p, &views.lords[chosen], 214.0, Color::WHITE);
                p.spawn(Node { width: px(500), ..stack(FlexDirection::Column, 7.0) }).with_children(|p| {
                    p.spawn(label(&art.display_font, &land.lord.name, 30.0, GOLD));
                    p.spawn(label(&art.text_font, &land.lord.title, 17.0, DIM));
                    p.spawn(label(&art.text_font, &land.text, 19.0, BONE));
                    if !land.custom.is_empty() {
                        p.spawn(label(&art.text_font, &land.custom, 17.0, GOLD));
                    }
                    let long = if land.endless {
                        "Attacks: as many as you can stand".to_owned()
                    } else {
                        let minutes = land.waves.last().map_or(0.0, |w| w.at / 60.0);
                        format!("Attacks: {}, over {minutes:.0} minutes", land.waves.len())
                    };
                    p.spawn(label(&art.text_font, long, 16.0, DIM));
                });
                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..stack(FlexDirection::Column, 9.0) })
                    .with_children(|p| {
                        p.spawn(stack(FlexDirection::Row, 6.0)).with_children(|p| {
                            // The heroes' names for how hard it is would be the wrong way round.
                            for (i, name) in ["Gentle", "Fair", "Cruel"]
                                .iter()
                                .enumerate()
                                .take(db.tuning.difficulties.len())
                            {
                                let on = usize::from(settings.difficulty) == i;
                                button(p, art, *name, Act::Difficulty(i as u8), on);
                            }
                        });
                        let line = if campaign.boons.is_empty() {
                            "The first victory over each Lord is worth a gift that lasts.".to_owned()
                        } else {
                            "What you have brought away:".into()
                        };
                        let harder = [
                            "Heroes come a level lower.",
                            "As it was meant to be.",
                            "Heroes come a level higher, and one in four brings a friend.",
                        ][usize::from(settings.difficulty).min(2)];
                        p.spawn(label(&art.text_font, harder, 16.0, BONE));
                        p.spawn(label(&art.text_font, line, 16.0, DIM));
                        p.spawn(Node { flex_wrap: FlexWrap::Wrap, ..stack(FlexDirection::Row, 6.0) })
                            .with_children(|p| {
                                for b in campaign.boons.iter().filter(|b| **b < rules.boons.len()) {
                                    let node = Node {
                                        width: px(76),
                                        align_items: AlignItems::Center,
                                        ..stack(FlexDirection::Column, 2.0)
                                    };
                                    p.spawn(node).with_children(|p| {
                                        picture(p, &views.boons[*b], 58.0, Color::WHITE);
                                        let name = label(&art.text_font, &rules.boons[*b].name, 12.0, BONE);
                                        p.spawn((name, TextLayout::justify(Justify::Center)));
                                    });
                                }
                            });
                        let mut court: Vec<String> =
                            campaign.retinue(rules, campaign.chosen).into_iter().map(|f| f.name).collect();
                        if !court.is_empty() {
                            let last = court.pop().unwrap_or_default();
                            let all = if court.is_empty() {
                                last
                            } else {
                                format!("{} and {last}", court.join(", "))
                            };
                            let line = format!("Coming along: {all}.");
                            p.spawn(label(&art.text_font, line, 16.0, GOLD));
                        }
                    });
            });
            p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
                if let Some(w) = campaign.left(chosen) {
                    let node = Node { padding: UiRect::axes(px(30), px(10)), ..default() };
                    p.spawn((pressable(Act::Resume(chosen), node), Chosen)).with_child(label(
                        &art.display_font,
                        format!("Go on digging, attack {}", w.wave + 1),
                        28.0,
                        GOLD,
                    ));
                    let ask = if sure { "Sure? What is down there will be lost" } else { "Start over" };
                    button(p, art, ask, Act::Begin(chosen), sure);
                } else if campaign.open(rules, chosen) {
                    let node = Node { padding: UiRect::axes(px(44), px(10)), ..default() };
                    p.spawn((pressable(Act::Begin(chosen), node), Chosen)).with_child(label(
                        &art.display_font,
                        format!("Dig under {}", land.name),
                        28.0,
                        GOLD,
                    ));
                } else {
                    p.spawn(label(&art.text_font, "Take the land before it first.", 18.0, DIM));
                }
                p.spawn(Node { flex_grow: 1.0, ..default() });
                button(p, art, "Back", Act::Back, false);
            });
        });
}

fn raid(
    p: &mut ChildSpawnerCommands,
    art: &Art,
    db: &ContentDb,
    settings: &Settings,
    menu: &Menu,
    emblems: &Emblems,
) {
    p.spawn(Node {
        width: percent(100),
        height: percent(100),
        padding: px(36).into(),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..stack(FlexDirection::Column, 10.0)
    })
    .insert(Pickable::IGNORE)
    .with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Center, ..stack(FlexDirection::Column, 2.0) }).with_children(
            |p| {
                p.spawn(label(&art.display_font, "Who goes down first?", 58.0, GOLD));
                p.spawn(label(
                    &art.text_font,
                    "The other way in. The dungeon has standards. You will do.",
                    23.0,
                    DIM,
                ));
            },
        );

        p.spawn(Node { align_items: AlignItems::Center, ..stack(FlexDirection::Column, 14.0) })
            .with_children(|p| {
                // Who. The names stand at their owners' feet.
                p.spawn(stack(FlexDirection::Row, 26.0)).with_children(|p| {
                    for (i, a) in db.archetypes.iter().enumerate() {
                        let chosen = usize::from(menu.class) == i;
                        let node = Node {
                            width: px(262),
                            padding: UiRect::axes(px(10), px(7)),
                            justify_content: JustifyContent::Center,
                            ..default()
                        };
                        let mut e = p.spawn(pressable(Act::Class(i as u16), node));
                        if chosen {
                            e.insert(Chosen);
                        }
                        let color = if chosen { GOLD } else { DIM };
                        e.with_child(label(&art.display_font, &a.name, 27.0, color));
                    }
                });
                if let Some(a) = db.archetypes.get(usize::from(menu.class)) {
                    recruit(p, art, db, a, emblems);
                }
                // How hard, and with whom.
                p.spawn(Node { align_items: AlignItems::Center, ..stack(FlexDirection::Row, 8.0) })
                    .with_children(|p| {
                        for (i, d) in db.tuning.difficulties.iter().enumerate() {
                            let chosen = usize::from(settings.difficulty) == i;
                            button(p, art, &d.name, Act::Difficulty(i as u8), chosen);
                        }
                        p.spawn(Node { width: px(18), ..default() });
                        button(p, art, "Raid alone", Act::Solo, false);
                        button(p, art, "Host a party", Act::Host, false);
                        button(p, art, "Join", Act::Join, false);
                        let typing = menu.typing.is_some();
                        let shown = menu
                            .typing
                            .clone()
                            .map_or_else(|| settings.last_address.clone(), |t| format!("{t}_"));
                        let node = Node { width: px(200), padding: UiRect::axes(px(12), px(8)), ..default() };
                        let mut field = p.spawn(pressable(Act::EditAddress, node));
                        if typing {
                            field.insert(Chosen);
                        }
                        field.with_child(label(&art.text_font, shown, 18.0, if typing { GOLD } else { DIM }));
                    });
                button(p, art, "Back", Act::Back, false);
                let line =
                    menu.notice.clone().unwrap_or_else(|| match (settings.victories, settings.best_floor) {
                        (0, 0) => String::new(),
                        (0, f) => format!("Deepest floor reached: {f}"),
                        (v, _) => format!("Kings unmade: {v}"),
                    });
                let color = if menu.notice.is_some() { BAD } else { DIM };
                p.spawn(label(&art.text_font, line, 18.0, color));
            });
    });
}

fn heading(p: &mut ChildSpawnerCommands, art: &Art, text: &str) {
    p.spawn(label(&art.display_font, text, 34.0, GOLD));
}

fn column(width: f32) -> Node {
    Node { width: px(width), max_height: percent(94), ..stack(FlexDirection::Column, 10.0) }
}

fn pause_panel(p: &mut ChildSpawnerCommands, art: &Art, session: Option<&Session>, keeper: bool, sure: bool) {
    p.spawn(panel(Node { align_items: AlignItems::Stretch, ..column(360.0) })).with_children(|p| {
        heading(p, art, "A moment's rest");
        let line = match session {
            _ if keeper => {
                "The imps have noticed that you are not looking. Everything is written down when you leave."
                    .into()
            }
            Some(s) if s.hosting => {
                format!("Others can join you on port {}. The dungeon does not wait.", das_net::DEFAULT_PORT)
            }
            Some(s) if s.is_solo() => "The dungeon is holding its breath.".into(),
            _ => "The dungeon does not wait for you.".into(),
        };
        p.spawn(label(&art.text_font, line, 18.0, DIM));
        button(p, art, "Back to the dark", Act::Back, false);
        if keeper {
            let ask = if sure { "Sure? This dungeon will be lost" } else { "Start this land again" };
            button(p, art, ask, Act::Again, sure);
        }
        button(p, art, "Settings", Act::Open(Panel::Settings), false);
        button(p, art, if keeper { "Leave it for later" } else { "Abandon the run" }, Act::Leave, false);
        button(p, art, "Quit the game", Act::Quit, false);
    });
}

fn settings_panel(p: &mut ChildSpawnerCommands, art: &Art, s: &Settings) {
    let on = |v: bool| if v { "On" } else { "Off" }.to_owned();
    let tenth = |v: f32| format!("{:.0}%", v * 100.0);
    p.spawn(panel(column(1240.0))).with_children(|p| {
        heading(p, art, "Settings");
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, ..stack(FlexDirection::Row, 10.0) }).with_children(|p| {
            for (name, value, note, act) in [
                (
                    "Graphics quality",
                    s.quality.label().to_owned(),
                    "Shadows, bloom and particle density",
                    Act::Quality,
                ),
                ("Shadows", on(s.shadows), "", Act::Shadows),
                ("Dark corners", on(s.occlusion), "Ambient occlusion, on High only", Act::Occlusion),
                ("Glow", on(s.bloom), "Bloom round anything bright", Act::Bloom),
                (
                    "Colour vision",
                    s.vision.label().to_owned(),
                    "Recolours danger zones, health and allies",
                    Act::Vision,
                ),
                ("Interface size", tenth(s.ui_scale), "", Act::Scale),
                ("Screen shake", tenth(s.screen_shake), "", Act::Shake),
                ("Damage numbers", on(s.damage_numbers), "", Act::Numbers),
                ("Volume", tenth(s.volume), "", Act::Volume),
                ("Effects", tenth(s.effects), "Blows, spells and voices", Act::Effects),
                (
                    "Music and moans",
                    tenth(s.ambience),
                    "The drone and the noises off. 0% is silence.",
                    Act::Ambience,
                ),
                (
                    "Click to move",
                    on(s.click_to_move),
                    "Left click walks and attacks. Shift stands still.",
                    Act::ClickToMove,
                ),
                (
                    "Window",
                    if s.borderless { "Whole screen" } else { "In a window" }.to_owned(),
                    "",
                    Act::Window,
                ),
                ("Vertical sync", on(s.vsync), "", Act::Vsync),
                (
                    "Frame limit",
                    if s.frame_cap == 0 { "None".to_owned() } else { format!("{} fps", s.frame_cap) },
                    "",
                    Act::FrameCap,
                ),
                ("Keep the cursor in", on(s.confine), "For more than one screen", Act::Confine),
                ("Scroll at the edges", on(s.edge_scroll), "The Keeper's view", Act::EdgeScroll),
                ("Scroll speed", tenth(s.scroll_speed), "Or drag with the middle button", Act::ScrollSpeed),
                ("Keeper's hints", on(s.hints), "", Act::Hints),
                (
                    "Play diary",
                    on(s.telemetry),
                    "Notes about your runs, kept in a file on this computer. Never sent.",
                    Act::Telemetry,
                ),
            ] {
                p.spawn(Node {
                    width: px(590),
                    align_items: AlignItems::Center,
                    ..stack(FlexDirection::Row, 14.0)
                })
                .with_children(|p| {
                    p.spawn(Node { width: px(180), ..default() }).with_child(label(
                        &art.bold_font,
                        name,
                        19.0,
                        BONE,
                    ));
                    p.spawn(Node { width: px(150), ..default() }).with_children(|p| {
                        let node = Node {
                            width: percent(100),
                            padding: UiRect::axes(px(10), px(6)),
                            justify_content: JustifyContent::Center,
                            ..default()
                        };
                        p.spawn(pressable(act, node)).with_child(label(&art.bold_font, value, 18.0, GOLD));
                    });
                    p.spawn(Node { max_width: px(215), ..default() }).with_child(label(
                        &art.text_font,
                        note,
                        15.0,
                        DIM,
                    ));
                });
            }
        });
        p.spawn(label(
            &art.text_font,
            "Left click for the next value, right click for the previous one.",
            16.0,
            DIM,
        ));
        p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
            button(p, art, "Controls", Act::Open(Panel::Keys), false);
            let read = s.tutorial_done || s.hints_over != 0;
            let text = if read { "Show the hints again" } else { "Hints are on" };
            button(p, art, text, Act::ReplayTutorial, !read);
            button(p, art, "Done", Act::Back, false);
        });
    });
}

fn keys_panel(p: &mut ChildSpawnerCommands, art: &Art, s: &Settings, menu: &Menu) {
    p.spawn(panel(column(900.0))).with_children(|p| {
        heading(p, art, "Controls");
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, ..stack(FlexDirection::Row, 10.0) }).with_children(|p| {
            for a in Action::ALL {
                if a == Action::Primary || a == Action::Halt {
                    let text = if a.keeps() { "Only for Keepers" } else { "Only for heroes" };
                    p.spawn(Node { width: percent(100), ..default() }).with_child(label(
                        &art.bold_font,
                        text,
                        17.0,
                        DIM,
                    ));
                }
                p.spawn(Node {
                    width: px(275),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|p| {
                    p.spawn(label(&art.text_font, a.label(), 18.0, BONE));
                    let waiting = menu.rebinding == Some(a);
                    let text = if waiting { "Press a key".into() } else { s.bind(a).label() };
                    button(p, art, text, Act::Rebind(a), waiting);
                });
            }
        });
        p.spawn(label(
            &art.text_font,
            "F3 shows network and frame statistics. F8 writes a note to your play diary.",
            16.0,
            DIM,
        ));
        p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
            button(p, art, "Restore defaults", Act::ResetKeys, false);
            button(p, art, "Done", Act::Back, false);
        });
    });
}

fn slot_name(s: Slot) -> &'static str {
    match s {
        Slot::Weapon => "Weapon",
        Slot::Helm => "Helm",
        Slot::Armour => "Armour",
        Slot::Boots => "Boots",
        Slot::Ring => "Ring",
        Slot::Amulet => "Amulet",
    }
}

/// A framed photograph of an item, or an empty frame.
fn portrait(p: &mut ChildSpawnerCommands, picture: Option<Handle<Image>>, size: f32, color: Color) {
    let frame =
        Node { width: px(size), height: px(size), flex_shrink: 0.0, border: px(1).into(), ..default() };
    let mut frame = p.spawn((frame, BackgroundColor(INK), BorderColor::all(color)));
    if let Some(picture) = picture {
        frame.insert(ImageNode::new(picture));
    }
}

fn item_row(
    p: &mut ChildSpawnerCommands,
    art: &Art,
    emblems: &Emblems,
    db: &ContentDb,
    item: &Item,
    act: Act,
    worn: Option<&Item>,
) {
    let node = Node {
        width: percent(100),
        padding: UiRect::new(px(3), px(10), px(3), px(3)),
        align_items: AlignItems::Center,
        column_gap: px(10),
        ..default()
    };
    p.spawn((pressable(act, node), Shows(item.clone()))).with_children(|p| {
        let color = palette::rarity(item.rarity);
        portrait(p, Some(emblems.item(item)), 50.0, color.with_alpha(0.55));
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..default() }).with_child(label(
            &art.bold_font,
            item.name(db),
            17.0,
            color,
        ));
        let better = worn.map_or(item.score(db), |w| item.score(db) - w.score(db));
        let (mark, color) = match better {
            i32::MIN..=-1 => ("-", DIM),
            0 => ("", DIM),
            _ => ("+", GOOD),
        };
        p.spawn(label(&art.bold_font, mark, 17.0, color));
    });
}

/// The chosen hero, in as few words as they would use themselves.
fn recruit(p: &mut ChildSpawnerCommands, art: &Art, db: &ContentDb, a: &ArchetypeDef, emblems: &Emblems) {
    let column = |wide: f32| Node { width: px(wide), ..stack(FlexDirection::Column, 3.0) };
    p.spawn((
        Node {
            padding: UiRect::axes(px(22), px(14)),
            border: px(1).into(),
            ..stack(FlexDirection::Row, 28.0)
        },
        BackgroundColor(INK.with_alpha(0.86)),
        BorderColor::all(BRASS),
    ))
    .with_children(|p| {
        p.spawn(column(330.0)).with_children(|p| {
            p.spawn(label(&art.text_font, &a.text, 17.0, BONE));
            p.spawn(label(&art.text_font, &a.tagline, 16.0, DIM));
        });
        p.spawn(column(250.0)).with_children(|p| {
            p.spawn(label(&art.bold_font, &a.gift.name, 18.0, GOLD));
            p.spawn(label(&art.text_font, &a.gift.text, 16.0, BONE));
        });
        p.spawn(stack(FlexDirection::Row, 8.0)).with_children(|p| {
            for (i, r) in a.abilities.iter().enumerate() {
                let rite = i == RITE;
                let node = Node {
                    width: px(82),
                    align_items: AlignItems::Center,
                    ..stack(FlexDirection::Column, 4.0)
                };
                p.spawn(node).with_children(|p| {
                    p.spawn((
                        Node { width: px(62), height: px(62), border: px(2).into(), ..default() },
                        BorderColor::all(if rite { BAD } else { BRASS }),
                        ImageNode::new(emblems.skills.get(&r.id).cloned().unwrap_or_default()),
                    ));
                    let name =
                        label(&art.text_font, &db.ability(r.id).name, 13.0, if rite { BAD } else { DIM });
                    p.spawn((name, TextLayout::justify(Justify::Center)));
                });
            }
        });
    });
}

fn inventory(
    p: &mut ChildSpawnerCommands,
    art: &Art,
    emblems: &Emblems,
    db: &ContentDb,
    sheet: &HeroSheet,
    embers: u32,
) {
    p.spawn(panel(Node {
        width: px(1180),
        max_width: percent(98),
        height: px(690),
        max_height: percent(96),
        ..stack(FlexDirection::Row, 24.0)
    }))
    .with_children(|p| {
        p.spawn(Node { width: px(330), ..stack(FlexDirection::Column, 7.0) }).with_children(|p| {
            heading(p, art, &db.archetypes[sheet.archetype as usize].name);
            for slot in Slot::ALL {
                match sheet.gear.get(slot) {
                    Some(i) => item_row(p, art, emblems, db, i, Act::Worn(slot), Some(i)),
                    None => {
                        p.spawn((
                            Node {
                                width: percent(100),
                                padding: UiRect::all(px(3)),
                                border: px(1).into(),
                                align_items: AlignItems::Center,
                                column_gap: px(10),
                                ..default()
                            },
                            BorderColor::all(BRASS.with_alpha(0.3)),
                        ))
                        .with_children(|p| {
                            portrait(p, None, 50.0, BRASS.with_alpha(0.2));
                            p.spawn(label(&art.text_font, slot_name(slot), 17.0, DIM.with_alpha(0.6)));
                        });
                    }
                }
            }
            if !sheet.boons.is_empty() {
                p.spawn(label(&art.text_font, "Boons", 14.0, DIM));
                let list: Vec<_> = sheet
                    .boons
                    .iter()
                    .map(|(b, n)| {
                        let name = &db.boons[*b as usize].name;
                        if *n > 1 { format!("{name} {n}") } else { name.clone() }
                    })
                    .collect();
                p.spawn(label(&art.text_font, list.join(", "), 16.0, GOLD));
            }
        });
        p.spawn(Node { width: px(380), ..stack(FlexDirection::Column, 8.0) }).with_children(|p| {
            heading(p, art, &format!("Bag  {}/{}", sheet.bag.len(), das_sim::heroes::BAG_SIZE));
            let list = Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                overflow: Overflow::scroll_y(),
                ..stack(FlexDirection::Column, 5.0)
            };
            p.spawn((list, ScrollPosition::default())).with_children(|p| {
                let mut bag: Vec<_> = sheet.bag.iter().collect();
                bag.sort_by_key(|i| (i.slot(db) as u8, std::cmp::Reverse(i.score(db))));
                for i in bag {
                    item_row(p, art, emblems, db, i, Act::Bag(i.uid), sheet.gear.get(i.slot(db)));
                }
            });
            p.spawn(label(&art.text_font, format!("{embers} embers. Salvage everything up to:"), 16.0, DIM));
            p.spawn(stack(FlexDirection::Row, 6.0)).with_children(|p| {
                for r in [Rarity::Common, Rarity::Magic, Rarity::Rare] {
                    button(p, art, palette::rarity_name(r), Act::SalvageUpTo(r), false);
                }
            });
            let hint = format!(
                "Left click wears. Right click salvages. T reforges for {} embers.",
                db.tuning.reforge_cost
            );
            p.spawn(label(&art.text_font, hint, 15.0, DIM));
        });
        p.spawn((Details, Node { flex_grow: 1.0, flex_basis: px(0), ..stack(FlexDirection::Column, 5.0) }))
            .with_children(|p| stat_sheet(p, art, db, sheet));
    });
}

fn stat_sheet(p: &mut ChildSpawnerCommands, art: &Art, db: &ContentDb, sheet: &HeroSheet) {
    heading(p, art, "You");
    for s in Stat::ALL {
        let v = sheet.stats[*s];
        if v == 0 {
            continue;
        }
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|p| {
            p.spawn(label(&art.text_font, s.label(), 17.0, BONE));
            p.spawn(label(&art.bold_font, format!("{v}{}", s.suffix()), 17.0, GOLD));
        });
    }
    let class = &db.archetypes[sheet.archetype as usize];
    p.spawn(label(&art.bold_font, &class.gift.name, 16.0, GOLD));
    p.spawn(label(&art.text_font, &class.gift.text, 15.0, DIM));
    for a in &class.abilities {
        let d = db.ability(a.id);
        p.spawn(label(&art.bold_font, format!("{}  {}", d.name, numbers(d.damage, d.shape)), 16.0, GOLD));
        p.spawn(label(&art.text_font, &d.text, 15.0, DIM));
    }
}

fn numbers(damage: Option<Damage>, shape: Shape) -> String {
    let count = if let Shape::Projectile { count, .. } = shape { count } else { 1 };
    match damage {
        Some(d) if count > 1 => format!("{count} x {} {:?}", d.dice, d.kind),
        Some(d) => format!("{} {:?}", d.dice, d.kind),
        None => String::new(),
    }
}

/// Fills the right-hand column with whatever item is under the cursor.
fn inspect(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    art: Res<Art>,
    content: Res<Content>,
    session: Option<Res<Session>>,
    emblems: Res<Emblems>,
    items: Query<(&Hovered, &Shows)>,
    details: Query<Entity, With<Details>>,
) {
    let (Ok(pane), Some(sheet)) = (details.single(), session.as_ref().and_then(|s| s.client.sheet.as_ref()))
    else {
        return;
    };
    let item = items.iter().find(|(h, _)| h.get()).map(|(_, s)| &s.0);
    let id = item.map(|i| i.uid);
    if menu.hovered == id {
        return;
    }
    menu.hovered = id;
    let (art, db) = (&*art, &*content.0);
    commands.entity(pane).despawn_children().with_children(|p| {
        let Some(item) = item else {
            stat_sheet(p, art, db, sheet);
            return;
        };
        describe(p, art, &emblems, db, item, sheet);
        let slot = item.slot(db);
        match sheet.gear.get(slot) {
            Some(worn) if worn.uid != item.uid => {
                p.spawn((
                    Node { height: px(1), margin: UiRect::axes(px(0), px(12)), ..default() },
                    BackgroundColor(BRASS),
                ));
                p.spawn(label(&art.text_font, "Wearing now", 15.0, DIM));
                describe(p, art, &emblems, db, worn, sheet);
            }
            _ => {}
        }
    });
}

fn describe(
    p: &mut ChildSpawnerCommands,
    art: &Art,
    emblems: &Emblems,
    db: &ContentDb,
    item: &Item,
    sheet: &HeroSheet,
) {
    let color = palette::rarity(item.rarity);
    p.spawn(Node { align_items: AlignItems::Center, column_gap: px(14), ..default() }).with_children(|p| {
        portrait(p, Some(emblems.item(item)), 96.0, color);
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..default() }).with_child(label(
            &art.display_font,
            item.name(db),
            24.0,
            color,
        ));
    });
    let line = format!(
        "{} {}, item level {}",
        palette::rarity_name(item.rarity),
        slot_name(item.slot(db)).to_lowercase(),
        item.level
    );
    p.spawn(label(&art.text_font, line, 15.0, DIM));
    let implicit = db.bases[item.base as usize].implicit.len();
    let worn = sheet.gear.get(item.slot(db)).filter(|w| w.uid != item.uid);
    for (i, (s, v)) in item.stats(db).enumerate() {
        let sign = if v > 0 { "+" } else { "" };
        let mut text = format!("{sign}{v}{} {}", s.suffix(), s.label());
        let mut color = if i < implicit { BONE } else { Color::srgb(0.62, 0.74, 1.0) };
        if let Some(w) = worn {
            let other: i32 = w.stats(db).filter(|(o, _)| *o == s).map(|(_, v)| v).sum();
            let gap = v - other;
            if other != 0 && gap != 0 {
                text += &format!("   ({gap:+})");
                color = if gap > 0 { GOOD } else { BAD };
            }
        }
        p.spawn(label(&art.text_font, text, 18.0, color));
    }
    if let Some(l) = item.legendary.map(|l| &db.legendaries[l as usize]) {
        p.spawn(label(&art.bold_font, &l.text, 18.0, palette::rarity(Rarity::Legendary)));
        p.spawn(label(&art.text_font, format!("\"{}\"", l.flavour), 16.0, DIM));
    }
    if let Some(id) = item.set {
        let set = &db.sets[id as usize];
        let have = sheet.gear.set_count(id);
        for ((need, _), text) in set.bonuses.iter().zip(&set.texts) {
            let active = have >= *need;
            let color = if active { palette::rarity(Rarity::Set) } else { DIM };
            p.spawn(label(&art.text_font, format!("({need}) {text}"), 17.0, color));
        }
    }
    p.spawn(label(
        &art.text_font,
        match item.salvage_value() {
            1 => "Salvages for 1 ember".to_owned(),
            n => format!("Salvages for {n} embers"),
        },
        15.0,
        DIM,
    ));
}

fn boons(p: &mut ChildSpawnerCommands, art: &Art, db: &ContentDb, sheet: &HeroSheet, emblems: &Emblems) {
    let Some(offer) = sheet.offer else { return };
    p.spawn(Node { align_items: AlignItems::Center, ..stack(FlexDirection::Column, 18.0) }).with_children(
        |p| {
            p.spawn(label(&art.display_font, "Something below has noticed you", 40.0, GOLD));
            p.spawn(label(&art.text_font, "Take one. It lasts until you die.", 20.0, DIM));
            p.spawn(stack(FlexDirection::Row, 18.0)).with_children(|p| {
                for (i, id) in offer.iter().enumerate() {
                    let b = &db.boons[*id as usize];
                    let have = sheet.boons.iter().find(|(x, _)| x == id).map_or(0, |(_, n)| *n);
                    let node = Node {
                        width: px(300),
                        min_height: px(370),
                        align_items: AlignItems::Center,
                        padding: px(20).into(),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(10),
                        ..default()
                    };
                    // Some change what an ability is. Those deserve to stand out.
                    let changes = b.effects.iter().find_map(|e| match e {
                        Effect::Swap(from, _) => Some(db.ability(from.id).name.as_str()),
                        _ => None,
                    });
                    let mut card = p.spawn(pressable(Act::Boon(i as u8), node));
                    if changes.is_some() {
                        card.insert(BoxShadow::new(GOLD.with_alpha(0.35), px(0), px(0), px(2), px(26)));
                    }
                    card.with_children(|p| {
                        p.spawn((
                            Node {
                                width: px(116),
                                height: px(116),
                                border: px(2).into(),
                                border_radius: BorderRadius::all(px(6)),
                                ..default()
                            },
                            BorderColor::all(if changes.is_some() { GOLD } else { BRASS }),
                            ImageNode::new(emblems.boons[*id as usize].clone()),
                            Pickable::IGNORE,
                        ));
                        let centred = TextLayout::justify(Justify::Center);
                        p.spawn((label(&art.display_font, &b.name, 26.0, GOLD), centred));
                        if let Some(name) = changes {
                            let line = format!("Changes {name}");
                            p.spawn(label(&art.bold_font, line, 16.0, Color::srgb(0.88, 0.42, 0.22)));
                        }
                        p.spawn((label(&art.text_font, &b.text, 20.0, BONE), centred));
                        let rank = if b.max_ranks > 1 {
                            format!("Rank {} of {}", have + 1, b.max_ranks)
                        } else {
                            "One of a kind".into()
                        };
                        p.spawn(label(&art.text_font, rank, 16.0, DIM));
                        p.spawn(Node { flex_grow: 1.0, ..default() });
                        p.spawn(label(&art.bold_font, format!("Press {}", i + 1), 16.0, DIM));
                    });
                }
            });
            if sheet.offers_waiting > 1 {
                p.spawn(label(
                    &art.text_font,
                    format!("{} more waiting", sheet.offers_waiting - 1),
                    18.0,
                    DIM,
                ));
            }
        },
    );
}

fn summary(p: &mut ChildSpawnerCommands, art: &Art, db: &ContentDb, session: &Session) {
    let Some(r) = &session.summary else { return };
    let won = r.phase == RunPhase::Victory;
    p.spawn(panel(Node { align_items: AlignItems::Center, ..column(720.0) })).with_children(|p| {
        let (head, line) = if won {
            (
                "The King is unmade",
                "The water goes still. For the first time in four hundred years, so does everything in it."
                    .to_owned(),
            )
        } else {
            let by = if r.killer.is_empty() { "The dungeon".to_owned() } else { r.killer.clone() };
            ("You died", format!("Added to the collection by: {by}."))
        };
        p.spawn(label(&art.display_font, head, 48.0, if won { GOLD } else { BAD }));
        p.spawn((label(&art.text_font, line, 20.0, BONE), TextLayout::justify(Justify::Center)));
        p.spawn(Node { margin: UiRect::axes(px(0), px(12)), ..stack(FlexDirection::Row, 34.0) })
            .with_children(|p| {
                for (name, value) in [
                    ("Floor", r.depth.to_string()),
                    ("Level", r.level.to_string()),
                    ("Kills", r.kills.to_string()),
                    ("Items", r.items.to_string()),
                    ("Time", format!("{}:{:02}", r.seconds / 60, r.seconds % 60)),
                ] {
                    p.spawn(Node { align_items: AlignItems::Center, ..stack(FlexDirection::Column, 2.0) })
                        .with_children(|p| {
                            p.spawn(label(&art.display_font, value, 34.0, GOLD));
                            p.spawn(label(&art.text_font, name, 17.0, DIM));
                        });
                }
            });
        p.spawn(label(&art.text_font, "Go again as", 18.0, DIM));
        p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
            let current = session.client.sheet.as_ref().map(|s| s.archetype as usize);
            for (i, a) in db.archetypes.iter().enumerate() {
                button(p, art, &a.name, Act::NewRun(i as u16), current == Some(i));
            }
            button(p, art, "Leave", Act::Leave, false);
        });
    });
}

fn feedback(p: &mut ChildSpawnerCommands, art: &Art, menu: &Menu) {
    p.spawn(panel(column(640.0))).with_children(|p| {
        heading(p, art, "Tell your diary");
        p.spawn(label(
            &art.text_font,
            "What just happened, and how did it feel? This stays on your computer.",
            18.0,
            DIM,
        ));
        let text = menu.typing.clone().unwrap_or_default();
        p.spawn((
            Node { min_height: px(110), padding: px(12).into(), border: px(1).into(), ..default() },
            BackgroundColor(INK_LIGHT),
            BorderColor::all(BRASS),
        ))
        .with_child(label(&art.text_font, format!("{text}_"), 20.0, BONE));
        button(p, art, "Write it down", Act::SendFeedback, false);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_wrap_both_ways() {
        assert_eq!(next(&Quality::ALL, Quality::High, false), Quality::Low);
        assert_eq!(next(&Quality::ALL, Quality::Low, true), Quality::High);
        assert!((notch(1.0, 0.0, 1.0, false)).abs() < 1e-6);
        assert!((notch(0.7, 0.7, 1.6, true) - 1.6).abs() < 1e-6);
    }
}
