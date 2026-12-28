//! The panel along the bottom, and the voice that comments on it all.

use super::{
    Happening, Reign,
    hand::{Grasp, Tool},
    reigning,
};
use crate::{
    Screen,
    art::Art,
    icons::{image, picture},
    library::Library,
    menus::{Act, Panel},
    settings::Settings,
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
    Command, Doing, Event, Ground, Keep, Kind, Outcome, Room, Side, Spell, Trap, Unit, What,
    map::{Dungeon, SIZE},
};
use std::{collections::HashMap, fmt::Write};

/// Height of the panel, and size and place of the map in it.
const BAR: f32 = 186.0;
const MAP: f32 = 166.0;
const PAD: f32 = 10.0;

/// Which cards are out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Rooms,
    Spells,
    Traps,
    Minions,
}

impl Tab {
    const ALL: [Self; 4] = [Self::Rooms, Self::Spells, Self::Traps, Self::Minions];

    fn label(self) -> &'static str {
        match self {
            Self::Rooms => "Rooms",
            Self::Spells => "Spells",
            Self::Traps => "Traps",
            Self::Minions => "Minions",
        }
    }
}

/// What a card stands for.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
enum Card {
    Work(What),
    Minion(Kind),
}

/// The line under a card's picture.
#[derive(Component)]
struct Price(Card);

#[derive(Component)]
struct DeckRoot;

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
    mana_fill: Entity,
    heart_fill: Entity,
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

fn still(card: Card) -> &'static str {
    match card {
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
    }
}

