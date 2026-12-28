//! Particles, ground markings, slashes, damage numbers and light flashes.
//!
//! Drawing is immediate: each frame fills a few vertex buffers and submits
//! them as single meshes. Thousands of particles cost a handful of draw calls
//! and no entity churn.

use crate::{
    Screen,
    art::Art,
    camera::{MainCamera, Shake},
    materials::SpellMaterial,
    palette,
    session::{Content, GameEvent, Session},
    settings::{Quality, Settings},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use das_rules::{
    Pcg32,
    effects::{AbilityDef, DamageKind, Shape, Status},
};
use das_sim::{SimEvent, events::HitGrade, motor::MotorEvent};
use std::collections::VecDeque;

/// How the shader paints a shape. Numbers match `spell.wesl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Flat = 0,
    Soft = 1,
    Flame = 2,
    Smoke = 3,
    Streak = 4,
    Glint = 5,
    Slash = 6,
    Shock = 7,
    Threat = 8,
    Venom = 9,
    Fire = 10,
    Frost = 11,
    Storm = 12,
    Oil = 13,
    Splat = 14,
    Seal = 15,
    /// Something burning that flies: hot at the head, torn behind.
    Comet = 16,
    /// A blade hanging point down: this one is ready.
    Doom = 17,
    /// A hole that turns.
    Well = 18,
}

const MAX_MARKS: usize = 160;
const MAX_PARTICLES: usize = 6000;
const MAX_NUMBERS: usize = 60;

#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub pos: Vec3,
    pub velocity: Vec3,
    /// Random velocity added when emitted.
    pub scatter: f32,
    pub color: LinearRgba,
    pub size: f32,
    pub grow: f32,
    pub life: f32,
    pub gravity: f32,
    pub drag: f32,
    /// Seconds since emitted.
    pub age: f32,
    pub style: Style,
    pub seed: f32,
}

impl Particle {
    pub fn new(pos: Vec3, color: LinearRgba, size: f32, life: f32) -> Self {
        Self {
            pos,
            velocity: Vec3::ZERO,
            scatter: 0.0,
            color,
            size,
            grow: 0.0,
            life,
            gravity: 0.0,
            drag: 1.5,
            age: 0.0,
            style: Style::Soft,
            seed: 0.0,
        }
    }

    pub fn flame(pos: Vec3) -> Self {
        Self {
            velocity: Vec3::Y * 1.0,
            scatter: 0.28,
            grow: -0.2,
            style: Style::Flame,
            ..Self::new(pos, LinearRgba::new(2.7, 0.66, 0.08, 0.7), 0.3, 0.6)
        }
    }

    pub fn puff(pos: Vec3, scatter: f32, color: LinearRgba, size: f32) -> Self {
        Self {
            scatter,
            grow: 0.8,
            drag: 3.5,
            gravity: -0.4,
            style: Style::Smoke,
            ..Self::new(pos, color, size, 1.1)
        }
    }

    pub fn spark(pos: Vec3, velocity: Vec3, scatter: f32, color: LinearRgba) -> Self {
        Self {
            velocity,
            scatter,
            gravity: 9.0,
            drag: 1.0,
            style: Style::Streak,
            ..Self::new(pos, color, 0.1, 0.45)
        }
    }

    /// A flash of light where something connects.
    pub fn glint(pos: Vec3, color: LinearRgba, size: f32) -> Self {
        Self { style: Style::Glint, grow: size * 2.0, ..Self::new(pos, color, size, 0.14) }
    }
}

/// Coloured triangles gathered over one frame.
#[derive(Default)]
pub struct Canvas {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    styles: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    /// Applied to everything drawn from now on.
    brush: [f32; 2],
}

impl Canvas {
    /// Sets how the next shapes are painted. `seed` is a whole number that
    /// varies the pattern, plus the age as a fraction.
    pub fn brush(&mut self, style: Style, seed: f32) -> &mut Self {
        self.brush = [style as u8 as f32, seed];
        self
    }

    fn clear(&mut self) {
        self.positions.clear();
        self.uvs.clear();
        self.styles.clear();
        self.brush = [0.0; 2];
        self.colors.clear();
        self.indices.clear();
    }

    fn vertex(&mut self, p: Vec3, uv: [f32; 2], c: LinearRgba) -> u32 {
        self.positions.push(p.to_array());
        self.uvs.push(uv);
        self.styles.push(self.brush);
        self.colors.push(c.to_f32_array());
        self.positions.len() as u32 - 1
    }

    pub fn quad(&mut self, p: [Vec3; 4], c: [LinearRgba; 4]) {
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let base = self.positions.len() as u32;
        for i in 0..4 {
            self.vertex(p[i], uv[i], c[i]);
        }
        self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Ring segment around `centre`, from radius `r0` to `r1`.
    pub fn sector(
        &mut self,
        centre: Vec3,
        dir: Vec2,
        half_angle: f32,
        r0: f32,
        r1: f32,
        inner: LinearRgba,
        outer: LinearRgba,
    ) {
        let steps =
            ((half_angle * 2.0 * r1.max(0.5) * 2.2) as u32).clamp(8, 48).max((half_angle * 9.0) as u32);
        let start = dir.to_angle() - half_angle;
        let mut last = None;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let a = start + half_angle * 2.0 * u;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let v = (
                self.vertex(centre + d * r0, [u, 0.0], inner),
                self.vertex(centre + d * r1, [u, 1.0], outer),
            );
            if let Some((a, b)) = last {
                self.indices.extend([a, b, v.1, a, v.1, v.0]);
            }
            last = Some(v);
        }
    }

    pub fn ring(&mut self, centre: Vec3, r0: f32, r1: f32, inner: LinearRgba, outer: LinearRgba) {
        self.sector(centre, Vec2::X, std::f32::consts::PI, r0, r1, inner, outer);
    }

    /// A strip on the ground from `a` to `b`.
    pub fn strip(&mut self, a: Vec3, b: Vec3, width: f32, from: LinearRgba, to: LinearRgba) {
        let side = (b - a).normalize_or_zero().cross(Vec3::Y) * width * 0.5;
        self.quad([a - side, a + side, b + side, b - side], [from, from, to, to]);
    }

