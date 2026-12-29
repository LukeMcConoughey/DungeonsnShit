//! The hand: what it points at, what it holds, and how long it has been held.
//! The camera is here too, since the same hand moves it.

use super::{Reign, TALL, TILE, place, reigning, spectacle};
use crate::{
    Screen,
    camera::{MainCamera, Shake},
    fx::{Fx, Particle, Style},
    library::Library,
    menus::Panel,
    options::Options,
    settings::{Action, Quality, Settings},
    widgets::Press,
};
use bevy::{
    input::mouse::MouseWheel,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshTag,
    picking::hover::Hovered,
    prelude::*,
    window::PrimaryWindow,
};
use das_keep::{
    Command, Ground, Keep, Room, Side, Spell, Trap,
    map::{SIZE, tile},
    world::HAND,
};
use std::f32::consts::TAU;

/// What the hand is for at the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// Marks earth, picks up, drops and slaps.
    #[default]
    Bare,
    Build(Room),
    Lay(Trap),
    Cast(Spell),
    Sell,
}

#[derive(Resource)]
pub struct Grasp {
    pub tool: Tool,
    /// In tiles, on the floor or on top of whatever is there.
    pub cursor: Vec2,
    /// The same on the ground, in tiles, whatever stands on it.
    pub tile: IVec2,
    pub unit: Option<u32>,
    from: Option<IVec2>,
    /// Whether the drag marks or unmarks.
    marking: bool,
    /// How long a spell has been held.
    pub charge: Option<f32>,
    /// The cursor is on the panel, not on the dungeon.
    pub away: bool,
    /// What the camera looks at, in tiles.
    pub focus: Vec2,
    aim: Vec2,
    yaw: f32,
    yaw_aim: f32,
    zoom: f32,
    zoom_aim: f32,
    settled: bool,
    /// How far the light has gone out of the room, for something larger.
    pub gloom: f32,
    /// No rings, no bars and no marks: a film is being made.
    pub bare: bool,
    /// How close the camera has gone to somebody making an entrance.
    pub scene: f32,
    /// Where that somebody stands, or lies.
    pub star: Vec2,
    /// How much of the view belongs to whoever is possessed.
    low: f32,
    /// Counts down after a slap or a cast, while the hand shows it.
    gesture: f32,
}

impl Default for Grasp {
    fn default() -> Self {
        Self {
            tool: Tool::Bare,
            cursor: Vec2::ZERO,
            tile: IVec2::ZERO,
            unit: None,
            from: None,
            marking: true,
            charge: None,
            away: false,
            focus: Vec2::ZERO,
            aim: Vec2::ZERO,
            yaw: 0.0,
            yaw_aim: 0.0,
            zoom: 1.35,
            zoom_aim: 1.0,
            settled: false,
            low: 0.0,
            bare: false,
            scene: 0.0,
            star: Vec2::ZERO,
            gloom: 0.0,
            gesture: 0.0,
        }
    }
}

impl Grasp {
    /// Looks at another part of the dungeon.
    pub fn aim(&self) -> Vec2 {
        self.aim
    }

    pub fn look(&mut self, at: Vec2) {
        self.aim = at;
    }

    /// Puts the camera exactly somewhere, for a film.
    pub fn film(&mut self, at: Vec2, yaw: f32, zoom: f32, low: f32) {
        (self.aim, self.focus) = (at, at);
        (self.yaw, self.yaw_aim) = (yaw, yaw);
        (self.zoom, self.zoom_aim, self.settled) = (zoom, zoom, true);
        self.low = low;
    }

