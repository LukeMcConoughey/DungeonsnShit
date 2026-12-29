//! What the Keeper ought to know about: alarms one can click on, prisoners who
//! are waiting to hear, and the Lord, who insists on being introduced.

use super::{Happening, Reign, centre, hand::Grasp, panel::BAR, place, reigning};
use crate::{
    Screen,
    art::Art,
    camera::MainCamera,
    icons::picture,
    library::Library,
    materials::GaugeMaterial,
    menus::{Act, Panel},
    settings::{Action, Settings},
    widgets::{BAD, BONE, BRASS, Chosen, DIM, GOLD, GOOD, INK, Painter, Pressed, label, pressable, stack},
};
use bevy::{prelude::*, window::PrimaryWindow};
use das_keep::{Command, Event, Kind, Outcome, Sentence, Side, blood, ransom};

/// Seconds that an alarm stays up, and how many there is room for.
const STAYS: f32 = 18.0;
const MOST: usize = 5;
/// Seconds of a Lord's entrance.
const SCENE: f32 = 4.6;

struct Notice {
    text: String,
    place: Option<Vec2>,
    color: Color,
    age: f32,
    entity: Entity,
}

#[derive(Resource)]
struct Notices {
    list: Vec<Notice>,
    root: Entity,
    column: Entity,
    captives: Entity,
    /// Who is on the cards: which body, and what was decided.
    docket: Vec<(u32, Sentence)>,
    /// Whether there was no room for anybody else when it was written.
    full: bool,
    marker: Entity,
    lord: Entity,
    lord_name: Entity,
    lord_words: Entity,
    dial: Handle<GaugeMaterial>,
    level: Vec2,
    /// How long he will be quoted for.
    quoted: f32,
    bars: [Entity; 2],
    card: Entity,
    /// His face, name, title and words.
    card_face: Entity,
    card_says: [Entity; 3],
    /// The same for whoever was here last, who may be dead by now.
    who: (String, String, [String; 4]),
    faces: Vec<Handle<Image>>,
    look: usize,
    /// How far into his entrance he is, and what was being looked at before.
    scene: Option<(f32, Vec2)>,
    /// He is not coming in, but going, and this is where.
    dying: Option<Vec2>,
}

