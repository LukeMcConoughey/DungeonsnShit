//! The panel along the bottom, and the voice that comments on it all.

use super::{
    Happening, Reign,
    campaign::Campaign,
    hand::{Grasp, Tool},
    reigning,
};
use crate::{
    Screen,
    art::Art,
    icons::{image, picture},
    library::Library,
    materials::GaugeMaterial,
    menus::{Act, Panel},
    settings::{Action, Settings},
    widgets::{
        BAD, BONE, BRASS, Chosen, DIM, GOLD, GOOD, INK, Painter, Press, Pressed, button, label, panel,
        pressable, stack,
    },
};
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    picking::hover::Hovered,
    prelude::*,
    window::PrimaryWindow,
};
use das_keep::{
    Command, Doing, Event, Ground, Keep, Kind, Outcome, Plan, Room, Side, Spell, Trap, Unit, What,
    map::{Dungeon, SIZE},
    world::Sentence,
};
use std::{collections::HashMap, fmt::Write};

/// Height of the panel, and size and place of the map in it.
pub const BAR: f32 = 186.0;
const MAP: f32 = 166.0;
const PAD: f32 = 10.0;
/// Dots of the map to a tile.
const FINE: i32 = 4;

/// Which cards are out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Rooms,
    Spells,
    Traps,
    Study,
    Minions,
}

impl Tab {
    const ALL: [Self; 5] = [Self::Rooms, Self::Spells, Self::Traps, Self::Study, Self::Minions];

    fn label(self) -> &'static str {
        match self {
            Self::Rooms => "Rooms",
            Self::Spells => "Spells",
            Self::Traps => "Traps",
            Self::Study => "Study",
            Self::Minions => "Minions",
        }
    }
}

/// What a card stands for.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
enum Card {
    Work(What),
    /// Something the Library could work on.
    Topic(What),
    Minion(Kind),
}

/// The line under a card's picture.
#[derive(Component)]
struct Price(Card);

#[derive(Component)]
pub struct DeckRoot;

#[derive(Resource)]
struct Deck {
    tab: Tab,
    /// Cards have to be dealt again.
    dirty: bool,
    root: Entity,
    tabs: Entity,
    cards: Entity,
    gold: Entity,
    income: Entity,
    mana: Entity,
    heart: Entity,
    dials: [Handle<GaugeMaterial>; 2],
    levels: [Vec2; 2],
    times: Entity,
    roster: Entity,
    hurry: Entity,
    hurry_text: Entity,
    staff: Entity,
    payday: Entity,
    wave: Entity,
    rate: Entity,
    study: Entity,
    tip: Entity,
    tip_title: Entity,
    tip_text: Entity,
    voice: Entity,
    voice_text: Entity,
    advice: Entity,
    advice_text: Entity,
    alarm: Entity,
    map: Handle<Image>,
    /// Until the map is painted again.
    due: f32,
    /// How long the voice still has to speak.
    said: f32,
    /// How often each line was used, so that they take turns.
    used: HashMap<&'static str, usize>,
    pictures: HashMap<&'static str, Handle<Image>>,
    ending: Option<Entity>,
    /// How many boons were on offer when the end was drawn.
    offered: usize,
    scolded: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Keep), build).add_systems(OnExit(Screen::Keep), tear_down).add_systems(
        Update,
        (press, shortcuts, deal, count, explain, pace, speak, advise, chart, travel, conclude)
            .chain()
            .run_if(reigning.and_then(resource_exists::<Deck>)),
    );
}

/// Whether a point of the interface is the panel's.
pub fn covers(at: Vec2, size: Vec2) -> bool {
    at.y > size.y - BAR
}

const CRAFTS: [&str; 8] =
    ["craft/0", "craft/1", "craft/2", "craft/3", "craft/4", "craft/5", "craft/6", "craft/7"];

fn still(card: Card) -> &'static str {
    match card {
        Card::Topic(w) => still(Card::Work(w)),
        Card::Work(What::Craft(c)) => CRAFTS[usize::from(c).min(CRAFTS.len() - 1)],
        Card::Work(What::Room(r)) => match r {
            Room::Hoard => "keep/hoard",
            Room::Lair => "keep/lair",
            Room::Larder => "keep/larder",
            Room::Training => "keep/training",
            Room::Library => "keep/library",
            Room::Graveyard => "keep/graveyard",
            Room::Torture => "keep/torture",
            Room::Guard => "keep/guard",
        },
        Card::Work(What::Trap(t)) => match t {
            Trap::Spikes => "keep/spikes",
            Trap::Vent => "keep/vent",
            Trap::Boulder => "keep/boulder",
            Trap::Door => "keep/door",
        },
        Card::Work(What::Spell(s)) => match s {
            Spell::Imp => "keep/spell_imp",
            Spell::Bolt => "keep/spell_bolt",
            Spell::Mend => "keep/spell_mend",
            Spell::Frenzy => "keep/spell_frenzy",
            Spell::Rally => "keep/spell_rally",
            Spell::CaveIn => "keep/spell_cavein",
            Spell::Raise => "keep/spell_raise",
            Spell::Hellmouth => "keep/spell_hellmouth",
        },
        Card::Minion(k) => match k {
            Kind::Imp => "keep/imp",
            Kind::Ghoul => "keep/ghoul",
            Kind::Skeleton => "keep/skeleton",
            Kind::Archer => "keep/archer",
            Kind::Bloater => "keep/bloater",
            Kind::Necromancer => "keep/necromancer",
            Kind::Knight => "keep/knight",
            Kind::Pilgrim => "keep/pilgrim",
            Kind::Warden => "keep/warden",
            Kind::Ashcaller => "keep/ashcaller",
            Kind::Gravestalker => "keep/gravestalker",
            Kind::Lord => "keep/lord",
        },
    }
}

fn tool(w: What) -> Tool {
    match w {
        What::Room(r) => Tool::Build(r),
        What::Trap(t) => Tool::Lay(t),
        What::Spell(s) => Tool::Cast(s),
        // There is nothing to hold.
        What::Craft(_) => Tool::Bare,
    }
}

/// The cards of a tab, in order.
fn hand_of(k: &Keep, tab: Tab) -> Vec<Card> {
    let work = |w: What| Card::Work(w);
    match tab {
        Tab::Rooms => k.def.rooms.iter().map(|r| work(What::Room(r.kind))).collect(),
        Tab::Spells => k.def.spells.iter().map(|r| work(What::Spell(r.kind))).collect(),
        Tab::Traps => k.def.traps.iter().map(|r| work(What::Trap(r.kind))).collect(),
        Tab::Study => k.offer().into_iter().map(Card::Topic).collect(),
        Tab::Minions => Kind::ALL
            .into_iter()
            .filter(|c| !c.hero() || k.units.iter().any(|u| u.kind == *c && u.side == Side::Keeper))
            .map(Card::Minion)
            .collect(),
    }
}

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn row_at_top() -> Node {
    let mut n = stack(FlexDirection::Row, 5.0);
    n.position_type = PositionType::Absolute;
    n
}

