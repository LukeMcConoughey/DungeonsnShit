//! Turns keys and mouse into intent. Knows two schemes: direct movement with
//! mouse aim, and classic click-to-move.

use crate::{
    Screen,
    camera::MainCamera,
    menus::Panel,
    session::Session,
    settings::{Action, Bind, Settings},
};
use bevy::prelude::*;
use das_sim::{Buttons, EntityKind};
use das_worldgen::{FlowField, map::tile_of};

/// What the player wants, accumulated between ticks. Presses are latched so a
/// tap shorter than a tick still counts.
#[derive(Resource, Default)]
pub struct Intent {
    movement: Vec2,
    aim: Vec2,
    held: u8,
    latched: u8,
    pub cursor_world: Vec2,
}

impl Intent {
    pub fn take(&mut self) -> (Vec2, Vec2, u8) {
        let buttons = self.held | std::mem::take(&mut self.latched);
        (self.movement, self.aim, buttons)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Intent>().add_systems(
        RunFixedMainLoop,
        read_input
            .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
            .run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
    );
}

/// Both device states, so a bind can be a key or a button.
pub struct Devices<'a> {
    pub keys: &'a ButtonInput<KeyCode>,
    pub mouse: &'a ButtonInput<MouseButton>,
}

impl Devices<'_> {
    pub fn held(&self, b: Bind) -> bool {
        match b {
            Bind::Key(k) => self.keys.pressed(k),
            Bind::Mouse(m) => self.mouse.pressed(m),
        }
    }

    pub fn tapped(&self, b: Bind) -> bool {
        match b {
            Bind::Key(k) => self.keys.just_pressed(k),
            Bind::Mouse(m) => self.mouse.just_pressed(m),
        }
    }
}

fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    settings: Res<Settings>,
    session: Res<Session>,
    panel: Res<Panel>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut intent: ResMut<Intent>,
    mut walk: Local<(FlowField, Option<Vec2>)>,
) {
    let pos = session.client.predictor.motor.pos;
    if let Some(cursor) = window.cursor_position()
        && let Ok(ray) = camera.0.viewport_to_world(camera.1, cursor)
        // Aim at chest height, where bodies are, not at their feet.
        && let Some(d) = ray.intersect_plane(Vec3::Y * 0.6, InfinitePlane3d::new(Vec3::Y))
    {
        let p = ray.get_point(d);
        intent.cursor_world = Vec2::new(p.x, p.z);
    }
    if *panel != Panel::None {
        intent.held = 0;
        intent.latched = 0;
        intent.movement = Vec2::ZERO;
        walk.1 = None;
        return;
    }
    let devices = Devices { keys: &keys, mouse: &mouse };
    let axis = |plus, minus| {
        f32::from(u8::from(devices.held(settings.bind(plus))))
            - f32::from(u8::from(devices.held(settings.bind(minus))))
    };
    let mut movement = Vec2::new(axis(Action::Right, Action::Left), axis(Action::Down, Action::Up));
    let mut aim = intent.cursor_world - pos;
    let mut held = 0;
    let mut latched = 0;
    for (action, bit) in [
        (Action::Primary, Buttons::PRIMARY),
        (Action::Secondary, Buttons::SECONDARY),
        (Action::Skill1, Buttons::SKILL_1),
        (Action::Skill2, Buttons::SKILL_2),
        (Action::Rite, Buttons::RITE),
        (Action::Dodge, Buttons::DODGE),
        (Action::Flask, Buttons::FLASK),
        (Action::Interact, Buttons::INTERACT),
    ] {
        let bind = settings.bind(action);
        if devices.held(bind) {
            held |= bit;
        }
        if devices.tapped(bind) {
            latched |= bit;
        }
    }

    if settings.click_to_move
        && let Some(floor) = session.floor()
    {
        let primary = held & Buttons::PRIMARY != 0;
        held &= !Buttons::PRIMARY;
        latched &= !Buttons::PRIMARY;
        let prey = session.client.latest().and_then(|s| {
            s.entities
                .iter()
                .filter(|e| matches!(e.kind, EntityKind::Monster(_) | EntityKind::Barrel(_)))
                .filter(|e| e.pos().distance(intent.cursor_world) < e.radius() + 0.7)
                .min_by(|a, b| {
                    let d = |e: &das_sim::EntitySnap| e.pos().distance(intent.cursor_world);
                    d(a).total_cmp(&d(b))
                })
        });
        let stand = keys.pressed(KeyCode::ShiftLeft);
        if primary {
            if stand {
                held |= Buttons::PRIMARY;
                walk.1 = None;
            } else if let Some(prey) = prey {
                let me = session.me();
                let reach =
                    me.map_or(2.0, |m| das_sim::ai::threat_radius(session.db_ability(m.params.abilities[0])));
                aim = prey.pos() - pos;
                if aim.length() < (reach * 0.85).min(10.0) + prey.radius() && floor.map.sees(pos, prey.pos())
                {
                    held |= Buttons::PRIMARY;
                    walk.1 = None;
                } else {
                    walk.1 = Some(prey.pos());
                }
            } else {
                walk.1 = Some(intent.cursor_world);
            }
        }
        if movement != Vec2::ZERO {
            walk.1 = None;
        }
        if let Some(goal) = walk.1 {
            let gap = goal.distance(pos);
            if gap < 0.25 {
                walk.1 = None;
            } else if gap < 1.5 || floor.map.sees(pos, goal) {
                movement = (goal - pos).normalize_or_zero();
            } else {
                let tile = tile_of(goal);
                if walk.0.goal() != Some(tile) {
                    walk.0.compute(&floor.map, tile, 80);
                }
                match walk.0.direction(&floor.map, pos) {
                    Some(d) => movement = d,
                    None => walk.1 = None,
                }
            }
            if !primary && held == 0 {
                aim = movement * 3.0;
            }
        }
    }
    intent.movement = movement.clamp_length_max(1.0);
    intent.aim = aim;
    intent.held = held;
    intent.latched |= latched;
}
