//! Sampling and blending animation, without knowing anything about rendering.

use crate::{Clip, Pack};
use glam::{Quat, Vec3};

/// Slides are stored as whole ten-thousandths of a metre.
pub const SLIDE_UNIT: f32 = 1.0e-4;

/// Rotation and offset of every joint, relative to its parent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pose {
    pub turns: Vec<Quat>,
    pub slides: Vec<Vec3>,
}

impl Pose {
    pub fn rest(pack: &Pack) -> Self {
        Self {
            turns: pack.joints.iter().map(super::Joint::turn).collect(),
            slides: pack.joints.iter().map(super::Joint::at).collect(),
        }
    }

    /// Moves towards `other`. `weight` is asked for each joint, which is how
    /// an attack can own the arms while the legs keep running.
    pub fn blend(&mut self, other: &Self, weight: impl Fn(usize) -> f32) {
        for i in 0..self.turns.len().min(other.turns.len()) {
            let w = weight(i).clamp(0.0, 1.0);
            if w <= 0.0 {
                continue;
            }
            self.turns[i] = nlerp(self.turns[i], other.turns[i], w);
            self.slides[i] = self.slides[i].lerp(other.slides[i], w);
        }
    }
}

fn nlerp(a: Quat, b: Quat, t: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - t) + b * t).normalize()
}

impl Clip {
    /// Samples at `seconds`, wrapping when `looped` and holding the ends otherwise.
    pub fn sample(&self, seconds: f32, looped: bool, out: &mut Pose) {
        let frames = usize::from(self.frames);
        if frames == 0 {
            return;
        }
        let count = self.turns.len() / frames;
        let last = (frames - 1) as f32;
        let mut at = if self.seconds > 0.0 { seconds / self.seconds } else { 0.0 };
        at = if looped { at.rem_euclid(1.0) } else { at.clamp(0.0, 1.0) } * last;
        let (a, t) = ((at as usize).min(frames - 1), at.fract());
        let b = (a + 1).min(frames - 1);
        out.turns.resize(count, Quat::IDENTITY);
        out.slides.resize(count, Vec3::ZERO);
        for j in 0..count {
            let (p, q) = (a * count + j, b * count + j);
            out.turns[j] = nlerp(turn(self.turns[p]), turn(self.turns[q]), t);
            out.slides[j] = slide(self.slides[p]).lerp(slide(self.slides[q]), t);
        }
    }
}

fn turn(q: [i16; 4]) -> Quat {
    let [x, y, z, w] = q.map(|c| f32::from(c) / f32::from(i16::MAX));
    Quat::from_xyzw(x, y, z, w)
}

fn slide(v: [i16; 3]) -> Vec3 {
    Vec3::from(v.map(|c| f32::from(c) * SLIDE_UNIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Clip {
        let quarter = Quat::from_rotation_y(1.0).to_array().map(|c| (c * f32::from(i16::MAX)) as i16);
        Clip {
            name: "turn".into(),
            seconds: 1.0,
            frames: 2,
            turns: vec![[0, 0, 0, i16::MAX], quarter],
            slides: vec![[0; 3], [10_000, 0, 0]],
        }
    }

    #[test]
    fn samples_between_frames() {
        let mut p = Pose::default();
        clip().sample(0.5, false, &mut p);
        assert!((p.slides[0].x - 0.5).abs() < 1e-3);
        assert!((p.turns[0].angle_between(Quat::from_rotation_y(0.5))) < 1e-2);
    }

    #[test]
    fn holds_or_wraps_past_the_end() {
        let (mut held, mut wrapped) = (Pose::default(), Pose::default());
        clip().sample(1.25, false, &mut held);
        clip().sample(1.25, true, &mut wrapped);
        assert!((held.slides[0].x - 1.0).abs() < 1e-3);
        assert!((wrapped.slides[0].x - 0.25).abs() < 1e-3);
    }

    #[test]
    fn blending_respects_the_mask() {
        let mut a = Pose { turns: vec![Quat::IDENTITY; 2], slides: vec![Vec3::ZERO; 2] };
        let b = Pose { turns: vec![Quat::from_rotation_x(1.0); 2], slides: vec![Vec3::ONE; 2] };
        a.blend(&b, |i| if i == 1 { 1.0 } else { 0.0 });
        assert_eq!(a.slides, vec![Vec3::ZERO, Vec3::ONE]);
        assert_eq!(a.turns[0], Quat::IDENTITY);
    }
}