fn tear_down(mut commands: Commands, roots: Query<Entity, With<DeckRoot>>) {
    for e in &roots {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<Deck>();
}

#[allow(clippy::too_many_lines)]
fn build(
    mut commands: Commands,
    art: Res<Art>,
    settings: Res<Settings>,
    mut images: ResMut<Assets<Image>>,
    mut dials: ResMut<Assets<GaugeMaterial>>,
) {
    let wide = SIZE * FINE;
    let map = images.add(image(wide as u32, vec![0; (wide * wide * 4) as usize]));
    let root = commands
        .spawn((
            DeckRoot,
            Node { width: percent(100), height: percent(100), ..absolute() },
            Pickable::IGNORE,
            GlobalZIndex(1),
        ))
        .id();
    let mut add = |parent: Entity, b: &mut dyn FnMut(&mut EntityCommands)| {
        let mut e = commands.spawn((ChildOf(parent), Pickable::IGNORE));
        b(&mut e);
        e.id()
    };
    let text = |s: f32, c: Color| (label(&art.text_font, "", s, c),);
    let bold = |s: f32, c: Color| (label(&art.bold_font, "", s, c),);

    let alarm = add(root, &mut |e| {
        let edge = |to| {
            LinearGradient::new(
                to,
                vec![
                    ColorStop::new(Color::srgba(0.7, 0.02, 0.0, 0.55), percent(0)),
                    ColorStop::new(Color::srgba(0.4, 0.0, 0.0, 0.0), percent(16)),
                ],
            )
            .into()
        };
        e.insert((
            Node { width: percent(100), height: percent(100), display: Display::None, ..absolute() },
            BackgroundGradient(vec![
                edge(LinearGradient::TO_RIGHT),
                edge(LinearGradient::TO_LEFT),
                edge(LinearGradient::TO_BOTTOM),
            ]),
        ));
    });

    let bar = add(root, &mut |e| {
        e.insert((
            Node {
                bottom: px(0),
                width: percent(100),
                height: px(BAR),
                padding: px(PAD).into(),
                border: UiRect::top(px(2)),
                column_gap: px(12),
                ..absolute()
            },
            BackgroundColor(INK),
            BorderColor::all(BRASS),
            BoxShadow::new(Color::BLACK.with_alpha(0.9), px(0), px(-4), px(2), px(26)),
        ));
    });
    add(bar, &mut |e| {
        e.insert((
            Node { width: px(MAP), height: px(MAP), border: px(1.5).into(), flex_shrink: 0.0, ..default() },
            BorderColor::all(BRASS),
            ImageNode::new(map.clone()),
        ));
    });

    // What it lives on, and what it lives for.
    let mut red = settings.vision.health().to_linear() * 0.8;
    red.alpha = 1.0;
    let blood = dials.add(GaugeMaterial::globe(red));
    let spirit = dials.add(GaugeMaterial::globe(LinearRgba::rgb(0.10, 0.16, 0.62)));
    let mut globe = |dial: &Handle<GaugeMaterial>, name: &str| {
        let frame = add(bar, &mut |e| {
            e.insert((
                Node {
                    width: px(100),
                    height: px(100),
                    flex_shrink: 0.0,
                    align_self: AlignSelf::Center,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                MaterialNode(dial.clone()),
            ));
        });
        let value = add(frame, &mut |e| {
            e.insert(bold(22.0, BONE));
        });
        add(frame, &mut |e| {
            e.insert((
                label(&art.text_font, name, 14.0, DIM),
                TextLayout::justify(Justify::Center),
                Node {
                    bottom: px(-24),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..absolute()
                },
            ));
        });
        value
    };
    let heart = globe(&blood, "Heart");
    let mana = globe(&spirit, "Mana");

    // What there is.
    let purse = add(bar, &mut |e| {
        e.insert(Node {
            width: px(192),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            ..stack(FlexDirection::Column, 4.0)
        });
    });
    let line = add(purse, &mut |e| {
        e.insert(Node { align_items: AlignItems::Baseline, ..stack(FlexDirection::Row, 10.0) });
    });
    let gold = add(line, &mut |e| {
        e.insert(label(&art.display_font, "", 32.0, GOLD));
    });
    let income = add(line, &mut |e| {
        e.insert(text(15.0, DIM));
    });
    let staff = add(purse, &mut |e| {
        e.insert(text(16.0, BONE));
    });
    let payday = add(purse, &mut |e| {
        e.insert(text(16.0, DIM));
    });
    let study = add(purse, &mut |e| {
        e.insert(text(16.0, DIM));
    });

    // What can be done about it.
    let middle = add(bar, &mut |e| {
        e.insert(Node { flex_grow: 1.0, ..stack(FlexDirection::Column, 7.0) });
    });
    let tabs = add(middle, &mut |e| {
        e.insert(stack(FlexDirection::Row, 6.0));
    });
    let cards = add(middle, &mut |e| {
        e.insert(stack(FlexDirection::Row, 7.0));
    });

    // Said out loud, at the top.
    let top = add(root, &mut |e| {
        e.insert(Node {
            top: px(16),
            width: percent(100),
            align_items: AlignItems::Center,
            ..{
                let mut n = stack(FlexDirection::Column, 8.0);
                n.position_type = PositionType::Absolute;
                n
            }
        });
    });
    let backed = || (Node { padding: UiRect::axes(px(10), px(1)), ..default() }, BackgroundColor(INK));
    let wave = add(top, &mut |e| {
        e.insert((bold(19.0, BONE), backed()));
    });
    let roster = add(top, &mut |e| {
        e.insert((text(16.0, BONE), backed()));
    });
    let hurry = add(top, &mut |e| {
        let node = Node { padding: UiRect::axes(px(14), px(5)), display: Display::None, ..default() };
        e.insert(pressable(Act::Hasten, node)).insert(Pickable::default());
    });
    let hurry_text = add(hurry, &mut |e| {
        e.insert(text(16.0, GOLD));
    });
    let times = add(root, &mut |e| {
        e.insert(Node { right: px(16), top: px(14), ..row_at_top() });
    });
    let rate = add(root, &mut |e| {
        e.insert((text(16.0, DIM), Node { right: px(16), top: px(58), ..absolute() }));
    });
    let voice = add(top, &mut |e| {
        e.insert((
            Node {
                padding: UiRect::axes(px(20), px(8)),
                border: px(1).into(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(BRASS),
        ));
    });
    let voice_text = add(voice, &mut |e| {
        e.insert(text(21.0, BONE));
    });
    let advice = add(root, &mut |e| {
        e.insert((
            Node {
                left: px(16),
                top: px(16),
                width: px(360),
                column_gap: px(10),
                padding: px(12).into(),
                border: UiRect::left(px(3)),
                display: Display::None,
                ..absolute()
            },
            BackgroundColor(INK.with_alpha(0.82)),
            BorderColor::all(GOLD),
        ));
    });
    let advice_text = add(advice, &mut |e| {
        e.insert((text(17.0, BONE), Node { flex_shrink: 1.0, ..default() }));
    });
    let close = add(advice, &mut |e| {
        let node =
            Node { padding: UiRect::axes(px(9), px(2)), align_self: AlignSelf::FlexStart, ..default() };
        e.insert(pressable(Act::Hush, node)).insert(Pickable::default());
    });
    add(close, &mut |e| {
        e.insert(label(&art.bold_font, "x", 16.0, DIM));
    });

    let tip = add(root, &mut |e| {
        e.insert((
            Node {
                right: px(16),
                bottom: px(BAR + 14.0),
                width: px(350),
                padding: px(14).into(),
                border: px(1.5).into(),
                display: Display::None,
                ..{
                    let mut n = stack(FlexDirection::Column, 5.0);
                    n.position_type = PositionType::Absolute;
                    n
                }
            },
            BackgroundColor(INK),
            BorderColor::all(BRASS),
        ));
    });
    let tip_title = add(tip, &mut |e| {
        e.insert(label(&art.display_font, "", 24.0, GOLD));
    });
    let tip_text = add(tip, &mut |e| {
        e.insert(text(17.0, BONE));
    });
    commands.insert_resource(Deck {
        tab: Tab::Rooms,
        dirty: true,
        root,
        tabs,
        cards,
        gold,
        income,
        mana,
        heart,
        dials: [blood, spirit],
        levels: [Vec2::ONE; 2],
        times,
        roster,
        hurry,
        hurry_text,
        staff,
        payday,
        wave,
        rate,
        study,
        tip,
        tip_title,
        tip_text,
        voice,
        voice_text,
        advice,
        advice_text,
        alarm,
        map,
        due: 0.0,
        said: 0.0,
        // Not always the same first words, whatever happens first.
        used: HashMap::new(),
        pictures: HashMap::new(),
        ending: None,
        offered: 0,
        scolded: 0.0,
    });
}

fn press(
    mut pressed: MessageReader<Pressed>,
    mut reign: ResMut<Reign>,
    mut grasp: ResMut<Grasp>,
    mut deck: ResMut<Deck>,
    mut campaign: ResMut<Campaign>,
    keys: Res<ButtonInput<KeyCode>>,
    mut turn: Local<usize>,
) {
    for Pressed { act, alternate } in pressed.read() {
        match act {
            Act::Tab(t) => {
                deck.tab = *t;
                deck.dirty = true;
            }
            Act::Tool(t) => {
                grasp.tool = if grasp.tool == *t { Tool::Bare } else { *t };
                deck.dirty = true;
            }
            Act::Study(w) => {
                reign.keep.command(Command::Study(*w));
                deck.dirty = true;
            }
            Act::Hasten => reign.keep.command(Command::Hasten),
            Act::Halt => {
                reign.halted ^= true;
                deck.dirty = true;
            }
            Act::Speed(n) => {
                reign.halted = false;
                reign.speed = f32::from(*n);
                deck.dirty = true;
            }
            Act::Boon(b) if deck.ending.is_some() => campaign.take(usize::from(*b)),
            Act::Fate(s) if deck.ending.is_some() => campaign.judge(*s),
            Act::Bring(i) if deck.ending.is_some() => campaign.bring(usize::from(*i)),
            Act::Fetch(kind) => {
                let k = &mut reign.keep;
                let mut mine: Vec<&Unit> = k
                    .units
                    .iter()
                    .filter(|u| u.kind == *kind && u.side == Side::Keeper && !u.held() && u.alive())
                    .collect();
                // The one most worth having: whole, seasoned, and not in a fight already.
                let worth = |u: &Unit| {
                    let busy = matches!(u.goal, das_keep::world::Goal::Fight(_));
                    f32::from(u.level) + 6.0 * u.health / u.max_health - if busy { 9.0 } else { 0.0 }
                };
                mine.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
                let mine: Vec<(u32, Vec2)> = mine.into_iter().map(|u| (u.id, u.pos)).collect();
                if mine.is_empty() {
                    continue;
                }
                if keys.pressed(KeyCode::ShiftLeft) && !*alternate {
                    grasp.tool = Tool::Bare;
                    for (id, _) in mine {
                        k.command(Command::Grab(id));
                    }
                    continue;
                }
                // Looking goes round all of them. Picking takes the best.
                *turn = if *alternate { (*turn + 1) % mine.len() } else { 0 };
                let (id, pos) = mine[*turn];
                if *alternate {
                    grasp.look(pos);
                } else {
                    grasp.tool = Tool::Bare;
                    k.command(Command::Grab(id));
                }
            }
            _ => {}
        }
    }
}

const DIGITS: [KeyCode; 8] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
];

fn shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    panel: Res<Panel>,
    reign: Res<Reign>,
    mut deck: ResMut<Deck>,
    mut pressed: MessageWriter<Pressed>,
    grasp: Res<Grasp>,
    settings: Res<Settings>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut held: Local<Tool>,
) {
    // A tool can also be put away with the right button or by key.
    if *held != grasp.tool {
        *held = grasp.tool;
        deck.dirty = true;
    }
    if *panel != Panel::None {
        return;
    }
    let devices = crate::input::Devices { keys: &keys, mouse: &mouse };
    let mut send = |act| {
        pressed.write(Pressed { act, alternate: false });
    };
    if devices.tapped(settings.bind(Action::Halt)) {
        send(Act::Halt);
    }
    let speeds = [1u8, 2, 4];
    let now = speeds.iter().position(|s| f32::from(*s) == reign.speed).unwrap_or(0);
    if devices.tapped(settings.bind(Action::Faster)) {
        send(Act::Speed(speeds[(now + usize::from(!reign.halted)).min(2)]));
    }
    if devices.tapped(settings.bind(Action::Slower)) {
        send(Act::Speed(speeds[now.saturating_sub(1)]));
    }
    if keys.just_pressed(KeyCode::Tab) {
        let i = Tab::ALL.iter().position(|t| *t == deck.tab).unwrap_or(0);
        pressed.write(Pressed { act: Act::Tab(Tab::ALL[(i + 1) % Tab::ALL.len()]), alternate: false });
    }
    let cards = hand_of(&reign.keep, deck.tab);
    for (card, key) in cards.into_iter().zip(DIGITS) {
        if keys.just_pressed(key) {
            let act = match card {
                Card::Work(w) if reign.keep.knows(w) => Act::Tool(tool(w)),
                Card::Work(_) => continue,
                Card::Topic(w) => Act::Study(w),
                Card::Minion(k) => Act::Fetch(k),
            };
            pressed.write(Pressed { act, alternate: false });
        }
    }
}

/// Puts the cards of the open tab on the table.
fn deal(
    mut commands: Commands,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    art: Res<Art>,
    library: Res<Library>,
    mut images: ResMut<Assets<Image>>,
    mut deck: ResMut<Deck>,
    mut seen: Local<(usize, usize, Option<What>)>,
) {
    let k = &reign.keep;
    let now = (k.known.len(), hand_of(k, Tab::Minions).len(), k.topic);
    if !deck.dirty && *seen == now {
        return;
    }
    *seen = now;
    let deck = &mut *deck;
    deck.dirty = false;
    commands.entity(deck.tabs).despawn_related::<Children>();
    commands.entity(deck.cards).despawn_related::<Children>();
    commands.entity(deck.tabs).with_children(|p| {
        for t in Tab::ALL {
            button(p, &art, t.label(), Act::Tab(t), deck.tab == t);
        }
        p.spawn(Node { flex_grow: 1.0, ..default() });
        button(p, &art, "Sell (X)", Act::Tool(Tool::Sell), grasp.tool == Tool::Sell);
    });
    commands.entity(deck.times).despawn_related::<Children>().with_children(|p| {
        button(p, &art, "Stop", Act::Halt, reign.halted);
        for n in [1u8, 2, 4] {
            button(p, &art, format!("{n}x"), Act::Speed(n), !reign.halted && reign.speed == f32::from(n));
        }
    });
    let cards = hand_of(k, deck.tab);
    let learnt = deck.tab == Tab::Study && cards.is_empty();
    let pictures = &mut deck.pictures;
    commands.entity(deck.cards).with_children(|p| {
        if learnt {
            p.spawn(label(
                &art.text_font,
                "There is nothing left to learn. Nobody has told the Bloaters.",
                18.0,
                DIM,
            ));
        }
        for (i, card) in cards.into_iter().enumerate() {
            let name = still(card);
            let handle =
                pictures.entry(name).or_insert_with(|| images.add(picture(&library.pack, name))).clone();
            let (act, chosen, known) = match card {
                Card::Work(w) => (Act::Tool(tool(w)), grasp.tool == tool(w), k.knows(w)),
                Card::Minion(c) => (Act::Fetch(c), false, true),
                Card::Topic(w) => (Act::Study(w), k.topic == Some(w), true),
            };
            let node = Node {
                width: px(91),
                height: px(118),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: px(3).into(),
                ..default()
            };
            let mut e = p.spawn((pressable(act, node), card));
            if chosen {
                e.insert(Chosen);
            }
            if !known {
                // It can still be read about, but not used.
                e.remove::<Press>();
                e.insert(BorderColor::all(BRASS.with_alpha(0.35)));
            }
            e.with_children(|p| {
                p.spawn((
                    ImageNode::new(handle).with_color(if known {
                        Color::WHITE
                    } else {
                        Color::srgb(0.34, 0.31, 0.30)
                    }),
                    Node { width: px(84), height: px(84), ..default() },
                    Pickable::IGNORE,
                ));
                p.spawn((Price(card), label(&art.bold_font, "", 16.0, DIM)));
                p.spawn((
                    label(&art.bold_font, (i + 1).to_string(), 13.0, BONE.with_alpha(0.7)),
                    Node { left: px(7), top: px(4), ..absolute() },
                ));
            });
        }
    });
}

fn clock(t: f32) -> String {
    let s = t.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn roster(k: &Keep) -> String {
    if k.land().quirk == das_keep::def::Quirk::Dark {
        return "Too dark to count them".into();
    }
    let all: Vec<String> = k
        .coming
        .who
        .iter()
        .filter(|w| w.0 != Kind::Lord)
        .map(|(kind, n, _)| format!("{n} {}{}", k.def.creature(*kind).name, if *n == 1 { "" } else { "s" }))
        .collect();
    let level = k.coming.who.iter().map(|w| w.2).max().unwrap_or(1);
    format!("{}, up to level {level}", all.join(", "))
}

fn count(
    reign: Res<Reign>,
    mut deck: ResMut<Deck>,
    time: Res<Time>,
    mut dials: ResMut<Assets<GaugeMaterial>>,
    mut paint: Painter,
    prices: Query<(Entity, &Price)>,
    mut shown_gold: Local<f32>,
) {
    let k = &reign.keep;
    // Gold rolls up instead of jumping.
    let gold = k.gold() as f32;
    *shown_gold += (gold - *shown_gold) * (1.0 - (-9.0 * time.delta_secs()).exp());
    if (*shown_gold - gold).abs() < 1.0 {
        *shown_gold = gold;
    }
    paint.text(deck.gold, &format!("{:.0}", *shown_gold));
    let wages = k.wages();
    paint.text(deck.income, "gold");
    paint.text(deck.mana, &format!("{:.0}", k.mana));
    paint.text(deck.heart, &format!("{:.0}", k.heart.max(0.0)));
    let ease = |rate: f32| 1.0 - (-rate * time.delta_secs()).exp();
    for (i, truth) in [k.heart / k.heart_full, k.mana / k.def.mana_cap].into_iter().enumerate() {
        let mut v = deck.levels[i];
        v.x += (truth - v.x) * ease(12.0);
        v.y = if v.y < v.x { v.x } else { v.y + (truth - v.y) * ease(2.0) };
        deck.levels[i] = v;
        let state = v.clamp(Vec2::ZERO, Vec2::ONE).extend(0.0).extend(0.0);
        if dials.get(&deck.dials[i]).is_some_and(|d| d.gauge.state != state)
            && let Some(mut d) = dials.get_mut(&deck.dials[i])
        {
            d.gauge.state = state;
        }
    }
    let minions = k.minions().count();
    paint.text(deck.staff, &format!("{minions} of {} minions, {} imps", k.def.max_minions, k.imps()));
    paint.text(deck.payday, &format!("Payday in {}: {wages}", clock(k.payday)));
    paint.color(deck.payday, if wages > k.gold() { BAD } else { BONE });
    let study = match k.studying() {
        _ if k.tiles_of(Room::Library) == 0 => "No library yet".into(),
        Some((w, done)) => format!("{}, {:.0}%", k.def.name(w), done * 100.0),
        None if k.offer().is_empty() => "Nothing left to learn".to_owned(),
        None => "Choose what to study".to_owned(),
    };
    paint.text(deck.study, &study);
    let foes = k.invaders().count();
    let land = k.land();
    let count = if land.endless {
        format!("attack {}", k.wave + 1)
    } else {
        format!("{} of {}", k.wave + 1, land.waves.len())
    };
    let (line, color) = if foes > 0 {
        let more = match k.until_wave() {
            Some(t) => format!(".  More in {}", clock(t)),
            None => String::new(),
        };
        (format!("Heroes in the dungeon: {foes}{more}"), BAD)
    } else {
        match k.until_wave() {
            Some(t) if k.lord_next() => (format!("{} comes in {}", land.lord.name, clock(t)), GOLD),
            Some(t) => {
                let c = if t < 25.0 { BAD } else { BONE };
                (format!("{} in {}   ({count})", k.coming.name, clock(t)), c)
            }
            None => (String::new(), BONE),
        }
    };
    let line = if reign.halted { format!("Time has stopped.   {line}") } else { line };
    let expected = foes == 0 && k.until_wave().is_some() && k.outcome == Outcome::Going;
    paint.show(deck.roster, expected);
    if expected {
        paint.text(deck.roster, &roster(k));
    }
    let hurry = foes == 0 && k.time > 30.0 && k.until_wave().is_some_and(|t| t > 15.0);
    paint.show(deck.hurry, hurry && k.outcome == Outcome::Going);
    if hurry {
        paint.text(deck.hurry_text, &format!("Call them now for {} gold", k.haste_pays()));
    }
    paint.text(deck.wave, &line);
    paint.color(deck.wave, color);
    paint.show(deck.alarm, k.alarm > 0.0 && (time.elapsed_secs() * 1.4).fract() < 0.6);
    for (e, Price(card)) in &prices {
        let (text, enough) = match card {
            Card::Topic(w) => {
                let done = k.studying().filter(|(t, _)| t == w).map(|(_, d)| d);
                (done.map_or_else(|| "Study".into(), |d| format!("{:.0}%", d * 100.0)), done.is_some())
            }
            Card::Work(w) if !k.knows(*w) => ("Unlearned".to_owned(), false),
            Card::Work(What::Craft(_)) => (String::new(), true),
            Card::Work(What::Room(r)) => {
                let c = k.def.room(*r).cost;
                (c.to_string(), c <= k.gold())
            }
            Card::Work(What::Trap(t)) => {
                let c = k.def.trap(*t).cost;
                (c.to_string(), c <= k.gold())
            }
            Card::Work(What::Spell(s)) => {
                let c = k.price(*s, 1);
                (format!("{c:.0}"), c <= k.mana)
            }
            Card::Minion(c) => {
                let n = k.units.iter().filter(|u| u.kind == *c && u.side == Side::Keeper).count();
                (format!("x{n}"), n > 0)
            }
        };
        let learned = !matches!(card, Card::Work(w) if !k.knows(*w));
        paint.text(e, &text);
        paint.color(
            e,
            if enough {
                GOLD
            } else if learned && !matches!(card, Card::Minion(_) | Card::Topic(_)) {
                BAD
            } else {
                DIM
            },
        );
    }
}

fn state(u: &Unit) -> &'static str {
    match u.doing {
        Doing::Held => "In your hand",
        Doing::Sleep => "Asleep",
        Doing::Eat => "Eating",
        Doing::Study => "Studying",
        Doing::Work if u.kind == Kind::Imp => "Hard at work",
        Doing::Work => "Training",
        Doing::Swing { .. } | Doing::Rest { .. } => "Fighting",
        Doing::Reel { .. } => "Reeling",
        Doing::Walk | Doing::Idle => {
            if u.gripe > 0.8 {
                "Thinking of leaving"
            } else if u.gripe > 0.5 {
                "Unhappy"
            } else if u.hunger > 0.8 {
                "Hungry"
            } else if u.tired > 0.85 {
                "Tired"
            } else if u.doing == Doing::Walk {
                "On its way"
            } else {
                "Waiting"
            }
        }
    }
}

/// What a hero is up to, as far as anybody can tell by looking.
fn errand(p: Plan) -> &'static str {
    match p {
        Plan::Heart => "Here for the heart.",
        Plan::Loot => "Here for the gold.",
        Plan::Burn => "Here to burn things down.",
        Plan::Hunt => "Here for your archers and mourners.",
        Plan::Flee => "Has had enough, and is leaving.",
    }
}

fn about(k: &Keep, card: Card) -> (String, String) {
    let mut s = String::new();
    let missing = "\nMinions in the Library work out how.";
    match card {
        Card::Topic(w) => {
            let (name, text) = about(k, Card::Work(w));
            let entry = k.def.research.iter().find(|r| r.what == w);
            let whole = entry.map_or(0.0, |r| r.study);
            let other = entry.and_then(|r| r.against).map_or_else(String::new, |a| {
                format!("\n\nIt is this or {}. Nobody has ever managed both.", k.def.name(a))
            });
            let other = match k.studying() {
                Some((now, done)) if now != w && done > 0.02 => {
                    format!("{other}\n\nHalf of the notes on {} would be of no use for it.", k.def.name(now))
                }
                _ => other,
            };
            let _ = write!(
                s,
                "{}{other}\n\nClick to set your readers to it. It is {whole:.0} pages long.",
                text.replace(missing, "").trim_end()
            );
            (name, s)
        }
        Card::Work(What::Craft(c)) => {
            let d = &k.def.crafts[usize::from(c)];
            (d.name.clone(), d.text.clone())
        }
        Card::Work(w @ What::Room(r)) => {
            let d = k.def.room(r);
            let _ = write!(s, "{}\n{} gold a tile. Drag over claimed floor.", d.text, d.cost);
            if !k.knows(w) {
                s.push_str(missing);
            }
            (d.name.clone(), s)
        }
        Card::Work(w @ What::Trap(t)) => {
            let d = k.def.trap(t);
            let _ = write!(s, "{}\n{} gold. Goes on claimed floor.", d.text, d.cost);
            if !k.knows(w) {
                s.push_str(missing);
            }
            (d.name.clone(), s)
        }
        Card::Work(w @ What::Spell(p)) => {
            let d = k.def.spell(p);
            let cost = |l| k.price(p, l);
            let _ = write!(
                s,
                "{}\n{:.0} mana.\n\nHold to supercharge:\nII, {:.0} mana. {}.\nIII, {:.0} mana. {}.",
                d.text,
                cost(1),
                cost(2),
                d.charged[0],
                cost(3),
                d.charged[1]
            );
            if !k.knows(w) {
                s.push('\n');
                s.push_str(missing);
            }
            (d.name.clone(), s)
        }
        Card::Minion(c) => {
            let d = k.def.creature(c);
            let _ = write!(s, "{}\n{:.0} health, {:.0} damage", d.text, d.health, d.damage);
            if d.wage > 0 {
                let _ = write!(s, ", {} gold a payday", d.wage);
            }
            s.push('.');
            if !d.needs.is_empty() {
                s.push_str("\nComes for: ");
                for (i, (r, n)) in d.needs.iter().enumerate() {
                    let sep = if i == 0 { "" } else { ", " };
                    let _ = write!(s, "{sep}{} {} of {n}", k.def.room(*r).name, k.tiles_of(*r).min(*n));
                }
                s.push('.');
            }
            let mine = |u: &&Unit| u.kind == c && u.side == Side::Keeper && c != Kind::Imp;
            for u in k.units.iter().filter(mine).take(7) {
                let t = &k.def.temper(u.temper).name;
                let _ =
                    write!(s, "\n{}, {}, level {}, {} killed", u.name, t.to_lowercase(), u.level, u.kills);
            }
            s.push_str("\n\nClick to pick one up. Right click to see where it is.");
            (d.name.clone(), s)
        }
    }
}

/// Explains whatever is under the cursor, on the panel or off it.
fn explain(
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    panel: Res<Panel>,
    deck: Res<Deck>,
    cards: Query<(&Hovered, &Card)>,
    mut paint: Painter,
) {
    let k = &reign.keep;
    if let Some(u) = k.ridden.and_then(|r| k.unit(r)) {
        // Somebody else's knees.
        let left = k.mana / das_keep::POSSESSION;
        let text = format!(
            "{:.0} of {:.0} health\nThe heart can hold on for {left:.0} more seconds.\nMove with the arrow keys or the usual ones, click to strike. F lets go.",
            u.health.max(0.0),
            u.max_health,
        );
        paint.show(deck.tip, true);
        paint.text(deck.tip_title, &k.called(u.id));
        paint.text(deck.tip_text, &text);
        return;
    }
    let mut said = cards.iter().find(|(h, _)| h.get()).map(|(_, c)| about(k, *c));
    if said.is_none() && !grasp.away {
        said = match (grasp.tool, grasp.stretch()) {
            (Tool::Build(r), Some((a, b))) => {
                let (cost, n) = k.quote(r, a, b);
                let d = k.def.room(r);
                let line = if n == 0 {
                    "Rooms go on floor that your imps have claimed.".into()
                } else {
                    format!("{n} {}, {cost} gold", if n == 1 { "tile" } else { "tiles" })
                };
                Some((d.name.clone(), line))
            }
            (Tool::Lay(trap), _) => {
                let (d, t) = (k.def.trap(trap), k.map.get(grasp.tile));
                let line = if t.trap.is_some() {
                    "There is something here already.".into()
                } else if t.ground != Ground::Floor {
                    "Only on floor that your imps have claimed, and not in a room.".into()
                } else if trap == Trap::Door && !k.map.doorway(grasp.tile) {
                    "A door needs a wall on both sides.".into()
                } else {
                    format!("{} gold", d.cost)
                };
                Some((d.name.clone(), line))
            }
            (Tool::Sell, Some(_)) => Some(("Sell".into(), "Half of what it cost comes back.".into())),
            (Tool::Cast(s), _) => {
                let (level, _) = grasp.strength(k, s);
                let d = k.def.spell(s);
                let line = match (grasp.charge, k.reaches(s, grasp.cursor)) {
                    (_, false) => if s == Spell::Imp {
                        "Imps can only be made on claimed floor."
                    } else {
                        "That needs open ground."
                    }
                    .into(),
                    (None, _) => "Click to cast. Hold to supercharge.".into(),
                    (Some(_), _) if level == 1 => format!("{:.0} mana. Keep holding.", k.price(s, 1)),
                    (Some(_), _) => {
                        format!("{:.0} mana. {}.", k.price(s, level), d.charged[usize::from(level) - 2])
                    }
                };
                let mark =
                    ["", " II", " III"][if grasp.charge.is_some() { usize::from(level) - 1 } else { 0 }];
                Some((format!("{}{mark}", d.name), line))
            }
            _ => None,
        };
    }
    if said.is_none()
        && !grasp.away
        && let Some(u) = grasp.unit.and_then(|u| k.unit(u))
    {
        let temper = k.def.temper(u.temper);
        let mut s = format!("Level {}   {:.0} of {:.0} health", u.level, u.health.max(0.0), u.max_health,);
        if u.kind != Kind::Imp {
            let _ = write!(s, "\n{}. {}\n{}", temper.name, temper.text, state(u));
            let _ = write!(s, ".  {} killed, helped with {}.  Paid {}.", u.kills, u.helped, k.wage(u));
        } else {
            let _ = write!(s, "\n{}.", state(u));
        }
        if u.side == Side::Heroes {
            s = format!(
                "Level {}   {:.0} of {:.0} health\n{}",
                u.level,
                u.health.max(0.0),
                u.max_health,
                errand(u.plan)
            );
        }
        said = Some((k.called(u.id), s));
    }
    if said.is_none()
        && !grasp.away
        && let Some(t) = k.map.get(grasp.tile).trap
    {
        let (d, c) = (k.def.trap(t), k.map.get(grasp.tile));
        let ready = match t {
            Trap::Door => {
                let whole = d.damage * k.gifts.trap;
                format!("{:.0} of {whole:.0} left in it.", c.work.max(0.0))
            }
            _ if c.rest > 0.0 => format!("Ready again in {:.0} seconds.", c.rest.ceil()),
            _ => "Ready.".into(),
        };
        said = Some((d.name.clone(), format!("{}\n{ready}", d.text)));
    }
    if said.is_none() && !grasp.away {
        let c = k.map.get(grasp.tile);
        said = match c.ground {
            Ground::Gold => {
                Some(("Gold seam".into(), "Mark it, and make sure there is a Hoard to bring it to.".into()))
            }
            Ground::Portal => Some((
                "Portal".into(),
                if k.map.portal_open() {
                        "Yours. Minions come through when the rooms they want are ready. Drop one in here to let it go."
                } else {
                    "Claim the floor beside it and minions will come through."
                }
                .into(),
            )),
            Ground::Gate => {
                Some(("The way in".into(), "Heroes come through here. It does not close.".into()))
            }
            Ground::Heart => Some((
                "The heart".into(),
                format!("{:.0} of {:.0}. If it stops, so do you.", k.heart.max(0.0), k.heart_full),
            )),
            Ground::Room(r) => {
                Some((k.def.room(r).name.clone(), format!("{}{}", k.def.room(r).text, status(k, r))))
            }
            _ => None,
        };
    }
    paint.show(deck.tip, said.is_some() && *panel == Panel::None);
    if let Some((a, b)) = said {
        paint.text(deck.tip_title, &a);
        paint.text(deck.tip_text, &b);
    }
}

/// How a kind of room is doing, on a line of its own.
fn status(k: &Keep, r: Room) -> String {
    let tiles = k.tiles_of(r);
    let line = match r {
        Room::Hoard => {
            let held: u32 = Dungeon::tiles()
                .map(|t| k.map.get(t))
                .filter(|c| c.ground == Ground::Room(r))
                .map(|c| c.gold)
                .sum();
            format!("{held} of {} gold.", tiles * k.def.hoard_per_tile)
        }
        Room::Lair => {
            let beds = k.minions().filter(|u| u.lair.is_some()).count();
            format!("{beds} of {tiles} beds taken.")
        }
        Room::Larder => {
            let rats = Dungeon::tiles()
                .map(|t| k.map.get(t))
                .filter(|c| c.ground == Ground::Room(r) && c.work >= 1.0)
                .count();
            format!("{rats} of {tiles} plates full.")
        }
        Room::Torture => {
            let on = k.bodies.iter().filter(|b| b.racked.is_some()).count();
            let lord = if tiles >= 6 { "Big enough for a Lord." } else { "Six tiles would hold a Lord." };
            format!("{on} on the rack. {lord}")
        }
        _ => format!("{tiles} tiles."),
    };
    format!("\n{line}")
}

/// The frame rate, for whoever asks with F3.
fn pace(
    keys: Res<ButtonInput<KeyCode>>,
    diagnostics: Res<DiagnosticsStore>,
    settings: Res<Settings>,
    deck: Res<Deck>,
    mut paint: Painter,
    mut shown: Local<bool>,
) {
    *shown ^= keys.just_pressed(KeyCode::F3);
    let fps = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0);
    let line = if *shown { format!("{fps:.0} fps, {}", settings.quality.label()) } else { String::new() };
    paint.text(deck.rate, &line);
}