/// The cards of a tab, in order.
fn hand_of(k: &Keep, tab: Tab) -> Vec<Card> {
    let work = |w: What| Card::Work(w);
    match tab {
        Tab::Rooms => k.def.rooms.iter().map(|r| work(What::Room(r.kind))).collect(),
        Tab::Spells => k.def.spells.iter().map(|r| work(What::Spell(r.kind))).collect(),
        Tab::Traps => k.def.traps.iter().map(|r| work(What::Trap(r.kind))).collect(),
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

fn tear_down(mut commands: Commands, roots: Query<Entity, With<DeckRoot>>) {
    for e in &roots {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<Deck>();
}

#[allow(clippy::too_many_lines)]
fn build(mut commands: Commands, art: Res<Art>, mut images: ResMut<Assets<Image>>) {
    let map = images.add(image(SIZE as u32, vec![0; (SIZE * SIZE * 4) as usize]));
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
                column_gap: px(18),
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

    // What there is.
    let purse = add(bar, &mut |e| {
        e.insert(Node { width: px(226), flex_shrink: 0.0, ..stack(FlexDirection::Column, 3.0) });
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
    let mut gauge = |color: Color| {
        let frame = add(purse, &mut |e| {
            e.insert((
                Node { height: px(18), border: px(1).into(), align_items: AlignItems::Center, ..default() },
                BackgroundColor(Color::BLACK),
                BorderColor::all(BRASS),
            ));
        });
        let fill = add(frame, &mut |e| {
            e.insert((
                Node { height: percent(100), width: percent(0), left: px(0), ..absolute() },
                BackgroundColor(color),
            ));
        });
        let value = add(frame, &mut |e| {
            e.insert((bold(13.0, BONE), Node { margin: UiRect::left(px(7)), ..default() }));
        });
        (fill, value)
    };
    let (mana_fill, mana) = gauge(Color::srgb(0.17, 0.25, 0.62));
    let (heart_fill, heart) = gauge(Color::srgb(0.52, 0.07, 0.05));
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
    let wave = add(top, &mut |e| {
        e.insert(bold(19.0, BONE));
    });
    let rate = add(root, &mut |e| {
        e.insert((text(16.0, DIM), Node { right: px(16), top: px(12), ..absolute() }));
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
                width: px(320),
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
        e.insert(text(17.0, BONE));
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
    commands.entity(heart).insert(Text::new("The heart"));
    commands.insert_resource(Deck {
        tab: Tab::Rooms,
        dirty: true,
        root,
        tabs,
        cards,
        gold,
        income,
        mana,
        mana_fill,
        heart_fill,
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
        used: HashMap::new(),
        pictures: HashMap::new(),
        ending: None,
        scolded: 0.0,
    });
}

fn press(
    mut pressed: MessageReader<Pressed>,
    mut reign: ResMut<Reign>,
    mut grasp: ResMut<Grasp>,
    mut deck: ResMut<Deck>,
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
            Act::Fetch(kind) => {
                let k = &mut reign.keep;
                let mine: Vec<(u32, Vec2)> = k
                    .units
                    .iter()
                    .filter(|u| u.kind == *kind && u.side == Side::Keeper && !u.held())
                    .map(|u| (u.id, u.pos))
                    .collect();
                if mine.is_empty() {
                    continue;
                }
                *turn = (*turn + 1) % mine.len();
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
    if keys.just_pressed(KeyCode::Tab) {
        let i = Tab::ALL.iter().position(|t| *t == deck.tab).unwrap_or(0);
        pressed.write(Pressed { act: Act::Tab(Tab::ALL[(i + 1) % 4]), alternate: false });
    }
    let cards = hand_of(&reign.keep, deck.tab);
    for (card, key) in cards.into_iter().zip(DIGITS) {
        if keys.just_pressed(key) {
            let act = match card {
                Card::Work(w) if reign.keep.knows(w) => Act::Tool(tool(w)),
                Card::Work(_) => continue,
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
    mut seen: Local<(usize, usize)>,
) {
    let k = &reign.keep;
    let now = (k.known.len(), hand_of(k, Tab::Minions).len());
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
    let cards = hand_of(k, deck.tab);
    let pictures = &mut deck.pictures;
    commands.entity(deck.cards).with_children(|p| {
        for (i, card) in cards.into_iter().enumerate() {
            let name = still(card);
            let handle =
                pictures.entry(name).or_insert_with(|| images.add(picture(&library.pack, name))).clone();
            let (act, chosen, known) = match card {
                Card::Work(w) => (Act::Tool(tool(w)), grasp.tool == tool(w), k.knows(w)),
                Card::Minion(c) => (Act::Fetch(c), false, true),
            };
            let node = Node {
                width: px(94),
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
                    Node { width: px(85), height: px(85), ..default() },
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

fn count(
    reign: Res<Reign>,
    deck: Res<Deck>,
    time: Res<Time>,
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
    let wages: u32 = k.minions().map(|u| k.def.creature(u.kind).wage).sum();
    paint.text(deck.income, "gold");
    paint.text(deck.mana, &format!("Mana {:.0}   +{:.1}", k.mana, k.income()));
    paint.node(deck.mana_fill, |n| n.width = percent(k.mana / k.def.mana_cap * 100.0));
    paint.node(deck.heart_fill, |n| n.width = percent(k.heart / k.def.heart_health * 100.0));
    let minions = k.minions().count();
    paint.text(deck.staff, &format!("{} imps, {minions} of {} minions", k.imps(), k.def.max_minions));
    paint.text(deck.payday, &format!("Payday in {}, about {wages}", clock(k.payday)));
    paint.color(deck.payday, if wages > k.gold() { BAD } else { DIM });
    let studying = k.first_unlearned().map_or_else(
        || "Nothing left to learn".to_owned(),
        |(w, done)| format!("Studying {}, {:.0}%", k.def.name(w), done * 100.0),
    );
    paint.text(deck.study, &if k.tiles_of(Room::Library) == 0 { "No library yet".into() } else { studying });
    let foes = k.invaders().count();
    let last = k.def.waves.len();
    let (line, color) = if foes > 0 {
        (format!("Heroes in the dungeon: {foes}"), BAD)
    } else {
        match k.until_wave() {
            Some(t) if k.wave + 1 == last => (format!("The Lord of the Land comes in {}", clock(t)), GOLD),
            Some(t) => {
                let c = if t < 25.0 { BAD } else { BONE };
                (format!("Heroes in {}   ({} of {last})", clock(t), k.wave + 1), c)
            }
            None => (String::new(), BONE),
        }
    };
    paint.text(deck.wave, &line);
    paint.color(deck.wave, color);
    paint.show(deck.alarm, k.alarm > 0.0 && (time.elapsed_secs() * 1.4).fract() < 0.6);
    for (e, Price(card)) in &prices {
        let (text, enough) = match card {
            Card::Work(w) if !k.knows(*w) => ("Unlearned".to_owned(), false),
            Card::Work(What::Room(r)) => {
                let c = k.def.room(*r).cost;
                (c.to_string(), c <= k.gold())
            }
            Card::Work(What::Trap(t)) => {
                let c = k.def.trap(*t).cost;
                (c.to_string(), c <= k.gold())
            }
            Card::Work(What::Spell(s)) => {
                let c = k.def.price(*s, 1);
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
            } else if learned && !matches!(card, Card::Minion(_)) {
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

fn about(k: &Keep, card: Card) -> (String, String) {
    let mut s = String::new();
    let missing = "\nMinions in the Library work out how.";
    match card {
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
            let cost = |l| k.def.price(p, l);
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
                    (Some(_), _) if level == 1 => format!("{:.0} mana. Keep holding.", k.def.price(s, 1)),
                    (Some(_), _) => {
                        format!("{:.0} mana. {}.", k.def.price(s, level), d.charged[usize::from(level) - 2])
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
        let d = k.def.creature(u.kind);
        let mut s = format!(
            "Level {}   {:.0} of {:.0} health\n{}",
            u.level,
            u.health.max(0.0),
            u.max_health,
            state(u)
        );
        if u.side == Side::Heroes {
            s = format!(
                "Level {}   {:.0} of {:.0} health\nNot one of yours. Yet.",
                u.level,
                u.health.max(0.0),
                u.max_health
            );
        }
        said = Some((d.name.clone(), s));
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
                    "Yours. Minions come through when the rooms they want are ready."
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
                format!("{:.0} of {:.0}. If it stops, so do you.", k.heart.max(0.0), k.def.heart_health),
            )),
            Ground::Room(r) => Some((k.def.room(r).name.clone(), k.def.room(r).text.clone())),
            _ => None,
        };
    }
    paint.show(deck.tip, said.is_some() && *panel == Panel::None);
    if let Some((a, b)) = said {
        paint.text(deck.tip_title, &a);
        paint.text(deck.tip_text, &b);
    }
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
        let Event::Say(line, gap) = e else { continue };
        // "You cannot afford that" once is enough for one drag.
        if line.starts_with("no_") {
            if deck.scolded > 0.0 {
                continue;
            }
            deck.scolded = 3.0;
        }
        let Some(all) = reign.keep.def.voice.get(*line).filter(|a| !a.is_empty()) else { continue };
        let turn = deck.used.entry(line).or_default();
        let text = all[*turn % all.len()].replace("{}", gap.as_deref().unwrap_or(""));
        *turn += 1;
        deck.said = 4.0 + text.len() as f32 * 0.035;
        paint.text(deck.voice_text, &text);
        let grave = matches!(*line, "heart" | "wave" | "lord" | "warning" | "unpaid" | "lost");
        paint.color(deck.voice_text, if grave { BAD } else { BONE });
    }
    deck.said -= dt;
    paint.show(deck.voice, deck.said > 0.0);
}

/// What a new Keeper should do next, until there is nothing left to say.
fn advise(
    reign: Res<Reign>,
    panel: Res<Panel>,
    deck: Res<Deck>,
    mut paint: Painter,
    mut cast: Local<bool>,
    mut events: MessageReader<Happening>,
) {
    let k = &reign.keep;
    *cast |= events.read().any(|h| matches!(h.0, Event::Cast { level: 2.., .. }));
    if k.time < 1.0 {
        *cast = false;
    }
    let dug = Dungeon::tiles().any(|t| k.map.get(t).marked) || k.tiles_of(Room::Hoard) > 0 || k.time > 40.0;
    let has = |r: Room, n: u32| k.tiles_of(r) >= n;
    let line = if !dug {
        Some(
            "Drag over earth to mark it. Your imps dig out whatever is marked. The gold seams first. Move with W A S D, zoom with the wheel, turn with Q and E.",
        )
    } else if !has(Room::Hoard, 4) {
        Some(
            "Choose the Hoard below and drag it over claimed floor, so the imps have somewhere to put the gold.",
        )
    } else if !has(Room::Lair, 4) {
        Some("Now a Lair. Every minion needs a bed, one tile each.")
    } else if !has(Room::Larder, 4) {
        Some("Now a Larder. Four tiles of rats will tempt a Ghoul.")
    } else if !k.map.portal_open() {
        Some(
            "Dig a way to the portal, the purple light on the map. Minions come from there once its edge is yours.",
        )
    } else if !has(Room::Training, 6) {
        Some("Lay a Training Pit. Six tiles bring Archers, and everybody gets better at hitting things.")
    } else if !has(Room::Library, 6) {
        Some("Lay a Library. Those who study there teach you new rooms, traps and spells.")
    } else if !*cast {
        Some(
            "Choose a spell and hold the button down. The rings fill, and it lands harder. Try it with Bolt when the heroes come.",
        )
    } else if k.wave < 2 {
        Some("Click minions to pick them up, then click to drop them beside the heroes. A right click slaps.")
    } else {
        None
    };
    paint.show(deck.advice, line.is_some() && *panel == Panel::None && k.outcome == Outcome::Going);
    if let Some(l) = line {
        paint.text(deck.advice_text, l);
    }
}

/// Paints the map.
fn chart(
    time: Res<Time>,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    mut deck: ResMut<Deck>,
    mut images: ResMut<Assets<Image>>,
) {
    deck.due -= time.delta_secs();
    if deck.due > 0.0 {
        return;
    }
    deck.due = 0.12;
    let k = &reign.keep;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    let mut dot = |t: IVec2, c: [u8; 3]| {
        if t.x >= 0 && t.y >= 0 && t.x < SIZE && t.y < SIZE {
            let i = ((t.y * SIZE + t.x) * 4) as usize;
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
        dot(t, color);
    }
    for u in &k.units {
        let c = match (u.side, u.kind) {
            (Side::Heroes, _) => [120, 210, 255],
            (_, Kind::Imp) => [230, 210, 180],
            _ => [255, 120, 90],
        };
        dot(u.on(), c);
    }
    // Four corners round what is on screen.
    let f = grasp.focus.floor().as_ivec2();
    for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        for d in 0..3 {
            dot(f + IVec2::new(sx * (9 - d), sy * 6), [240, 230, 210]);
            dot(f + IVec2::new(sx * 9, sy * (6 - d)), [240, 230, 210]);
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
    mut deck: ResMut<Deck>,
    mut menu: ResMut<Panel>,
) {
    let k = &reign.keep;
    if k.outcome == Outcome::Going || deck.ending.is_some() {
        // Escape opens and closes other panels over it, but the end stays.
        if deck.ending.is_some() && *menu == Panel::None {
            *menu = Panel::Reckoning;
        }
        return;
    }
    *menu = Panel::Reckoning;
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
            BackgroundColor(Color::BLACK.with_alpha(0.55)),
            GlobalZIndex(10),
        ))
        .id();
    deck.ending = Some(cover);
    let line = k
        .def
        .voice
        .get(if won { "won" } else { "lost" })
        .and_then(|l| l.first())
        .cloned()
        .unwrap_or_default();
    let owned = Dungeon::tiles().filter(|t| k.map.ground(*t).yours()).count();
    commands.entity(cover).with_children(|p| {
        let node =
            Node { width: px(680), align_items: AlignItems::Center, ..stack(FlexDirection::Column, 12.0) };
        p.spawn(panel(node)).with_children(|p| {
            let head = if won { "The land is yours" } else { "The heart has stopped" };
            p.spawn(label(&art.display_font, head, 46.0, if won { GOOD } else { BAD }));
            p.spawn((label(&art.text_font, line, 20.0, BONE), TextLayout::justify(Justify::Center)));
            p.spawn(Node { margin: UiRect::axes(px(0), px(10)), ..stack(FlexDirection::Row, 36.0) })
                .with_children(|p| {
                    for (name, value) in [
                        ("Heroes killed", k.kills.to_string()),
                        (
                            "Attacks survived",
                            if won { k.def.waves.len() } else { k.wave.saturating_sub(1) }.to_string(),
                        ),
                        ("Minions", k.minions().count().to_string()),
                        ("Tiles owned", owned.to_string()),
                        ("Time", clock(k.time)),
                    ] {
                        p.spawn(Node {
                            align_items: AlignItems::Center,
                            ..stack(FlexDirection::Column, 2.0)
                        })
                        .with_children(|p| {
                            p.spawn(label(&art.display_font, value, 32.0, GOLD));
                            p.spawn(label(&art.text_font, name, 16.0, DIM));
                        });
                    }
                });
            p.spawn(stack(FlexDirection::Row, 10.0)).with_children(|p| {
                button(p, &art, "Dig another", Act::Keeper, true);
                button(p, &art, "Leave", Act::Leave, false);
            });
        });
    });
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
        for card in cards.chain(Kind::ALL.map(Card::Minion)) {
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
