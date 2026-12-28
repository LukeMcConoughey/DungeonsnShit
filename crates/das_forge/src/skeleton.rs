//! The bones everything is hung on. The motion was made for a toy with a big
//! head and short legs; here it is given the reach of a grown, underfed adult.

use das_art::{Clip, Joint, pose::SLIDE_UNIT};
use glam::{Mat4, Quat, Vec3};
use std::sync::LazyLock;

static MOTION: &[u8] = include_bytes!("../../../assets/motion.bin");

pub struct Skeleton {
    pub joints: Vec<Joint>,
    pub clips: Vec<Clip>,
    /// Each joint's own line, for deciding which one moves a point.
    lines: Vec<(Vec3, Vec3)>,
}

pub static SKELETON: LazyLock<Skeleton> = LazyLock::new(build);

/// Hips move this much more than they did in the original.
const STRIDE: f32 = 2.02;

/// Offset from the parent, in the parent's own directions.
fn place(name: &str) -> Option<Vec3> {
    let side = if name.ends_with(".r") { -1.0 } else { 1.0 };
    let at = |x: f32, y: f32, z: f32| Some(Vec3::new(x, y, z));
    match name.split('.').next().unwrap_or_default() {
        "hips" => at(0.0, 1.0, 0.0),
        "spine" => at(0.0, 0.15, 0.0),
        "chest" => at(0.0, 0.23, 0.0),
        "upperarm" => at(0.185 * side, 0.165, 0.0),
        "lowerarm" => at(0.0, 0.30, 0.0),
        "wrist" => at(0.0, 0.275, 0.0),
        "hand" => at(0.0, 0.05, 0.0),
        "handslot" => at(0.0, 0.055, -0.035),
        "head" => at(0.0, 0.275, 0.0),
        "upperleg" => at(0.10 * side, 0.03, 0.0),
        "lowerleg" => at(0.0, 0.46, 0.0),
        "foot" => at(0.0, 0.43, 0.0),
        "toes" => at(0.0, 0.17, 0.0),
        _ => None,
    }
}

/// Bones the original never had. They swing by themselves.
const LOOSE: [(&str, &str, Vec3); 7] = [
    ("cloak.a", "chest", Vec3::new(0.0, 0.14, -0.15)),
    ("cloak.b", "cloak.a", Vec3::new(0.0, -0.42, -0.02)),
    ("cloak.c", "cloak.b", Vec3::new(0.0, -0.42, -0.02)),
    ("skirt.f", "hips", Vec3::new(0.0, 0.0, 0.12)),
    ("skirt.b", "hips", Vec3::new(0.0, 0.0, -0.12)),
    ("jaw", "head", Vec3::new(0.0, 0.06, 0.02)),
    ("hood", "head", Vec3::new(0.0, 0.12, -0.08)),
];

fn build() -> Skeleton {
    let (old, clips): (Vec<Joint>, Vec<Clip>) =
        bitcode::decode(MOTION).expect("assets/motion.bin was written by this project");
    let mut joints: Vec<Joint> = Vec::new();
    let mut world: Vec<Mat4> = Vec::new();
    let mut push = |name: String, parent: Option<usize>, at: Vec3, turn: Quat| {
        let above = parent.map_or(Mat4::IDENTITY, |p| world[p]);
        let here = above * Mat4::from_rotation_translation(turn, at);
        world.push(here);
        joints.push(Joint {
            name,
            parent: parent.map(|p| p as u8),
            at: at.to_array(),
            turn: turn.to_array(),
            inverse_bind: here.inverse().to_cols_array(),
        });
    };
    for j in &old {
        push(j.name.clone(), j.parent.map(usize::from), place(&j.name).unwrap_or(j.at()), j.turn());
    }
    for (name, parent, at) in LOOSE {
        let known: Vec<&str> = old.iter().map(|j| j.name.as_str()).chain(LOOSE.iter().map(|l| l.0)).collect();
        let parent = known.iter().position(|n| *n == parent);
        push(name.to_owned(), parent, at, Quat::IDENTITY);
    }
    let clips = clips.into_iter().map(|c| retarget(c, &old, &joints)).collect();
    let point = |i: usize| world[i].w_axis.truncate();
    let lines = (0..joints.len())
        .map(|i| {
            let a = point(i);
            let end = match joints[i].name.as_str() {
                "head" => a + Vec3::Y * 0.24,
                "chest" => a + Vec3::Y * 0.2,
                "cloak.c" => a - Vec3::Y * 0.45,
                "skirt.f" | "skirt.b" => a - Vec3::Y * 0.9,
                "jaw" => a + Vec3::Z * 0.1,
                "hood" => a + Vec3::Y * 0.1,
                "hips" => a + Vec3::Y * 0.12,
                n if n.starts_with("toes") => a + Vec3::Z * 0.08,
                n if n.starts_with("hand.") => a + Vec3::X * 0.1 * a.x.signum(),
                _ => (0..joints.len())
                    .find(|c| {
                        joints[*c].parent == Some(i as u8) && !LOOSE.iter().any(|l| l.0 == joints[*c].name)
                    })
                    .map_or(a, point),
            };
            (a, end)
        })
        .collect();
    Skeleton { joints, clips, lines }
}

fn retarget(c: Clip, old: &[Joint], new: &[Joint]) -> Clip {
    let was = old.len();
    let mut out = Clip { name: c.name, seconds: c.seconds, frames: c.frames, ..Clip::default() };
    for f in 0..usize::from(c.frames) {
        for (j, joint) in new.iter().enumerate() {
            if j >= was {
                out.turns.push([0, 0, 0, i16::MAX]);
                out.slides.push(joint.at.map(|v| (v / SLIDE_UNIT).round() as i16));
                continue;
            }
            out.turns.push(c.turns[f * was + j]);
            let slide = Vec3::from(c.slides[f * was + j].map(|v| f32::from(v) * SLIDE_UNIT));
            let moved = slide - old[j].at();
            let by = if joint.name == "hips" || joint.name == "root" { STRIDE } else { 1.0 };
            let at = joint.at() + moved * by;
            out.slides.push(at.to_array().map(|v| (v / SLIDE_UNIT).round().clamp(-32767.0, 32767.0) as i16));
        }
    }
    out
}

impl Skeleton {
    pub fn joint(&self, name: &str) -> usize {
        self.joints.iter().position(|j| j.name == name).unwrap_or_else(|| panic!("no bone called {name}"))
    }

    /// Where a bone starts, in the pose everything is sculpted in.
    pub fn point(&self, name: &str) -> Vec3 {
        self.lines[self.joint(name)].0
    }

    /// Which of these bones move a point, and how much.
    pub fn hold(&self, bones: &[usize], p: Vec3) -> ([u8; 4], [u8; 4]) {
        let mut near: Vec<(f32, usize)> = bones
            .iter()
            .map(|b| {
                let (a, e) = self.lines[*b];
                let ab = e - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let d = p.distance(a + ab * t);
                (1.0 / (d * d + 2e-4).powi(3), *b)
            })
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        near.truncate(4);
        let sum: f32 = near.iter().map(|n| n.0).sum();
        let (mut joints, mut weights) = ([0u8; 4], [0u8; 4]);
        for (i, (w, b)) in near.into_iter().enumerate() {
            joints[i] = b as u8;
            weights[i] = (w / sum * 255.0).round() as u8;
        }
        (joints, weights)
    }
}