/// The voice.
fn speak(
    time: Res<Time>,
    mut events: MessageReader<Happening>,
    reign: Res<Reign>,
    mut deck: ResMut<Deck>,
    mut paint: Painter,
) {
    let deck = &mut *deck;
    let dt = time.delta_secs();
    deck.scolded -= dt;
    for Happening(e) in events.read() {
        let Event::Say(line, gap, _) = e else { continue };
        // "You cannot afford that" once is enough for one drag.
        if line.starts_with("no_") {
            if deck.scolded > 0.0 {
                continue;
            }
            deck.scolded = 3.0;
        }
        let Some(all) = reign.keep.def.voice.get(*line).filter(|a| !a.is_empty()) else { continue };
        let start = reign.keep.charter.seed as usize % 7;
        let turn = deck.used.entry(line).or_insert(start);
        let text = all[*turn % all.len()].replace("{}", gap.as_deref().unwrap_or(""));
        *turn += 1;
        deck.said = 4.0 + text.len() as f32 * 0.035;
        paint.text(deck.voice_text, &text);
        let grave = matches!(
            *line,
            "heart"
                | "wave"
                | "lord"
                | "arrival"
                | "warning"
                | "unpaid"
                | "lost"
                | "thief"
                | "burning"
                | "door"
        );
        paint.color(deck.voice_text, if grave { BAD } else { BONE });
    }
    deck.said -= dt;
    paint.show(deck.voice, deck.said > 0.0);
}