    /// The four corners of what the camera sees of the floor, in tiles.
    pub fn view(&self, aspect: f32) -> [Vec2; 4] {
        let eye = eye(self);
        let tall = (FOV.to_radians() * 0.5).tan();
        [(-1.0, 1.0), (1.0, 1.0), (1.0, -0.62), (-1.0, -0.62)].map(|(x, y): (f32, f32)| {
            let dir = eye.rotation * Vec3::new(x * tall * aspect, y * tall, -1.0);
            // The far corners stop where the fog does.
            let far = if dir.y < -0.02 { (-eye.translation.y / dir.y).min(60.0) } else { 60.0 };
            (eye.translation + dir * far).xz() / TILE
        })
    }

    /// From the ground towards the camera, in tiles.
    pub fn back(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    /// The tiles that letting go now would change.
    pub fn stretch(&self) -> Option<(IVec2, IVec2)> {
        if self.away || self.bare || self.scene > 0.0 {
            return None;
        }
        match self.tool {
            Tool::Cast(_) => None,
            Tool::Lay(_) => Some((self.tile, self.tile)),
            Tool::Bare if self.unit.is_some() && self.from.is_none() => None,
            _ => Some((self.from.unwrap_or(self.tile), self.tile)),
        }
    }

    /// Whether the tool in hand does anything to a tile.
    pub fn suits(&self, k: &Keep, t: IVec2) -> bool {
        let c = k.map.get(t);
        match self.tool {
            Tool::Bare => c.ground.diggable() && (self.from.is_none() || c.marked != self.marking),
            Tool::Build(_) => c.ground == Ground::Floor && c.trap.is_none(),
            Tool::Lay(trap) => {
                c.ground == Ground::Floor && c.trap.is_none() && (trap != Trap::Door || k.map.doorway(t))
            }
            Tool::Sell => matches!(c.ground, Ground::Room(_)) || c.trap.is_some(),
            Tool::Cast(_) => false,
        }
    }

    pub fn ink(&self) -> LinearRgba {
        match self.tool {
            Tool::Bare if self.from.is_some() && !self.marking => LinearRgba::rgb(1.4, 0.35, 0.10),
            Tool::Bare => LinearRgba::rgb(0.45, 0.85, 1.7),
            Tool::Build(_) => LinearRgba::rgb(0.45, 1.5, 0.50),
            Tool::Lay(_) => LinearRgba::rgb(1.6, 0.75, 0.15),
            Tool::Sell => LinearRgba::rgb(1.7, 0.30, 0.15),
            Tool::Cast(s) => spectacle::hue(s),
        }
    }

    /// How far a spell held this long has got, 1 to 3, and how near the next
    /// step is. It never goes past what can be paid for.
    pub fn strength(&self, k: &Keep, s: Spell) -> (u8, f32) {
        let held = self.charge.unwrap_or(0.0);
        let times = k.def.charge_time;
        let mut level = 1u8;
        for n in 2..=3u8 {
            let at = times[usize::from(n) - 1];
            if k.mana < k.price(s, n) {
                return (level, 0.0);
            }
            if held < at {
                let since = times[usize::from(n) - 2];
                return (level, ((held - since) / (at - since)).clamp(0.0, 1.0));
            }
            level = n;
        }
        (level, 1.0)
    }
}

/// One of the ways of holding the hand.
#[derive(Component)]
struct Pose(usize);

const POSES: [&str; 4] = ["hand_open", "hand_point", "hand_grip", "hand_cast"];

/// The light it carries.
#[derive(Component)]
struct Lamp;

/// Whatever moves the camera.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Steering;

pub fn plugin(app: &mut App) {
    app.init_resource::<Grasp>()
        .add_systems(OnEnter(Screen::Keep), appear)
        .add_systems(OnExit(Screen::Keep), vanish)
        .add_systems(Update, (steer.in_set(Steering), feel, act, circle).chain().run_if(reigning))
        .add_systems(PostUpdate, (watch, show).chain().before(TransformSystems::Propagate).run_if(reigning));
}

fn appear(
    mut commands: Commands,
    settings: Res<Settings>,
    reign: Res<Reign>,
    mut grasp: ResMut<Grasp>,
    mut library: ResMut<Library>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    *grasp = Grasp::default();
    // The heart, with a little more of the side the portal is on.
    let heart = reign.keep.map.heart.as_vec2() + 0.5;
    let portal = reign.keep.map.portal.as_vec2() + 0.5;
    grasp.focus = heart.lerp(portal, 0.12);
    grasp.aim = grasp.focus;
    for (i, name) in POSES.into_iter().enumerate() {
        let mesh = library.prop(&mut meshes, name);
        commands.spawn((
            Pose(i),
            Mesh3d(mesh),
            MeshMaterial3d(library.thing.clone()),
            MeshTag::default(),
            NotShadowCaster,
            NotShadowReceiver,
            Visibility::Hidden,
            Transform::default(),
        ));
    }
    commands.spawn((
        Lamp,
        PointLight {
            color: Color::srgb(1.0, 0.80, 0.56),
            intensity: 900_000.0,
            range: 19.0,
            radius: 0.2,
            shadow_maps_enabled: settings.shadows && settings.quality != Quality::Low,
            shadow_depth_bias: 0.06,
            shadow_normal_bias: 1.4,
            ..default()
        },
        Transform::default(),
    ));
}

fn vanish(
    mut commands: Commands,
    all: Query<Entity, Or<(With<Pose>, With<Lamp>)>>,
    mut window: Single<&mut bevy::window::CursorOptions, With<PrimaryWindow>>,
) {
    for e in &all {
        commands.entity(e).despawn();
    }
    window.visible = true;
}

/// Metres from the focus to the camera at a zoom of one.
const BACK: f32 = 18.5;
const FOV: f32 = 40.0;

fn eye(g: &Grasp) -> Transform {
    let low = g.low * g.low * (3.0 - 2.0 * g.low);
    // Closer in, it also comes down to look along the corridors.
    let pitch = (1.02 + 0.22 * (g.zoom - 1.0).min(0.4)).lerp(0.58, low);
    let far = (BACK * g.zoom).lerp(8.6, low);
    let flat = Vec3::new(g.yaw.sin(), 0.0, g.yaw.cos());
    let back = flat * pitch.cos() + Vec3::Y * pitch.sin();
    // The panel hides the bottom of the view, so the middle is a little higher.
    let focus = place(g.focus, 0.6 + low * 0.5) + flat * (1.9 * g.zoom).lerp(0.6, low);
    Transform::from_translation(focus + back * far).looking_at(focus, Vec3::Y)
}

/// Moves the camera.
fn steer(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    settings: Res<Settings>,
    options: Res<Options>,
    panel: Res<Panel>,
    reign: Res<Reign>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut grasp: ResMut<Grasp>,
) {
    let g = &mut *grasp;
    let dt = time.delta_secs().min(0.1);
    let turned: f32 = wheel.read().map(|w| if w.y.abs() > 8.0 { w.y / 40.0 } else { w.y }).sum();
    if *panel == Panel::None {
        let devices = crate::input::Devices { keys: &keys, mouse: &mouse };
        let down = |a: Action, k: KeyCode| devices.held(settings.bind(a)) || keys.pressed(k);
        let mut go = Vec2::ZERO;
        go.y -= f32::from(u8::from(down(Action::Up, KeyCode::ArrowUp)));
        go.y += f32::from(u8::from(down(Action::Down, KeyCode::ArrowDown)));
        go.x -= f32::from(u8::from(down(Action::Left, KeyCode::ArrowLeft)));
        go.x += f32::from(u8::from(down(Action::Right, KeyCode::ArrowRight)));
        if options.shots.is_none()
            && settings.edge_scroll
            && window.focused
            && let Some(c) = window.cursor_position()
        {
            const EDGE: f32 = 3.0;
            go.x += f32::from(u8::from(c.x > window.width() - EDGE)) - f32::from(u8::from(c.x < EDGE));
            go.y += f32::from(u8::from(c.y > window.height() - EDGE)) - f32::from(u8::from(c.y < EDGE));
        }
        if reign.keep.ridden.is_some() {
            // The feet are somebody else's now.
            go = Vec2::ZERO;
        }
        let fast = if keys.pressed(KeyCode::ShiftLeft) { 2.0 } else { 1.0 };
        let go = Vec2::from_angle(-g.yaw).rotate(go.clamp_length_max(1.0));
        g.aim += go * dt * 13.0 * g.zoom * fast * settings.scroll_speed;
        if mouse.pressed(MouseButton::Middle) && reign.keep.ridden.is_none() {
            // The ground stays under the cursor.
            let across =
                2.0 * (FOV.to_radians() * 0.5).tan() * BACK * g.zoom / window.height().max(1.0) / TILE;
            let by = Vec2::new(motion.delta.x, motion.delta.y * 1.18) * across;
            g.aim -= Vec2::from_angle(-g.yaw).rotate(by);
            g.focus -= Vec2::from_angle(-g.yaw).rotate(by);
        }
        let held = |a: Action| f32::from(u8::from(devices.held(settings.bind(a))));
        let spin = held(Action::TurnRight) - held(Action::TurnLeft);
        g.yaw_aim += spin * dt * 2.0;
        let zoom = g.zoom_aim;
        g.zoom_aim = (g.zoom_aim * (1.0 - turned * 0.10)).clamp(0.42, 1.75);
        if g.zoom_aim < zoom && !g.away && reign.keep.ridden.is_none() {
            // In towards whatever is being pointed at.
            let to = (g.cursor - g.aim).clamp_length_max(9.0);
            g.aim += to * (1.0 - g.zoom_aim / zoom);
        }
        if devices.tapped(settings.bind(Action::Heart)) {
            g.aim = reign.keep.map.heart.as_vec2() + 0.5;
        }
    }
    if reign.auto.is_some()
        && g.scene <= 0.0
        && let Some(u) = reign.keep.invaders().min_by(|a, b| {
            let far = |u: &das_keep::Unit| u.pos.distance_squared(reign.keep.map.heart.as_vec2());
            far(a).total_cmp(&far(b))
        })
    {
        // Nobody is steering, so it goes where the trouble is.
        g.aim = u.pos;
        g.zoom_aim = 0.85;
    }
    let skin = reign.keep.ridden.and_then(|r| reign.keep.unit(r));
    if let Some(u) = skin {
        g.aim = reign.at(u.id, u.pos);
        g.focus = g.focus.lerp(g.aim, 1.0 - (-14.0 * dt).exp());
    }
    let low = if skin.is_some() { 1.0 } else { g.scene * 0.85 };
    g.low += (low - g.low) * (1.0 - (-4.0 * dt).exp());
    // The way in is right at the edge, and so is whoever comes through it.
    let edge = if g.scene > 0.0 { 0.5 } else { 3.0 };
    g.aim = g.aim.clamp(Vec2::splat(edge), Vec2::splat(SIZE as f32 - edge));
    let k = 1.0 - (-11.0 * dt).exp();
    g.focus = g.focus.lerp(g.aim, k);
    g.yaw += (g.yaw_aim - g.yaw) * k;
    // Comes down out of the dark at the start.
    let ease = if g.settled { k } else { 1.0 - (-2.2 * dt).exp() };
    g.zoom += (g.zoom_aim - g.zoom) * ease;
    g.settled |= (g.zoom - g.zoom_aim).abs() < 0.03;
}

/// Finds out what is under the cursor.
fn feel(
    reign: Res<Reign>,
    scale: Res<UiScale>,
    panel: Res<Panel>,
    options: Res<Options>,
    sunk: Res<super::ground::Sunk>,
    buttons: Query<&Hovered, With<Press>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut grasp: ResMut<Grasp>,
) {
    let k = &reign.keep;
    let size = Vec2::new(window.width(), window.height());
    // Nobody is there while pictures are taken, so it hovers over the middle.
    let pointer =
        window.cursor_position().or(options.shots.is_some().then_some(size * Vec2::new(0.62, 0.42)));
    let Some(at) = pointer else {
        grasp.away = true;
        return;
    };
    grasp.away = *panel != Panel::None
        || super::panel::covers(at / scale.0, size / scale.0)
        || buttons.iter().any(Hovered::get);
    let Ok(ray) = camera.0.viewport_to_world(camera.1, at) else { return };
    let (from, dir) = (ray.origin, *ray.direction);
    if dir.y > -0.05 {
        return;
    }
    let level = |y: f32| from + dir * ((y - from.y) / dir.y);
    let flat = |p: Vec3| p.xz() / TILE;
    // Down through whatever stands there, until it meets something.
    let (top, floor) = (level(TALL), level(0.0));
    let mut hit = floor;
    for i in 0..=32 {
        let p = top.lerp(floor, i as f32 / 32.0);
        if k.map.ground(tile(flat(p))).solid() && k.map.ground(tile(flat(p))) != Ground::Heart {
            hit = p;
            break;
        }
    }
    grasp.cursor = flat(hit);
    grasp.tile = tile(flat(hit));
    // Earth that is not cut away belongs to whoever is pointing at it.
    let reach = from.distance(hit);
    let earth = k.map.ground(grasp.tile).solid();
    let sunk = sunk.contains(grasp.tile);
    let mut best = (if earth && !sunk { 0.45f32 } else { 0.80 }, None);
    for u in k.units.iter().filter(|u| u.alive() && !u.held()) {
        let p = place(reign.at(u.id, u.pos), 0.8);
        let d = (p - from).cross(dir).length();
        if earth && !sunk && (p - from).dot(dir) > reach - 0.4 {
            // Behind the wall, so not what is meant.
            continue;
        }
        // Whoever is worth more is easier to catch.
        let d = if u.kind == das_keep::Kind::Imp { d + 0.15 } else { d };
        if d < best.0 {
            best = (d, Some(u.id));
        }
    }
    grasp.unit = if grasp.away || grasp.from.is_some() { None } else { best.1 };
}

/// Does what the buttons say.
fn act(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    panel: Res<Panel>,
    mut reign: ResMut<Reign>,
    mut grasp: ResMut<Grasp>,
) {
    let g = &mut *grasp;
    let reign = &mut *reign;
    let k = &mut reign.keep;
    let devices = crate::input::Devices { keys: &keys, mouse: &mouse };
    g.gesture = (g.gesture - time.delta_secs() * 3.0).max(0.0);
    // Nobody gives orders while a Lord is speaking.
    if *panel != Panel::None || g.scene > 0.0 {
        g.from = None;
        g.charge = None;
        return;
    }
    let tapped = |a: Action| devices.tapped(settings.bind(a));
    if tapped(Action::Possess) {
        let mine = g.unit.filter(|u| k.unit(*u).is_some_and(|u| u.side == Side::Keeper)).or_else(|| {
            // They do not stand still for it, so near is good enough.
            let far = |u: &das_keep::Unit| u.pos.distance(g.cursor);
            k.units
                .iter()
                .filter(|u| u.side == Side::Keeper && !u.held() && far(u) < 3.0)
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .map(|u| u.id)
        });
        k.command(Command::Possess(if k.ridden.is_some() { None } else { mine }));
        g.tool = Tool::Bare;
    }
    if let Some(u) = k.ridden.and_then(|r| k.unit(r)) {
        let held = |a: Action| f32::from(u8::from(devices.held(settings.bind(a))));
        let go = Vec2::new(held(Action::Right) - held(Action::Left), held(Action::Down) - held(Action::Up));
        let to = (g.cursor - u.pos).normalize_or(u.dir);
        let strike = mouse.pressed(MouseButton::Left) && !g.away;
        let dir = if strike { to } else { Vec2::from_angle(-g.yaw).rotate(go).clamp_length_max(1.0) };
        k.command(Command::Drive { dir, strike });
        g.from = None;
        g.charge = None;
        return;
    }
    let (left, right) = (mouse.just_pressed(MouseButton::Left), mouse.just_pressed(MouseButton::Right));
    if left && !g.away {
        match g.tool {
            Tool::Bare => {
                let mine = g.unit.filter(|u| k.unit(*u).is_some_and(|u| u.side == Side::Keeper));
                // What is held is put down first, or it would be picked up again.
                let more = keys.pressed(KeyCode::ShiftLeft);
                if !k.hand.is_empty() && (!more || mine.is_none() || k.hand.len() >= HAND) {
                    k.command(Command::Empty(g.cursor));
                } else if let Some(u) = mine {
                    k.command(Command::Grab(u));
                    if more {
                        sweep(k, g.cursor);
                    }
                } else {
                    g.from = Some(g.tile);
                    // The first tile decides for all of them.
                    g.marking = !k.map.get(g.tile).marked;
                }
            }
            Tool::Build(_) | Tool::Sell => g.from = Some(g.tile),
            Tool::Lay(trap) => k.command(Command::Lay { trap, at: g.tile }),
            Tool::Cast(_) => g.charge = Some(0.0),
        }
    }
    if let Some(c) = &mut g.charge {
        *c += time.delta_secs();
    }
    if mouse.just_released(MouseButton::Left) {
        if let Some(from) = g.from.take() {
            let to = g.tile;
            match g.tool {
                Tool::Bare => k.command(Command::Dig { from, to, on: g.marking }),
                Tool::Build(room) => k.command(Command::Build { room, from, to }),
                Tool::Sell => k.command(Command::Sell { from, to }),
                _ => {}
            }
        }
        if let (Some(_), Tool::Cast(spell)) = (g.charge, g.tool) {
            let level = g.strength(k, spell).0;
            g.charge = None;
            if !g.away {
                k.command(Command::Cast { spell, level, at: g.cursor });
                g.gesture = 1.0;
            }
        }
    }
    if right && !g.away {
        if g.charge.take().is_some() || g.from.take().is_some() {
            // Thought better of it.
        } else if !k.hand.is_empty() {
            k.command(Command::Drop(g.cursor));
        } else if g.tool != Tool::Bare {
            g.tool = Tool::Bare;
        } else if let Some(u) = g.unit {
            k.command(Command::Slap(u));
            g.gesture = 1.0;
        }
    }
    if tapped(Action::Sell) {
        g.tool = if g.tool == Tool::Sell { Tool::Bare } else { Tool::Sell };
    }
}

/// Whoever else is near enough, until the hand is full.
fn sweep(k: &mut Keep, at: Vec2) {
    let mut near: Vec<(f32, u32)> = k
        .minions()
        .filter(|u| !u.held() && u.alive())
        .map(|u| (u.pos.distance(at), u.id))
        .filter(|(d, _)| *d < 3.5)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, id) in near.into_iter().take(HAND - k.hand.len().min(HAND)) {
        k.command(Command::Grab(id));
    }
}

