//! The camera: fixed angle, soft follow, shake, and quality-dependent effects.

use crate::{
    Screen,
    session::{Content, Session},
    settings::{Quality, Settings},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion},
    post_process::{bloom::Bloom, effect_stack::Vignette},
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal},
};

#[derive(Component)]
pub struct MainCamera;

/// Trauma decays over time and shakes with its square, so small hits barely
/// register and big ones land.
#[derive(Resource, Default)]
pub struct Shake {
    trauma: f32,
    focus: Vec2,
    settled: bool,
}

impl Shake {
    pub fn add(&mut self, trauma: f32) {
        self.trauma = (self.trauma + trauma).min(1.0);
    }

    pub fn jump(&mut self) {
        self.settled = false;
    }
}

const OFFSET: Vec3 = Vec3::new(0.0, 13.4, 8.6);

pub fn plugin(app: &mut App) {
    app.init_resource::<Shake>()
        .add_systems(Startup, spawn)
        .add_systems(Update, apply_quality.run_if(resource_changed::<Settings>))
        .add_systems(PostUpdate, follow.before(TransformSystems::Propagate));
}

fn spawn(mut commands: Commands, content: Res<Content>) {
    let fog = content.biomes[0].palette.fog;
    let ambient = content.biomes[0].palette.ambient;
    let fog = Color::linear_rgb(fog[0], fog[1], fog[2]);
    // Solid rock is darker still, so rooms read as islands of light.
    commands.insert_resource(ClearColor(Color::LinearRgba(fog.to_linear() * 0.16)));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(ambient[0], ambient[1], ambient[2]),
        brightness: 95.0,
        ..default()
    });
    // A faint cold key light gives shapes an edge where no torch reaches.
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.55, 0.68, 1.0), illuminance: 420.0, ..default() },
        Transform::from_xyz(-3.0, 6.0, -5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Projection::Perspective(PerspectiveProjection { fov: 42f32.to_radians(), far: 90.0, ..default() }),
        Transform::from_translation(OFFSET).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog { color: fog, falloff: FogFalloff::Linear { start: 17.0, end: 36.0 }, ..default() },
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 1.08, exposure: 0.35, ..default() },
            ..default()
        },
        Vignette { intensity: 0.85, radius: 0.95, smoothness: 1.6, ..default() },
    ));
}

fn apply_quality(mut commands: Commands, settings: Res<Settings>, camera: Single<Entity, With<MainCamera>>) {
    let mut c = commands.entity(*camera);
    // Everything is removed first so that switching down really switches off.
    c.remove::<(Bloom, ScreenSpaceAmbientOcclusion, Fxaa)>();
    match settings.quality {
        Quality::Low => {
            c.insert(Msaa::Off);
        }
        Quality::Medium => {
            c.insert((Msaa::Off, Fxaa::default(), Bloom { intensity: 0.16, ..Bloom::NATURAL }));
        }
        Quality::High => {
            c.insert((
                Msaa::Off,
                Fxaa::default(),
                Bloom { intensity: 0.2, ..Bloom::NATURAL },
                ScreenSpaceAmbientOcclusion::default(),
            ));
        }
    }
}

fn follow(
    time: Res<Time>,
    settings: Res<Settings>,
    session: Option<Res<Session>>,
    screen: Res<State<Screen>>,
    intent: Res<crate::input::Intent>,
    mut shake: ResMut<Shake>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
) {
    if *screen.get() == Screen::Menu {
        // Eye level with the heroes behind the title.
        let sway = (time.elapsed_secs() * 0.25).sin() * 0.12;
        **camera = Transform::from_xyz(sway, 2.1, 8.1).looking_at(Vec3::new(0.0, 0.88, 0.0), Vec3::Y);
        shake.settled = false;
        return;
    }
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let (target, lead) = match &session {
        Some(s) if s.client.predictor.ready() => {
            let pos = s.hero_pos();
            // Lean towards the cursor to see further where you are aiming.
            (pos, ((intent.cursor_world - pos) * 0.12).clamp_length_max(1.6))
        }
        _ => (shake.focus, Vec2::ZERO),
    };
    let goal = target + lead;
    if shake.settled && shake.focus.distance(goal) < 12.0 {
        let k = 1.0 - (-9.0 * dt).exp();
        shake.focus = shake.focus.lerp(goal, k);
    } else {
        shake.focus = goal;
        shake.settled = true;
    }
    shake.trauma = (shake.trauma - dt * 1.7).max(0.0);
    let power = shake.trauma * shake.trauma * settings.screen_shake;
    let wobble = |f: f32, p: f32| (t * f + p).sin() * 0.6 + (t * f * 1.7 + p * 2.3).sin() * 0.4;
    let jitter = Vec3::new(wobble(47.0, 0.0), wobble(53.0, 1.3), wobble(43.0, 2.9)) * power * 0.45;
    let focus = Vec3::new(shake.focus.x, 0.0, shake.focus.y);
    **camera = Transform::from_translation(focus + OFFSET + jitter).looking_at(focus + jitter * 0.6, Vec3::Y);
    camera.rotate_local_z(wobble(39.0, 4.0) * power * 0.02);
}