/// What a new Keeper should do next: whether it is done, and what to say until
/// then. The first that is not done is on show, for a while.
fn advice(k: &Keep, charged: bool, held: bool) -> [(bool, &'static str); 10] {
    let has = |r: Room, n: u32| k.tiles_of(r) >= n;
    let dug = k.tiles_of(Room::Hoard) > 0 || Dungeon::tiles().any(|t| k.map.get(t).marked);
    [
        (
            dug,
            "Drag over earth to mark it, gold seams first, and your imps will dig it out. Move with W A S D, zoom with the wheel, turn with Q and E.",
        ),
        (
            has(Room::Hoard, 4),
            "Choose the Hoard below and drag it over claimed floor, so the imps have somewhere to put the gold.",
        ),
        (has(Room::Lair, 4), "Now a Lair. Every minion needs a bed, one tile each."),
        (has(Room::Larder, 4), "Now a Larder. Four tiles of rats will tempt a Ghoul."),
        (
            k.map.portal_open(),
            "Dig a way to the portal, the purple light on the map. Minions come from there once its edge is yours.",
        ),
        (
            has(Room::Training, 6),
            "Lay a Training Pit. Six tiles bring Archers, and everybody learns to hit harder.",
        ),
        (
            has(Room::Library, 6),
            "Lay a Library. Choose under Study what those who read there should work on.",
        ),
        (
            Room::ALL.iter().any(|r| has(*r, 9)),
            "A room of three by three tiles gets a centrepiece. It is how one tells a dungeon from a hole.",
        ),
        (
            held || k.wave > 1,
            "Click minions to pick them up, with Shift for all of them nearby. The next click drops them all, beside the heroes for preference. A right click drops one. Space stops time while you think.",
        ),
        (
            charged,
            "Choose a spell and hold the button down. The rings fill, and it lands harder. Try it with Bolt.",
        ),
    ]
}

/// Which hints were read, waved away or outlived, and how long this one has been up.
#[derive(Default)]
struct Hints {
    over: [bool; 10],
    shown: usize,
    age: f32,
    charged: bool,
    held: bool,
}

fn advise(
    time: Res<Time<Real>>,
    reign: Res<Reign>,
    panel: Res<Panel>,
    mut settings: ResMut<Settings>,
    deck: Res<Deck>,
    mut paint: Painter,
    mut hints: Local<Hints>,
    options: Res<crate::options::Options>,
    mut events: MessageReader<Happening>,
    mut pressed: MessageReader<Pressed>,
) {
    /// Nobody needs to be told anything for longer than this.
    const PATIENCE: f32 = 45.0;
    let k = &reign.keep;
    let h = &mut *hints;
    if k.time < 0.2 {
        *h = Hints::default();
    }
    // What has been said once is not said again in the next land.
    for (i, over) in h.over.iter_mut().enumerate() {
        *over |= settings.hints_over & (1 << i) != 0;
    }
    for Happening(e) in events.read() {
        h.charged |= matches!(e, Event::Cast { level: 2.., .. });
        h.held |= matches!(e, Event::Dropped { .. });
    }
    if pressed.read().any(|p| p.act == Act::Hush) {
        h.over[h.shown] = true;
    }
    let list = advice(k, h.charged, h.held);
    // What was done once is known, even if it is undone.
    for (over, (done, _)) in h.over.iter_mut().zip(&list) {
        *over |= done;
    }
    let now = h.over.iter().position(|over| !over);
    let going = *panel == Panel::None && k.outcome == Outcome::Going && settings.hints;
    if let Some(i) = now {
        if i != h.shown {
            h.shown = i;
            h.age = 0.0;
        }
        if going && !reign.frozen() {
            h.age += time.delta_secs();
        }
        h.over[i] |= h.age > PATIENCE;
        paint.text(deck.advice_text, list[i].1);
    }
    let known = h.over.iter().enumerate().fold(0, |b, (i, o)| b | u16::from(*o) << i);
    if options.shots.is_none() && known != settings.hints_over {
        settings.hints_over = known;
    }
    paint.show(deck.advice, now.is_some() && going);
}

/// Paints the map.
fn chart(
    time: Res<Time>,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut deck: ResMut<Deck>,
    mut images: ResMut<Assets<Image>>,
) {
    deck.due -= time.delta_secs();
    if deck.due > 0.0 {
        return;
    }
    deck.due = 0.12;
    let k = &reign.keep;
    let wide = SIZE * FINE;
    let mut data = vec![0u8; (wide * wide * 4) as usize];
    let mut dot = |t: IVec2, c: [u8; 3]| {
        if t.x >= 0 && t.y >= 0 && t.x < wide && t.y < wide {
            let i = ((t.y * wide + t.x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    for t in Dungeon::tiles() {
        let c = k.map.get(t);
        let color = match c.ground {
            Ground::Crag => [14, 13, 14],
            _ if c.marked => [92, 142, 214],
            Ground::Earth => [58, 42, 30],
            Ground::Gold => [206, 156, 54],
            Ground::Wall => [96, 60, 48],
            Ground::Path => [104, 86, 68],
            Ground::Floor => [142, 62, 44],
            Ground::Water => [38, 66, 96],
            Ground::Lava => [226, 92, 22],
            Ground::Heart => [255, 60, 40],
            Ground::Portal => [168, 88, 255],
            Ground::Gate => [170, 214, 255],
            Ground::Room(r) => match r {
                Room::Hoard => [236, 196, 84],
                Room::Lair => [148, 120, 72],
                Room::Larder => [130, 144, 62],
                Room::Training => [186, 142, 92],
                Room::Library => [70, 122, 132],
                Room::Graveyard => [96, 126, 98],
                Room::Torture => [150, 40, 60],
                Room::Guard => [184, 108, 48],
            },
        };
        // Whatever is a different sort of ground next door gets an edge.
        let edge = |d: IVec2| k.map.ground(t + d) != c.ground;
        for (x, y) in (0..FINE).flat_map(|y| (0..FINE).map(move |x| (x, y))) {
            let rim = x == 0 && edge(IVec2::NEG_X) || y == 0 && edge(IVec2::NEG_Y);
            let color = if rim { color.map(|c: u8| c / 2) } else { color };
            dot(t * FINE + IVec2::new(x, y), color);
        }
    }
    // Where they will come in, before they do.
    let beat = time.elapsed_secs() * 3.0;
    if k.until_wave().is_some_and(|t| t < 60.0) || k.invaders().next().is_some() {
        let gate = if k.invaders().next().is_some() { None } else { Some(k.next_gate()) };
        if let Some(g) = gate {
            let r = 3.0 + beat.fract() * 14.0;
            for i in 0..60 {
                let at = Vec2::from_angle(i as f32 * 0.1047) * r;
                dot(g * FINE + FINE / 2 + at.as_ivec2(), [255, 60, 40]);
            }
        }
    }
    let dark = k.land().quirk == das_keep::def::Quirk::Dark;
    for u in &k.units {
        if dark && u.side == Side::Heroes && !k.map.ground(u.on()).yours() {
            continue;
        }
        let c = match (u.side, u.kind) {
            (Side::Heroes, _) => [120, 210, 255],
            (_, Kind::Imp) => [230, 210, 180],
            _ => [255, 120, 90],
        };
        let at = (u.pos * FINE as f32).as_ivec2();
        let r = if u.kind == Kind::Imp { 0 } else { 1 };
        for (x, y) in (-r..=r).flat_map(|y| (-r..=r).map(move |x| (x, y))) {
            dot(at + IVec2::new(x, y), c);
        }
    }
    // What is on screen.
    let corners = grasp.view(window.width() / window.height().max(1.0));
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % 4];
        let steps = (a.distance(b) * FINE as f32).ceil().max(1.0);
        for n in 0..steps as i32 {
            dot((a.lerp(b, n as f32 / steps) * FINE as f32).as_ivec2(), [240, 230, 210]);
        }
    }
    if let Some(mut i) = images.get_mut(&deck.map) {
        i.data = Some(data);
    }
}

/// Clicking the map looks there.
fn travel(
    mouse: Res<ButtonInput<MouseButton>>,
    scale: Res<UiScale>,
    panel: Res<Panel>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut grasp: ResMut<Grasp>,
    mut going: Local<bool>,
) {
    let Some(at) = window.cursor_position().filter(|_| *panel == Panel::None) else { return };
    let at = at / scale.0;
    let from = Vec2::new(PAD, window.height() / scale.0 - BAR + PAD + 2.0);
    let on = (at - from) / MAP;
    let inside = on.cmpge(Vec2::ZERO).all() && on.cmple(Vec2::ONE).all();
    if mouse.just_pressed(MouseButton::Left) {
        *going = inside;
    }
    *going &= mouse.pressed(MouseButton::Left);
    if *going {
        grasp.look(on.clamp(Vec2::ZERO, Vec2::ONE) * SIZE as f32);
    }
}

/// The end, one way or the other.
fn conclude(
    mut commands: Commands,
    reign: Res<Reign>,
    art: Res<Art>,
    library: Res<Library>,
    campaign: Res<Campaign>,
    mut images: ResMut<Assets<Image>>,
    mut deck: ResMut<Deck>,
    mut menu: ResMut<Panel>,
) {
    let k = &reign.keep;
    if k.outcome == Outcome::Going {
        return;
    }
    // Escape opens and closes other panels over it, but the end stays.
    if *menu == Panel::None {
        *menu = Panel::Reckoning;
    }
    let open =
        campaign.offer.len() * 10 + campaign.hopefuls.len() + usize::from(campaign.judging.is_some()) * 100;
    if deck.ending.is_some() && deck.offered == open {
        return;
    }
    deck.offered = open;
    if let Some(old) = deck.ending.take() {
        commands.entity(old).despawn();
    }
    let won = k.outcome == Outcome::Won;
    let cover = commands
        .spawn((
            ChildOf(deck.root),
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..absolute()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.62)),
            GlobalZIndex(10),
        ))
        .id();
    deck.ending = Some(cover);
    let say = |l: &str| k.def.voice.get(l).and_then(|l| l.first()).cloned().unwrap_or_default();
    let land = k.land();
    let lord = &land.lord;
    let here = |l: &[usize]| !land.endless && l.contains(&k.charter.land);
    let line = if !won {
        say("lost")
    } else if !k.racked {
        say("won")
    } else if campaign.judging.is_some()
        || !(here(&campaign.lords) || here(&campaign.sold) || here(&campaign.bled))
    {
        if lord.racked.is_empty() { say("racked") } else { lord.racked.clone() }
    } else if here(&campaign.lords) {
        format!("{} has been given a bed, a list of duties, and somebody to report to.", lord.name)
    } else if here(&campaign.sold) {
        format!("The family of {} has paid. They sent the wagon with the good springs.", lord.name)
    } else {
        format!("{} is in the heart now. It has stopped trembling.", lord.name)
    };
    let picture = |images: &mut Assets<Image>, name: &str| images.add(picture(&library.pack, name));
    let view = picture(&mut images, &format!("land/{}", k.charter.land));
    let face = picture(&mut images, &format!("lord/{}", k.charter.land));
    let boons: Vec<(usize, Handle<Image>)> =
        campaign.offer.iter().map(|b| (*b, picture(&mut images, boon_still(*b)))).collect();
    let best = k.minions().max_by_key(|u| u.kills).filter(|u| u.kills > 0);
    let fates = campaign.judging.filter(|_| won).map(|l| &k.def.lands[l].lord);
    let hopefuls: Vec<(String, String, Handle<Image>)> = campaign
        .hopefuls
        .iter()
        .map(|f| {
            let temper = k.def.temper(f.temper).name.to_lowercase();
            let deeds = if f.kills == 0 { "Was there".to_owned() } else { format!("{} killed", f.kills) };
            let line = format!("{}, {temper}. {deeds}.", k.def.creature(f.kind).name);
            (f.name.clone(), line, picture(&mut images, still(Card::Minion(f.kind))))
        })
        .collect();
    // The last Lord of the last land that has one.
    let over = won && !land.endless && k.def.lands.get(k.charter.land + 1).is_some_and(|l| l.endless);
    let thrones: Vec<Handle<Image>> = if over {
        (0..=k.charter.land).map(|l| picture(&mut images, &format!("lord/{l}"))).collect()
    } else {
        Vec::new()
    };
    commands.entity(cover).with_children(|p| {
        let node =
            Node { width: px(960), align_items: AlignItems::Center, ..stack(FlexDirection::Column, 12.0) };
        p.spawn(panel(node)).with_children(|p| {
            let head = if over { "Everything above is yours".into() } else if won { format!("{} is yours", land.name) } else { "The heart has stopped".into() };
            p.spawn(label(&art.display_font, head, 46.0, if won { GOOD } else { BAD }));
            let last = over && fates.is_none() && boons.is_empty() && hopefuls.is_empty();
            if !last {
                p.spawn((
                    Node { max_width: px(820), ..default() },
                    label(&art.text_font, line, 19.0, BONE),
                    TextLayout::justify(Justify::Center),
                ));
            }
            if over && fates.is_none() && boons.is_empty() && hopefuls.is_empty() {
                p.spawn(stack(FlexDirection::Row, 12.0)).with_children(|p| {
                    for (i, face) in thrones.into_iter().enumerate() {
                        let yours = campaign.lords.contains(&i);
                        let node = Node { align_items: AlignItems::Center, ..stack(FlexDirection::Column, 4.0) };
                        p.spawn(node).with_children(|p| {
                            let tint = if yours { Color::WHITE } else { Color::srgb(0.34, 0.28, 0.28) };
                            p.spawn((
                                Node { width: px(168), height: px(168), border: px(2).into(), ..default() },
                                BorderColor::all(if yours { GOLD } else { BRASS }),
                                ImageNode::new(face).with_color(tint),
                            ));
                            p.spawn(label(&art.bold_font, &k.def.lands[i].lord.name, 16.0, GOLD));
                            let fate = if yours {
                                "Yours"
                            } else if campaign.sold.contains(&i) {
                                "Sold back"
                            } else if campaign.bled.contains(&i) {
                                "In the heart"
                            } else {
                                "Under the floor"
                            };
                            p.spawn(label(&art.text_font, fate, 15.0, if yours { GOOD } else { DIM }));
                        });
                    }
                });
                for line in epilogue(&campaign, &k.def) {
                    p.spawn((
                        Node { max_width: px(820), ..default() },
                        label(&art.text_font, line, 19.0, BONE),
                        TextLayout::justify(Justify::Center),
                    ));
                }
                p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
                    let next = k.charter.land + 1;
                    button(p, &art, format!("On to {}", k.def.lands[next].name), Act::Begin(next), true);
                    button(p, &art, "Leave", Act::Leave, false);
                });
                return;
            }
            p.spawn(stack(FlexDirection::Row, 22.0)).with_children(|p| {
                let frame = |size: f32| {
                    (
                        Node {
                            width: px(size),
                            height: px(size),
                            border: px(2).into(),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BorderColor::all(BRASS),
                    )
                };
                p.spawn((frame(210.0), ImageNode::new(if won { face } else { view })));
                p.spawn(Node { width: px(290), ..stack(FlexDirection::Column, 5.0) }).with_children(|p| {
                    let mut rows = vec![
                        ("Heroes killed".to_owned(), k.kills.to_string()),
                        (
                            "Attacks survived".into(),
                            if won { land.waves.len() } else { k.wave.saturating_sub(1) }.to_string(),
                        ),
                        ("Minions left".into(), k.minions().count().to_string()),
                        ("Time".into(), clock(k.time)),
                    ];
                    if let Some(u) = best {
                        rows.push((
                            format!("Best of them, {}", k.called(u.id)),
                            format!("{} killed", u.kills),
                        ));
                    }
                    for (name, value) in rows {
                        p.spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|p| {
                            p.spawn(label(&art.text_font, name, 17.0, DIM));
                            p.spawn((
                                Node { flex_shrink: 0.0, ..default() },
                                label(&art.bold_font, value, 17.0, GOLD),
                            ));
                        });
                    }
                });
                // How it went, for whoever was not there.
                p.spawn(Node { width: px(350), ..stack(FlexDirection::Column, 3.0) }).with_children(|p| {
                    for d in k.tale(10) {
                        let line = format!("{}  {}", clock(d.at), d.text);
                        p.spawn(label(&art.text_font, line, 15.0, BONE));
                    }
                });
            });
            if let Some(lord) = fates {
                let head = format!("{} is on your rack", lord.name);
                p.spawn(label(&art.display_font, head, 26.0, GOLD));
                p.spawn(stack(FlexDirection::Row, 14.0)).with_children(|p| {
                    let gold = das_keep::world::STIPEND;
                    let more = das_keep::world::BLOOD * 100.0;
                    let stays = match campaign.displaced().and_then(|l| k.def.lands.get(l)) {
                        Some(l) => format!("Comes along and fights for you. Two Lords travel, so {} stays at home.", l.lord.name),
                        None => "Comes along, and does for you what was done to you. Can die of it.".to_owned(),
                    };
                    let all = [
                        (Sentence::Turn, "Turn", stays),
                        (Sentence::Ransom, "Sell", format!("The family sends {gold} gold down at the start of every land.")),
                        (Sentence::Bleed, "Bleed", format!("The heart is {more:.0}% stronger from now on.")),
                    ];
                    for ((what, name, text), words) in all.into_iter().zip(&lord.fates) {
                        let node = Node {
                            width: px(280),
                            padding: px(14).into(),
                            ..stack(FlexDirection::Column, 5.0)
                        };
                        p.spawn(pressable(Act::Fate(what), node)).with_children(|p| {
                            p.spawn(label(&art.bold_font, name, 21.0, GOLD));
                            p.spawn(label(&art.text_font, text, 15.0, BONE));
                            p.spawn(label(&art.text_font, format!("\"{words}\""), 16.0, DIM));
                        });
                    }
                });
                return;
            }
            if !boons.is_empty() {
                p.spawn(label(&art.display_font, "Take something with you", 26.0, GOLD));
                p.spawn(stack(FlexDirection::Row, 14.0)).with_children(|p| {
                    for (b, still) in boons {
                        let d = &k.def.boons[b];
                        let node = Node {
                            width: px(270),
                            padding: px(10).into(),
                            align_items: AlignItems::Center,
                            column_gap: px(12),
                            ..default()
                        };
                        p.spawn(pressable(Act::Boon(b as u8), node)).with_children(|p| {
                            p.spawn((
                                Node { width: px(72), height: px(72), flex_shrink: 0.0, ..default() },
                                ImageNode::new(still),
                                Pickable::IGNORE,
                            ));
                            p.spawn((
                                Node { flex_shrink: 1.0, ..stack(FlexDirection::Column, 3.0) },
                                Pickable::IGNORE,
                            ))
                            .with_children(|p| {
                                p.spawn(label(&art.bold_font, &d.name, 18.0, GOLD));
                                p.spawn(label(&art.text_font, &d.text, 15.0, BONE));
                            });
                        });
                    }
                });
                return;
            }
            if !hopefuls.is_empty() {
                p.spawn(label(&art.display_font, "Somebody would like to come along", 26.0, GOLD));
                p.spawn(stack(FlexDirection::Row, 14.0)).with_children(|p| {
                    for (i, (name, line, still)) in hopefuls.into_iter().enumerate() {
                        let node = Node {
                            width: px(270),
                            padding: px(10).into(),
                            align_items: AlignItems::Center,
                            column_gap: px(12),
                            ..default()
                        };
                        p.spawn(pressable(Act::Bring(i as u8), node)).with_children(|p| {
                            p.spawn((
                                Node { width: px(72), height: px(72), flex_shrink: 0.0, ..default() },
                                ImageNode::new(still),
                                Pickable::IGNORE,
                            ));
                            p.spawn((
                                Node { flex_shrink: 1.0, ..stack(FlexDirection::Column, 3.0) },
                                Pickable::IGNORE,
                            ))
                            .with_children(|p| {
                                p.spawn(label(&art.bold_font, name, 18.0, GOLD));
                                p.spawn(label(&art.text_font, line, 15.0, BONE));
                            });
                        });
                    }
                });
                p.spawn(label(
                    &art.text_font,
                    "They keep their name, their grudges, and their level up to the fifth. If they die down there, they stay dead, even if you lose.",
                    16.0,
                    DIM,
                ));
                button(p, &art, "Nobody. I work alone", Act::Bring(u8::MAX), false);
                return;
            }
            let next = k.charter.land + 1;
            p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
                if won && next < k.def.lands.len() {
                    button(p, &art, format!("On to {}", k.def.lands[next].name), Act::Begin(next), true);
                }
                button(p, &art, if won { "Take it again" } else { "Try again" }, Act::Again, !won);
                button(p, &art, "Leave", Act::Leave, false);
            });
        });
    });
}