/// Draws where a spell will land, and how much has been put into it.
fn circle(time: Res<Time>, reign: Res<Reign>, grasp: Res<Grasp>, mut fx: ResMut<Fx>) {
    let Tool::Cast(spell) = grasp.tool else { return };
    if grasp.away {
        return;
    }
    let k = &reign.keep;
    let (level, part) = grasp.strength(k, spell);
    let fits = k.reaches(spell, grasp.cursor) && k.mana >= k.price(spell, 1);
    let c = if fits { spectacle::hue(spell) } else { LinearRgba::rgb(0.5, 0.05, 0.04) };
    let at = place(grasp.cursor, 0.16);
    let wide = |l: u8| Keep::width(spell, l) * TILE;
    let held = grasp.charge.is_some();
    let r = if held { wide(level).lerp(wide((level + 1).min(3)), part * part * 0.6) } else { wide(1) };
    let glow = 0.55 + 0.2 * fx.pulse(5.0) + 0.25 * f32::from(level - 1);
    fx.light.ring(at, r * 0.90, r, c.with_alpha(0.0), c.with_alpha(glow));
    fx.light.ring(at, r, r + 0.10, c.with_alpha(glow), c.with_alpha(0.0));
    fx.light.ring(at, 0.0, r, c.with_alpha(0.02), c.with_alpha(0.05 * f32::from(level)));
    if !held || !fits {
        return;
    }
    // A sweep for each step of the charge, one outside the other.
    for n in 0..3u8 {
        let full = if n + 1 < level {
            1.0
        } else if n + 1 == level {
            part
        } else {
            0.0
        };
        let r = r + 0.30 + f32::from(n) * 0.22;
        let dim = c.with_alpha(0.12);
        fx.light.ring(at, r, r + 0.12, dim, dim);
        if full > 0.0 {
            let bright = LinearRgba::new(c.red * 1.6, c.green * 1.6, c.blue * 1.6, 0.95);
            let turn = -std::f32::consts::FRAC_PI_2 + full * TAU * 0.5;
            fx.light.sector(at, Vec2::from_angle(turn), full * TAU * 0.5, r, r + 0.12, bright, bright);
        }
    }
    fx.light.brush(Style::Seal, 0.0).patch(
        at,
        r * 0.92,
        fx_spin(k.time, level),
        c.with_alpha(0.22 + 0.08 * f32::from(level)),
    );
    fx.light.brush(Style::Flat, 0.0);
    // Everything loose is drawn in.
    for _ in 0..(time.delta_secs() * 70.0 * f32::from(level)).ceil() as usize {
        let off = fx.random_in_disc(1.0).normalize_or(Vec3::X) * (r + 1.6);
        let hot = LinearRgba::new(c.red * 2.4, c.green * 2.4, c.blue * 2.4, 0.9);
        fx.glow(Particle {
            velocity: -off * 2.1 + Vec3::Y * 2.2,
            drag: 0.2,
            style: Style::Streak,
            ..Particle::new(at + off + Vec3::Y * 0.2, hot, 0.07, 0.42)
        });
    }
}

