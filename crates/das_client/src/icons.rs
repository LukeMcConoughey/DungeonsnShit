//! Pictures for abilities and boons, drawn from what they do.

use crate::{art::fractal, palette, session::Content};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use das_rules::{
    ContentDb,
    content::BoonDef,
    effects::{AbilityDef, DamageKind, Effect, ProcAction, Shape, Status},
    stats::Stat,
};

/// One picture for each boon, in the order of the content.
#[derive(Resource)]
pub struct Emblems(pub Vec<Handle<Image>>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, engrave);
}

fn engrave(mut commands: Commands, content: Res<Content>, mut images: ResMut<Assets<Image>>) {
    let all = content.boons.iter().map(|b| images.add(emblem(b, &content))).collect();
    commands.insert_resource(Emblems(all));
}

fn emblem(boon: &BoonDef, db: &ContentDb) -> Image {
    // Anything that casts looks like what it casts.
    let cast = boon.effects.iter().find_map(|e| match e {
        Effect::Swap(_, to) => Some(to.id),
        Effect::Proc { action: ProcAction::CastOnSelf(a) | ProcAction::CastOnTarget(a), .. } => Some(a.id),
        _ => None,
    });
    if let Some(id) = cast {
        return icon_image(db.ability(id));
    }
    let steel = LinearRgba::rgb(0.6, 0.72, 0.9);
    let gold = LinearRgba::rgb(1.0, 0.7, 0.25);
    let blood = LinearRgba::rgb(0.9, 0.07, 0.06);
    match boon.effects.first() {
        Some(Effect::Stat(Stat::MaxHealth | Stat::Defence, _)) => plain_icon(steel, shield),
        Some(Effect::Proc { .. } | Effect::Stat(Stat::LifeOnHit, _)) => plain_icon(blood, heart),
        Some(Effect::Stat(Stat::CritRange | Stat::CritPower, _)) => plain_icon(gold, star),
        Some(Effect::Stat(Stat::MoveSpeed, _)) => plain_icon(steel, dodge_shape),
        Some(Effect::Stat(Stat::Recovery | Stat::FocusGain | Stat::Affliction, _)) => {
            plain_icon(LinearRgba::rgb(0.3, 0.45, 1.0), eye)
        }
        Some(Effect::Area(_) | Effect::Echo(_)) => plain_icon(gold, ripples),
        Some(Effect::Pierce(_) | Effect::ExtraProjectiles(_)) => plain_icon(steel, arrows),
        _ => plain_icon(LinearRgba::rgb(1.0, 0.42, 0.2), blade),
    }
}

fn line(p: Vec2, a: Vec2, b: Vec2, w: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - w
}

fn shield(p: Vec2) -> f32 {
    let q = Vec2::new(p.x.abs(), p.y);
    let side = q.x - 0.58 + (q.y + 0.1).max(0.0).powi(2) * 0.75;
    let body = side.max(-q.y - 0.68).max(q.y - 0.78);
    let boss = q.length() - 0.17;
    body.max(-(body + 0.12)).min(boss)
}

fn heart(p: Vec2) -> f32 {
    let q = Vec2::new(p.x.abs(), p.y + 0.1);
    let lobe = q.distance(Vec2::new(0.31, -0.16)) - 0.35;
    let point = (q.x + q.y * 0.86 - 0.55).max(-q.y - 0.08) * 0.75;
    lobe.min(point)
}

fn star(p: Vec2) -> f32 {
    let q = p.abs();
    let long = (q.x * 5.0 + q.y - 0.88).min(q.y * 5.0 + q.x - 0.88) * 0.24;
    let r = Vec2::from_angle(0.785).rotate(p).abs();
    long.min((r.x * 5.0 + r.y - 0.5).min(r.y * 5.0 + r.x - 0.5) * 0.24)
}

fn eye(p: Vec2) -> f32 {
    let lens = p.distance(Vec2::new(0.0, 0.55)).max(p.distance(Vec2::new(0.0, -0.55))) - 0.95;
    let lid = lens.max(-(lens + 0.1));
    lid.min(p.length() - 0.2)
}

fn ripples(p: Vec2) -> f32 {
    let r = p.length();
    [0.12, 0.42, 0.74].iter().map(|at| (r - at).abs() - 0.07).fold(9.0, f32::min)
}