/// What became of everybody, once there is nobody left to conquer.
fn epilogue(c: &Campaign, def: &das_keep::KeepDef) -> Vec<String> {
    // The last King was the last Keeper, who sold the heart and bought a crown.
    let king = if c.lords.contains(&4) {
        "Osric kept this heart for thirty years, sold it, and bought a crown. He is back at work now, on nights. The heart lets him do the candles. It does not let him near the stairs."
    } else if c.sold.contains(&4) {
        "Osric sold this heart once, and bought a crown with it. You have sold Osric, and bought a longer table. The heart has noticed who it takes after."
    } else if c.bled.contains(&4) {
        "Osric kept this heart for thirty years, sold it, and bought a crown. He has paid it back. It beats a little like him now, late at night, when the candles go out."
    } else {
        "Osric kept this heart for thirty years, sold it, and bought a crown. He lies under it now, as near as he could get. The imps go round him. They used to be his."
    };
    let mut all = vec![king.to_owned()];
    // One line for each of the others, in the order they came down the stairs.
    for (i, land) in def.lands.iter().enumerate().take(4) {
        let fate = [&c.lords, &c.sold, &c.bled].iter().position(|l| l.contains(&i)).unwrap_or(3);
        all.push(land.lord.after[fate].clone());
    }
    all.push(format!(
        "{} heroes are buried under what used to be theirs. Rents above have come down considerably.",
        c.buried
    ));
    if let Some(f) = c.friends.iter().filter(|f| f.kills > 0).max_by_key(|f| f.kills) {
        all.push(format!(
            "{} killed {} of them, and has asked for a chair of its own. You have said you will think about it.",
            f.name, f.kills
        ));
    }
    if let Some(l) = c.lost.last() {
        all.push(format!("Nobody sleeps in {l}'s bed. Nobody has been told not to."));
    }
    all.push("The heart beats. Somewhere overhead, somebody is sharpening something. It is going to be a long night.".into());
    all
}

