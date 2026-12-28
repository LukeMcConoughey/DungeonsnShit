//! Hero movement and ability timing.
//!
//! This is the one piece of simulation that runs in two places: on the server
//! as truth and on the client as prediction. It is a pure function of its
//! arguments, so replaying the same inputs always lands on the same state.

use das_rules::{
    ContentDb, TICK_DT,
    content::{RITE, SLOTS},
    effects::Shape,
};
use das_worldgen::TileMap;
use glam::Vec2;
use serde::{Deserialize, Serialize};

pub const HERO_RADIUS: f32 = 0.4;
pub const FOCUS_MAX: f32 = 100.0;
/// What a rite costs.
pub const DREAD_MAX: f32 = 100.0;
const FOCUS_REGEN: f32 = 5.0;
const DODGE_TIME: f32 = 0.34;
/// Slipping a blow this soon after starting a dodge is perfect.
const PERFECT_TIME: f32 = 0.2;
const DODGE_SPEED: f32 = 13.5;
pub const DODGE_COOLDOWN: f32 = 1.1;
const DASH_SPEED: f32 = 21.0;
const ACCELERATION: f32 = 16.0;
/// A press this long before it becomes possible still counts.
const BUFFER_TIME: f32 = 0.2;
/// How long after a swing the next one still continues the combo.
const COMBO_TIME: f32 = 0.55;

pub struct Buttons;

impl Buttons {
    pub const PRIMARY: u8 = 1;
    pub const SECONDARY: u8 = 1 << 1;
    pub const SKILL_1: u8 = 1 << 2;
    pub const SKILL_2: u8 = 1 << 3;
    pub const DODGE: u8 = 1 << 4;
    pub const FLASK: u8 = 1 << 5;
    pub const INTERACT: u8 = 1 << 6;
    pub const RITE: u8 = 1 << 7;

    /// The button for each ability slot.
    pub const SLOTS: [u8; SLOTS] = [Self::PRIMARY, Self::SECONDARY, Self::SKILL_1, Self::SKILL_2, Self::RITE];
}

/// One tick of player intent, quantized so client and server see equal values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InputFrame {
    pub seq: u32,
    pub movement: [i8; 2],
    /// Aim point relative to the hero, in centimetres.
    pub aim: [i16; 2],
    pub buttons: u8,
}

impl InputFrame {
    #[must_use]
    pub fn new(seq: u32, movement: Vec2, aim: Vec2, buttons: u8) -> Self {
        let m = movement.clamp_length_max(1.0) * 127.0;
        let a = aim.clamp(Vec2::splat(-300.0), Vec2::splat(300.0)) * 100.0;
        Self { seq, movement: [m.x as i8, m.y as i8], aim: [a.x as i16, a.y as i16], buttons }
    }

    #[must_use]
    pub fn movement(&self) -> Vec2 {
        // Clamped again: a tampered client must not outrun an honest one.
        (Vec2::new(f32::from(self.movement[0]), f32::from(self.movement[1])) / 127.0).clamp_length_max(1.0)
    }

    #[must_use]
    pub fn aim(&self) -> Vec2 {
        Vec2::new(f32::from(self.aim[0]), f32::from(self.aim[1])) / 100.0
    }