    /// Part of a blade's path: hilt and tip now, then tip and hilt before.
    /// `along` runs from 0 at the tail to 1 at the head.
    pub fn ribbon(&mut self, p: [Vec3; 4], along: [f32; 2], color: LinearRgba) {
        self.brush(Style::Slash, 3.0);
        let base = self.positions.len() as u32;
        let uv = [[along[0], 0.0], [along[0], 1.0], [along[1], 1.0], [along[1], 0.0]];
        for i in 0..4 {
            self.vertex(p[i], uv[i], color);
        }
        self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        self.brush(Style::Flat, 0.0);
    }

    /// A flat square on the ground.
    pub fn patch(&mut self, at: Vec3, half: f32, turn: f32, color: LinearRgba) {
        let (a, b) = (Vec2::from_angle(turn) * half, Vec2::from_angle(turn).perp() * half);
        let c = |v: Vec2| at + Vec3::new(v.x, 0.0, v.y);
        self.quad([c(-a - b), c(a - b), c(a + b), c(b - a)], [color; 4]);
    }

    fn upload(&self, mesh: &mut Mesh) {
        // The renderer complains about empty meshes, so draw an invisible speck.
        let speck = Self {
            positions: vec![[0.0; 3]; 3],
            uvs: vec![[0.0; 2]; 3],
            styles: vec![[0.0; 2]; 3],
            colors: vec![[0.0; 4]; 3],
            indices: vec![0, 1, 2],
            brush: [0.0; 2],
        };
        let c = if self.indices.is_empty() { &speck } else { self };
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, c.positions.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, c.uvs.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, c.styles.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, c.colors.clone());
        mesh.insert_indices(Indices::U32(c.indices.clone()));
    }
}

struct Slash {
    pos: Vec3,
    dir: Vec2,
    range: f32,
    half: f32,
    color: LinearRgba,
    age: f32,
    /// Bigger, slower and brighter: the end of a combo.
    grand: bool,
}

struct Ring {
    pos: Vec3,
    radius: f32,
    color: LinearRgba,
    age: f32,
    life: f32,
}

/// Blood, soot and the like. Stays a while.
struct Mark {
    at: Vec2,
    size: f32,
    turn: f32,
    color: LinearRgba,
    age: f32,
}

#[derive(Resource)]
pub struct Fx {
    marks: VecDeque<Mark>,
    glow: Vec<Particle>,
    smoke: Vec<Particle>,
    slashes: Vec<Slash>,
    rings: Vec<Ring>,
    /// Flat markings on the floor. Redrawn every frame.
    pub ground: Canvas,
    /// Camera-facing bars and beams. Redrawn every frame.
    pub overlay: Canvas,
    /// Additive light in the air. Redrawn every frame.
    pub light: Canvas,
    rng: Pcg32,
    /// Camera axes, for anything that faces the viewer.
    pub right: Vec3,
    pub up: Vec3,
    /// Seconds since the start, for anything that turns or throbs.
    pub clock: f32,
    density: f32,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            marks: VecDeque::new(),
            glow: Vec::new(),
            smoke: Vec::new(),
            slashes: Vec::new(),
            rings: Vec::new(),
            ground: Canvas::default(),
            overlay: Canvas::default(),
            light: Canvas::default(),
            rng: Pcg32::new(1, 0xF),
            right: Vec3::X,
            up: Vec3::Y,
            clock: 0.0,
            density: 1.0,
        }
    }
}

impl Fx {
    fn jitter(&mut self, mut p: Particle) -> Particle {
        let r = &mut self.rng;
        p.velocity +=
            Vec3::new(r.range_f32(-1.0, 1.0), r.range_f32(-0.6, 1.0), r.range_f32(-1.0, 1.0)) * p.scatter;
        p.life *= r.range_f32(0.65, 1.2);
        p.size *= r.range_f32(0.7, 1.25);
        p.seed = (r.unit() * 60.0).floor();
        p
    }

    pub fn glow(&mut self, p: Particle) {
        if self.glow.len() < MAX_PARTICLES && self.rng.chance(self.density) {
            let p = self.jitter(p);
            self.glow.push(p);
        }
    }

    pub fn smoke(&mut self, p: Particle) {
        if self.smoke.len() < MAX_PARTICLES / 2 && self.rng.chance(self.density) {
            let p = self.jitter(p);
            self.smoke.push(p);
        }
    }

    pub fn ring(&mut self, pos: Vec3, radius: f32, color: LinearRgba, life: f32) {
        self.rings.push(Ring { pos, radius, color, age: 0.0, life });
    }

    /// Leaves a stain on the floor.
    pub fn mark(&mut self, at: Vec2, size: f32, color: LinearRgba) {
        if self.marks.len() >= MAX_MARKS {
            self.marks.pop_front();
        }
        let r = &mut self.rng;
        let (size, turn) = (size * r.range_f32(0.7, 1.3), r.range_f32(0.0, std::f32::consts::TAU));
        self.marks.push_back(Mark { at, size, turn, color, age: 0.0 });
    }

    /// Draws a comet facing the camera, its head at `head`, for this frame.
    pub fn comet(&mut self, head: Vec3, dir: Vec3, radius: f32, color: LinearRgba, seed: f32) {
        let flat = Vec2::new(dir.dot(self.right), dir.dot(self.up)).normalize_or(Vec2::X);
        let along = self.right * flat.x + self.up * flat.y;
        let across = (self.right * -flat.y + self.up * flat.x) * radius * 1.7;
        let (front, back) = (head + along * radius * 1.7, head - along * radius * 4.1);
        self.light.brush(Style::Comet, seed.floor());
        self.light.quad([back + across, front + across, front - across, back - across], [color; 4]);
        self.light.brush(Style::Flat, 0.0);
    }

    /// Swings between 0 and 1.
    pub fn pulse(&self, rate: f32) -> f32 {
        (self.clock * rate).sin() * 0.5 + 0.5
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.rng.chance(p)
    }

    pub fn random_in_disc(&mut self, r: f32) -> Vec3 {
        let a = self.rng.range_f32(0.0, std::f32::consts::TAU);
        let d = self.rng.unit().sqrt() * r;
        Vec3::new(a.cos() * d, 0.0, a.sin() * d)
    }

