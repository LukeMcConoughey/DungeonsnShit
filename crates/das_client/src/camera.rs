//! The camera: fixed angle, soft follow, shake, and quality-dependent effects.

use crate::{
    Screen,
    session::{Content, Session},
    settings::{Quality, Settings},
};
use bevy::{
    anti_alias::{fxaa::Fxaa, smaa::Smaa},
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    light::{EnvironmentMapLight, FogVolume, VolumetricFog},
    pbr::{ContactShadows, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion},
    post_process::{
        bloom::Bloom,
        effect_stack::{ChromaticAberration, Vignette},
    },
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};

/// Mist that gathers around whatever the camera looks at.
#[derive(Component)]
struct Mist;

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

    /// How far off its mark the camera is this frame. Dies down by itself.
    pub fn sway(&mut self, t: f32, dt: f32, strength: f32) -> Vec3 {
        self.trauma = (self.trauma - dt * 1.7).max(0.0);
        let power = self.trauma * self.trauma * strength;
        let wobble = |f: f32, p: f32| (t * f + p).sin() * 0.6 + (t * f * 1.7 + p * 2.3).sin() * 0.4;
        Vec3::new(wobble(47.0, 0.0), wobble(53.0, 1.3), wobble(43.0, 2.9)) * power * 0.6
    }

    pub fn jump(&mut self) {
        self.settled = false;
    }
}

const FOV: f32 = 38.0;
const OFFSET: Vec3 = Vec3::new(0.0, 10.9, 8.7);

pub fn plugin(app: &mut App) {
    app.init_resource::<Shake>()
        .add_systems(Startup, spawn)
        .add_systems(Update, apply_quality.run_if(resource_changed::<Settings>))
        .add_systems(Update, mood.run_if(resource_changed::<Settings>.or_else(state_changed::<Screen>)))
        .add_systems(
            PostUpdate,
            follow.run_if(not(in_state(Screen::Keep))).before(TransformSystems::Propagate),
        );
}

/// The one light that comes from nowhere.
#[derive(Component)]
struct Moon;

/// A Keeper has to see everything at once. A hero does not get to.
fn mood(
    screen: Res<State<Screen>>,
    settings: Res<Settings>,
    camera: Single<
        (&mut DistanceFog, &mut EnvironmentMapLight, &mut ColorGrading, &mut Vignette),
        With<MainCamera>,
    >,
    moon: Single<(&mut DirectionalLight, &mut Transform), With<Moon>>,
    mut mist: Query<&mut Visibility, With<Mist>>,
    grasp: Res<crate::keeper::hand::Grasp>,
    reign: Option<Res<crate::keeper::Reign>>,
    library: Option<Res<crate::library::Library>>,
    mut stones: ResMut<Assets<crate::materials::StoneMaterial>>,
) {
    let (mut fog, mut sky, mut grading, mut vignette) = camera.into_inner();
    let (mut light, mut from) = moon.into_inner();
    let keeping = *screen.get() == Screen::Keep;
    for mut m in &mut mist {
        *m = if keeping { Visibility::Hidden } else { Visibility::Inherited };
    }
    // Every land has its own stone and its own fire.
    let air = crate::keeper::air::of(reign.filter(|_| keeping).map_or(0, |r| r.keep.charter.land));
    if let Some(l) = library {
        for (h, cast) in [(&l.yard, air.stone), (&l.wild, air.wild)] {
            if let Some(mut m) = stones.get_mut(h) {
                m.extension.look.cast = cast;
                m.extension.look.moss = air.film;
                m.extension.look.look.y = air.damp;
            }
        }
    }
    if keeping {
        fog.falloff = FogFalloff::Linear { start: 34.0, end: 70.0 };
        sky.intensity = 430.0;
        grading.global.exposure = 1.0 - grasp.gloom * 1.5;
        grading.global.post_saturation = 1.18;
        vignette.intensity = 0.45 + grasp.gloom * 0.4;
        light.color = air.moon;
        light.illuminance = air.power;
        light.shadow_maps_enabled = settings.shadows && settings.quality != Quality::Low;
        *from = Transform::from_xyz(-3.4, 8.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y);
    } else {
        fog.falloff = FogFalloff::Linear { start: 23.0, end: 46.0 };
        sky.intensity = 540.0;
        grading.global.exposure = 1.35;
        grading.global.post_saturation = 1.18;
        vignette.intensity = 0.55;
        light.color = Color::srgb(0.76, 0.84, 0.96);
        light.illuminance = 2300.0;
        light.shadow_maps_enabled = settings.shadows && settings.quality != Quality::Low;
        *from = Transform::from_xyz(-3.4, 8.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y);
    }
}

