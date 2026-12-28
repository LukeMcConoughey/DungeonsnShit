//! The in-game overlay: globes, skills, map, messages and hints.

use crate::{
    Screen,
    art::Art,
    menus::Panel,
    palette,
    session::{Content, GameEvent, Session},
    settings::{Action, Settings},
    widgets::{BAD, BONE, BRASS, DIM, GOLD, GOOD, INK, Painter, label, stack},
};
use bevy::{
    asset::RenderAssetUsages,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use das_rules::{
    content::Brain,
    effects::{AbilityDef, DamageKind, Shape, Status},
};
use das_sim::{EntityKind, Pose, SimEvent, events::Notice, motor::MotorEvent};
use das_worldgen::Tile;

const GLOBE: f32 = 132.0;
const SKILL: f32 = 58.0;
/// Texture pixels per tile on the map.
const MAP_SCALE: usize = 4;
const MAP_SPAN: f32 = 46.0;

struct SkillSlot {
    root: Entity,
    icon: Entity,
    shade: Entity,
    time: Entity,
    shown: Option<u16>,
}

#[derive(Resource)]
struct Hud {
    health: Entity,
    health_text: Entity,
    focus: Entity,
    focus_text: Entity,
    skills: Vec<SkillSlot>,
    dodge: Entity,
    flasks: Entity,
    flask_fill: Entity,
    xp: Entity,
    level: Entity,
    embers: Entity,
    statuses: Entity,
    boss: Entity,
    boss_name: Entity,
    boss_fill: Entity,
    toasts: Entity,
    prompt: Entity,
    prompt_text: Entity,
    boon: Entity,
    banner: Entity,
    banner_title: Entity,
    banner_text: Entity,
    hint: Entity,
    hint_text: Entity,
    party: Entity,
    map: Entity,
    map_image: Handle<Image>,
    depth: Entity,
    downed: Entity,
    danger: Entity,
    stats: Entity,
}

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct Toast(f32);

/// What the player has seen of this floor.
#[derive(Resource, Default)]
struct Chart {
    explored: Vec<bool>,
    timer: f32,
}

#[derive(Resource, Default)]
struct Banner {
    age: f32,
    active: bool,
}

/// First-run hints. Each waits for the player to do the thing.
#[derive(Resource, Default)]
struct Tutorial {
    step: usize,
    done: bool,
    /// A short pause between hints, with the last one ticked off.
    rest: f32,
    travelled: f32,
    last: Vec2,
}

#[derive(Resource, Default)]
struct ShowStats(bool);

pub fn plugin(app: &mut App) {
    app.add_plugins(FrameTimeDiagnosticsPlugin::default())
        .init_resource::<Chart>()
        .init_resource::<Banner>()
        .init_resource::<Tutorial>()
        .init_resource::<ShowStats>()
        .add_systems(OnEnter(Screen::Game), build)
        .add_systems(OnExit(Screen::Game), tear_down)
        .add_systems(
            Update,
            (
                vitals,
                skills,
                announce,
                fade_toasts,
                fade_banner,
                nearby,
                chart,
                party,
                teach,
                boss,
                net_stats,
            )
                .run_if(
                    in_state(Screen::Game)
                        .and_then(resource_exists::<Session>)
                        .and_then(resource_exists::<Hud>),
                ),
        );
}

fn tear_down(mut commands: Commands, roots: Query<Entity, With<HudRoot>>) {
    for e in &roots {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<Hud>();
}

/// A lit glass sphere, cropped from the top as it empties.
fn globe_image(liquid: [f32; 3]) -> Image {
    let size = 128u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / size as f32 * 2.0 - 1.0;
            let r = p.length();
            let rim = 1.0 - r.powi(4) * 0.75;
            let swirl = ((p.x * 7.0 + (p.y * 5.0).sin() * 1.5).sin() * 0.5 + 0.5) * 0.18;
            let shine = (1.0 - (p - Vec2::new(-0.34, -0.42)).length() * 2.6).max(0.0).powi(2);
            for c in liquid {
                let v = c * (rim * 0.85 + swirl) + shine * 0.55;
                data.push((v.clamp(0.0, 1.0).powf(0.45) * 255.0) as u8);
            }
            data.push((((1.0 - r) * 40.0).clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    image(size, data)
}

fn image(size: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// A small picture of what an ability does, in the colour of what it does it with.
pub fn icon_image(def: &AbilityDef) -> Image {
    const N: u32 = 64;
    let oil = def.inflicts.iter().any(|i| i.status == Status::Oiled);
    let c = if oil {
        LinearRgba::rgb(0.55, 0.38, 0.62)
    } else {
        palette::damage(def.damage.map_or(DamageKind::Physical, |d| d.kind))
    };
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    // Soft-edged coverage from a signed distance.
    let ink = |d: f32| (0.5 - d * 18.0).clamp(0.0, 1.0);
    let halo = |d: f32| (1.0 - d.max(0.0) * 3.2).clamp(0.0, 1.0).powi(2) * 0.35;
    let segment = |p: Vec2, a: Vec2, b: Vec2, w: f32| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, t)) - w * (1.0 - t * 0.75)
    };
    for y in 0..N {
        for x in 0..N {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let d = match def.shape {
                Shape::Arc { degrees, .. } if degrees > 100.0 => {
                    let q = p - Vec2::new(-0.15, 0.35);
                    let ring =
                        (q.length() - 0.78).abs() - 0.16 * (1.0 - (q.to_angle() + 0.9).abs() * 0.55).max(0.0);
                    ring.max((q.to_angle() + 0.9).abs() - 1.5)
                }
                Shape::Arc { .. } => {
                    let head = (p - Vec2::new(0.28, -0.28)).rotate(Vec2::from_angle(0.785)).abs()
                        - Vec2::new(0.36, 0.2);
                    segment(p, Vec2::new(0.2, -0.2), Vec2::new(-0.7, 0.7), 0.09).min(head.max_element())
                }
                Shape::Projectile { count, blast, .. } => {
                    if count > 1 {
                        (0..count.min(5))
                            .map(|i| {
                                let a = -1.57 + (f32::from(i) - 2.0) * 0.36;
                                let o = Vec2::new(0.0, 0.8);
                                segment(
                                    p,
                                    o + Vec2::from_angle(a) * 1.45,
                                    o + Vec2::from_angle(a) * 0.45,
                                    0.09,
                                )
                            })
                            .fold(9.0, f32::min)
                    } else {
                        let r = if blast > 0.0 { 0.36 } else { 0.22 };
                        segment(p, Vec2::new(0.34, -0.34), Vec2::new(-0.75, 0.75), r)
                    }
                }
                Shape::Nova { .. } => {
                    let a = p.to_angle();
                    let spikes = ((a * 4.0).cos() * 0.5 + 0.5).powi(2);
                    (p.length() - 0.34 - spikes * 0.42).max(0.2 - p.length())
                }
                Shape::Dash { .. } => (0..3)
                    .map(|i| {
                        let o = Vec2::new(i as f32 * 0.42 - 0.62, 0.0);
                        let q = Vec2::new(p.x - o.x, p.y.abs());
                        segment(q, Vec2::new(0.35, 0.0), Vec2::new(-0.1, 0.55), 0.12)
                    })
                    .fold(9.0, f32::min),
                Shape::Zone { delay, duration, .. } if duration == 0.0 && delay > 0.0 => {
                    let a = segment(p, Vec2::new(0.25, -0.85), Vec2::new(-0.3, 0.05), 0.12);
                    let b = segment(p, Vec2::new(0.35, -0.02), Vec2::new(-0.3, 0.05), 0.1);
                    a.min(b).min(segment(p, Vec2::new(0.35, -0.05), Vec2::new(-0.25, 0.85), 0.16))
                }
                Shape::Zone { .. } => {
                    let pool = Vec2::new(p.x, (p.y - 0.45) * 2.3).length() - 0.72;
                    let drops = [(0.0, -0.45, 0.2), (-0.42, -0.1, 0.12), (0.42, -0.18, 0.14)]
                        .iter()
                        .map(|(x, y, r)| p.distance(Vec2::new(*x, *y)) - r)
                        .fold(9.0, f32::min);
                    pool.min(drops)
                }
            };
            let v = (ink(d) + halo(d)).min(1.2);
            let back = 0.05 + 0.05 * (1.0 - p.length()).max(0.0);
            for k in [c.red, c.green, c.blue] {
                let lit = back * (0.4 + k) + v * (k * 0.85 + 0.12);
                data.push((lit.clamp(0.0, 1.0).powf(0.45) * 255.0) as u8);
            }
            data.push(255);
        }
    }
    image(N, data)
}

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn build(
    mut commands: Commands,
    art: Res<Art>,
    settings: Res<Settings>,
    mut images: ResMut<Assets<Image>>,
    mut chart: ResMut<Chart>,
    mut tutorial: ResMut<Tutorial>,
    mut banner: ResMut<Banner>,
) {
    *chart = Chart::default();
    *banner = Banner::default();
    *tutorial = Tutorial { done: settings.tutorial_done, ..default() };
    let health_color = settings.vision.health().to_linear();
    let red = images.add(globe_image([health_color.red, health_color.green, health_color.blue]));
    let blue = images.add(globe_image([0.04, 0.16, 0.62]));
    let map_image = images.add(image(4, vec![0; 64]));
    let text = |size: f32, color: Color| label(&art.text_font, "", size, color);
    let bold = |size: f32, color: Color| label(&art.bold_font, "", size, color);
    let title = |size: f32, color: Color| label(&art.display_font, "", size, color);

    let root = commands
        .spawn((
            HudRoot,
            Node { width: percent(100), height: percent(100), ..absolute() },
            Pickable::IGNORE,
            GlobalZIndex(1),
        ))
        .id();
    let mut c = |parent: Entity, bundle: Box<dyn FnOnce(&mut EntityCommands) + '_>| {
        let mut e = commands.spawn((ChildOf(parent), Pickable::IGNORE));
        bundle(&mut e);
        e.id()
    };
    macro_rules! ui {
        ($parent:expr, $($part:expr),+ $(,)?) => {
            c($parent, Box::new(|e| { $(e.insert($part);)+ }))
        };
    }

    // Red creeps in from the edges when close to death.
    let danger =
        ui!(root, Node { width: percent(100), height: percent(100), ..absolute() }, danger_gradient(0.0),);

    // Globes in the corners.
    let mut globe = |left: bool, image: Handle<Image>| {
        let mut frame = Node { width: px(GLOBE), height: px(GLOBE), bottom: px(18), ..absolute() };
        if left {
            frame.left = px(24);
        } else {
            frame.right = px(24);
        }
        frame.border = px(4).into();
        frame.border_radius = BorderRadius::MAX;
        let frame = ui!(
            root,
            frame,
            BackgroundColor(Color::srgba(0.02, 0.018, 0.025, 0.88)),
            BorderColor::all(BRASS),
            BoxShadow::new(Color::BLACK.with_alpha(0.8), px(0), px(2), px(2), px(14)),
        );
        let fill = ui!(
            frame,
            Node { left: px(0), bottom: px(0), width: percent(100), height: percent(100), ..absolute() },
            ImageNode::new(image),
        );
        let cover = ui!(
            frame,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..absolute()
            },
        );
        let value = ui!(cover, bold(21.0, BONE));
        (fill, value)
    };
    let (health, health_text) = globe(true, red);
    let (focus, focus_text) = globe(false, blue);

    // Everything in the middle at the bottom is one centred column.
    let bottom = ui!(
        root,
        Node {
            bottom: px(16),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(8),
            ..absolute()
        },
    );
    let prompt = ui!(
        bottom,
        Node {
            padding: UiRect::axes(px(18), px(8)),
            margin: UiRect::bottom(px(18)),
            border: px(1).into(),
            max_width: px(620),
            border_radius: BorderRadius::all(px(4)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(INK),
        BorderColor::all(BRASS),
    );
    let prompt_text = ui!(prompt, text(20.0, BONE), TextLayout::justify(Justify::Center));
    let boon = ui!(
        bottom,
        Node {
            padding: UiRect::axes(px(16), px(6)),
            border: px(1).into(),
            border_radius: BorderRadius::all(px(4)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.24, 0.17, 0.06, 0.95)),
        BorderColor::all(GOLD),
    );
    let key = settings.bind(Action::Boons).label();
    ui!(boon, label(&art.bold_font, format!("Level up! Press {key} to choose a boon"), 19.0, GOLD));
    let statuses = ui!(bottom, Node { height: px(22), ..default() });
    let statuses = ui!(statuses, bold(17.0, GOLD));

    let row = ui!(bottom, Node { align_items: AlignItems::End, ..stack(FlexDirection::Row, 8.0) });
    let mut slot = |key: String, wide: f32| {
        let column = ui!(row, Node { align_items: AlignItems::Center, ..stack(FlexDirection::Column, 3.0) });
        let frame = ui!(
            column,
            Node {
                width: px(wide),
                height: px(SKILL),
                border: px(2).into(),
                border_radius: BorderRadius::all(px(5)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(BRASS),
        );
        ui!(column, label(&art.bold_font, key, 15.0, DIM));
        frame
    };
    let mut frames = Vec::new();
    for action in [Action::Primary, Action::Secondary, Action::Skill1, Action::Skill2] {
        frames.push(slot(settings.bind(action).label(), SKILL));
    }
    let dodge_frame = slot(settings.bind(Action::Dodge).label(), 46.0);
    let flask_frame = slot(settings.bind(Action::Flask).label(), 46.0);
    let shade_node =
        || Node { bottom: px(0), left: px(0), width: percent(100), height: percent(0), ..absolute() };
    let centre = || Node {
        width: percent(100),
        height: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..absolute()
    };
    let skills = frames
        .into_iter()
        .map(|root| {
            let icon = ui!(
                root,
                Node { width: percent(100), height: percent(100), ..absolute() },
                ImageNode::default()
            );
            let shade = ui!(root, shade_node(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.78)));
            let middle = ui!(root, centre());
            let time = ui!(middle, bold(22.0, BONE));
            SkillSlot { root, icon, shade, time, shown: None }
        })
        .collect();
    let m = ui!(dodge_frame, centre());
    ui!(m, label(&art.bold_font, "Dodge", 13.0, BONE));
    let dodge = ui!(dodge_frame, shade_node(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)));
    let flask_fill = ui!(flask_frame, shade_node(), BackgroundColor(Color::srgba(0.55, 0.04, 0.06, 0.55)));
    let m = ui!(flask_frame, centre());
    let flasks = ui!(m, bold(24.0, BONE));

    let xp_frame = ui!(
        bottom,
        Node { width: px(430), height: px(7), border: px(1).into(), ..default() },
        BackgroundColor(INK),
        BorderColor::all(BRASS.with_alpha(0.6)),
    );
    let xp = ui!(
        xp_frame,
        Node { height: percent(100), ..default() },
        BackgroundColor(Color::srgb(0.80, 0.58, 0.22))
    );
    let line = ui!(bottom, stack(FlexDirection::Row, 26.0));
    let level = ui!(line, bold(15.0, DIM));
    let embers = ui!(line, bold(15.0, Color::srgb(1.0, 0.62, 0.26)));

    // Top: boss, banner, messages.
    let top = ui!(
        root,
        Node {
            top: px(20),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
            ..absolute()
        },
    );
    let boss = ui!(
        top,
        Node { display: Display::None, align_items: AlignItems::Center, ..stack(FlexDirection::Column, 4.0) }
    );
    let boss_name = ui!(boss, title(25.0, GOLD));
    let frame = ui!(
        boss,
        Node { width: px(560), height: px(18), border: px(2).into(), ..default() },
        BackgroundColor(INK),
        BorderColor::all(BRASS),
    );
    let boss_fill =
        ui!(frame, Node { height: percent(100), ..default() }, BackgroundColor(settings.vision.health()));
    let toasts = ui!(
        top,
        Node {
            margin: UiRect::top(px(8)),
            align_items: AlignItems::Center,
            ..stack(FlexDirection::Column, 3.0)
        }
    );

    let banner = ui!(
        root,
        Node {
            top: percent(20),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(10),
            display: Display::None,
            ..absolute()
        },
    );
    let banner_title = ui!(banner, title(50.0, GOLD));
    let banner_text = ui!(
        banner,
        text(22.0, BONE),
        Node { max_width: px(760), ..default() },
        TextLayout::justify(Justify::Center)
    );

    let downed = ui!(
        root,
        Node {
            top: percent(36),
            width: percent(100),
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..absolute()
        },
    );
    ui!(downed, label(&art.display_font, "You have fallen. An ally can still raise you.", 32.0, BAD));

    let hint = ui!(
        root,
        Node {
            left: px(24),
            bottom: px(GLOBE + 50.0),
            padding: px(16).into(),
            border: px(1.5).into(),
            max_width: px(360),
            border_radius: BorderRadius::all(px(4)),
            display: Display::None,
            ..absolute()
        },
        BackgroundColor(INK),
        BorderColor::all(GOLD),
    );
    let hint_text = ui!(hint, text(20.0, BONE));

    let party = ui!(
        root,
        Node { left: px(24), top: px(24), ..stack(FlexDirection::Column, 8.0) },
        Node {
            left: px(24),
            top: px(24),
            position_type: PositionType::Absolute,
            ..stack(FlexDirection::Column, 8.0)
        }
    );

    let corner = ui!(
        root,
        Node {
            right: px(20),
            top: px(20),
            position_type: PositionType::Absolute,
            align_items: AlignItems::End,
            ..stack(FlexDirection::Column, 6.0)
        }
    );
    let frame = ui!(
        corner,
        Node {
            width: px(210),
            height: px(210),
            border: px(2).into(),
            border_radius: BorderRadius::all(px(4)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.012, 0.018, 0.82)),
        BorderColor::all(BRASS),
    );
    let map = ui!(
        frame,
        Node { width: percent(100), height: percent(100), ..default() },
        ImageNode::new(map_image.clone())
    );
    let depth = ui!(corner, bold(16.0, DIM));
    let stats = ui!(corner, text(15.0, DIM), TextLayout::justify(Justify::Right));

    commands.insert_resource(Hud {
        health,
        health_text,
        focus,
        focus_text,
        skills,
        dodge,
        flasks,
        flask_fill,
        xp,
        level,
        embers,
        statuses,
        boss,
        boss_name,
        boss_fill,
        toasts,
        prompt,
        prompt_text,
        boon,
        banner,
        banner_title,
        banner_text,
        hint,
        hint_text,
        party,
        map,
        map_image,
        depth,
        downed,
        danger,
        stats,
    });
}

fn danger_gradient(strength: f32) -> BackgroundGradient {
    let red = |a: f32| Color::srgba(0.45, 0.0, 0.0, a * strength);
    RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![ColorStop::percent(red(0.0), 45.0), ColorStop::percent(red(1.0), 100.0)],
    )
    .into()
}

fn vitals(
    session: Res<Session>,
    content: Res<Content>,
    hud: Res<Hud>,
    time: Res<Time>,
    panel: Res<Panel>,
    mut paint: Painter,
    mut gradients: Query<&mut BackgroundGradient>,
    mut shown: Local<(f32, f32)>,
) {
    let Some(me) = session.me() else { return };
    let health = me.health as f32 / me.max_health.max(1) as f32;
    let focus = session.client.predictor.motor.focus / das_sim::motor::FOCUS_MAX;
    // Liquid levels slosh towards the truth instead of snapping.
    let k = 1.0 - (-12.0 * time.delta_secs()).exp();
    shown.0 += (health - shown.0) * k;
    shown.1 += (focus - shown.1) * k;
    for (e, level) in [(hud.health, shown.0), (hud.focus, shown.1)] {
        let level = level.clamp(0.0, 1.0);
        paint.node(e, |n| n.height = percent(level * 100.0));
        paint.image(e, |i| i.rect = Some(Rect::new(0.0, 128.0 * (1.0 - level), 128.0, 128.0)));
    }
    paint.text(hud.health_text, &format!("{}", me.health));
    paint.text(hud.focus_text, &format!("{:.0}", focus * 100.0));
    paint.text(hud.flasks, &me.flasks.to_string());
    let need = f32::from(content.tuning.kills_per_flask);
    paint.node(hud.flask_fill, |n| n.height = percent(f32::from(me.flask_progress) / need * 100.0));
    paint.node(hud.xp, |n| n.width = percent(me.xp as f32 / me.xp_next.max(1) as f32 * 100.0));
    paint.text(hud.level, &format!("Level {}", me.level));
    paint.text(hud.embers, &format!("{} embers", me.embers));
    let mut names = Vec::new();
    for s in Status::ALL {
        if me.status & s.bit() != 0 {
            names.push(format!("{s:?}"));
        }
    }
    paint.text(hud.statuses, &names.join("   "));
    let waiting = session.client.sheet.as_ref().is_some_and(|s| s.offer.is_some());
    paint.show(hud.boon, waiting && *panel == Panel::None);
    paint.show(hud.downed, me.downed.is_some() && *panel != Panel::Summary);

    let strength = ((0.42 - health) * 2.2).clamp(0.0, if *panel == Panel::Summary { 0.3 } else { 0.85 });
    let pulse = 0.8 + 0.2 * (time.elapsed_secs() * 5.0).sin();
    if let Ok(mut g) = gradients.get_mut(hud.danger) {
        let next = danger_gradient(if strength > 0.0 { strength * pulse } else { 0.0 });
        g.set_if_neq(next);
    }
}

fn skills(
    session: Res<Session>,
    content: Res<Content>,
    mut hud: ResMut<Hud>,
    mut images: ResMut<Assets<Image>>,
    mut paint: Painter,
    mut borders: Query<&mut BorderColor>,
) {
    let p = &session.client.predictor;
    if !p.ready() {
        return;
    }
    let dodge = p.motor.dodge_cooldown / das_sim::motor::DODGE_COOLDOWN;
    paint.node(hud.dodge, |n| n.height = percent(dodge.clamp(0.0, 1.0) * 100.0));
    for (i, slot) in hud.skills.iter_mut().enumerate() {
        let id = p.params.abilities[i];
        let def = content.ability(id);
        if slot.shown != Some(id) {
            slot.shown = Some(id);
            let icon = images.add(icon_image(def));
            paint.image(slot.icon, |n| *n = ImageNode::new(icon));
        }
        let left = p.motor.cooldowns[i];
        let poor = p.motor.focus < def.cost as f32;
        paint.node(slot.shade, |n| {
            n.height = percent((left / def.cooldown.max(0.01)).clamp(0.0, 1.0) * 100.0)
        });
        paint.text(
            slot.time,
            &if left > 0.05 { format!("{:.1}", left / p.params.recovery.max(0.1)) } else { String::new() },
        );
        paint.image(slot.icon, |n| {
            let c = if poor { Color::srgb(0.32, 0.32, 0.45) } else { Color::WHITE };
            if n.color != c {
                n.color = c;
            }
        });
        if let Ok(mut b) = borders.get_mut(slot.root) {
            let ready = left <= 0.0 && !poor;
            b.set_if_neq(BorderColor::all(if ready { GOLD } else { BRASS.with_alpha(0.5) }));
        }
    }
}

/// Turns events into words.
fn announce(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    session: Res<Session>,
    content: Res<Content>,
    art: Res<Art>,
    hud: Res<Hud>,
    mut banner: ResMut<Banner>,
    mut chart: ResMut<Chart>,
    mut paint: Painter,
) {
    let me = session.client.player;
    let mut say = |text: String, color: Color| {
        commands.spawn((label(&art.bold_font, text, 21.0, color), Toast(0.0), ChildOf(hud.toasts)));
    };
    for e in events.read() {
        match e {
            GameEvent::FloorReady => {
                let depth = session.floor().map_or(1, |f| f.depth);
                let biome = &content.biomes[0];
                paint.text(hud.banner_title, &biome.name);
                let intro = biome.intro.get(depth.saturating_sub(1) as usize).or(biome.intro.last());
                paint.text(hud.banner_text, intro.map_or("", String::as_str));
                paint.text(hud.depth, &format!("Floor {depth} of {}", biome.floors));
                *banner = Banner { age: 0.0, active: true };
                *chart = Chart::default();
            }
            GameEvent::Resumed => say("Reconnected. Everything is as you left it.".into(), GOOD),
            GameEvent::Sim(e) => match e {
                SimEvent::Notice { notice, .. } => say(
                    match notice {
                        Notice::GatherParty => "You must gather your party before venturing forth.",
                        Notice::BagFull => "Your bag is full. Salvage something.",
                        Notice::NotEnoughEmbers => "Not enough embers.",
                        Notice::TooWeakForAltar => "The altar wants more blood than you can spare.",
                        Notice::NoFlasks => "Your flasks are empty. Kills refill them.",
                    }
                    .into(),
                    BAD,
                ),
                SimEvent::DeathSave { player, roll, needed, saved } if Some(*player) == me => {
                    let (verdict, color) =
                        if *saved { ("You refuse to die.", GOLD) } else { ("Not today.", BAD) };
                    say(format!("Death save: rolled {roll}, needed {needed}. {verdict}"), color);
                }
                SimEvent::DeathSave { roll, needed, saved, .. } => {
                    let verdict = if *saved { "An ally cheats death" } else { "An ally falls" };
                    say(format!("{verdict}: rolled {roll}, needed {needed}."), DIM);
                }
                SimEvent::Downed { player, by } if Some(*player) != me => {
                    say(format!("An ally was felled by {by}. Stand beside them to help."), BAD);
                }
                SimEvent::Rescued { .. } => say("Back on your feet.".into(), GOOD),
                SimEvent::LevelUp { player, level } if Some(*player) == me => {
                    say(format!("You reached level {level}"), GOLD)
                }
                SimEvent::Looted { item, rarity, .. } => {
                    let name =
                        session.client.sheet.as_ref().and_then(|s| s.bag.iter().find(|i| i.uid == *item));
                    let name = name.map_or_else(
                        || format!("{} item", palette::rarity_name(*rarity)),
                        |i| i.name(&content),
                    );
                    say(name, palette::rarity(*rarity));
                }
                SimEvent::BossStage { stage } => {
                    let text = match stage {
                        2 => "\"MY ARMY. ON YOUR FEET.\"",
                        _ => "\"I WAS KING WHEN THE SEA WAS A PUDDLE.\"",
                    };
                    say(text.into(), Color::srgb(0.55, 0.85, 1.0));
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn fade_toasts(
    mut commands: Commands,
    time: Res<Time>,
    mut toasts: Query<(Entity, &mut Toast, &mut TextColor)>,
) {
    let crowd = toasts.iter().count();
    for (e, mut t, mut color) in &mut toasts {
        // Old messages hurry along when new ones are waiting.
        t.0 += time.delta_secs() * if crowd > 5 { 3.0 } else { 1.0 };
        if t.0 > 4.0 {
            commands.entity(e).despawn();
        } else {
            color.0.set_alpha((4.0 - t.0).min(1.0));
        }
    }
}

fn fade_banner(
    time: Res<Time>,
    hud: Res<Hud>,
    panel: Res<Panel>,
    mut banner: ResMut<Banner>,
    mut paint: Painter,
) {
    if !banner.active {
        return;
    }
    banner.age += time.delta_secs();
    if *panel != Panel::None {
        // A panel has the player's attention now.
        banner.age = banner.age.max(5.6);
    }
    let a = (banner.age * 1.4).min(1.0) * (5.5 - banner.age).clamp(0.0, 1.0);
    paint.show(hud.banner, a > 0.0);
    paint.color(hud.banner_title, GOLD.with_alpha(a));
    paint.color(hud.banner_text, BONE.with_alpha(a));
    banner.active = banner.age < 5.6;
}

/// Prompts for whatever the hero is standing next to.
fn nearby(
    session: Res<Session>,
    content: Res<Content>,
    settings: Res<Settings>,
    hud: Res<Hud>,
    mut paint: Painter,
) {
    let pos = session.hero_pos();
    let key = settings.bind(Action::Interact).label();
    let nearest = session.client.latest().and_then(|s| {
        s.entities
            .iter()
            .filter(|e| {
                let d = e.pos().distance(pos);
                match e.kind {
                    EntityKind::Chest | EntityKind::Altar | EntityKind::Stairs => d < das_sim::heroes::REACH,
                    EntityKind::Inscription(_) => d < 2.4,
                    EntityKind::Hero { .. } => {
                        e.pose == Pose::Downed && d < 2.2 && Some(e.id) != s.me.as_ref().map(|m| m.id)
                    }
                    _ => false,
                }
            })
            .min_by(|a, b| a.pos().distance(pos).total_cmp(&b.pos().distance(pos)))
    });
    let text = nearest.map(|e| match e.kind {
        EntityKind::Chest => format!("[{key}]  Open the chest"),
        EntityKind::Altar => {
            let cost =
                session.me().map_or(0, |m| (m.max_health as f32 * content.tuning.altar_blood_price) as i32);
            format!("[{key}]  Bleed on the altar. It takes {cost} health and gives fine loot.")
        }
        EntityKind::Stairs => format!("[{key}]  Descend"),
        EntityKind::Inscription(i) => {
            content.biomes[0].inscriptions.get(i as usize).cloned().unwrap_or_default()
        }
        _ => "Hold your ground here to raise your ally".into(),
    });
    paint.show(hud.prompt, text.is_some());
    if let Some(t) = text {
        paint.text(hud.prompt_text, &t);
    }
}

fn boss(session: Res<Session>, content: Res<Content>, hud: Res<Hud>, mut paint: Painter) {
    let boss = session.client.latest().and_then(|s| {
        s.entities.iter().find_map(|e| match e.kind {
            EntityKind::Monster(k) if e.pose != Pose::Asleep => {
                let m = &content.monsters[k as usize];
                (m.brain == Brain::Boss).then_some((m, e.health))
            }
            _ => None,
        })
    });
    paint.show(hud.boss, boss.is_some());
    if let Some((m, health)) = boss {
        paint.text(hud.boss_name, &m.name);
        paint.node(hud.boss_fill, |n| n.width = percent(f32::from(health) / 2.55));
    }
}

/// Reveals and redraws the map a few times a second.
fn chart(
    session: Res<Session>,
    settings: Res<Settings>,
    hud: Res<Hud>,
    time: Res<Time>,
    mut chart: ResMut<Chart>,
    mut images: ResMut<Assets<Image>>,
    mut paint: Painter,
) {
    chart.timer -= time.delta_secs();
    let (Some(floor), Some(snap)) = (session.floor(), session.client.latest()) else { return };
    let map = &floor.map;
    let (w, h) = (map.width as usize, map.height as usize);
    let pos = session.hero_pos();
    let scale = MAP_SCALE as f32;
    paint.image(hud.map, |n| {
        let half = Vec2::splat(MAP_SPAN * 0.5);
        let size = Vec2::new(w as f32, h as f32);
        let centre = pos.clamp(half.min(size * 0.5), (size - half).max(size * 0.5));
        n.rect = Some(Rect::from_center_half_size(centre * scale, half * scale));
    });
    if chart.timer > 0.0 {
        return;
    }
    chart.timer = 0.15;
    if chart.explored.len() != w * h {
        chart.explored = vec![false; w * h];
    }
    let here = pos.floor().as_ivec2();
    for dy in -10i32..=10 {
        for dx in -13i32..=13 {
            let t = here + IVec2::new(dx, dy);
            if t.x < 0 || t.y < 0 || t.x >= w as i32 || t.y >= h as i32 {
                continue;
            }
            let i = t.y as usize * w + t.x as usize;
            if !chart.explored[i] && map.walkable(t) && map.sees(pos, t.as_vec2() + 0.5) {
                chart.explored[i] = true;
            }
        }
    }
    let known = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && chart.explored[y as usize * w + x as usize]
    };
    let mut data = vec![0u8; w * h * MAP_SCALE * MAP_SCALE * 4];
    let mut dot = |x: usize, y: usize, c: [u8; 4]| {
        if x < w * MAP_SCALE && y < h * MAP_SCALE {
            let i = (y * w * MAP_SCALE + x) * 4;
            data[i..i + 4].copy_from_slice(&c);
        }
    };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let color = if known(x, y) {
                match map.get(IVec2::new(x, y)) {
                    Tile::Water => [34, 62, 92, 230],
                    _ => [74, 70, 78, 230],
                }
            } else if !map.walkable(IVec2::new(x, y))
                && (-1..=1).any(|a| (-1..=1).any(|b| known(x + a, y + b)))
            {
                [172, 146, 98, 255]
            } else {
                continue;
            };
            for sy in 0..MAP_SCALE {
                for sx in 0..MAP_SCALE {
                    dot(x as usize * MAP_SCALE + sx, y as usize * MAP_SCALE + sy, color);
                }
            }
        }
    }
    let mut blot = |p: Vec2, r: i32, c: [u8; 4]| {
        let q = (p * scale).as_ivec2();
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r + 1 && q.x + dx >= 0 && q.y + dy >= 0 {
                    dot((q.x + dx) as usize, (q.y + dy) as usize, c);
                }
            }
        }
    };
    let bytes = |c: LinearRgba| {
        let s = Srgba::from(c);
        [s.red, s.green, s.blue, 1.0].map(|v| (v * 255.0) as u8)
    };
    let hostile = bytes(settings.vision.hostile());
    let friendly = bytes(settings.vision.friendly());
    for e in &snap.entities {
        let p = e.pos();
        let t = p.floor().as_ivec2();
        if !matches!(e.kind, EntityKind::Hero { .. }) && !known(t.x, t.y) {
            continue;
        }
        match e.kind {
            // The player is drawn last, from prediction.
            EntityKind::Hero { .. } if snap.me.as_ref().is_some_and(|m| m.id == e.id) => {}
            EntityKind::Hero { .. } => blot(p, 4, friendly),
            EntityKind::Monster(_) if map.sees(pos, p) => blot(p, if e.elite { 4 } else { 2 }, hostile),
            EntityKind::Chest => blot(p, 4, [255, 200, 80, 255]),
            EntityKind::Altar => blot(p, 4, [220, 60, 200, 255]),
            EntityKind::Stairs => blot(p, 5, [120, 230, 255, 255]),
            EntityKind::Item(_) => blot(p, 2, [255, 240, 190, 255]),
            _ => {}
        }
    }
    blot(pos, 3, [255, 255, 255, 255]);
    blot(pos + session.client.predictor.motor.facing * 1.2, 1, [255, 255, 255, 255]);
    let next = Image::new(
        Extent3d { width: (w * MAP_SCALE) as u32, height: (h * MAP_SCALE) as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    if let Err(e) = images.insert(&hud.map_image, next) {
        warn!("map image: {e}");
    }
}

fn party(
    mut commands: Commands,
    session: Res<Session>,
    content: Res<Content>,
    settings: Res<Settings>,
    art: Res<Art>,
    hud: Res<Hud>,
    mut shown: Local<Vec<(u32, u8, bool)>>,
) {
    let Some(s) = session.client.latest() else { return };
    let me = s.me.as_ref().map_or(0, |m| m.id);
    let allies: Vec<_> =
        s.entities.iter().filter(|e| matches!(e.kind, EntityKind::Hero { .. }) && e.id != me).collect();
    let state: Vec<_> = allies.iter().map(|e| (e.id, e.health, e.pose == Pose::Downed)).collect();
    if *shown == state {
        return;
    }
    *shown = state;
    commands.entity(hud.party).despawn_children();
    for e in allies {
        let EntityKind::Hero { archetype, .. } = e.kind else { continue };
        let a = &content.archetypes[archetype as usize];
        let down = e.pose == Pose::Downed;
        commands.entity(hud.party).with_children(|p| {
            p.spawn(stack(FlexDirection::Column, 3.0)).with_children(|p| {
                let text = if down { format!("{} (down)", a.name) } else { a.name.clone() };
                p.spawn(label(&art.bold_font, text, 17.0, if down { BAD } else { BONE }));
                p.spawn((
                    Node { width: px(170), height: px(10), border: px(1).into(), ..default() },
                    BackgroundColor(INK),
                    BorderColor::all(BRASS),
                ))
                .with_child((
                    Node { height: percent(100), width: percent(f32::from(e.health) / 2.55), ..default() },
                    BackgroundColor(settings.vision.health()),
                ));
            });
        });
    }
}

fn teach(
    session: Res<Session>,
    content: Res<Content>,
    time: Res<Time>,
    panel: Res<Panel>,
    hud: Res<Hud>,
    mut settings: ResMut<Settings>,
    mut tutorial: ResMut<Tutorial>,
    mut events: MessageReader<GameEvent>,
    mut paint: Painter,
) {
    if tutorial.done {
        events.clear();
        paint.show(hud.hint, false);
        return;
    }
    let pos = session.hero_pos();
    let stride = pos.distance(tutorial.last);
    if stride < 2.0 {
        tutorial.travelled += stride;
    }
    tutorial.last = pos;
    let key = |a: Action| settings.bind(a).label();
    let class = session.client.sheet.as_ref().map_or(0, |s| s.archetype as usize);
    let combo = match content.archetypes[class].id.as_str() {
        "warden" => "The ring of frost chills. Chill twice to freeze, then shatter them with a heavy blow.",
        "ashcaller" => "Throw oil first, then set it alight. Fire on oil hits everything standing in it.",
        _ => "Poisoned enemies burn well and hit poorly. Step through a crowd to make it bleed.",
    };
    let steps = [
        if settings.click_to_move {
            "Click the ground to walk.".to_owned()
        } else {
            format!(
                "Walk with {} {} {} {}. The mouse aims.",
                key(Action::Up),
                key(Action::Left),
                key(Action::Down),
                key(Action::Right)
            )
        },
        format!("{} attacks and builds focus, the blue globe.", key(Action::Primary)),
        format!("{} is a heavy attack. It spends focus.", key(Action::Secondary)),
        format!("Red ground means a blow is coming. {} dodges through it, untouched.", key(Action::Dodge)),
        format!("{} and {} are your skills. {combo}", key(Action::Skill1), key(Action::Skill2)),
        format!("Find something to wear, then press {} to look at it.", key(Action::Inventory)),
        "Take the glowing stairs when you are ready. The King is on floor three.".to_owned(),
    ];
    let mut did = [false; 7];
    did[0] = tutorial.travelled > 5.0;
    did[5] = *panel == Panel::Inventory;
    for e in events.read() {
        match e {
            GameEvent::Predicted(MotorEvent::Fired { slot, .. }) => match slot {
                0 => did[1] = true,
                1 => did[2] = true,
                _ => did[4] = true,
            },
            GameEvent::Predicted(MotorEvent::Dodged) => did[3] = true,
            GameEvent::FloorReady => did[6] = session.floor().is_some_and(|f| f.depth > 1),
            _ => {}
        }
    }
    if tutorial.rest > 0.0 {
        tutorial.rest -= time.delta_secs();
        if tutorial.rest <= 0.0 {
            tutorial.step += 1;
            if tutorial.step >= steps.len() {
                tutorial.done = true;
                settings.tutorial_done = true;
                return;
            }
        }
    } else if did[tutorial.step] {
        tutorial.rest = 0.7;
    }
    paint.show(hud.hint, *panel == Panel::None);
    paint.text(hud.hint_text, &steps[tutorial.step]);
    paint.color(hud.hint_text, if tutorial.rest > 0.0 { GOOD } else { BONE });
}

fn net_stats(
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<Session>,
    diagnostics: Res<DiagnosticsStore>,
    hud: Res<Hud>,
    mut show: ResMut<ShowStats>,
    mut paint: Painter,
) {
    if keys.just_pressed(KeyCode::F3) {
        show.0 = !show.0;
    }
    if !show.0 {
        paint.text(hud.stats, "");
        return;
    }
    let fps = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0);
    let c = &session.client;
    let text = format!(
        "{fps:.0} fps\n{:.0} ms ping\n{:.1}% loss\n{:.1} kB/s",
        c.ping(),
        c.packet_loss() * 100.0,
        c.bytes_per_second() / 1000.0
    );
    paint.text(hud.stats, &text);
}