    pub fn burst(&mut self, pos: Vec3, radius: f32, kind: DamageKind) {
        let c = palette::damage(kind);
        let hot = |k: f32, a: f32| LinearRgba::new(c.red * k, c.green * k, c.blue * k, a);
        // Mostly dirt. The light is only what the dirt is lit by.
        let n = (radius * 13.0) as i32;
        for i in 0..n {
            let off = self.random_in_disc(radius * 0.8);
            let out = off.normalize_or_zero();
            match kind {
                DamageKind::Fire => {
                    self.glow(Particle {
                        velocity: Vec3::Y * 2.4 + out * 2.2,
                        scatter: 1.0,
                        style: Style::Flame,
                        grow: -0.5,
                        ..Particle::new(pos + off * 0.5, hot(2.0, 0.5), 0.5, 0.5)
                    });
                    self.smoke(Particle {
                        velocity: Vec3::Y * 1.7 + out * 1.1,
                        life: 1.7,
                        ..Particle::puff(
                            pos + off * 0.8,
                            0.8,
                            LinearRgba::new(0.016, 0.012, 0.011, 0.62),
                            0.62,
                        )
                    });
                    self.glow(Particle {
                        gravity: 2.2,
                        life: 1.3,
                        size: 0.045,
                        ..Particle::spark(pos + off * 0.3, Vec3::Y * 4.2 + out * 2.6, 1.8, hot(3.6, 1.0))
                    });
                }
                DamageKind::Cold => {
                    self.smoke(Particle {
                        velocity: out * 2.6,
                        life: 1.5,
                        ..Particle::puff(
                            pos + off * 0.6,
                            0.5,
                            LinearRgba::new(0.05, 0.066, 0.072, 0.32),
                            0.55,
                        )
                    });
                    self.smoke(Particle {
                        gravity: 11.0,
                        life: 0.7,
                        size: 0.05,
                        ..Particle::spark(
                            pos + off * 0.3,
                            out * 4.5 + Vec3::Y * 2.6,
                            1.4,
                            LinearRgba::new(0.16, 0.21, 0.23, 0.95),
                        )
                    });
                }
                DamageKind::Storm => {
                    self.glow(Particle {
                        gravity: 0.5,
                        drag: 6.0,
                        life: 0.28,
                        ..Particle::spark(pos + off, out * 3.0, 4.0, hot(3.2, 0.9))
                    });
                    if i % 2 == 0 {
                        self.smoke(Particle::puff(
                            pos + off,
                            0.9,
                            LinearRgba::new(0.03, 0.028, 0.036, 0.45),
                            0.5,
                        ));
                    }
                }
                DamageKind::Venom => {
                    self.smoke(Particle {
                        life: 1.6,
                        ..Particle::puff(pos + off * 0.8, 0.7, LinearRgba::new(0.036, 0.048, 0.008, 0.5), 0.6)
                    });
                    self.smoke(Particle {
                        gravity: 10.0,
                        life: 0.7,
                        size: 0.06,
                        ..Particle::spark(
                            pos + off * 0.3,
                            out * 2.6 + Vec3::Y * 3.4,
                            1.0,
                            LinearRgba::new(0.17, 0.21, 0.025, 0.95),
                        )
                    });
                }
                DamageKind::Physical => {
                    self.smoke(Particle::puff(
                        pos + off * 0.9,
                        1.6,
                        LinearRgba::new(0.034, 0.029, 0.025, 0.42),
                        0.5,
                    ));
                    self.smoke(Particle {
                        gravity: 12.0,
                        life: 0.8,
                        size: 0.055,
                        ..Particle::spark(
                            pos + off * 0.3,
                            out * 4.4 + Vec3::Y * 3.4,
                            1.2,
                            LinearRgba::new(0.11, 0.095, 0.08, 1.0),
                        )
                    });
                }
            }
        }
        if kind == DamageKind::Storm {
            self.bolt(pos + Vec3::Y * 7.0, pos, hot(4.0, 1.0));
        }
    }

    /// A jagged streak of particles.
    fn bolt(&mut self, from: Vec3, to: Vec3, color: LinearRgba) {
        let mut p = from;
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            let wander = if i == 12 { Vec3::ZERO } else { self.random_in_disc(0.5) };
            let next = from.lerp(to, t) + wander;
            for k in 0..6 {
                self.glow(Particle::new(p.lerp(next, k as f32 / 6.0), color, 0.26, 0.22));
            }
            p = next;
        }
    }
}

/// When the frame's drawing is handed over. Draw before this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Submit;

#[derive(Component)]
enum Layer {
    Glow,
    Smoke,
    Ground,
    Overlay,
    Light,
}

#[derive(Component)]
struct FloatingText {
    word: bool,
    at: Vec3,
    drift: Vec3,
    age: f32,
    life: f32,
    pop: f32,
    size: f32,
}