#[derive(Component)]
struct Root;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Keep), build).add_systems(OnExit(Screen::Keep), clear).add_systems(
        Update,
        (hear, answer, age, docket, lord, entrance, point)
            .chain()
            .run_if(reigning.and_then(resource_exists::<Notices>)),
    );
}

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn clear(mut commands: Commands, roots: Query<Entity, With<Root>>) {
    for e in &roots {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<Notices>();
}

fn build(
    mut commands: Commands,
    art: Res<Art>,
    settings: Res<Settings>,
    reign: Res<Reign>,
    library: Res<Library>,
    mut images: ResMut<Assets<Image>>,
    mut dials: ResMut<Assets<GaugeMaterial>>,
) {
    let mut red = settings.vision.health().to_linear() * 0.8;
    red.alpha = 1.0;
    let dial = dials.add(GaugeMaterial::bar(red));
    let whole = || Node { width: percent(100), height: percent(100), ..absolute() };
    let root = commands.spawn((Root, whole(), Pickable::IGNORE, GlobalZIndex(2))).id();
    let mut add = |parent: Entity, b: &mut dyn FnMut(&mut EntityCommands)| {
        let mut e = commands.spawn((ChildOf(parent), Pickable::IGNORE));
        b(&mut e);
        e.id()
    };
    let pinned = |mut n: Node| {
        n.position_type = PositionType::Absolute;
        n
    };
    let column = add(root, &mut |e| {
        let n = Node {
            left: px(16),
            bottom: px(BAR + 14.0),
            width: px(340),
            ..stack(FlexDirection::Column, 5.0)
        };
        e.insert(pinned(n));
    });
    let captives = add(root, &mut |e| {
        let n = Node { right: px(16), top: px(90), width: px(330), ..stack(FlexDirection::Column, 8.0) };
        e.insert(pinned(n));
    });
    let lord = add(root, &mut |e| {
        let n = Node {
            top: px(112),
            width: percent(100),
            align_items: AlignItems::Center,
            display: Display::None,
            ..stack(FlexDirection::Column, 2.0)
        };
        e.insert(pinned(n));
    });
    let lord_name = add(lord, &mut |e| {
        e.insert((
            label(&art.display_font, "", 25.0, GOLD),
            Node { padding: UiRect::axes(px(26), px(1)), ..default() },
            BackgroundGradient::from(LinearGradient::to_right(vec![
                ColorStop::auto(INK.with_alpha(0.0)),
                ColorStop::auto(INK),
                ColorStop::auto(INK.with_alpha(0.0)),
            ])),
        ));
    });
    add(lord, &mut |e| {
        e.insert((Node { width: px(620), height: px(26), ..default() }, MaterialNode(dial.clone())));
    });
    let lord_words = add(lord, &mut |e| {
        e.insert(label(&art.text_font, "", 21.0, BONE));
    });
    let marker = add(root, &mut |e| {
        let node = Node {
            width: px(42),
            height: px(42),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..absolute()
        };
        e.insert(pressable(Act::Alarm, node)).insert(Pickable::default());
        e.insert(UiTransform::from_rotation(Rot2::FRAC_PI_4));
    });
    add(marker, &mut |e| {
        e.insert(label(&art.bold_font, "!", 25.0, BAD));
        e.insert(UiTransform::from_rotation(Rot2::radians(-std::f32::consts::FRAC_PI_4)));
    });
    let mut bar = |top: bool| {
        add(root, &mut |e| {
            let mut n = Node { width: percent(100), height: px(0), ..absolute() };
            if top {
                n.top = px(0);
            } else {
                n.bottom = px(0);
            }
            e.insert((n, BackgroundColor(Color::BLACK), GlobalZIndex(6)));
        })
    };
    let bars = [bar(true), bar(false)];
    let land = reign.keep.land();
    // Where they never stop coming, it is not always the same one.
    let faces: Vec<_> = if land.endless { (0..5).collect() } else { vec![reign.keep.charter.land] };
    let faces: Vec<Handle<Image>> =
        faces.into_iter().map(|l| images.add(picture(&library.pack, &format!("lord/{l}")))).collect();
    let card = add(root, &mut |e| {
        let n = Node {
            left: px(0),
            bottom: px(120),
            align_items: AlignItems::Center,
            padding: UiRect::new(px(90), px(260), px(30), px(30)),
            display: Display::None,
            ..stack(FlexDirection::Row, 24.0)
        };
        // Something dark to be read against, whatever burns behind it.
        let shade = LinearGradient::new(
            LinearGradient::TO_RIGHT,
            vec![
                ColorStop::new(Color::srgba(0.01, 0.01, 0.01, 0.88), percent(0)),
                ColorStop::new(Color::srgba(0.01, 0.01, 0.01, 0.72), percent(60)),
                ColorStop::new(Color::srgba(0.01, 0.01, 0.01, 0.0), percent(100)),
            ],
        );
        e.insert((pinned(n), GlobalZIndex(7), BackgroundGradient::from(shade)));
    });
    let card_face = add(card, &mut |e| {
        let n = Node { width: px(210), height: px(210), border: px(2).into(), ..default() };
        e.insert((n, BorderColor::all(BRASS), ImageNode::new(faces[0].clone())));
    });
    let words = add(card, &mut |e| {
        e.insert(stack(FlexDirection::Column, 4.0));
    });
    let card_says = [
        (land.lord.name.clone(), 62.0, GOLD, &art.display_font),
        (land.lord.title.clone(), 24.0, BONE, &art.text_font),
        (format!("\"{}\"", land.lord.words[0]), 26.0, BONE, &art.text_font),
    ]
    .map(|(text, size, color, font)| {
        add(words, &mut |e| {
            e.insert(label(font, text.clone(), size, color));
        })
    });
    commands.insert_resource(Notices {
        list: Vec::new(),
        root,
        column,
        captives,
        docket: Vec::new(),
        full: false,
        marker,
        lord,
        lord_name,
        lord_words,
        dial,
        level: Vec2::ONE,
        quoted: 0.0,
        bars,
        card,
        card_face,
        card_says,
        who: (land.lord.name.clone(), land.lord.title.clone(), land.lord.words.clone()),
        faces,
        look: 0,
        scene: None,
        dying: None,
    });
}

/// What an alarm says, and how bad it is.
fn word(line: &str, gap: &str, party: &str) -> Option<(String, Color)> {
    let (text, color) = match line {
        "warning" => (format!("{party}: they will come in here"), GOLD),
        "wave" | "lord" => ("They have broken in".into(), BAD),
        "returned" => (format!("{gap} is back"), BAD),
        "thief" => (format!("{gap} is robbing the hoard"), BAD),
        "robbed" => (format!("{gap} got away with your gold"), BAD),
        "burning" => (format!("{gap} is setting fire to a room"), BAD),
        "disarmed" => (format!("{gap} took a trap apart"), BAD),
        "axe" => ("Somebody is at a door, with an axe".into(), BAD),
        "door" => ("They have broken a door down".into(), BAD),
        "named" => (format!("{gap} has earned a name"), GOOD),
        "gold_full" => ("There is nowhere left to put the gold".into(), GOLD),
        "heart" => ("They are at the heart".into(), BAD),
        "leaving" => (format!("{gap} is walking out"), BAD),
        "fallen" => (format!("{gap} is dead"), DIM),
        "unpaid" => ("There was not enough to pay everybody".into(), BAD),
        "arrived" => (format!("{gap} has come to work here"), GOOD),
        "captive" => (format!("{gap} is on the rack"), GOLD),
        "turned" => (format!("{gap} works for you now"), GOOD),
        "learned" => (format!("Learned: {gap}"), GOOD),
        "serving" => (gap.to_owned(), GOLD),
        "rout" => ("Their courage has gone, and so are they".into(), GOOD),
        _ => return None,
    };
    Some((text, color))
}

fn hear(
    mut commands: Commands,
    mut events: MessageReader<Happening>,
    reign: Res<Reign>,
    art: Res<Art>,
    mut grasp: ResMut<Grasp>,
    mut notes: ResMut<Notices>,
) {
    let k = &reign.keep;
    let notes = &mut *notes;
    for Happening(e) in events.read() {
        match e {
            Event::Say(line, gap, at) => {
                let Some((text, color)) = word(line, gap.as_deref().unwrap_or(""), &k.coming.name) else {
                    continue;
                };
                let at = at.or_else(|| (*line == "heart").then(|| k.map.heart.as_vec2() + 0.5));
                let node = Node {
                    padding: UiRect::axes(px(11), px(6)),
                    border: UiRect::left(px(3)),
                    align_self: AlignSelf::FlexStart,
                    ..default()
                };
                let act = Act::Look(at.map(|p| p.floor().as_ivec2()));
                let entity = commands
                    .spawn((ChildOf(notes.column), pressable(act, node)))
                    .insert(BorderColor::all(color))
                    .with_child(label(
                        &art.text_font,
                        text.clone(),
                        16.0,
                        if color == DIM { DIM } else { BONE },
                    ))
                    .id();
                notes.list.push(Notice { text, place: at, color, age: 0.0, entity });
                if notes.list.len() > MOST {
                    let old = notes.list.remove(0);
                    commands.entity(old.entity).despawn();
                }
            }
            Event::Spoke { act, pos, .. } => {
                notes.quoted = 6.0;
                if (*act == 0 || *act == 3) && k.time > 1.0 {
                    notes.dying = (*act == 3).then_some(*pos);
                    notes.scene = Some((0.0, grasp.focus));
                    grasp.look(*pos);
                }
            }
            _ => {}
        }
    }
}

/// Goes to see what the matter is.
fn answer(
    mut pressed: MessageReader<Pressed>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    settings: Res<Settings>,
    notes: Res<Notices>,
    mut reign: ResMut<Reign>,
    mut grasp: ResMut<Grasp>,
) {
    let k = &mut reign.keep;
    let devices = crate::input::Devices { keys: &keys, mouse: &mouse };
    let mut alarm = devices.tapped(settings.bind(Action::Alert));
    for Pressed { act, .. } in pressed.read() {
        match act {
            Act::Look(Some(t)) => grasp.look(t.as_vec2() + 0.5),
            Act::Alarm => alarm = true,
            Act::Judge(body, sentence) => k.command(Command::Judge(*body, *sentence)),
            _ => {}
        }
    }
    if alarm {
        // Whatever is going on now comes before whatever was going on.
        let bad = notes.list.iter().rev().find_map(|n| n.place.filter(|_| n.color == BAD));
        let any = notes.list.iter().rev().find_map(|n| n.place);
        let foe = k.invaders().next().map(|u| u.pos);
        if let Some(p) = bad.or(foe).or(any) {
            grasp.look(p);
        }
    }
}

fn age(
    mut commands: Commands,
    time: Res<Time<Real>>,
    reign: Res<Reign>,
    panel: Res<Panel>,
    mut notes: ResMut<Notices>,
    mut paint: Painter,
) {
    let dt = if reign.frozen() { 0.0 } else { time.delta_secs() };
    notes.list.retain_mut(|n| {
        n.age += dt;
        if n.age > STAYS {
            commands.entity(n.entity).despawn();
        }
        n.age <= STAYS
    });
    paint.show(notes.root, *panel == Panel::None && reign.keep.outcome == Outcome::Going);
    debug_assert!(notes.list.iter().all(|n| !n.text.is_empty()));
}

/// A card for everybody on the rack.
fn docket(mut commands: Commands, reign: Res<Reign>, art: Res<Art>, mut notes: ResMut<Notices>) {
    let k = &reign.keep;
    let on: Vec<_> = k.bodies.iter().filter(|b| b.racked.is_some() && b.breathing).take(3).collect();
    let now: Vec<(u32, Sentence)> = on.iter().map(|b| (b.id, b.sentence)).collect();
    let full = k.minions().count() >= k.def.max_minions;
    if now == notes.docket && full == notes.full {
        return;
    }
    notes.full = full;
    notes.docket = now;
    commands.entity(notes.captives).despawn_related::<Children>().with_children(|p| {
        for b in on {
            let node =
                Node { padding: px(12).into(), border: px(1.5).into(), ..stack(FlexDirection::Column, 6.0) };
            p.spawn((node, BackgroundColor(INK), BorderColor::all(BRASS))).with_children(|p| {
                let name = das_keep::world::title(&k.def, b.kind, &b.name);
                p.spawn(label(&art.display_font, name, 20.0, GOLD));
                p.spawn(label(
                    &art.text_font,
                    if full && b.sentence == Sentence::Turn {
                        format!(
                            "Level {}. No bed left: {} of {}. Let one go, through the portal.",
                            b.level, k.def.max_minions, k.def.max_minions
                        )
                    } else {
                        format!("On the rack, level {}. What is it to be?", b.level)
                    },
                    15.0,
                    DIM,
                ));
                p.spawn(stack(FlexDirection::Row, 5.0)).with_children(|p| {
                    for (text, s) in [
                        ("Turn".to_owned(), Sentence::Turn),
                        (format!("Sell, {} gold", ransom(b.level)), Sentence::Ransom),
                        (format!("Bleed, {:.0} mana", blood(b.level)), Sentence::Bleed),
                    ] {
                        let node = Node { padding: UiRect::axes(px(8), px(5)), ..default() };
                        let mut e = p.spawn(pressable(Act::Judge(b.id, s), node));
                        if b.sentence == s {
                            e.insert(Chosen);
                        }
                        let color = if b.sentence == s { GOLD } else { BONE };
                        e.with_child(label(&art.bold_font, text, 15.0, color));
                    }
                });
            });
        }
    });
}

/// His health, and what he has to say about it.
fn lord(
    time: Res<Time<Real>>,
    reign: Res<Reign>,
    mut notes: ResMut<Notices>,
    mut dials: ResMut<Assets<GaugeMaterial>>,
    mut paint: Painter,
) {
    let k = &reign.keep;
    let notes = &mut *notes;
    let him = k.units.iter().find(|u| u.kind == Kind::Lord && u.side == Side::Heroes);
    paint.show(notes.lord, him.is_some() && notes.scene.is_none());
    let Some(u) = him else {
        notes.level = Vec2::ONE;
        return;
    };
    let dt = time.delta_secs();
    let truth = u.health / u.max_health;
    let v = &mut notes.level;
    v.x += (truth - v.x) * (1.0 - (-12.0 * dt).exp());
    v.y = if v.y < v.x { v.x } else { v.y + (truth - v.y) * (1.0 - (-2.0 * dt).exp()) };
    if let Some(mut d) = dials.get_mut(&notes.dial) {
        d.gauge.state = v.clamp(Vec2::ZERO, Vec2::ONE).extend(0.0).extend(0.0);
    }
    let def = k.guise(u);
    paint.text(notes.lord_name, &format!("{}, {}", def.name, def.title));
    if notes.who.0 != def.name {
        notes.who = (def.name.clone(), def.title.to_owned(), def.words.clone());
        notes.look = def.look.min(notes.faces.len() - 1);
    }
    notes.quoted -= if reign.frozen() { 0.0 } else { dt };
    let words = &def.words[usize::from(u.stage).min(2)];
    paint.text(notes.lord_words, &if notes.quoted > 0.0 { format!("\"{words}\"") } else { String::new() });
}

/// Time slows, the camera goes to him, and he is told to get on with it.
fn entrance(
    time: Res<Time<Real>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut reign: ResMut<Reign>,
    mut grasp: ResMut<Grasp>,
    mut notes: ResMut<Notices>,
    mut deck: Query<&mut Visibility, With<super::panel::DeckRoot>>,
    mut paint: Painter,
) {
    let mut wide = 0.0;
    let mut said = false;
    let dying = notes.dying;
    if let Some((age, from)) = &mut notes.scene {
        *age += time.delta_secs();
        // Anybody who has met him before can skip it.
        if *age > 0.5 && (mouse.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::Escape)) {
            *age = age.max(SCENE - 0.35);
        }
        wide = (*age * 3.0).min((SCENE - *age) * 3.0).clamp(0.0, 1.0);
        let near = grasp.focus.distance(dying.unwrap_or(grasp.aim())) < 2.0;
        said = near && *age > 0.35 && *age < SCENE - 0.3;
        if let Some(at) = dying {
            grasp.star = at;
            grasp.look(at);
        } else if let Some(u) =
            reign.keep.units.iter().find(|u| u.kind == Kind::Lord && u.side == Side::Heroes)
        {
            grasp.star = u.pos;
            // He is tall, and the name wants the lower half of the picture.
            let above = u.pos - grasp.back() * 0.9;
            grasp.look(above);
        }
        grasp.scene = wide;
        if *age >= SCENE {
            // After the last of them there is nothing to go back to.
            if dying.is_none() || reign.keep.finale.is_none() {
                grasp.look(*from);
            }
            grasp.scene = 0.0;
            notes.scene = None;
        }
    }
    reign.slowed = if wide > 0.0 { 0.22 } else { 1.0 };
    let tall = 92.0 * wide * (2.0 - wide);
    for b in notes.bars {
        paint.node(b, |n| n.height = px(tall));
    }
    let part = if notes.dying.is_some() { 3 } else { 0 };
    let says = [notes.who.0.clone(), notes.who.1.clone(), format!("\"{}\"", notes.who.2[part])];
    for (e, text) in notes.card_says.into_iter().zip(says) {
        paint.text(e, &text);
    }
    let face = &notes.faces[notes.look];
    paint.image(notes.card_face, |i| {
        if i.image != *face {
            i.image = face.clone();
        }
    });
    paint.show(notes.card, said);
    // The stage is his: no gauges, no buttons, no small print.
    let bare = wide > 0.0;
    paint.show(notes.column, !bare);
    paint.show(notes.captives, !bare);
    for mut v in &mut deck {
        v.set_if_neq(if bare { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Points at the nearest trouble that is not on screen.
fn point(
    time: Res<Time<Real>>,
    reign: Res<Reign>,
    scale: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    notes: Res<Notices>,
    mut paint: Painter,
) {
    let k = &reign.keep;
    let heart = centre(k.map.heart, 0.0);
    let far = |u: &das_keep::Unit| place(u.pos, 0.0).distance_squared(heart);
    let foe = k.invaders().min_by(|a, b| far(a).total_cmp(&far(b)));
    let size = Vec2::new(window.width(), window.height()) / scale.0;
    let area = Vec2::new(size.x, size.y - BAR);
    let mut shown = None;
    if let Some(u) = foe {
        let to = camera.1.affine().inverse().transform_point3(place(u.pos, 0.5));
        let at = camera.0.world_to_viewport(camera.1, place(u.pos, 0.5)).ok().map(|p| p / scale.0);
        let inside = at.is_some_and(|p| p.cmpge(Vec2::splat(10.0)).all() && p.cmple(area - 10.0).all());
        if !inside {
            // Which way to turn, whether or not it is in front of the camera.
            let way = Vec2::new(to.x, -to.y + if to.z > 0.0 { 6.0 } else { 0.0 }).normalize_or(Vec2::Y);
            let half = area * 0.5 - 46.0;
            let reach = (half.x / way.x.abs().max(1e-3)).min(half.y / way.y.abs().max(1e-3));
            shown = Some(area * 0.5 + way * reach);
        }
    }
    let beat = 1.0 + (time.elapsed_secs() * 6.0).sin() * 0.06;
    paint.show(notes.marker, shown.is_some() && notes.scene.is_none());
    if let Some(p) = shown {
        paint.node(notes.marker, |n| {
            n.left = px((p.x - 21.0).round());
            n.top = px((p.y - 21.0).round());
            n.width = px((42.0 * beat).round());
            n.height = px((42.0 * beat).round());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_worth_an_alarm_has_words() {
        for l in [
            "axe",
            "named",
            "gold_full",
            "warning",
            "wave",
            "thief",
            "burning",
            "door",
            "heart",
            "leaving",
            "captive",
        ] {
            assert!(word(l, "Grask", "A choir").is_some_and(|(t, _)| !t.contains("{}")), "{l}");
        }
        assert!(word("slap", "", "").is_none());
    }
}