fn fx_spin(t: f32, level: u8) -> f32 {
    t * (0.7 + 0.9 * f32::from(level))
}

fn watch(
    time: Res<Time>,
    settings: Res<Settings>,
    reign: Res<Reign>,
    mut grasp: ResMut<Grasp>,
    mut shake: ResMut<Shake>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (mut at, mut projection) = camera.into_inner();
    let mut sway = shake.sway(time.elapsed_secs(), time.delta_secs(), settings.screen_shake);
    if grasp.charge.is_some_and(|c| c > 1.6) {
        sway += Vec3::new((time.elapsed_secs() * 71.0).sin(), 0.0, (time.elapsed_secs() * 63.0).cos()) * 0.02;
    }
    // The last step of a charge drinks the light out of the room.
    let goal = match (grasp.charge, grasp.tool) {
        (Some(_), Tool::Cast(s)) => match grasp.strength(&reign.keep, s) {
            (1, _) => 0.0,
            (2, part) => 0.25 + 0.45 * part,
            _ => 1.0,
        },
        _ => 0.0,
    };
    let goal = goal.max(grasp.scene * 0.40);
    let pace = if goal > grasp.gloom { 5.0 } else { 14.0 };
    grasp.gloom += (goal - grasp.gloom) * (1.0 - (-pace * time.delta_secs()).exp());
    *at = eye(&grasp);
    at.translation += sway;
    if let Projection::Perspective(p) = &mut *projection {
        p.fov = FOV.to_radians();
    }
}