#[derive(Component)]
struct Flash {
    age: f32,
    life: f32,
    power: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fx>()
        .add_systems(Startup, setup)
        .add_systems(First, begin_frame)
        .add_systems(Update, react.run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)))
        .add_systems(Update, (float_texts, fade_flashes, draw_swings))
        .add_systems(PostUpdate, (simulate, submit).chain().in_set(Submit).after(TransformSystems::Propagate))
        .add_systems(OnExit(Screen::Game), sweep)
        .add_systems(OnExit(Screen::Keep), sweep);
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SpellMaterial>>,
) {
    // Later layers are drawn over earlier ones. Floor markings float just
    // clear of the paving, which is not perfectly flat.
    for (layer, adds, bias, lift) in [
        (Layer::Ground, 0.0, 0.0, 0.09),
        (Layer::Smoke, 0.0, 100.0, 0.0),
        (Layer::Glow, 1.0, 200.0, 0.0),
        (Layer::Light, 1.0, 200.0, 0.0),
        (Layer::Overlay, 0.0, 300.0, 0.0),
    ] {
        let empty = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        let mut mesh = empty;
        Canvas::default().upload(&mut mesh);
        commands.spawn((
            layer,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(SpellMaterial { mode: Vec4::new(adds, 0.0, 0.0, 0.0), bias })),
            Transform::from_xyz(0.0, lift, 0.0),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

fn begin_frame(
    mut fx: ResMut<Fx>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    settings: Res<Settings>,
    time: Res<Time>,
) {
    // Wraps before it loses precision.
    fx.clock = time.elapsed_secs_wrapped();
    fx.ground.clear();
    fx.overlay.clear();
    fx.light.clear();
    if let Ok(c) = camera.single() {
        fx.right = c.right().into();
        fx.up = c.up().into();
    }
    fx.density = match settings.quality {
        Quality::Low => 0.35,
        Quality::Medium => 0.7,
        Quality::High => 1.0,
    };
}

fn sweep(
    mut commands: Commands,
    mut fx: ResMut<Fx>,
    loose: Query<Entity, Or<(With<FloatingText>, With<Flash>)>>,
) {
    *fx = Fx::default();
    for e in &loose {
        commands.entity(e).despawn();
    }
}

pub fn ground(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// A number or a word that rises and fades.
pub fn float(commands: &mut Commands, art: &Art, at: Vec3, text: String, color: Color, size: f32, life: f32) {
    commands.spawn((
        FloatingText {
            word: false,
            at,
            drift: Vec3::new((at.x * 7.7).sin() * 0.5, 1.5, 0.0),
            age: 0.0,
            life,
            pop: 1.0,
            size,
        },
        Text::new(text),
        TextFont { font: art.bold_font.clone().into(), font_size: FontSize::Px(size), ..default() },
        TextColor(color),
        TextShadow { offset: Vec2::splat(1.5), color: Color::BLACK.with_alpha(0.9) },
        Node { position_type: PositionType::Absolute, ..default() },
        GlobalZIndex(5),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

/// A light that is gone almost before it is seen.
pub fn flash(commands: &mut Commands, at: Vec3, color: LinearRgba, power: f32, life: f32) {
    commands.spawn((
        Flash { age: 0.0, life, power },
        PointLight { color: Color::LinearRgba(color), intensity: power, range: 16.0, ..default() },
        Transform::from_translation(at),
    ));
}

/// Turns game events into light, sparks and numbers.
fn react(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    mut fx: ResMut<Fx>,
    mut shake: ResMut<Shake>,
    session: Res<Session>,
    content: Res<Content>,
    settings: Res<Settings>,
    art: Res<Art>,
    texts: Query<&FloatingText>,
    flashes: Query<(), With<Flash>>,
    time: Res<Time>,
    mut named: Local<Vec<f32>>,
) {
    let now = time.elapsed_secs();
    named.resize(content.reactions.len(), -9.0);
    let me = session.me().map_or(0, |m| m.id);
    let mut room = MAX_NUMBERS.saturating_sub(texts.iter().count());
    let mut lights = 8usize.saturating_sub(flashes.iter().count());
    // Words that would land on top of each other stack up instead.
    let mut fresh: Vec<Vec3> = texts.iter().filter(|t| t.word && t.age < 0.7).map(|t| t.at).collect();
    let mut say =
        |commands: &mut Commands, mut at: Vec3, text: String, color: Color, size: f32, life: f32| {
            let near = |f: &Vec3| f.xz().distance(at.xz()) < 2.2;
            let once = matches!(text.as_str(), "Dodged" | "STAGGERED");
            if room == 0 || (once && fresh.iter().any(near)) {
                return;
            }
            room -= 1;
            let word = text.chars().any(char::is_alphabetic);
            if word {
                while fresh.iter().any(|f| (f.y - at.y).abs() < 0.4 && f.xz().distance(at.xz()) < 2.2) {
                    at.y += 0.42;
                }
                fresh.push(at);
            }
            commands.spawn((
                FloatingText {
                    word,
                    at,
                    drift: Vec3::new((at.x * 7.7).sin() * 0.5, 1.5, 0.0),
                    age: 0.0,
                    life,
                    pop: 1.0,
                    size,
                },
                Text::new(text),
                TextFont { font: art.bold_font.clone().into(), font_size: FontSize::Px(size), ..default() },
                TextColor(color),
                TextShadow { offset: Vec2::splat(1.5), color: Color::BLACK.with_alpha(0.9) },
                Node { position_type: PositionType::Absolute, ..default() },
                GlobalZIndex(5),
                Visibility::Hidden,
            ));
        };
    let mut flash = |commands: &mut Commands, at: Vec3, color: LinearRgba, power: f32| {
        if lights == 0 {
            return;
        }
        lights -= 1;
        commands.spawn((
            Flash { age: 0.0, life: 0.3, power },
            PointLight { color: Color::LinearRgba(color), intensity: power, range: 12.0, ..default() },
            Transform::from_translation(at),
        ));
    };

    for e in events.read() {
        match e {
            GameEvent::Predicted(MotorEvent::Fired { ability, .. }) => {
                // Own swings show at once instead of a round trip later.
                let m = &session.client.predictor;
                let ability = content.ability(*ability);
                cast_effect(&mut fx, ability, m.display_pos(), m.motor.facing, 1.0, true);
                if matches!(ability.shape, Shape::Nova { .. } | Shape::Fissure { .. }) {
                    shake.add(0.3);
                }
            }
            GameEvent::Predicted(MotorEvent::Dodged) => {
                let p = ground(session.hero_pos(), 0.15);
                for _ in 0..12 {
                    fx.smoke(Particle::puff(p, 1.1, LinearRgba::new(0.13, 0.12, 0.12, 0.25), 0.3));
                }
            }
            GameEvent::Sim(SimEvent::Cast { source, ability, pos, dir, area }) => {
                let own = *source == me && *source != 0;
                if !own {
                    let def = content.ability(*ability);
                    cast_effect(&mut fx, def, *pos, *dir, *area, false);
                    if let (Shape::Nova { radius }, Some(d)) = (def.shape, def.damage) {
                        let gap = pos.distance(session.hero_pos());
                        shake.add((radius * 0.12 * (1.0 - gap / 14.0)).max(0.0));
                        flash(&mut commands, ground(*pos, 1.4), palette::damage(d.kind), radius * 130_000.0);
                    }
                }
            }
            GameEvent::Sim(SimEvent::Impact { ability, pos, blast }) => {
                let def = content.ability(*ability);
                let kind = def.damage.map_or(DamageKind::Physical, |d| d.kind);
                let at = ground(*pos, 0.6);
                if *blast > 0.0 && def.damage.is_some() {
                    fx.burst(ground(*pos, 0.3), *blast, kind);
                    if kind == DamageKind::Fire {
                        // The bulk of it, behind the tongues.
                        for _ in 0..5 {
                            let off = fx.random_in_disc(*blast * 0.45);
                            fx.glow(Particle {
                                grow: 1.2,
                                ..Particle::new(
                                    ground(*pos, 0.7) + off,
                                    LinearRgba::new(0.55, 0.085, 0.008, 0.5),
                                    *blast * 0.55,
                                    0.45,
                                )
                            });
                        }
                    }
                    fx.ring(ground(*pos, 0.12), *blast, palette::damage(kind), 0.35);
                    fx.glow(Particle::glint(ground(*pos, 0.6), palette::damage(kind) * 1.6, *blast * 0.4));
                    scorch(&mut fx, *pos, *blast, kind);
                    flash(&mut commands, ground(*pos, 1.6), palette::damage(kind), blast * 150_000.0);
                    let gap = pos.distance(session.hero_pos());
                    shake.add((blast * 0.13 * (1.0 - gap / 14.0)).max(0.0));
                } else {
                    for _ in 0..5 {
                        if kind == DamageKind::Physical {
                            let chip = LinearRgba::new(0.10, 0.08, 0.06, 1.0);
                            fx.smoke(Particle {
                                gravity: 9.0,
                                size: 0.05,
                                ..Particle::spark(at, Vec3::Y, 2.2, chip)
                            });
                        } else {
                            fx.glow(Particle::spark(at, Vec3::Y, 2.2, palette::damage(kind) * 1.2));
                        }
                    }
                }
            }
            GameEvent::Sim(SimEvent::Hit {
                target,
                source,
                pos,
                dir,
                amount,
                grade,
                kind,
                reaction,
                on_hero,
            }) => {
                let at = ground(*pos, 1.0);
                let away = ground(*dir, 0.25);
                let mine = *target == me;
                if *grade != HitGrade::Tick {
                    let c = palette::damage(*kind);
                    let crit = *grade == HitGrade::Critical;
                    let n = if crit { 11 } else { 4 };
                    let bright = LinearRgba::new(c.red * 1.7, c.green * 1.5, c.blue * 1.4, 0.9);
                    fx.glow(Particle::glint(at, bright, if crit { 0.55 } else { 0.3 }));
                    for _ in 0..n {
                        fx.glow(Particle::spark(
                            at,
                            away * 5.0,
                            2.4,
                            LinearRgba::new(c.red * 2.6, c.green * 2.6, c.blue * 2.6, 1.0),
                        ));
                    }
                    if *on_hero {
                        fx.mark(*pos + *dir * 0.5, 0.4, LinearRgba::new(0.055, 0.002, 0.002, 0.85));
                    }
                    if *on_hero || *kind == DamageKind::Physical {
                        for i in 0..if crit { 22 } else { 11 } {
                            // The dead bleed too. It has just gone off.
                            let blood = match (*on_hero, i % 3) {
                                (true, _) => LinearRgba::new(0.20, 0.004, 0.004, 0.95),
                                (_, 0) => LinearRgba::new(0.15, 0.125, 0.095, 0.95),
                                _ => LinearRgba::new(0.075, 0.010, 0.012, 0.95),
                            };
                            fx.smoke(Particle {
                                gravity: 11.0,
                                life: 0.6,
                                size: 0.075,
                                ..Particle::spark(at, away * 5.0 + Vec3::Y * 1.6, 2.2, blood)
                            });
                        }
                        if !*on_hero && (crit || fx.chance(0.3)) {
                            let at = *pos + *dir * 0.7;
                            fx.mark(
                                at,
                                if crit { 0.5 } else { 0.3 },
                                LinearRgba::new(0.026, 0.006, 0.006, 0.8),
                            );
                        }
                    }
                }
                if mine {
                    let share = *amount as f32 / session.me().map_or(100, |m| m.max_health) as f32;
                    shake.add((share * 2.6).clamp(0.08, 0.6));
                } else if *source == me && *grade == HitGrade::Critical {
                    shake.add(0.22);
                    fx.ring(ground(*pos, 0.9), 1.1, LinearRgba::rgb(0.7, 0.32, 0.12), 0.2);
                }
                if settings.damage_numbers
                    && (*source == me || mine || *grade == HitGrade::Tick || reaction.is_some())
                {
                    let (color, size) = match (mine, grade) {
                        (true, _) => (Color::srgb(0.88, 0.16, 0.12), 25.0),
                        (_, HitGrade::Critical) => (Color::srgb(0.93, 0.62, 0.26), 38.0),
                        (_, HitGrade::Solid) => (Color::srgb(0.86, 0.81, 0.72), 23.0),
                        (_, HitGrade::Graze) => (Color::srgb(0.62, 0.62, 0.62), 18.0),
                        (_, HitGrade::Tick) => (Color::LinearRgba(palette::damage(*kind)), 17.0),
                    };
                    let text =
                        if *grade == HitGrade::Critical { format!("{amount}!") } else { amount.to_string() };
                    say(&mut commands, at + Vec3::Y * 0.8, text, color, size, 0.75);
                    if let Some(r) = reaction.and_then(|r| content.reactions.get(r as usize))
                        // A burning crowd says it once, not once each.
                        && now - named[reaction.map_or(0, usize::from)] > 0.35
                    {
                        named[reaction.map_or(0, usize::from)] = now;
                        let color = Color::LinearRgba(palette::damage(r.hit_by));
                        say(&mut commands, at + Vec3::Y * 1.5, r.name.to_uppercase(), color, 22.0, 1.1);
                    }
                }
            }
            GameEvent::Sim(SimEvent::Evaded { target, pos }) if *target == me => {
                let c = Color::LinearRgba(settings.vision.friendly());
                say(&mut commands, ground(*pos, 2.0), "Dodged".into(), c, 20.0, 0.7);
            }
            GameEvent::Sim(SimEvent::Perfect { target, pos }) => {
                let c = LinearRgba::rgb(0.9, 1.0, 1.15);
                fx.ring(ground(*pos, 0.1), 2.6, c, 0.35);
                fx.glow(Particle::glint(ground(*pos, 1.1), c * 1.6, 0.9));
                for _ in 0..12 {
                    fx.glow(Particle::spark(ground(*pos, 1.0), Vec3::ZERO, 6.0, c * 1.4));
                }
                flash(&mut commands, ground(*pos, 1.6), LinearRgba::rgb(0.8, 0.9, 1.0), 350_000.0);
                if *target == me {
                    shake.add(0.25);
                    let gold = Color::srgb(1.0, 0.93, 0.7);
                    say(&mut commands, ground(*pos, 2.3), "PERFECT".into(), gold, 34.0, 1.0);
                }
            }
            GameEvent::Sim(SimEvent::Staggered { pos, .. }) => {
                let c = LinearRgba::rgb(1.1, 0.42, 0.13);
                fx.ring(ground(*pos, 0.9), 1.6, c, 0.3);
                for _ in 0..9 {
                    fx.glow(Particle::spark(ground(*pos, 1.4), Vec3::Y * 2.0, 3.4, c * 2.0));
                }
                say(
                    &mut commands,
                    ground(*pos, 2.5),
                    "STAGGERED".into(),
                    Color::srgb(0.90, 0.52, 0.25),
                    22.0,
                    0.9,
                );
            }
            GameEvent::Sim(SimEvent::Executed { source, pos, dir }) => {
                let gold = LinearRgba::rgb(1.7, 0.5, 0.16);
                let at = ground(*pos, 1.0);
                fx.ring(ground(*pos, 0.1), 3.4, gold, 0.4);
                fx.ring(at, 2.0, LinearRgba::rgb(2.4, 0.4, 0.2), 0.25);
                fx.glow(Particle { life: 0.24, ..Particle::glint(at, gold * 1.8, 1.2) });
                fx.slashes.push(Slash {
                    pos: at,
                    dir: -*dir,
                    range: 2.6,
                    half: 2.6,
                    color: gold * 1.4,
                    age: 0.0,
                    grand: true,
                });
                for _ in 0..14 {
                    fx.glow(Particle::spark(at, ground(*dir, 0.3) * 6.5, 5.0, gold * 1.7));
                }
                for i in 0..46 {
                    let gore = if i % 4 == 0 {
                        LinearRgba::new(0.15, 0.125, 0.095, 1.0)
                    } else {
                        LinearRgba::new(0.13, 0.006, 0.008, 1.0)
                    };
                    fx.smoke(Particle {
                        gravity: 11.0,
                        life: 0.9,
                        ..Particle::spark(at, ground(*dir, 0.5) * 6.0 + Vec3::Y * 2.0, 3.6, gore)
                    });
                }
                for i in 0..3 {
                    let p = *pos + *dir * (0.5 + i as f32 * 0.7);
                    fx.mark(p, 0.6, LinearRgba::new(0.055, 0.004, 0.003, 0.85));
                }
                flash(&mut commands, ground(*pos, 1.8), LinearRgba::rgb(1.0, 0.7, 0.3), 650_000.0);
                let gap = pos.distance(session.hero_pos());
                shake.add(if *source == me { 0.6 } else { 0.3 * (1.0 - gap / 14.0).max(0.0) });
                say(
                    &mut commands,
                    ground(*pos, 2.7),
                    "EXECUTED".into(),
                    Color::srgb(0.86, 0.20, 0.10),
                    36.0,
                    1.1,
                );
            }
            GameEvent::Sim(SimEvent::Died { pos, by, elite, .. }) => {
                for _ in 0..if *elite { 40 } else { 14 } {
                    fx.smoke(Particle::puff(
                        ground(*pos, 0.6),
                        1.5,
                        LinearRgba::new(0.06, 0.054, 0.052, 0.55),
                        0.55,
                    ));
                }
                if *by == DamageKind::Fire {
                    fx.burst(ground(*pos, 0.4), 0.8, DamageKind::Fire);
                }
                if *elite {
                    shake.add(0.45);
                }
            }
            GameEvent::Sim(SimEvent::Raised { pos }) => {
                fx.ring(ground(*pos, 0.1), 1.4, LinearRgba::rgb(0.25, 0.40, 0.30), 0.6);
                for _ in 0..26 {
                    let off = fx.random_in_disc(0.8);
                    fx.smoke(Particle {
                        velocity: Vec3::Y * 1.8,
                        ..Particle::puff(
                            ground(*pos, 0.1) + off,
                            0.3,
                            LinearRgba::new(0.035, 0.055, 0.04, 0.45),
                            0.35,
                        )
                    });
                }
            }
            GameEvent::Sim(SimEvent::Opened { pos, .. }) => {
                shake.add(0.12);
                for _ in 0..20 {
                    fx.glow(Particle::spark(
                        ground(*pos, 0.7),
                        Vec3::Y * 4.5,
                        2.0,
                        LinearRgba::new(2.2, 1.1, 0.35, 1.0),
                    ));
                }
                flash(&mut commands, ground(*pos, 1.2), LinearRgba::rgb(1.0, 0.8, 0.35), 350_000.0);
            }
            GameEvent::Sim(SimEvent::LevelUp { player, .. }) if Some(*player) == session.client.player => {
                let p = session.hero_pos();
                fx.ring(ground(p, 0.1), 3.2, LinearRgba::rgb(0.9, 0.34, 0.10), 0.8);
                for i in 0..56 {
                    let off = fx.random_in_disc(1.0);
                    if i % 2 == 0 {
                        fx.smoke(Particle {
                            velocity: Vec3::Y * 2.6,
                            ..Particle::puff(
                                ground(p, 0.1) + off,
                                0.5,
                                LinearRgba::new(0.02, 0.016, 0.015, 0.6),
                                0.4,
                            )
                        });
                    }
                    fx.glow(Particle {
                        velocity: Vec3::Y * 3.4,
                        drag: 1.0,
                        ..Particle::new(
                            ground(p, 0.1) + off,
                            LinearRgba::new(3.0, 0.8, 0.12, 0.9),
                            0.055,
                            1.2,
                        )
                    });
                }
                flash(&mut commands, ground(p, 1.8), LinearRgba::rgb(1.0, 0.8, 0.4), 500_000.0);
            }
            GameEvent::Sim(SimEvent::Healed { player, amount }) if Some(*player) == session.client.player => {
                let p = session.hero_pos();
                say(
                    &mut commands,
                    ground(p, 2.2),
                    format!("+{amount}"),
                    Color::srgb(0.55, 0.76, 0.48),
                    22.0,
                    0.9,
                );
                for _ in 0..16 {
                    let off = fx.random_in_disc(0.6);
                    fx.glow(Particle {
                        velocity: Vec3::Y * 1.6,
                        ..Particle::new(
                            ground(p, 0.3) + off,
                            LinearRgba::new(0.9, 0.05, 0.04, 0.7),
                            0.09,
                            0.9,
                        )
                    });
                }
            }
            GameEvent::Sim(SimEvent::BossStage { .. }) => {
                shake.add(0.9);
            }
            _ => {}
        }
    }
}

/// What an explosion leaves behind.
fn scorch(fx: &mut Fx, at: Vec2, radius: f32, kind: DamageKind) {
    let color = match kind {
        DamageKind::Fire | DamageKind::Storm => LinearRgba::new(0.004, 0.003, 0.003, 0.8),
        DamageKind::Cold => LinearRgba::new(0.05, 0.10, 0.16, 0.3),
        DamageKind::Venom => LinearRgba::new(0.03, 0.07, 0.01, 0.6),
        DamageKind::Physical => return,
    };
    fx.mark(at, radius * 1.05, color);
}

fn cast_effect(fx: &mut Fx, ability: &AbilityDef, pos: Vec2, dir: Vec2, area: f32, own: bool) {
    let kind = ability.damage.map_or(DamageKind::Physical, |d| d.kind);
    let color = palette::damage(kind);
    match ability.shape {
        Shape::Arc { range, degrees } => fx.slashes.push(Slash {
            pos: ground(pos, 0.85),
            dir,
            range: range * area,
            half: degrees.to_radians() * 0.5,
            color: match (own, ability.finisher) {
                (_, true) => LinearRgba::rgb(1.35, 0.42, 0.14),
                (true, _) => color * 0.9,
                _ => LinearRgba::rgb(0.75, 0.20, 0.13),
            },
            age: 0.0,
            grand: ability.finisher,
        }),
        Shape::Nova { radius } if ability.finisher => {
            // A spin, not a spell.
            fx.slashes.push(Slash {
                pos: ground(pos, 0.85),
                dir,
                range: radius * area,
                half: std::f32::consts::PI,
                color: LinearRgba::rgb(1.35, 0.42, 0.14),
                age: 0.0,
                grand: true,
            });
            fx.burst(ground(pos, 0.2), radius * area * 0.6, kind);
        }
        Shape::Nova { radius } => {
            fx.burst(ground(pos, 0.3), radius * area, kind);
            scorch(fx, pos, radius * area, kind);
            fx.ring(ground(pos, 0.12), radius * area, color, 0.4);
        }
        Shape::Projectile { .. } if kind == DamageKind::Physical => {
            let dust = LinearRgba::new(0.04, 0.035, 0.03, 0.4);
            fx.smoke(Particle::puff(ground(pos + dir * 0.6, 1.0), 0.6, dust, 0.2));
        }
        Shape::Projectile { .. } => {
            for _ in 0..6 {
                fx.glow(Particle::spark(
                    ground(pos + dir * 0.6, 1.0),
                    ground(dir, 0.1) * 5.0,
                    1.2,
                    color * 1.6,
                ));
            }
        }
        Shape::Dash { .. } => {
            for i in 0..14 {
                let p = ground(pos + dir * i as f32 * 0.12, 0.5);
                fx.smoke(Particle::puff(p, 0.8, LinearRgba::new(0.07, 0.065, 0.06, 0.5), 0.45));
            }
        }
        Shape::Zone { .. } => {}
        Shape::Fissure { .. } => {
            fx.burst(ground(pos + dir * 0.8, 0.2), 0.8, kind);
            fx.ring(ground(pos, 0.12), 1.6, color, 0.25);
        }
    }
}

fn draw_swings(time: Res<Time>, mut fx: ResMut<Fx>) {
    let dt = time.delta_secs();
    let fx = &mut *fx;
    fx.slashes.retain_mut(|s| {
        s.age += dt;
        let t = s.age / if s.grand { 0.32 } else { 0.24 };
        if t >= 1.0 {
            return false;
        }
        // The blade sweeps across, trailing light behind it.
        let head = (t * 1.6).min(1.0);
        let tail = (t * 1.6 - 0.6).clamp(0.0, 1.0);
        let middle = Vec2::from_angle(s.half * (head + tail - 1.0)).rotate(s.dir);
        let half = s.half * (head - tail);
        let fade = 1.0 - t * t;
        let bright = s.color * 1.5;
        fx.light.brush(Style::Slash, (s.pos.x * 7.0).round().abs()).sector(
            s.pos,
            middle,
            half,
            s.range * 0.46,
            s.range,
            bright.with_alpha(fade),
            bright.with_alpha(fade),
        );
        if s.grand {
            // A second, thinner edge rides above the first.
            fx.light.sector(
                s.pos + Vec3::Y * 0.25,
                middle,
                half * 0.8,
                s.range * 0.8,
                s.range * 1.12,
                bright.with_alpha(fade),
                (bright * 1.6).with_alpha(fade),
            );
        }
        true
    });
    fx.rings.retain_mut(|r| {
        r.age += dt;
        let t = r.age / r.life;
        if t >= 1.0 {
            return false;
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        let outer = r.radius * ease;
        let c = r.color * 0.8 * (1.0 - t);
        let fade = c.with_alpha(0.45 * (1.0 - t));
        fx.light.brush(Style::Shock, 0.0).ring(r.pos, outer * 0.68, outer, fade, fade);
        true
    });
    fx.marks.retain_mut(|m| {
        m.age += dt;
        let left = ((40.0 - m.age) / 8.0).min(1.0);
        // Splashes spread as they land.
        let size = m.size * (0.6 + 0.4 * (m.age * 9.0).min(1.0));
        let color = m.color.with_alpha(m.color.alpha * left);
        fx.ground.brush(Style::Splat, (m.turn * 9.0).floor());
        fx.ground.patch(ground(m.at, 0.03), size, m.turn, color);
        left > 0.0
    });
    fx.ground.brush(Style::Flat, 0.0);
    fx.light.brush(Style::Flat, 0.0);
}

fn float_texts(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    scale: Res<UiScale>,
    mut texts: Query<(
        Entity,
        &mut FloatingText,
        &mut Node,
        &mut TextColor,
        &mut TextFont,
        &mut Visibility,
        &ComputedNode,
    )>,
) {
    let dt = time.delta_secs();
    for (e, mut f, mut node, mut color, mut font, mut visible, computed) in &mut texts {
        f.age += dt;
        if f.age >= f.life {
            commands.entity(e).despawn();
            continue;
        }
        let drift = f.drift * dt;
        f.at += drift;
        f.drift.y *= 1.0 - dt * 2.0;
        // Pops in large, settles, then fades.
        f.pop = (f.pop - dt * 7.0).max(0.0);
        font.font_size = FontSize::Px((f.size * (1.0 + f.pop * 0.5)).round());
        let t = f.age / f.life;
        color.0.set_alpha(((1.0 - t) * 2.5).min(1.0));
        if let Ok(p) = camera.0.world_to_viewport(camera.1, f.at) {
            let half = computed.size() * computed.inverse_scale_factor() * 0.5;
            node.left = px(p.x / scale.0 - half.x);
            node.top = px(p.y / scale.0 - half.y);
            *visible = Visibility::Inherited;
        } else {
            *visible = Visibility::Hidden;
        }
    }
}

fn fade_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight)>,
) {
    for (e, mut f, mut light) in &mut flashes {
        f.age += time.delta_secs();
        let left = 1.0 - f.age / f.life;
        if left <= 0.0 {
            commands.entity(e).despawn();
        } else {
            light.intensity = f.power * left * left;
        }
    }
}

fn simulate(time: Res<Time>, mut fx: ResMut<Fx>) {
    let dt = time.delta_secs().min(0.05);
    let advance = |list: &mut Vec<Particle>| {
        list.retain_mut(|p| {
            p.age += dt;
            p.velocity.y -= p.gravity * dt;
            p.velocity *= 1.0 - (p.drag * dt).min(1.0);
            p.pos += p.velocity * dt;
            if p.pos.y < 0.03 {
                p.pos.y = 0.03;
                p.velocity.y *= -0.3;
            }
            p.size = (p.size + p.grow * dt).max(0.0);
            p.age < p.life
        });
    };
    let fx = &mut *fx;
    advance(&mut fx.glow);
    advance(&mut fx.smoke);
}

fn submit(
    fx: Res<Fx>,
    layers: Query<(&Layer, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut scratch: Local<Canvas>,
) {
    for (layer, handle) in &layers {
        let Some(mut mesh) = meshes.get_mut(&handle.0) else { continue };
        let particles = match layer {
            Layer::Glow => &fx.glow,
            Layer::Smoke => &fx.smoke,
            Layer::Ground => {
                fx.ground.upload(&mut mesh);
                continue;
            }
            Layer::Overlay => {
                fx.overlay.upload(&mut mesh);
                continue;
            }
            Layer::Light => {
                fx.light.upload(&mut mesh);
                continue;
            }
        };
        scratch.clear();
        for p in particles {
            let t = p.age / p.life;
            // Quick fade in, long fade out.
            let fade = if p.style == Style::Flame { (1.0 - t).sqrt() } else { 1.0 - t };
            let alpha = p.color.alpha * (t * 8.0 + 0.2).min(1.0) * fade;
            let mut c = p.color.with_alpha(alpha);
            // Anything hot cools from yellow through orange to red.
            if p.style != Style::Smoke && c.red > c.green && c.green > c.blue {
                c.green *= 1.25 - 0.8 * t;
            }
            let (mut r, mut u) = (fx.right * p.size, fx.up * p.size);
            if p.style == Style::Flame {
                (r, u) = (r * 1.45, u * 1.75);
            }
            // Fast sparks smear along their path instead of flying as dots.
            let flat = Vec2::new(p.velocity.dot(fx.right), p.velocity.dot(fx.up));
            let speed = flat.length();
            if p.gravity > 0.0 && speed > 0.8 {
                let d = flat / speed;
                let along = fx.right * d.x + fx.up * d.y;
                let across = fx.right * -d.y + fx.up * d.x;
                r = along * (p.size * 0.8 + speed * 0.04);
                u = across * p.size * 0.32;
            }
            scratch.brush(p.style, p.seed + t.min(0.999));
            scratch.quad([p.pos - r + u, p.pos + r + u, p.pos + r - u, p.pos - r - u], [c; 4]);
        }
        scratch.upload(&mut mesh);
    }
}

/// Continuous particles for a status on an actor.
pub fn status_particles(fx: &mut Fx, mask: u16, at: Vec3, height: f32, rate: f32) {
    for s in Status::ALL {
        if mask & s.bit() == 0 || !fx.chance(rate) {
            continue;
        }
        let c = palette::status(s);
        let off = fx.random_in_disc(0.35) + Vec3::Y * height * 0.5;
        let p = match s {
            Status::Burning => Particle { size: 0.3, ..Particle::flame(at + off * 0.9) },
            Status::Poisoned => {
                fx.smoke(Particle::puff(at + off, 0.3, LinearRgba::new(0.075, 0.10, 0.018, 0.4), 0.22));
                continue;
            }
            Status::Shocked => Particle {
                scatter: 2.0,
                ..Particle::new(at + off, LinearRgba::new(2.0, 1.6, 3.6, 0.9), 0.1, 0.18)
            },
            Status::Chilled | Status::Frozen => {
                let mist = LinearRgba::new(0.06, 0.08, 0.09, 0.26);
                fx.smoke(Particle { gravity: 0.5, ..Particle::puff(at + off, 0.25, mist, 0.26) });
                continue;
            }
            // Drawn whole, not as sparks. See `markers::dazed`.
            Status::Staggered => continue,
            Status::Stunned => {
                // Flies. They know before anybody.
                let a = fx.clock * 9.0 + at.x * 3.0;
                let around =
                    Vec3::new(a.sin() * 0.35, height + 0.12 + (a * 1.7).sin() * 0.12, (a * 1.3).cos() * 0.35);
                fx.smoke(Particle {
                    scatter: 0.8,
                    ..Particle::new(at + around, LinearRgba::new(0.004, 0.004, 0.005, 1.0), 0.035, 0.35)
                });
                continue;
            }
            Status::Soaked | Status::Oiled | Status::Bleeding => {
                let drip = Particle {
                    gravity: 7.0,
                    ..Particle::new(at + off, LinearRgba::new(c.red, c.green, c.blue, 0.85), 0.08, 0.5)
                };
                if fx.chance(0.4) {
                    fx.smoke(drip);
                }
                continue;
            }
        };
        fx.glow(p);
    }
}