fn arrows(p: Vec2) -> f32 {
    [-0.42f32, 0.0, 0.42]
        .iter()
        .map(|y| {
            let q = Vec2::new(p.x, p.y - y);
            let tip = Vec2::new(0.7 - y.abs() * 0.5, 0.0);
            let shaft = line(q, Vec2::new(-0.7, 0.0), tip, 0.045);
            let head = Vec2::new(-0.2, 0.15);
            shaft.min(line(q, tip, tip + head, 0.05)).min(line(
                q,
                tip,
                tip + head * Vec2::new(1.0, -1.0),
                0.05,
            ))
        })
        .fold(9.0, f32::min)
}

fn blade(p: Vec2) -> f32 {
    let q = Vec2::from_angle(0.785).rotate(p);
    let edge =
        (q.x.abs() - 0.13 * (1.0 - (-q.y - 0.55).max(0.0) * 2.6).max(0.0)).max(-q.y - 0.92).max(q.y - 0.38);
    let guard = (q.x.abs() - 0.34).max((q.y - 0.42).abs() - 0.06);
    let grip = (q.x.abs() - 0.06).max((q.y - 0.65).abs() - 0.22);
    edge.min(guard).min(grip)
}

pub fn image(size: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// A small picture of what an ability does, in the colour of what it does it with.
pub fn icon_image(def: &AbilityDef) -> Image {
    const N: u32 = 128;
    let oil = def.inflicts.iter().any(|i| i.status == Status::Oiled);
    let c = if oil {
        LinearRgba::rgb(0.55, 0.38, 0.62)
    } else {
        palette::damage(def.damage.map_or(DamageKind::Physical, |d| d.kind))
    };
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    let segment = |p: Vec2, a: Vec2, b: Vec2, w: f32| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, t)) - w * (1.0 - t * 0.75)
    };
    for y in 0..N {
        for x in 0..N {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let d = match def.shape {
                Shape::Arc { degrees, .. } if degrees > 100.0 => {
                    let q = p - Vec2::new(-0.15, 0.35);
                    let ring =
                        (q.length() - 0.78).abs() - 0.16 * (1.0 - (q.to_angle() + 0.9).abs() * 0.55).max(0.0);
                    ring.max((q.to_angle() + 0.9).abs() - 1.5)
                }
                Shape::Arc { .. } => {
                    let head = (p - Vec2::new(0.28, -0.28)).rotate(Vec2::from_angle(0.785)).abs()
                        - Vec2::new(0.36, 0.2);
                    segment(p, Vec2::new(0.2, -0.2), Vec2::new(-0.7, 0.7), 0.09).min(head.max_element())
                }
                Shape::Projectile { count, blast, .. } => {
                    if count > 1 {
                        (0..count.min(5))
                            .map(|i| {
                                let a = -1.57 + (f32::from(i) - 2.0) * 0.36;
                                let o = Vec2::new(0.0, 0.8);
                                segment(
                                    p,
                                    o + Vec2::from_angle(a) * 1.45,
                                    o + Vec2::from_angle(a) * 0.45,
                                    0.09,
                                )
                            })
                            .fold(9.0, f32::min)
                    } else {
                        let r = if blast > 0.0 { 0.36 } else { 0.22 };
                        segment(p, Vec2::new(0.34, -0.34), Vec2::new(-0.75, 0.75), r)
                    }
                }
                Shape::Nova { .. } => {
                    let a = p.to_angle();
                    let spikes = ((a * 4.0).cos() * 0.5 + 0.5).powi(2);
                    (p.length() - 0.34 - spikes * 0.42).max(0.2 - p.length())
                }
                Shape::Dash { .. } => (0..3)
                    .map(|i| {
                        let o = Vec2::new(i as f32 * 0.42 - 0.62, 0.0);
                        let q = Vec2::new(p.x - o.x, p.y.abs());
                        segment(q, Vec2::new(0.35, 0.0), Vec2::new(-0.1, 0.55), 0.12)
                    })
                    .fold(9.0, f32::min),
                Shape::Fissure { lanes, .. } => {
                    // Cracks: one deep one, or several from a centre.
                    if lanes == 1 {
                        let a = segment(p, Vec2::new(-0.05, 0.2), Vec2::new(-0.35, 0.85), 0.2);
                        let b = segment(p, Vec2::new(-0.05, 0.2), Vec2::new(0.12, -0.25), 0.17);
                        a.min(b).min(segment(p, Vec2::new(0.12, -0.25), Vec2::new(-0.05, -0.9), 0.15))
                    } else {
                        let n = f32::from(lanes.min(6));
                        (0..lanes.min(6))
                            .map(|i| {
                                let d = Vec2::from_angle(f32::from(i) / n * std::f32::consts::TAU - 1.57);
                                segment(p, d * 0.22, d * 0.88, 0.15)
                            })
                            .fold(9.0, f32::min)
                    }
                }
                Shape::Zone { delay, duration, .. } if duration == 0.0 && delay > 0.0 => {
                    let a = segment(p, Vec2::new(0.25, -0.85), Vec2::new(-0.3, 0.05), 0.12);
                    let b = segment(p, Vec2::new(0.35, -0.02), Vec2::new(-0.3, 0.05), 0.1);
                    a.min(b).min(segment(p, Vec2::new(0.35, -0.05), Vec2::new(-0.25, 0.85), 0.16))
                }
                Shape::Zone { .. } => {
                    let pool = Vec2::new(p.x, (p.y - 0.45) * 2.3).length() - 0.72;
                    let drops = [(0.0, -0.45, 0.2), (-0.42, -0.1, 0.12), (0.42, -0.18, 0.14)]
                        .iter()
                        .map(|(x, y, r)| p.distance(Vec2::new(*x, *y)) - r)
                        .fold(9.0, f32::min);
                    pool.min(drops)
                }
            };
            data.extend(tint(d, p, c));
            data.push(255);
        }
    }
    image(N, data)
}