fn spawn(mut commands: Commands, content: Res<Content>, mut images: ResMut<Assets<Image>>) {
    let fog = content.biomes[0].palette.fog;
    let ambient = content.biomes[0].palette.ambient;
    let fog = Color::linear_rgb(fog[0], fog[1], fog[2]);
    // Solid rock is darker still, so rooms read as islands of light.
    commands.insert_resource(ClearColor(Color::LinearRgba(fog.to_linear() * 0.16)));
    commands.insert_resource(GlobalAmbientLight::NONE);
    // A faint cold key light gives shapes an edge where no torch reaches.
    commands.spawn((
        Moon,
        DirectionalLight { color: Color::srgb(0.55, 0.74, 0.80), illuminance: 620.0, ..default() },
        Transform::from_xyz(-3.0, 6.0, -5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mist,
        FogVolume {
            fog_color: Color::srgb(0.74, 0.82, 0.80),
            density_factor: 0.005,
            absorption: 0.12,
            scattering: 0.55,
            scattering_asymmetry: 0.2,
            ..default()
        },
        Transform::from_scale(Vec3::new(30.0, 4.5, 26.0)),
    ));
    let sky = Color::srgb(ambient[0], ambient[1], ambient[2]);
    let section = |saturation, contrast, gain, lift| ColorGradingSection {
        saturation,
        contrast,
        gain,
        lift,
        ..default()
    };
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Projection::Perspective(PerspectiveProjection { fov: FOV.to_radians(), far: 90.0, ..default() }),
        Transform::from_translation(OFFSET).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog { color: fog, falloff: FogFalloff::Linear { start: 16.0, end: 36.0 }, ..default() },
        // Cold from above, a little warmth thrown back by the floor.
        EnvironmentMapLight::hemispherical_gradient(
            &mut images,
            sky,
            Color::srgb(0.13, 0.18, 0.18),
            Color::srgb(0.20, 0.13, 0.09),
        )
        .with_intensity(330.0),
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 0.98, exposure: 0.62, ..default() },
            shadows: section(1.0, 1.0, 1.0, 0.0),
            midtones: section(1.05, 1.06, 1.02, 0.0),
            highlights: section(1.05, 1.0, 1.04, 0.0),
        },
        Vignette { intensity: 0.8, radius: 0.9, smoothness: 1.8, ..default() },
        ChromaticAberration { intensity: 0.0, ..default() },
    ));
}

fn apply_quality(mut commands: Commands, settings: Res<Settings>, camera: Single<Entity, With<MainCamera>>) {
    let mut c = commands.entity(*camera);
    // Everything is removed first so that switching down really switches off.
    c.remove::<(Bloom, ScreenSpaceAmbientOcclusion, Fxaa, Smaa, ContactShadows, VolumetricFog)>();
    match settings.quality {
        Quality::Low => {
            c.insert(Msaa::Off);
        }
        Quality::Medium => {
            c.insert((Msaa::Off, Fxaa::default()));
        }
        Quality::High => {
            c.insert((
                Msaa::Off,
                Smaa::default(),
                VolumetricFog { ambient_intensity: 0.0, step_count: 28, jitter: 0.3, ..default() },
            ));
            if settings.occlusion {
                c.insert(ScreenSpaceAmbientOcclusion::default());
            }
            if settings.shadows {
                c.insert(ContactShadows::default());
            }
        }
    }
    if settings.bloom && settings.quality != Quality::Low {
        c.insert(Bloom { intensity: 0.2, ..Bloom::NATURAL });
    }
}

fn follow(
    time: Res<Time>,
    settings: Res<Settings>,
    session: Option<Res<Session>>,
    screen: Res<State<Screen>>,
    panel: Res<crate::menus::Panel>,
    intent: Res<crate::input::Intent>,
    mut shake: ResMut<Shake>,
    camera: Single<(&mut Transform, &mut Projection, &mut ChromaticAberration), With<MainCamera>>,
    mut mist: Query<&mut Transform, (With<Mist>, Without<MainCamera>)>,
) {
    let (mut camera, mut projection, mut fringe) = camera.into_inner();
    if *screen.get() == Screen::Menu {
        let sway = (time.elapsed_secs() * 0.25).sin() * 0.12;
        if *panel != crate::menus::Panel::Raid {
            // The heart stands to the right, clear of the words.
            let from = Vec3::new(-2.1 + sway * 2.0, 2.3, 9.4);
            *camera = Transform::from_translation(crate::title::HEARTH + from)
                .looking_at(crate::title::HEARTH + Vec3::new(-2.3, 1.75, 0.0), Vec3::Y);
            for mut m in &mut mist {
                m.translation = crate::title::HEARTH + Vec3::Y * 1.2;
            }
            fringe.intensity = 0.0;
            shake.settled = false;
            return;
        }
        // Eye level with the heroes.
        *camera = Transform::from_xyz(sway, 1.35, 7.3).looking_at(Vec3::new(0.0, 0.42, 0.0), Vec3::Y);
        for mut m in &mut mist {
            m.translation = Vec3::new(0.0, 1.2, 0.0);
        }
        fringe.intensity = 0.0;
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
    *camera = Transform::from_translation(focus + OFFSET + jitter).looking_at(focus + jitter * 0.6, Vec3::Y);
    camera.rotate_local_z(wobble(39.0, 4.0) * power * 0.02);
    // Big hits push the lens in and split the light at its edges.
    fringe.intensity = power * 0.05;
    if let Projection::Perspective(p) = &mut *projection {
        p.fov = (FOV - 2.2 * power).to_radians();
    }
    for mut m in &mut mist {
        m.translation = focus + Vec3::Y * 1.2;
    }
}