/// Something that looks like what a boon does.
pub fn boon_still(b: usize) -> &'static str {
    const STILLS: [&str; 12] = [
        "keep/hoard",
        "craft/0",
        "craft/5",
        "keep/spell_rally",
        "keep/library",
        "keep/imp",
        "keep/spell_mend",
        "craft/2",
        "keep/spell_frenzy",
        "keep/guard",
        "keep/spell_bolt",
        "craft/3",
    ];
    STILLS[b.min(STILLS.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_art::Pack;
    use das_keep::KeepDef;
    use std::sync::Arc;

    #[test]
    fn every_card_has_a_picture() {
        let pack = Pack::decode(include_bytes!("../../../../assets/art.pack")).expect("a readable pack");
        let k = Keep::new(Arc::new(KeepDef::embedded().expect("valid content")), 1);
        let cards = Tab::ALL.into_iter().flat_map(|t| hand_of(&k, t));
        let crafts = (0..k.def.crafts.len()).map(|c| Card::Work(What::Craft(c as u8)));
        for b in 0..k.def.boons.len() {
            assert!(pack.picture(boon_still(b)).is_some(), "no picture for boon {b}");
        }
        for card in cards.chain(crafts).chain(Kind::ALL.map(Card::Minion)) {
            assert!(pack.picture(still(card)).is_some(), "no picture for {card:?}");
        }
    }

    #[test]
    fn nothing_said_is_left_without_words() {
        let def = KeepDef::embedded().expect("valid content");
        for line in ["welcome", "wave", "lord", "warning", "won", "lost", "learned", "no_gold", "no_mana"] {
            assert!(def.voice.get(line).is_some_and(|l| !l.is_empty()), "nothing to say for {line}");
        }
    }
}
