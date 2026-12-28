//! A small painter, to look at work without starting the game.

use crate::skeleton::SKELETON;
use das_art::{Matter, Shape, pose::Pose};
use glam::{Mat4, Vec2, Vec3};

/// Moves a figure into a clip's pose.
pub fn pose(shape: &mut Shape, clip: &str, seconds: f32) {
    let Some(clip) = SKELETON.clips.iter().find(|c| c.name == clip) else { return };
    let mut p = Pose::default();
    clip.sample(seconds, false, &mut p);
    let mut world: Vec<Mat4> = Vec::new();
    for (i, j) in SKELETON.joints.iter().enumerate() {
        let above = j.parent.map_or(Mat4::IDENTITY, |q| world[usize::from(q)]);
        world.push(above * Mat4::from_rotation_translation(p.turns[i], p.slides[i]));
    }
    let skin: Vec<Mat4> = world.iter().zip(&SKELETON.joints).map(|(w, j)| *w * j.inverse_bind()).collect();
    for i in 0..shape.positions.len() {
        let (mut at, mut n) = (Vec3::ZERO, Vec3::ZERO);
        for k in 0..4 {
            let w = f32::from(shape.weights[i][k]) / 255.0;
            let m = skin[usize::from(shape.joints[i][k])];
            at += m.transform_point3(Vec3::from(shape.positions[i])) * w;
            n += m.transform_vector3(Vec3::from(shape.normals[i])) * w;
        }
        shape.positions[i] = at.to_array();
        shape.normals[i] = n.normalize_or_zero().to_array();
    }
}

/// Draws a shape seen from `yaw` and `pitch`. Returns rgb rows.
pub fn draw(shape: &Shape, yaw: f32, pitch: f32, size: usize, centre: Vec3, span: f32) -> Vec<u8> {
    let (lit, solid) = photograph(shape, yaw, pitch, size, centre, span);
    lit.iter()
        .zip(solid)
        .flat_map(|(c, solid)| {
            if !solid {
                return [22; 3];
            }
            let c = (*c / (*c + 0.75) * 1.25).powf(1.0 / 2.2);
            c.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
        })
        .collect()
}

/// The light that arrives at each pixel, and whether anything is there.
pub fn photograph(
    shape: &Shape,
    yaw: f32,
    pitch: f32,
    size: usize,
    centre: Vec3,
    span: f32,
) -> (Vec<Vec3>, Vec<bool>) {
    let view = Mat4::from_rotation_x(pitch) * Mat4::from_rotation_y(yaw) * Mat4::from_translation(-centre);
    let k = size as f32 / span;
    let mid = size as f32 * 0.5;
    let mut depth = vec![f32::MIN; size * size];
    let mut out = vec![Vec3::ZERO; size * size];
    let lights = [
        (Vec3::new(-0.5, 0.8, 0.6).normalize(), Vec3::new(1.5, 1.15, 0.8) * 1.9),
        (Vec3::new(0.8, 0.3, -0.5).normalize(), Vec3::new(0.35, 0.5, 0.9) * 1.3),
        (Vec3::Y, Vec3::splat(0.35)),
    ];
    let points: Vec<Vec3> = shape.positions.iter().map(|p| view.transform_point3(Vec3::from(*p))).collect();
    let normals: Vec<Vec3> = shape.normals.iter().map(|n| view.transform_vector3(Vec3::from(*n))).collect();
    for t in shape.indices.as_chunks::<3>().0 {
        let i = t.map(|i| i as usize);
        let [a, b, c] = i.map(|i| Vec2::new(mid + points[i].x * k, mid - points[i].y * k));
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-6 {
            continue;
        }
        let lo = a.min(b).min(c).floor().max(Vec2::ZERO);
        let hi = a.max(b).max(c).ceil().min(Vec2::splat(size as f32 - 1.0));
        for y in lo.y as usize..=hi.y.max(0.0) as usize {
            for x in lo.x as usize..=hi.x.max(0.0) as usize {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w = [(b - p).perp_dot(c - p), (c - p).perp_dot(a - p), (a - p).perp_dot(b - p)]
                    .map(|w| w / area);
                if w.iter().any(|w| *w < -1e-4) {
                    continue;
                }
                let z: f32 = (0..3).map(|j| points[i[j]].z * w[j]).sum();
                let at = y * size + x;
                if at >= depth.len() || z <= depth[at] {
                    continue;
                }
                depth[at] = z;
                let n: Vec3 = (0..3).map(|j| normals[i[j]] * w[j]).sum::<Vec3>().normalize_or(Vec3::Z);
                let c: Vec3 = (0..3)
                    .map(|j| {
                        let c = shape.colors[i[j]];
                        Vec3::new(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])) / 255.0 * w[j]
                    })
                    .sum();
                let c = c.powf(2.2);
                let open = f32::from(shape.surface[i[0]][1]) / 255.0;
                let ember = shape.surface[i[0]][0] == Matter::Ember as u8;
                // Fire is hottest where it is thickest.
                let heat = n.z.max(0.0).powi(3);
                let hot = Vec3::new(1.0, 0.55, 0.16) * heat * heat * 0.9;
                let mut lit = if ember { c * (0.5 + 2.6 * heat) + hot * c.max_element() } else { Vec3::ZERO };
                let shiny = if shape.surface[i[0]][0] == Matter::Iron as u8 { 1.6 } else { 0.18 };
                for (d, l) in lights {
                    let h = (d + Vec3::Z).normalize().dot(n).max(0.0).powf(24.0);
                    lit += c * l * (d.dot(n).max(0.0) + h * shiny * 2.0) * (0.25 + 0.75 * open);
                }
                out[at] = lit;
            }
        }
    }
    let solid = depth.iter().map(|d| *d > f32::MIN).collect();
    (out, solid)
}