    #[must_use]
    pub fn pressed(&self, button: u8) -> bool {
        self.buttons & button != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub slot: u8,
    /// How far into the slot's combo this is.
    pub step: u8,
    pub ability: u16,
    pub elapsed: f32,
    pub fired: bool,
    pub aim: Vec2,
}

/// The follow-up waiting for its button.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Combo {
    pub slot: u8,
    pub step: u8,
    pub left: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Dash {
    pub dir: Vec2,
    pub left: f32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HeroMotor {
    pub pos: Vec2,
    pub velocity: Vec2,
    pub push: Vec2,
    pub facing: Vec2,
    pub dodge_left: f32,
    pub dodge_dir: Vec2,
    pub dodge_cooldown: f32,
    pub action: Option<Action>,
    pub combo: Option<Combo>,
    pub dash: Option<Dash>,
    pub cooldowns: [f32; SLOTS],
    pub focus: f32,
    pub dread: f32,
    pub buffered: Option<(u8, f32)>,
}

/// Everything about a hero, besides inputs, that changes how they move.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MotorParams {
    pub speed: f32,
    pub haste: f32,
    pub recovery: f32,
    pub abilities: [u16; SLOTS],
    /// Stunned, frozen, downed or otherwise out of control.
    pub disabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotorEvent {
    Dodged,
    Started { slot: u8 },
    Fired { slot: u8, ability: u16, aim: Vec2 },
}

impl HeroMotor {
    #[must_use]
    pub fn at(pos: Vec2) -> Self {
        Self { pos, facing: Vec2::Y, focus: FOCUS_MAX * 0.5, ..Self::default() }
    }

    /// Dodging and dashing heroes cannot be hit.
    #[must_use]
    pub fn evading(&self) -> bool {
        self.dodge_left > 0.06 || self.dash.is_some()
    }

    /// In the first moments of a dodge, when slipping a blow is perfect.
    #[must_use]
    pub fn sharp(&self) -> bool {
        self.dodge_left > DODGE_TIME - PERFECT_TIME
    }

    /// Advances one tick. Events are appended to `out`.
    pub fn step(
        &mut self,
        input: &InputFrame,
        params: &MotorParams,
        db: &ContentDb,
        map: &TileMap,
        out: &mut Vec<MotorEvent>,
    ) {
        let dt = TICK_DT;
        for c in &mut self.cooldowns {
            *c = (*c - dt * params.recovery).max(0.0);
        }
        self.dodge_cooldown = (self.dodge_cooldown - dt).max(0.0);
        self.focus = (self.focus + FOCUS_REGEN * dt).min(FOCUS_MAX);
        self.push *= (1.0 - 9.0 * dt).max(0.0);
        if self.push.length_squared() < 0.01 {
            self.push = Vec2::ZERO;
        }

        if params.disabled {
            if self.action.is_some_and(|a| usize::from(a.slot) == RITE && !a.fired) {
                self.dread = DREAD_MAX;
            }
            self.action = None;
            self.combo = None;
            self.dash = None;
            self.buffered = None;
            self.dodge_left = 0.0;
            self.velocity = Vec2::ZERO;
            self.pos = map.slide(self.pos, self.push * dt, HERO_RADIUS);
            return;
        }

        self.read_buttons(input, params, db, out);
        self.advance_action(input, params, db, out);

        let wish = input.movement();
        let mobility = self.action.map_or(1.0, |a| db.ability(a.ability).mobility);
        self.velocity = self.velocity.lerp(wish * params.speed * mobility, (ACCELERATION * dt).min(1.0));

        let motion = if let Some(dash) = &mut self.dash {
            let step = (DASH_SPEED * dt).min(dash.left);
            dash.left -= step;
            let motion = dash.dir * step;
            if dash.left <= 0.0 {
                self.dash = None;
            }
            motion
        } else if self.dodge_left > 0.0 {
            // Fast out of the gate, easing into the landing.
            let ease = 0.45 + 0.9 * (self.dodge_left / DODGE_TIME);
            self.dodge_left = (self.dodge_left - dt).max(0.0);
            self.facing = self.dodge_dir;
            self.dodge_dir * DODGE_SPEED * ease * dt
        } else {
            self.velocity * dt
        };
        self.pos = map.slide(self.pos, motion + self.push * dt, HERO_RADIUS);

        // Look where you walk. Attacks turn to the aim by themselves.
        if self.action.is_none()
            && self.dodge_left <= 0.0
            && self.dash.is_none()
            && let Some(dir) = wish.try_normalize()
        {
            self.facing = dir;
        }
    }

    fn read_buttons(
        &mut self,
        input: &InputFrame,
        params: &MotorParams,
        db: &ContentDb,
        out: &mut Vec<MotorEvent>,
    ) {
        if let Some((_, ttl)) = &mut self.buffered {
            *ttl -= TICK_DT;
            if *ttl <= 0.0 {
                self.buffered = None;
            }
        }
        // Later slots win: a held primary never swallows a skill press.
        for slot in (0..SLOTS as u8).rev() {
            if input.pressed(Buttons::SLOTS[usize::from(slot)]) {
                if slot > 0 || self.buffered.is_none() {
                    self.buffered = Some((slot, BUFFER_TIME));
                }
                break;
            }
        }
        // A dodge cancels any swing. Commitment comes from its cooldown.
        if input.pressed(Buttons::DODGE)
            && self.dodge_cooldown <= 0.0
            && self.dodge_left <= 0.0
            && self.dash.is_none()
        {
            let wish = input.movement();
            self.dodge_dir = if wish.length_squared() > 0.01 { wish.normalize() } else { self.facing };
            self.dodge_left = DODGE_TIME;
            self.dodge_cooldown = DODGE_COOLDOWN;
            if self.action.is_some_and(|a| usize::from(a.slot) == RITE && !a.fired) {
                // Interrupted, not spent.
                self.dread = DREAD_MAX;
            }
            self.action = None;
            out.push(MotorEvent::Dodged);
        }
        if self.action.is_some() || self.dodge_left > 0.0 || self.dash.is_some() {
            return;
        }
        self.combo = self.combo.filter(|c| c.left > 0.0).map(|c| Combo { left: c.left - TICK_DT, ..c });
        if let Some((slot, _)) = self.buffered {
            let step = self.combo.filter(|c| c.slot == slot).map_or(0, |c| c.step);
            let id = db.combo(params.abilities[slot as usize], step);
            let ability = db.ability(id);
            let rite = usize::from(slot) == RITE;
            let paid = if rite { self.dread >= DREAD_MAX } else { self.focus >= ability.cost as f32 };
            if self.cooldowns[slot as usize] <= 0.0 && paid {
                if rite {
                    self.dread = 0.0;
                }
                self.buffered = None;
                self.focus -= ability.cost.max(0) as f32;
                self.cooldowns[slot as usize] = ability.cooldown;
                self.action =
                    Some(Action { slot, step, ability: id, elapsed: 0.0, fired: false, aim: input.aim() });
                out.push(MotorEvent::Started { slot });
            }
        }
    }

    fn advance_action(
        &mut self,
        input: &InputFrame,
        params: &MotorParams,
        db: &ContentDb,
        out: &mut Vec<MotorEvent>,
    ) {
        let Some(mut action) = self.action else { return };
        let ability = db.ability(action.ability);
        action.elapsed += TICK_DT * params.haste;
        if !action.fired {
            // Aim stays live through the windup so shots go where you point.
            action.aim = input.aim();
            if action.aim.length_squared() > 0.04 {
                self.facing = action.aim.normalize();
            }
        }
        if !action.fired && action.elapsed >= ability.windup {
            action.fired = true;
            if let Shape::Dash { distance, .. } = ability.shape {
                self.dash = Some(Dash { dir: self.facing, left: distance });
            }
            out.push(MotorEvent::Fired { slot: action.slot, ability: action.ability, aim: action.aim });
        }
        let done = action.elapsed >= ability.windup + ability.recover;
        if done && ability.chain.is_some() {
            self.combo = Some(Combo { slot: action.slot, step: action.step + 1, left: COMBO_TIME });
        } else if done && self.combo.is_some_and(|c| c.slot == action.slot) {
            self.combo = None;
        }
        self.action = (!done).then_some(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_worldgen::Tile;
    use glam::IVec2;
    use proptest::prelude::*;
    use std::sync::LazyLock;

    static DB: LazyLock<ContentDb> =
        LazyLock::new(|| ContentDb::embedded().unwrap_or_else(|e| panic!("{e}")));

    fn arena() -> TileMap {
        let mut m = TileMap::new(40, 40);
        for y in 1..39 {
            for x in 1..39 {
                m.set(IVec2::new(x, y), Tile::Floor);
            }
        }
        m
    }

    fn params() -> MotorParams {
        MotorParams {
            speed: 5.0,
            haste: 1.0,
            recovery: 1.0,
            abilities: DB.archetypes[0].abilities.each_ref().map(|a| a.id),
            disabled: false,
        }
    }

    #[test]
    fn skill_pressed_during_a_swing_is_buffered() {
        let (map, p) = (arena(), params());
        let mut m = HeroMotor::at(Vec2::splat(20.0));
        m.focus = FOCUS_MAX;
        let mut out = Vec::new();
        m.step(&InputFrame::new(1, Vec2::ZERO, Vec2::X, Buttons::PRIMARY), &p, &DB, &map, &mut out);
        assert_eq!(out, [MotorEvent::Started { slot: 0 }]);
        out.clear();
        for i in 0..40 {
            // Tap the skill once, a few ticks before the swing ends.
            let b = if i == 14 { Buttons::SECONDARY } else { 0 };
            m.step(&InputFrame::new(2 + i, Vec2::ZERO, Vec2::X, b), &p, &DB, &map, &mut out);
        }
        assert!(out.contains(&MotorEvent::Started { slot: 1 }), "{out:?}");
    }

    #[test]
    fn a_tampered_input_is_no_faster() {
        let (map, p) = (arena(), params());
        let mut m = HeroMotor::at(Vec2::splat(5.0));
        let cheat = InputFrame { seq: 0, movement: [127, 127], aim: [0, 0], buttons: 0 };
        for _ in 0..60 {
            m.step(&cheat, &p, &DB, &map, &mut Vec::new());
        }
        assert!(m.pos.distance(Vec2::splat(5.0)) <= p.speed + 0.01);
    }

    #[test]
    fn held_attacks_run_through_the_combo_and_start_again() {
        let (map, p) = (arena(), params());
        let mut m = HeroMotor::at(Vec2::splat(20.0));
        let mut fired = Vec::new();
        for i in 0..200 {
            let mut out = Vec::new();
            m.step(&InputFrame::new(i, Vec2::ZERO, Vec2::X, Buttons::PRIMARY), &p, &DB, &map, &mut out);
            fired.extend(out.iter().filter_map(|e| match e {
                MotorEvent::Fired { ability, .. } => Some(*ability),
                _ => None,
            }));
        }
        let first = p.abilities[0];
        assert_eq!(fired[..4], [first, DB.combo(first, 1), DB.combo(first, 2), first]);
        assert!(DB.ability(fired[2]).finisher);
    }

    #[test]
    fn walking_faces_the_way_you_go_and_attacks_face_the_aim() {
        let (map, p) = (arena(), params());
        let mut m = HeroMotor::at(Vec2::splat(20.0));
        let step = |m: &mut HeroMotor, movement: Vec2, buttons| {
            m.step(&InputFrame::new(0, movement, Vec2::X * 5.0, buttons), &p, &DB, &map, &mut Vec::new());
        };
        for way in [Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y, Vec2::ONE.normalize()] {
            step(&mut m, way, 0);
            assert!(m.facing.dot(way) > 0.99, "walking {way}, facing {}", m.facing);
            step(&mut m, Vec2::ZERO, 0);
            assert!(m.facing.dot(way) > 0.99, "stopping does not turn you");
        }
        step(&mut m, Vec2::NEG_X, Buttons::PRIMARY);
        assert!(m.facing.dot(Vec2::X) > 0.99, "a blow goes where you point");
    }

    #[test]
    fn a_rite_waits_for_full_dread_and_spends_it() {
        let (map, p) = (arena(), params());
        let mut m = HeroMotor::at(Vec2::splat(20.0));
        let press = |m: &mut HeroMotor| {
            let mut out = Vec::new();
            for i in 0..90 {
                let b = if i == 0 { Buttons::RITE } else { 0 };
                m.step(&InputFrame::new(i, Vec2::ZERO, Vec2::X, b), &p, &DB, &map, &mut out);
            }
            out.iter().any(|e| matches!(e, MotorEvent::Fired { slot: 4, .. }))
        };
        m.dread = DREAD_MAX - 1.0;
        assert!(!press(&mut m), "one short is not enough");
        m.dread = DREAD_MAX;
        assert!(press(&mut m));
        assert!(m.dread < 1.0);
    }

    proptest! {
        #[test]
        fn replay_is_exact(inputs in prop::collection::vec((any::<[i8; 2]>(), any::<[i16; 2]>(), any::<u8>()), 1..200)) {
            let (map, p) = (arena(), params());
            let run = || {
                let mut m = HeroMotor::at(Vec2::splat(20.0));
                for (i, (movement, aim, buttons)) in inputs.iter().enumerate() {
                    let f = InputFrame { seq: i as u32, movement: *movement, aim: *aim, buttons: *buttons };
                    m.step(&f, &p, &DB, &map, &mut Vec::new());
                }
                m
            };
            let a = run();
            prop_assert_eq!(&a, &run());
            prop_assert!(!map.blocked(a.pos, HERO_RADIUS - 0.02));
            prop_assert!(a.focus >= 0.0 && a.focus <= FOCUS_MAX);
        }
    }
}