fn show(
    time: Res<Time>,
    reign: Res<Reign>,
    grasp: Res<Grasp>,
    options: Res<Options>,
    mut poses: Query<(&Pose, &mut Transform, &mut Visibility), Without<Lamp>>,
    mut lamp: Query<(&mut Transform, &mut PointLight), With<Lamp>>,
    mut pointer: Single<&mut bevy::window::CursorOptions, With<PrimaryWindow>>,
    mut last: Local<Vec3>,
) {
    let k = &reign.keep;
    let busy = grasp.charge.is_some();
    let pose = match grasp.tool {
        _ if grasp.gesture > 0.4 => 3,
        Tool::Cast(_) if busy => 3,
        _ if !k.hand.is_empty() || grasp.from.is_some() => 2,
        Tool::Bare if grasp.unit.is_some() => 0,
        Tool::Bare => 1,
        Tool::Cast(_) => 0,
        _ => 1,
    };
    let hidden = grasp.away || k.ridden.is_some();
    // The plain arrow is for the panel.
    if pointer.visible != (hidden || options.shots.is_some()) {
        pointer.visible = hidden || options.shots.is_some();
    }
    let hidden = hidden || grasp.scene > 0.0 || options.film.as_ref().is_some_and(|f| !f.hud);
    let solid = k.map.ground(grasp.tile).solid();
    let hover = if solid {
        TALL + 0.35
    } else if k.hand.is_empty() {
        0.9
    } else {
        3.6
    };
    let goal = place(grasp.cursor, hover);
    if last.distance(goal) > 12.0 {
        *last = goal;
    }
    *last = last.lerp(goal, 1.0 - (-34.0 * time.delta_secs()).exp());
    let lead = goal - *last;
    // The fingertip is what points, and the hand lies back towards the viewer.
    let swing = if grasp.gesture > 0.0 { -grasp.gesture * 0.9 } else { 0.0 };
    let shiver = if busy { (time.elapsed_secs() * 60.0).sin() * 0.03 } else { 0.0 };
    let turn = Quat::from_rotation_y(grasp.yaw + 0.42 + shiver)
        * Quat::from_rotation_x(-0.30 + swing + lead.z * 0.05)
        * Quat::from_rotation_z(-lead.x * 0.12);
    let size = 1.45 * grasp.zoom.sqrt();
    let tip =
        [Vec3::new(0.0, 0.0, -0.45), Vec3::new(-0.18, 0.0, -0.72), Vec3::new(0.0, -0.25, -0.30), Vec3::ZERO]
            [pose];
    let at = *last - turn * tip * size + Vec3::Y * (time.elapsed_secs() * 1.7).sin() * 0.04;
    for (p, mut t, mut v) in &mut poses {
        let want = if p.0 == pose && !hidden { Visibility::Inherited } else { Visibility::Hidden };
        v.set_if_neq(want);
        *t = Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size));
    }
    for (mut t, mut l) in &mut lamp {
        // Between the hand and what one is looking at, so turning to the panel does not put it out.
        let over = if hidden { place(grasp.focus, 0.0) } else { last.with_y(0.0) };
        let goal = over + Vec3::new(1.2, 6.2, 2.2);
        // Whoever has the stage has the light, from right above.
        let goal = goal.lerp(place(grasp.star, 4.6), grasp.scene);
        t.translation = t.translation.lerp(goal, 1.0 - (-9.0 * time.delta_secs()).exp());
        let charge = grasp.charge.unwrap_or(0.0).min(2.0);
        let c = if busy { grasp.ink() } else { LinearRgba::rgb(1.0, 0.62, 0.30) };
        l.color = Color::LinearRgba(c.mix(&LinearRgba::rgb(1.0, 0.80, 0.52), grasp.scene));
        l.intensity = 900_000.0 + charge * 700_000.0 + grasp.scene * 1_900_000.0;
    }
}