/// Colours a glyph from its signed distance: white-hot along the upper left,
/// deep at the edge, glowing into a smoky background.
fn tint(d: f32, p: Vec2, c: LinearRgba) -> [u8; 3] {
    let ink = (0.5 - d * 34.0).clamp(0.0, 1.0);
    let body = (-d * 7.0).clamp(0.0, 1.0);
    let slope = ((-p.x - p.y) * 0.35 + 0.55).clamp(0.0, 1.0);
    let halo = (1.0 - d.max(0.0) * 1.9).clamp(0.0, 1.0).powi(3) * 0.42;
    let smoke = fractal(p.x * 0.5 + 0.5, p.y * 0.5 + 0.5, 3, 77);
    let back = (0.025 + 0.16 * smoke * smoke) * (1.25 - p.length() * 0.75).max(0.1);
    [c.red, c.green, c.blue].map(|k| {
        let glyph = k * (0.35 + 0.5 * slope) + (0.75 * body * slope + 0.10) * (0.4 + 0.6 * k);
        let ground = back * (0.35 + k) + halo * k;
        let v = ground + (glyph - ground) * ink;
        (v.clamp(0.0, 1.0).powf(0.45) * 255.0) as u8
    })
}

/// Pictures for the two buttons that are not abilities.
pub fn plain_icon(color: LinearRgba, shape: impl Fn(Vec2) -> f32) -> Image {
    const N: u32 = 128;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for i in 0..N * N {
        let p = (Vec2::new((i % N) as f32, (i / N) as f32) + 0.5) / N as f32 * 2.0 - 1.0;
        data.extend(tint(shape(p), p, color));
        data.push(255);
    }
    image(N, data)
}

pub fn flask_shape(p: Vec2) -> f32 {
    let belly = p.distance(Vec2::new(0.0, 0.25)) - 0.48;
    let neck = (p.x.abs() - 0.15).max((p.y + 0.35).abs() - 0.35);
    let lip = (p.x.abs() - 0.25).max((p.y + 0.68).abs() - 0.07);
    belly.min(neck).min(lip)
}

/// A boot print with speed behind it.
pub fn dodge_shape(p: Vec2) -> f32 {
    let dash = |y: f32, from: f32, to: f32| {
        let x = (p.x - (from + to) * 0.5).abs() - (to - from) * 0.5;
        x.max((p.y - y).abs() - 0.055)
    };
    let q = p - Vec2::new(0.3, 0.0);
    let ring = (q.length() - 0.4).abs() - 0.1;
    let arrow = ring.max(-(q.x + 0.15)).max(0.0 - q.y - 0.42);
    let head = (q - Vec2::new(-0.05, -0.42)).abs().element_sum() - 0.2;
    arrow.min(head).min(dash(-0.42, -0.75, -0.1)).min(dash(0.0, -0.85, -0.35)).min(dash(0.42, -0.75, -0.1))
}
