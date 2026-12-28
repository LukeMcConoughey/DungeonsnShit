//! Client-side prediction and reconciliation.

use das_rules::ContentDb;
use das_sim::{HeroMotor, HeroView, InputFrame, MotorParams, motor::MotorEvent};
use das_worldgen::TileMap;
use glam::Vec2;
use std::collections::VecDeque;

/// Inputs remembered while waiting for the server: two seconds.
const MAX_PENDING: usize = 120;
/// Corrections larger than this are teleports and shown at once.
const TELEPORT: f32 = 4.0;

#[derive(Debug, Default)]
pub struct Predictor {
    pub motor: HeroMotor,
    pub params: MotorParams,
    pending: VecDeque<InputFrame>,
    /// Remaining visual error. Fades out instead of popping.
    offset: Vec2,
    ready: bool,
    /// Largest correction so far, for diagnostics and tests.
    pub worst_correction: f32,
    pub corrections: u32,
}

impl Predictor {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Applies an input locally, right now.
    pub fn step(&mut self, input: InputFrame, db: &ContentDb, map: &TileMap, out: &mut Vec<MotorEvent>) {
        if !self.ready {
            return;
        }
        if self.pending.len() == MAX_PENDING {
            self.pending.pop_front();
        }
        self.pending.push_back(input);
        self.motor.step(&input, &self.params, db, map, out);
    }

    /// Adopts the server's state, then replays whatever it has not seen yet.
    pub fn reconcile(&mut self, view: &HeroView, db: &ContentDb, map: &TileMap) {
        let before = self.motor.pos;
        while self.pending.front().is_some_and(|i| i.seq <= view.ack) {
            self.pending.pop_front();
        }
        self.motor = view.motor.clone();
        self.params = view.params.clone();
        let mut ignored = Vec::new();
        for input in &self.pending {
            self.motor.step(input, &self.params, db, map, &mut ignored);
        }
        if !self.ready {
            self.ready = true;
            return;
        }
        let error = before - self.motor.pos;
        let size = error.length();
        if size > TELEPORT {
            self.offset = Vec2::ZERO;
        } else if size > 1e-3 {
            self.offset += error;
            self.corrections += 1;
            self.worst_correction = self.worst_correction.max(size);
        }
    }

    pub fn decay(&mut self, dt: f32) {
        self.offset *= (-14.0 * dt).exp();
    }

    /// Where to draw the hero.
    #[must_use]
    pub fn display_pos(&self) -> Vec2 {
        self.motor.pos + self.offset
    }

    pub fn unconfirmed(&self) -> impl DoubleEndedIterator<Item = &InputFrame> {
        self.pending.iter()
    }

    #[must_use]
    pub fn ready(&self) -> bool {
        self.ready
    }
}
